# River policy TSV v1

**Problem.** Learned policies need an audit boundary that does not depend on the training loop's in-memory interpretation. The historical v1 river exporter is that boundary for two authored cases; [guarded v2](#standalone-guarded-river-snapshot-v2) is a separate native route.

## Reproduce v1

From the repository root, build [the exporter](export.rs), then run the [independent cross-check](../../tests/oracle/RIVER-CROSSCHECK.md). Arguments are `[--cfr-plus|--alternating-vanilla] half-pot|asymmetric [max_iters [target_centibb]]`. The historical default is 20,000 simultaneous vanilla CFR rounds. The snapshot contains the learned average, not the current iterate or the frozen policy in [cases.json](../../benchmarks/cases.json). Optional quality stopping checks every ten rounds and at the cap; a miss does not emit a success snapshot.

```powershell
cargo run --offline --release --manifest-path src/cpu/Cargo.toml --target-dir src/cpu/target --bin river-export -- half-pot
cargo run --offline --release --manifest-path src/cpu/Cargo.toml --target-dir src/cpu/target --bin river-export -- asymmetric
```

## Read v1 as a single document

UTF-8, tab delimited, one unquoted record per line; no separate column header. Seats are 0 (OOP) and 1 (IP). Monetary fields and centered values are centibb (cbb; 100 cbb = 1 bb).

| Record | Fields in serialized order |
|---|---|
| `river-policy` | version, case, completed rounds |
| `board` | five physical card labels in deal order |
| `game` | starting pot, OOP stack, IP stack, minimum bet, raise cap |
| `hand` | seat, physical combo, original nonnegative weight |
| `node` | ID (root 0), decision/fold/showdown, acting or folded seat (dash for showdown), OOP and IP contributions |
| `edge` | parent, action, child |
| `policy` | node, acting combo, action, average probability, conditional action EV, joint combo/path probability, path probability |
| `observed` | OOP EV, IP EV, OOP BR, IP BR, half NashConv |

Actions are `check`, `fold`, `call`, `bet-N` and `raise-N`; (N) is total river contribution. Every acting combo/action has a policy record, including zero-weight combos. `NA` in the action-EV field means no joint mass for the acting combo and public path. Otherwise the value is conditional on that information set: take the indicated action once, then follow the exported policy. Decimal values round-trip to binary64.

A fold transfers half the starting pot plus the folder's contribution; unmatched chips are returned. At showdown the winner receives half the starting pot plus matched contributions in centered payoff; a tie pays zero in centered units. Deal probability is proportional to the product of the two compatible weights. Best response chooses a single action for each acting combo and public history after integrating over hidden opponents. The independent verifier reconstructs these quantities rather than trusting `observed`.

The half-pot case matches the [analytic oracle](../../tests/oracle/exact.py) with root bet and facing-bet call probabilities substituted from the learned policy; combo card order is immaterial. Its OOP equilibrium value is (100/3) cbb. The asymmetric fixture has different stacks and menus, several raises, unequal weights and a shared-card blocker. Use the explicit tree for that fixture; the two-decision analytic manifest cannot represent it.

## Implementation reading

The historical reference implementation predates this comparison reading (revision `a5599f9`). It did not incorporate upstream code, tables or dependencies.

- [postflop-solver rank/blocker evaluator](https://github.com/b-inary/postflop-solver/blob/9d1509fe5077d019825f833eed04b16d342dfda1/src/game/evaluation.rs#L12-L165), [discounted updates](https://github.com/b-inary/postflop-solver/blob/9d1509fe5077d019825f833eed04b16d342dfda1/src/solver.rs#L208-L293) and [license](https://github.com/b-inary/postflop-solver/blob/9d1509fe5077d019825f833eed04b16d342dfda1/Cargo.toml): historical comparator uses rank-ordered reach and alternating DCFR, unlike the original small direct-pair, simultaneous reference.
- OpenSpiel v1.5 makes the distinction between [counterfactual reach](https://github.com/google-deepmind/open_spiel/blob/v1.5/open_spiel/python/algorithms/cfr.py#L265-L305) and [average-policy normalization](https://github.com/google-deepmind/open_spiel/blob/v1.5/open_spiel/python/algorithms/cfr.py#L82-L103) explicit. This crate uses its own public/card indices and physical compatibility, not the generic OpenSpiel engine or policy dictionaries.

## Standalone guarded river snapshot v2

The independent CLI advertises `bounded-river-tsv/2`; the guard applies on Windows x64:

```text
riverline-independent --memory-limit BYTES river-cpu-review BOARD POT STACK MIN OOP IP RIVER ROUNDS TARGET_CBB
```

The complete five-card board is the root, without a placeholder chance event. Menus use `cap/oop-bets/ip-bets/oop-raises/ip-raises`. This route runs alternating CFR+, checks after at most 20 rounds, and rejects invalid, unguarded or non-attaining requests without a completed snapshot. Do not interpret a diagnostic native route as a workbench feature or a broad capacity claim.

Authored 2×2 example: `Qh,8c,3d,6s,2c`, pot 1,000 cbb, stack 4,000 cbb, distinct opens and an IP 50% raise. It attained 0.889180528943 cbb (0.0889% of the pot) at 160 rounds. The independently reopened ten policy rows yielded the same EV and BRs under a separate five-card ranker. See [verification](../../tests/oracle/RIVER-CROSSCHECK.md) and the [comparison record](../../benchmarks/HEAD-TO-HEAD.md) before quoting timings.
