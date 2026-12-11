# Locked comparison scope: HU core, round 1

**Comparison identity:** historical CPU rows labeled “old” / “legacy” use the archived Riverline wrapper around `b-inary/postflop-solver@9d1509f`. SHA-256s below pin the executable, not the upstream source. See [baseline identities](BASELINES.md) for other campaigns.

## Question and scope

Can the independent CPU or CUDA route return a reusable result faster than the fastest valid historical route on the same six games? These locked cases define that question; the six-node river measurements below answer a smaller question about convergence and fixed overhead. The original six heavy flop/turn boards in [cases.json](cases.json) are a separate cohort.

## Locked method: cases and legal actions

| Case | Starting board | Range |
| --- | --- | --- |
| river-dry | 2c 7d Jh 9s 4c | Symmetric full |
| river-paired | Qs Qd 4c 2s 8c | Weighted IP |
| turn-connected | 8s 7h 2d 6c | Weighted IP |
| turn-monotone | Ts 9s 8s 2h | Symmetric full |
| flop-rainbow | 8s 7h 2d | Symmetric full |
| flop-paired | Qs Qd 4c | Weighted IP |

Both seats include every board-disjoint physical combo. Symmetric full assigns 1 to all combos; weighted IP assigns 1 to IP pocket pairs, 1/4 to other IP combos, and 1 to all OOP combos. Both seats have 2,000 centibb effective stacks and a starting pot of 200. Every street allows both players to open for 50% or 100% pot and raise by an increment of 50% or 100% of pot after matching. Minimal open: 100 centibb. Max raises per street: 2. No rake, locks, lossy quantization or silent action/tree changes. Round monetary amounts half-up to centibb, skip sub-minimum raises except a cap-induced short all-in, cap at effective stack, compare the actual resulting tree before any timing, and don't declare parity if either backend models different legal actions. Lossless isomorphism may be compared in a separately labeled series if the reverse mapping also reproduces every requested row. Fixtures can be infeasible on this laptop; flag those and report capacity separately instead of pruning.

## Locked method: endpoints and scoring

Primary comparison: fastest defensible old product core baseline, starting with the CPU/Rayon build below; include old CUDA on its supported fixtures if faster and exact. Compare same machine, input, tree, output coverage and external half NashConv <= 0.50 centibb. Clock from submission to the first usable root query and a reusable solution artifact. Record builds, roots, output sizes, completion, peak memory, and phase times; test 3 cold and 7 warm paired observations separately. Use cold median as the primary end-to-end ranking, warm results and 1.0/0.10 centibb as separately labeled comparisons. Target geometric mean gain above 1 only when all six matched comparisons exist; disclose any regressions. Timeouts and different trees are never wins. The six-case cohort is not a completed independent benchmark. The separate wide-turn study in the [research index](../docs/research/README.md) does not substitute for these cases.

## Legacy runner discovery (observed, not a matched run)

The old portable CPU package's validate-river subcommand rejects the historical schema-8 streetMenus payload; do not drive that command for this comparison. The old CPU/Rayon build below accepted the unchanged historical wide river payload, produced a root query and native artifact, and reported quality-target after 30 iterations with 0.33597278594970703 centibb. This is a CLI smoke with self-reported quality; it is not an independent timing baseline on any locked case.

- Binary: OLD_EXE
- SHA256: e1d30beaf10751d91196649c26c05372f0ea565c5826e58578e98d599e875a37
- Engine commit in report: 9d1509fe5077d019825f833eed04b16d342dfda1
- Interface: measure-general-postflop INPUT.json OUTPUT.json, also emits OUTPUT.json.native.bin
- Smoke input: ARCHIVED_FIXTURES/river.json (hashed in cases.json).
- Root fields include strategy, action EV, reach/weights, equity, and own legal actions. Real comparison still needs a shared tree attestation and independent policy evaluation for both cores.

## Audited small river pilot (not P1 and not a timing comparison)

