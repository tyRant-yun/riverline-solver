# River policy TSV v1

> The fixed-iteration v1 fixture below is historical. See [standalone guarded river v2](#standalone-guarded-river-snapshot-v2) and the [CPU code map](README.md) for active interfaces. The [postflop-solver comparator](../../benchmarks/BASELINES.md) is a separate build.

Run from the repository root. This v1 research exporter takes `[--cfr-plus|--alternating-vanilla] half-pot|asymmetric [max_iters [target_centibb]]`; the examples below use the historical defaults. Standard output is a complete single UTF-8 TSV document. By default it uses 20,000 simultaneous vanilla CFR iterations, deterministic traversal and realization-weighted averaging. The snapshot carries every legal action for every acting combo, including zero-weight combos.

```powershell
cargo run --offline --release --manifest-path src/cpu/Cargo.toml --target-dir src/cpu/target --bin river-export -- half-pot
cargo run --offline --release --manifest-path src/cpu/Cargo.toml --target-dir src/cpu/target --bin river-export -- asymmetric
```

Columns in order, no quoting or column header:

| Record | Fields after record name |
|---|---|
| river-policy | version, fixture, iterations |
| board | five rank/suit card labels in deal order |
| game | starting pot, OOP stack, IP stack, minimum bet, raise cap |
| hand | seat (0 OOP, 1 IP), physical combo, original nonnegative weight |
| node | integer ID (root 0), decision/fold/showdown, acting or folded seat (dash for showdown), contributions OOP and IP |
| edge | parent ID, action, child ID |
| policy | node ID, acting combo, action, average probability, observed conditional action EV, observed joint combo/path probability, observed path probability |
| observed | OOP EV, IP EV, OOP BR, IP BR, exploitability |

Actions are check, fold, call, bet-N and raise-N. N is the player's total river contribution. Monetary fields and centered EVs are centibb. A fold transfers half the starting pot plus the folder's contribution. A called bet or checked showdown transfers half the starting pot plus matched contributions to the winner, with zero on ties. Decimal fields round-trip to binary64. NA means the acting combo/path has zero joint mass. Action EV conditions on that information set, takes the specified action once, then follows the exported policy.

For audit, build the tree from node and edge records and deal disjoint physical combos with probability proportional to the product of the two hand weights. Recompute showdown, EV and BR independently. A BR chooses one action per acting combo and public history, averaging over compatible hidden hands before maximizing. Observed quantities are comparison targets. A downstream reader needs only the TSV.

Task 04 revision f738dcc708215194bee1279e4664d818eb316b2b has a single-bet river input in benchmarks/cases.json and tests/oracle/exact.py. For half-pot, use the same board, ranges, pot, effective stack and bet. Map root bet-100 policy rows into bet_probability and the facing call rows into call_probability. Combo card order is immaterial. The forced check after OOP checks yields the same showdown. The exported policy is the learned average. The manifest's frozen policy is a separate test input. The equilibrium OOP value is 100/3 centibb. The asymmetric fixture has different seat menus and stacks, unequal combo weights and a shared-card blocker. The v1 oracle manifest cannot represent its multiple raises, so the explicit tree is authoritative.

# Implementation reading

- postflop-solver revision 9d1509fe5077d019825f833eed04b16d342dfda1, AGPL-3.0-or-later. Its river evaluator filters impossible pairs using per-card reach totals, correcting double subtraction for identical hands. The no-rake showdown scan groups by strength. Riverline directly iterates compatible opponents for its small reference cases. Upstream's alternating DCFR discounts strategy history and applies different factors to positive and negative regrets. Riverline freezes one profile for both seats per iteration and accumulates own-reach-weighted average actions. Compression, unsafe memory access, discount schedules and the upstream evaluator were excluded. [River evaluation](https://github.com/b-inary/postflop-solver/blob/9d1509fe5077d019825f833eed04b16d342dfda1/src/game/evaluation.rs#L12-L165), [solver updates](https://github.com/b-inary/postflop-solver/blob/9d1509fe5077d019825f833eed04b16d342dfda1/src/solver.rs#L208-L293), [license declaration](https://github.com/b-inary/postflop-solver/blob/9d1509fe5077d019825f833eed04b16d342dfda1/Cargo.toml).
- OpenSpiel release v1.5, Apache-2.0. Its Python CFR traverses game histories, passes each player's reach forward, weights regrets with the other participants' reach and accumulates policy with the acting player's reach. It normalizes accumulated action weights per information set. Riverline uses physical hand and public node indices, integrates opponent reach over compatible hands and exports that normalized average. The generic game engine, policy dictionaries, linear averaging variant and Python dependencies were excluded. [Reach updates and license](https://github.com/google-deepmind/open_spiel/blob/v1.5/open_spiel/python/algorithms/cfr.py#L265-L305), [average policy](https://github.com/google-deepmind/open_spiel/blob/v1.5/open_spiel/python/algorithms/cfr.py#L82-L103).

Both upstreams were read for comparison after the reference implementation commit a5599f9. No upstream code, tables or dependencies were incorporated.

Optional quality stop: `river-export half-pot 100000 0.5` checks every 10 updates and at the cap; it emits the first accepted policy and the actual iteration count. Unmet targets fail without a success snapshot. Independent re-open audit on task 04 still applies.

## Standalone guarded river snapshot v2

The independent CLI now advertises `bounded-river-tsv/2`. Windows x64 only:
`riverline-independent --memory-limit BYTES river-cpu-review BOARD POT STACK MIN OOP IP RIVER ROUNDS TARGET_CBB`.
The exact fifth card is part of the root; there is no turn placeholder or chance event.
The street argument retains `cap/oop-bets/ip-bets/oop-raises/ip-raises` semantics.
It uses alternating CFR+, checks quality after 20-round chunks, and emits no completed
snapshot for a failed quality target, invalid input or missing verified memory guard.
The original `river-export` research fixture and the turn/flop snapshot contracts are unchanged.

Authored 2x2 case `Qh,8c,3d,6s,2c`, 1000/4000 cbb, with distinct opening sizes and an
IP 50% raise: 160 rounds, 0.889180528943 cbb (0.0889% of pot). The independent rational
oracle re-read 10 policy rows and reconstructed both EVs and best responses with its own
five-card rank. This is a native snapshot only and does not yet expose a river workbench
or imply broad tree capacity.
