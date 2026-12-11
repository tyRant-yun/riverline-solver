# HU turn chance reference

[CPU code map](README.md) · [Game and units](../../docs/research/ir-protocol.md) · [Benchmark records](../../benchmarks/README.md) · [Wide turn](#full-two-street-turn-trial-on-576--407-intact-combinations)

**Question.** Which parts of exact weighted heads-up traversal can be packed or shared without changing the physical game or the accepted average strategy? Topology, replay, training and successful archival answer different questions. None alone proves production readiness.

<a id="two-street-betting-topology"></a>
<a id="flop-topology-foundation"></a>
<a id="forced-responses-retain-topology-but-not-regret-buffers"></a>
## Method: represent physical deals, not equiprobable public labels

Weights at a node are original combo weights multiplied by each player's action reach. Joint mass is their product for disjoint hands compatible with the board, and zero otherwise. A turn node exposes 48 public river labels, but every legal private deal permits only 44; on flop the respective pairs are 49/45 and 48/44. A card's probability is its compatible mass divided by (the number of legal next cards per private deal × the total compatible mass). Equity is undefined when the branch has zero compatible mass.

A fold returns unmatched chips. A call moves matched investments to the next pot and reduces remaining stacks; the river uses its own menu and OOP acts first. An effective all-in retains the public runout without more betting. Shared topology or rank preparation cannot share strategy across distinct ordered histories. Compute BR by integrating over compatible hidden opponents **before** maximizing at one observable information set.

| Exact check | Result |
|---|---|
| AA versus KK, board 2c 3d 7h 9s, pot 200 cbb | Two losing rivers: centered OOP EV 100 × (42 − 2) / 44 cbb. |
| AA:1, QQ:2 versus KK:1, AcKs:1/2 | Centered EV −50/11 cbb; river Ac excludes one AA combo. |
| Turn bet/call with real river actions | Valid IP BR 75/11 cbb versus invalid opponent-aware 50 cbb. |
| Weighted flop checkdown | 5,940 legal ordered runouts, OOP EV 4200/143 cbb. |

See [IR](../ir/), [turn policy](turn_policy.rs), [checkdown](turn.rs), and [independent replay](../../tests/oracle/turn_best_response.py).

<a id="independent-turn-process-interface"></a>
## Process contract and reproduction

Monetary fields and quality targets are centibb (100 cbb = 1 bb). The two examples use a shared effective stack and street menus `cap/oop-bets/ip-bets/oop-raises/ip-raises`, expressed in pot basis points; `-` is an empty list. Give positive physical weights. Absolute amounts, multiples and all-ins differ; see [typed parser](postflop_args.rs).

```text
turn-export 2c,3d,7h,9s 200 300 10 AcAd:1,QcQd:0.5 KcKd:1,AcKs:0.25 0/5000/-/-/- 0/5000/-/-/- 1000 0.2
flop-export 2c,3d,7h 200 300 10 AcAd:1,QcQd:0.5 KcKd:1,AcKs:0.25 0/5000/-/-/- 0/2500/-/-/- 0/2500/-/-/- 1000 0.2
```

The [turn exporter](turn_export.rs) and [flop exporter](flop_export.rs) send progress records to stderr. Collect stdout provisionally; validate successful exit, entire artifact and request identity before independent replay and commitment. No completed success snapshot follows a rejected shape or missed target. An interrupted process may leave partial bytes and must not publish them. A Windows Job Object guard is verified before use; it caps **native process committed memory**, not total system, working set or GPU usage. A test child under 32 MiB rejected 96 MiB while allowing 2 MiB; bounded turn at 64 MiB succeeds, 1 MiB is denied. See [guard](native_memory.rs) and [Windows API](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_extended_limit_information).

```powershell
$env:RIVERLINE_TURN_RECEIPT = Join-Path $env:TEMP ("turn-" + [guid]::NewGuid().ToString("N") + ".tsv")
$env:RIVERLINE_FLOP_RECEIPT = Join-Path $env:TEMP ("flop-" + [guid]::NewGuid().ToString("N") + ".tsv")
cargo +1.85.1 test --release --offline --locked --manifest-path src/cpu/Cargo.toml --test turn_policy -- --nocapture
cargo +1.85.1 test --release --offline --locked --manifest-path src/cpu/Cargo.toml --test flop_policy -- --nocapture
python -B tests/oracle/turn_best_response.py $env:RIVERLINE_TURN_RECEIPT
python -B tests/oracle/flop_snapshot.py $env:RIVERLINE_FLOP_RECEIPT
```

<a id="bounded-turn-solving-2026-12-10"></a>
<a id="bounded-exact-three-street-training"></a>
<a id="width-stress-result-not-a-performance-comparison"></a>
<a id="accuracy-diagnosis-outside-the-normal-process-work-envelope-2026-12-10"></a>
<a id="matched-work-alternating-cfr-experiment"></a>
<a id="bounded-independently-advanced-factored-flop-trainer"></a>
<a id="small-range-exact-fast-path-and-representative-width-gate"></a>
<a id="medium-short-stack-research-fixture"></a>
<a id="hu-3-bet-pot-four-turn-sizes-stricter-convergence"></a>
<a id="exact-fold-blocker-aggregation-same-full-cpu-audit"></a>
### Bounded evidence

| Case | Result | Limit |
|---|---|---|
| 2×2 turn, 200 cbb pot, 300 cbb stack | 582 nodes/rows, 200 rounds, 0.173317619659 cbb; both seats' EV and BR independently matched. | Not arbitrary turn width. |
| Turn projection variations | Both seats bet: 1,600 rounds, 0.1284060 cbb, 2,610 pages; two sizes: 600, 0.1582245, 1,746; raise: 400, 0.1165274, 1,266. | Not packaged product evidence. |
| 2×2 three-street betting | 57,042 nodes/rows, 300 rounds, 0.113609141442 cbb. | Synthetic limited ranges. |
| Same 57,042 nodes, simultaneous 4×4 | At 400 rounds: 0.634216865692 cbb. Best of the 2,000-round diagnostic checkpoints: 0.202122422189 at 1,800. No pass at 0.20 cbb. | Raising the time limit was insufficient. |
| Same 4×4, alternating | 0.074882347431 cbb at 200 rounds (400 passes); 114,084 rows independently verified. SHA-256 `51b45096e12b615c73f33944eb4d546b06d0ba61ba840e4368f69252f42a7316`. | Matched passes, not wall time. |
| Same topology, 8×8 | Ordinary scalar work gate rejects. Separate factored route attained 0.163413677794 cbb at 140 rounds; accepted SHA-256 `5ae698b80bfd1f2a42164d4d1bc9f7eb4d457f54f0daa91cad154151996c0d19`. | Research result, not wider packaged admission. |
| Short stack 12×12 / 14×14 | 19,165 nodes, 128 MiB guard, 120 s host deadline. At 60 rounds: 0.1803296849277003 / 0.17826001520130408 cbb; 86,472 / 100,884 rows. | Separate topology from the 57,042-node case. |

Reproduce the last row with the [medium fixture driver](../../benchmarks/flop_medium_review.mjs). Snapshot hashes are `f3e1716ecb05778a83607392acdcffe3da6e180f4b6ae17839868cffc7edffff` and `2d0bee97d378748107afa6f0f75216250c8148cdeced3ddb05ad25ba0b94ae9b`. The medium guard retains 1M hand-node and 4M independent pair-audit bounds.

<a id="product-query-contract-probe"></a>
<a id="independent-process-lifecycle-and-cutover-matrix"></a>
<a id="selected-path-flop-product-contract"></a>
### Study and projection checks

[Turn job](../../benchmarks/test_turn_job_probe.mjs), [study reopen](../../benchmarks/test_turn_study_probe.mjs) and [cutover](../../benchmarks/test_turn_cutover_matrix.mjs) probes check wrong/missing engine, timeout, cancellation, non-attainment, modified bytes and reopen. They are isolated, not product-store or installer tests. The [turn bridge](../../benchmarks/turn_product_bridge.py) verified 1,164 pages and 2,328 rows, including all 48 labels at two chance nodes. The [flop path fixture](../../benchmarks/flop-product-paths.json) and [contract check](../../benchmarks/flop_product_accept.mts) cover seven paths for each seat (14 pages), including a river fold refund. Conditional action EVs must reconstruct displayed EV, and unreachable values must remain unavailable. Root-centered EV is not the same as display-node EV.

<a id="separate-terminal-winner-from-street-investment"></a>
<a id="rank-and-blocker-aggregation-for-a-single-river-terminal"></a>
<a id="frozen-river-public-tree-cross-check"></a>
<a id="frozen-turn-factored-reach-check"></a>
<a id="frozen-flop-factored-reach-check"></a>
<a id="frozen-flop-training-increment-parity-test-only"></a>
<a id="streaming-training-regret-and-exact-wide-storage-census"></a>
<a id="in-place-updates-under-a-frozen-strategy"></a>
<a id="board-compatible-factored-action-banks"></a>
<a id="cache-immutable-compatible-base-range-mass-per-board-and-seat"></a>
<a id="frozen-wide-weighted-terminal-both-seats"></a>
## Implementation: remove duplicated work without removing outcomes

The [factored trainer](flop_factored_train.rs) keeps a frozen per-pass mix with regret and average banks. Regret uses opponent action reach; average strategy uses own reach and compatible opponent **base** mass, with public chance/blocker weighting in both. Decision-local updates stream postorder. A failed partial update poisons the trainer. Forced probability-one decisions stay in the logical tree and TSV, but need no action bank. Blocked hands preserve canonical identifiers and export coverage without taking packed slots. Shared per-board base mass and rank plans never reuse dynamic action reach.

The [terminal evaluator](terminal_mass.rs) subtracts per-card opponent mass and restores the identical combination only for total compatible mass. Ties enter neither strict win nor strict loss. Near numerical cancellation for a positive small residual it replays a direct scan. Preserve reduction order with scratch reuse. Rank comparison may be reused for different histories but the stake and refund always derive from that specific node.

| Validation | Evidence |
|---|---|
| Fixed river | 7,230 terminal rows and 3,912 action/node CFVs against direct pairs. |
| Fixed turn/flop | Turn: 50,995 CFVs including 1,920 all-in values. Flop: 646,476 and 201,360 CFVs on full and short-stack fixtures. Agreement below 1e-9 cbb. |
| Frozen training increments | Nine replays, 1,369,008 compared regret/average cells; maximum absolute disagreements 3.98e-13 and 1.78e-15. Not a convergence series. |
| Wide terminal scratch | 498×712 board-bound plans, fresh vs reused bitwise; [Python oracle](../../tests/oracle/wide_terminal.py) verified 3,630 fields over 266,031 compatible pairs (max error 2.30e-12). Median 78.09→42.61 µs per both-seat call; nine alternating groups of 96. Warm terminal only. |

<a id="same-artifact-allocation-ablation"></a>
<a id="canonical-runout-rank-memoization"></a>
<a id="preregistered-medium-profile"></a>
<a id="pass-boundary-training-profile"></a>
<a id="sampled-terminal-attribution"></a>
<a id="reuse-showdown-bucket-storage"></a>
### Attribution and allocation ablations

On the bounded 2×2 game all three paired outputs matched as time to first audited TSV fell 2,846→1,088 ms. A separate rank-memoization ablation measured 1,036→939 ms on the success and 7,669→6,216 ms on a quality miss, with unchanged archive/no-archive behavior. Neither compares to the historical engine.

At fixed 14×14, cap and hash, scratch reuse (278d629 vs 68bf231) yielded 26.864/27.052/27.601 s before and 4.011/4.088/3.617 s after in three paired alternating tests. Training medians were 22.400 and 2.670 s. A prior half-pass measurement attributed 97.7% of that run's training to CFV/regret traversal; independent terminal sampling estimated ~20.34 s showdown cost including access and allocations. Do not infer a general fraction or whole-tree speedup from terminal-only timing.

<a id="shape-and-process-peak-separate-the-work-and-memory-gates"></a>
<a id="guarded-full-width-input-preflight"></a>
## Resource gates on intact ranges

Separate the expanded public count, actual compatible pair-node visits, selected payload bytes and measured process peak. In the 57,042-node reference, the [shape check](../../benchmarks/flop_shape_check.py) counted 144,198, 720,990 and 3,028,158 visits per pass for 2×2, 4×4 and 8×8. The last exceeds the 1M scalar reference gate and is not a measured solve. Keeping one signed winner byte per physical final-card pair instead of a separate payoff per pair/node reduced selected payload 456,336→2,704 B per pair. This does not measure peak. There are 9,507 forced decisions in the fixture.

[Guarded stdin admission](flop_capacity_stdin.rs) can carry intact ranges beyond 4,096-character argv fields (versioned ASCII frame up to 256 KiB, two range fields at most 96 KiB each); it does not loosen solver work caps. The synthetic 498×712 weighted game on 8h 7d 2c has 322,218 compatible pairs, pot 500 cbb, stack 9,750 cbb. Its restricted 57,042-node census counts 69,020,820 possible hand-node slots, 23,006,940 dense and 21,158,060 live action cells. Three f64 banks would save a calculated 44,373,120 B by packing, before maps or other overhead. Neither the restricted solve nor the richer rejected topology passed the 0.50 cbb target. Range/menu pruning would create a different case.

<a id="product-size-acceptance-fixture-full-weighted-hu-3-bet-flop"></a>
<a id="theory-guided-per-street-sizing-and-opt-in-defender-check"></a>
<a id="cuda-starting-point-on-the-actual-hu-line"></a>
<a id="gpu-resident-two-dimensional-reach-batch-control"></a>
<a id="complete-range-cpu-training-checkpoint-research-optional-after-product-scope-change"></a>
<a id="practical-full-range-cpu-baseline-distinct-from-a-wide-tree-stress-test"></a>
### Real-range three-street cases

The non-distributed local reference follows SB open 2.5 bb, BB 3-bet 10 bb, SB call. On 8h 7d 2c (pot 20 bb, 90 bb behind) the original 682/466 positive hands become 607/427 only after public blockers; 236,209 private pairs are compatible. The [capacity driver](../../benchmarks/hu_3bet_full_flop_capacity.mjs) and [capacity report](../../docs/research/SRP-DEPTH-WIDTH-ACCEPTANCE.md) separate count, training, and verified archive.

| Exact variant | Evidence |
|---|---|
| Four opening sizes both players; one raise per street | 11,015,226 nodes, 4,871,939,160 live cells; 108.90 GiB for three f64 banks, hypothetical 36.30 GiB for two f32, before overhead. Compact census only. |
| Four sizes, no raises | 3,744,558 nodes, 37.75 GiB for three f64 banks, no training proof. |
| Theory-guided balanced, defender checks flop only, defender checks all streets | 191,844 / 127,896 / 57,042 nodes; 81,065,600 / 54,043,044 / 18,080,524 live cells. Defender-check affects only opening bets on selected streets, not facing-bet responses; not a general default. |
| Defender checks flop only, full uniform fixed-policy audit | 127,896 nodes; EV ±641.1497048474 cbb, BR 1580.9704661305 and 802.1572117732 cbb, half NashConv 1191.5638389519 cbb. 512 MiB guard; exact fold-blocker optimization measured 63.225/63.590 s before and 13.344/13.798 s after, not interleaved. No training. |
| Same flop-only-check tree, two alternating rounds | 62ea964 to 5bdd64e, independent one-off observations: 62.565→26.525 s and 34.556→13.969 s training, same diagnostic EV/BR. Half NashConv 958.324315 cbb. No independent wide audit or archive. |
| 57,042-node practical full-range diagnostic | [Frozen case](../../benchmarks/cpu_practical_full_flop_baseline.mjs), 1,280 MiB cap, two rounds 6.775 s and 814.541088790 cbb; twelve rounds 30.026 s and 75.3969837964 cbb (3.76985% pot). Both miss 2 cbb; no archive. |

For the four-size raise tree, exact live action cells are 38,258 at flop, at most 484,025 turn-local, 102,153,731 per full turn subtree, or 2,179,845 per ordered river tile. The latter is ~49.89 MiB at 24 B/cell; this excludes all overhead. A tile is a storage boundary, not an independent game: mean policy, reach and continuation must still couple tiles in the original order. [GPU terminal controls](../../benchmarks/PERFORMANCE-GPU-ACCEPTANCE.md) and their [raw receipt](../../benchmarks/results/hu-3bet-cuda-terminal-batch-20261211.json) compare fixed reach rows, not complete training.

### Width is not equivalent to RAM: two opening sizes + one raise

This separate configuration uses the reference weights, 20 bb pot, 90 bb stack, 1 bb minimum, both seats 33%/75% opens and one 2.5× raise to the facing wager. The archived @1 is a cap; new syntax includes a cap plus explicit depth. Both systems realize Raise(1650) after Bet(660). A defender-check diagnostic leaves both facing raise menus available.

- Archived SHA-256 `bd9205ec0b7c51456979d8fefd4de7d74535ce277f7dd2ae157309869e60ce0e`. Full flop estimated 10,532,458,984 B uncompressed and 5,353,706,984 compressed; rejected at 2 GiB. Defender-check variant estimated 2,142,120,556 B, then missed 90 s at 5.6535797 cbb, no archive. Historical e31403a rejected intact ranges at the 4,096-byte argv limit before build.
- Compact census: 2,624,418 full nodes, 1,161,165,456 action cells (~25.95 GiB three f64 banks); defender-check 549,207 nodes and 213,224,661 cells (~4.77 GiB). Partition estimates are not peak process measurements.
- Archived 551×386 river saved/reopened at 1.21866 cbb, 90 rounds, ~23 ms one cold observation. The [guarded new river](../../benchmarks/hu_3bet_wide_river_proof.mjs) preserved all requested actions across 27 public states: 160 rounds, 1.63295753695 cbb, independently reopened 4,685 policy rows. Not a matched performance ratio or packaged integration.
- The [six-by-six multisize turn control](../../benchmarks/hu_3bet_multisize_example.mjs) reached 1.669985343096 cbb (0.0835% of root pot) in 160 alternating rounds, 3,045 nodes and 8,112 checked rows. The simultaneous reference at 300 rounds only reached 8.902632740149 cbb. Different schedules/cadences do not imply an elapsed speedup.

### Full two-street turn trial on 576 × 407 intact combinations

The [guarded trial](../../benchmarks/hu_wide_turn_trial.mjs) starts on turn and admits 11,115 nodes, the intact weighted ranges, same 20 bb pot/two opens/2.5× raise, 220-round cap and target 2 cbb (0.1% of pot). New routes use a 1 GiB committed-memory guard. These are single cold observations, not a repeated matched speed series.

| Route | Rounds | Half NashConv | Cold wall | Artifact |
|---|---:|---:|---:|---|
| Alternating CFR+ | 220 | 4.9355578631 cbb | 81.050 s | None: target miss |
| Alternating DCFR (alpha 1.5, beta 0, gamma 3, no restart) | 180 | 1.9975773135 cbb | 68.222 s | 138,638,748 B TSV |
| Same DCFR with focused active-seat training | 180 | 1.9975773135 cbb | 47.375 s | Byte-identical TSV |
| Archived on the matched request | 210 | 1.8644742966 cbb | ~6.05 s | 21,341,653 B native; reopened |

The [raw CSV](../../benchmarks/results/wide-turn-training.csv), [summary](../../benchmarks/results/wide-turn-summary.json) and [research paper](../../docs/research/WIDE-TURN.md) document the new controls. SHA-256 for both DCFR outputs: `c7df4f2dc7b18ba299c2886c5d3657486d57cace1484bbf2c8c165949175f29c`. Separate [direct-pair NumPy replay](../../tests/oracle/wide_turn_snapshot.py) took ~22.25 s and reproduced both EVs/BRs and 2,033,827 rows including root sizes and first raise. The archive formats and replay boundaries differ, and no repeated legacy/new end-to-end series exists. This is a research attainment result, not a portable product, space win or speed claim.

## Next validation

Test exact tiled frozen-policy CFV/BR before attempting broad strategy banks. Reuse rank/card structure without approximating reach or erasing legal tiny positive entries. A new precision path needs the same target, unchanged game and a separate replay. Report counted work, resource rejection, quality timeout, stop-to-archive, independent verification and first usable query as distinct outcomes.