Run `python -B benchmarks/legacy_river_pilot.py OLD_EXE`. It pins the old binary by SHA256, solves the canonical half-pot case, reopens the artifact with the actual query command, verifies all six public nodes, and independently evaluates both legacy players' strategies. Measured output of the quality audit: OOP EV 33.33274226 and half NashConv 0.32397434 centibb. The old AllIn(100) and new Bet(100) are the same physical action at effective stack. Legacy omits zero-weight private rows. For the timing pilot freeze the equal coverage target explicitly (the same positive hands, full average policy, reusable artifact, and independent audit). At this diagnostic stage, there was no matched timed save/reopen path. The paired six-node pilot below supplies a separate, explicitly labeled measurement.

New CPU artifact diagnostic: `python -B benchmarks/new_river_pilot.py src/cpu/target/release/river-export.exe` writes an actual snapshot, then reopens it for a positive-combo root query and separately audits the reopened file. On the pilot it checked 32 quantities and half NashConv 0.18548648 centibb. This is a fixed-iteration test; its trace is not a scored ratio against the legacy quality-stop runner. Match the primary stopping and archive protocols before scoring, including how the benchmark accounts for process startup and independent checking.

The new pilot defaults to the same 0.50 centibb threshold and 100,000 max updates as the legacy pilot. Its snapshot records the actual stop count, and independent exact evaluation of the persisted snapshot is mandatory. New CPU vanilla CFR reached 0.49152606 after 2,200 iterations; legacy DCFR reached 0.32397434 after 120. This is not a fair per-iteration measure or an elapsed-time ratio. The subsequent paired pilot uses one outer clock from a fresh process through reopening and the first equal-coverage root query, recording the independent audit separately. The topology proof and zero-weight-row accounting above still apply.

## Paired six-node CPU pilot (separate from the six locked cases)

Run python -B benchmarks/matched_river_pilot.py OLD_EXE NEW_RIVER_EXPORT_EXE --target 0.2. The old runner must match the baseline SHA above; the new runner is the release-mode river-export compiled from the independent checkout at e92e6e1 (binary SHA-256 54b6d0c70f51b274d093f8f048bc0eeccdfa970bc0db68b6a61f678bba586138). Same Windows i7-14700HX, six public nodes, identical two positive OOP hands and one IP hand, pot 200 and effective stack 100 cbb. Both sides report every positive root policy row and corresponding action values after a real file reopen. Old AllIn(100) and new Bet(100) match the effective stack; an extra zero-weight row in the independent snapshot does not change the game. Seven sequential alternating pairs per threshold. Fresh processes, ordinary OS file-cache conditions, no warm solver sessions. Stop + artifact and root-ready are measured separately; external audits of the reopened solution are not included in either time. Raw trial times are in results/matched-river-pilot-20261211.csv.

| Target, cbb | Audited old / independent | Stop + artifact old / independent | Root-ready old / independent |
| --- | --- | --- | --- |
| 0.20 (0.1% of initial pot) | 0.17888546 / 0.19906191 | 7.05 / 23.26 ms | 18.30 / 24.05 ms |
| 0.50 | 0.32397434 / 0.49152606 | 6.50 / 7.54 ms | 17.38 / 8.36 ms |

The old native reader starts a second process to reopen and query; the independent TSV reader parses in the benchmark process. Thus, at 0.50 cbb the independent path is faster to query even though it is slightly slower to stop and save; this is not a faster solver kernel result. At the product-normalized 0.1% threshold the old stack also wins the end-to-end pilot (18.30 vs 24.05 ms). Quantities are medians, and only mean the two observed research interfaces on this tiny fixture. They do not demonstrate whole product performance, a wide case, a GPU comparison, or target geometric-mean speedup.
## Independent update-schedule ablation at 0.20 cbb

The archived CPU runner is pinned to e1d30bea... above; archived outer source 046d750 and dependency 9d1509fe5077d019825f833eed04b16d342dfda1 were inspected read-only. In the dependency, src/solver.rs uses alternating discounted regret/strategy updates with asymmetric positive and negative discounts, and src/utility.rs dispatches contiguous action-by-hand kernels with optional Rayon. Its terminal routine in src/game/evaluation.rs sweeps rank-ordered hands with card-removal mass. Independent src/cpu/lib.rs originally made simultaneous updates from nested f64 profiles and recursively walked once per hero hand, allocating vectors for action values and opponent reach. These are architectural differences, not measured per-round attributions. The strict tiny-tree pilot actually needed 200 versus 13,090 rounds at the same 10-round quality check cadence. No archived source was copied.

Two explicit research flags distinguish the interventions. --alternating-vanilla rematches after each seat update, keeps signed regret, and averages own-reach policies uniformly; --cfr-plus additionally clips accumulated regret to zero and weights the own-reach average by the one-based round. Neither becomes the default, changes the wire format, switches release engines, or changes either fixture. The two controls do not distinguish clipping from the averaging weight.

On the same Windows i7-14700HX and 6-node tree, seven alternating archived/new fresh-process pairs per mode, with an independent persisted-policy audit:

| New mode | New rounds / audited cbb | Stop + artifact old / new | Root-ready old / new |
| --- | --- | --- | --- |
| Simultaneous vanilla | 13,090 / 0.19906191 | 8.36 / 29.04 ms | 21.29 / 29.85 ms |
| Alternating vanilla | 160 / 0.16121090 | 7.48 / 5.05 ms | 19.26 / 5.94 ms |
| Alternating CFR+ | 90 / 0.17377525 | 7.13 / 4.81 ms | 18.41 / 5.72 ms |

Archived DCFR stopped at 200 rounds and 0.17888546 cbb in all of these pairs. The independent binary SHA-256 was 2dcfc0921f26340d2c807c3cb16dd15d5ea24e4ff305281f044fcda5c415e6e8 for every mode. Raw samples: results/matched-river-ablation-20261211.csv. Reproduce with --new-rule vanilla, alternating-vanilla or cfr-plus on the paired harness above. Updating seats alternately explains most of the round reduction on this one game. CFR+ gains another 70 rounds versus alternating vanilla, but both are near the fixed-cost floor of a fresh executable on this fixture. The current 3.22x root-ready ratio includes structurally different reopen processes; stop-plus-artifact is ~1.48x. Do not infer iteration throughput, full product performance or wide-range release acceptance. No warm or GPU series.
The existing asymmetric, weighted 45-node river holdout has both seats betting and a two-raise cap. At the same absolute 0.20 cbb threshold, simultaneous vanilla exhausted 100,000 rounds and emitted no snapshot, alternating vanilla passed in 2,870 rounds at 0.19685377 cbb, and alternating CFR+ passed in 320 rounds at 0.13880753 cbb. The independent rational replay verified 332 fields for each saved profile (max discrepancy below 7e-14). This is an independent-mode holdout only: the archived binary was not matched on its asymmetric game, and there is no elapsed ratio on this fixture.

Wide next gate: keep the intact 498x712 weighted ranges and exact menus. First check a frozen river board with the existing scratch-reuse kernel against a directly enumerated pair oracle in both directions. Record allocation/runtime and compare the fresh and reusable terminal paths before moving to multi-street benchmarks. For the 57,042-node restricted flop, the naive pair-node bound is 20,225,724,192 and even the packed three action banks account for roughly 484 MiB before tree, rank cache, verifier and artifact. Verify bounded audit and account for memory phases; do not simply raise the cap or reuse a narrower game as launch proof.
### Memory and saved bytes, same strict six-node pilot
On the same Windows i7-14700HX, seven alternating 0.20 cbb old-DCFR vs independent-CFR+ runs were instrumented with Windows GetProcessMemoryInfo on the actual solve subprocess; its process handle was retained through termination. This excludes host and separate archive-query processes. Median OS peak working set was 6,230,016 vs 5,009,408 bytes (5.94 vs 4.78 MiB, ~20% lower). Median reported peak commit charge was 1,118,208 vs 761,856 bytes. Equal quality threshold was independently met (0.17888546 vs 0.17377525 cbb). The respective native binary and TSV artifacts were 11,024 vs 1,028 bytes, not equal formats and not comparable product package sizes. Do not extrapolate this process-footprint pilot to full-width solving or interpret the example's 128 MiB process limit as observed peak. Raw seven-per-mode measurements: results/matched-river-memory-20261211.json; rerun with python -B benchmarks/matched_river_memory.py OLD_EXE NEW_RIVER_EXPORT_EXE --target 0.2 --new-rule cfr-plus.
