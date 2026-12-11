# Benchmark atlas: Riverline Solver

**English** · [简体中文](README.zh-CN.md) · [Project home](../README.md) · [Baseline identities](BASELINES.md)

The **postflop-solver reference** is the archived Riverline CPU build around upstream `b-inary/postflop-solver@9d1509f`, not the stock upstream binary. The [baseline key](BASELINES.md) explains the raw labels and distinct CUDA/product families.

Start with the experiment table, not the fastest number. Each figure links to the original machine-readable evidence. Static SVGs are generated using Python standard library only; run `python -B benchmarks/generate_figures.py` or use `--check` to detect stale figures. This rerenders the charts and never starts a solver.

## Four charts to start with

### Wide turn: time to solution quality

![Wide turn: training seconds against pot-normalized exploitability, with a 0.1% target](figures/wide-turn-time-quality.svg)

**Why:** Faster iterations and faster convergence are different. The horizontal axis counts training only; the vertical axis is half-NashConv as a percentage of the root pot, on a log scale. The dashed horizontal line marks 0.1%.

**Readout:** On the 576 × 407 matched request, CFR+ missed the threshold. Both experimental DCFR paths reached it in 180 rounds and produced byte-identical TSVs. Active-seat traversal cut native start-to-candidate time from 68.22 to 47.38 s, while the postflop-solver reference wrote its native artifact in about 6.05 s. These are different artifact formats, and the new path is not a faster product result. [Curve CSV](results/wide-turn-training.csv) · [Wall time, size and checksum JSON](results/wide-turn-summary.json) · [Harness](hu_wide_turn_trial.mjs)

### Six-node river: when can the first strategy be read?

![Six-node river: paired median solve-and-save time and time to first queryable root](figures/matched-river-pilot-20261211.svg)

**Why:** Launching, saving and reopening can dominate tiny trees. Compare two quality targets, with seven fresh-process pairs per target; separate solve + artifact from first usable root.

**Readout:** At 0.5 cbb, the new path took longer to save but returned a queryable root sooner. At 0.2 cbb, do not carry over this conclusion. Neither case measures wide-range throughput. One cbb is 0.01 bb; pot-normalized values also depend on the root pot. [CSV](results/matched-river-pilot-20261211.csv) · [Harness](matched_river_pilot.py) · [Paired protocol](HEAD-TO-HEAD.md)

### Three-street single-raised pot: how large is the tree?

![Full tree versus BB-first-check: public nodes and live action cells](figures/srp-capacity.svg)

**Why:** Measure the structural cost of two sizes and up to one raise per street using identical 730 × 1,004 ranges. BB can still raise in the first-check variant. Each bar group has its own scale.

**Readout:** The full tree has 4.93M public nodes; the BB-first-check variant has 0.86M. The full tree was refused at 2 and 3 GiB. The smaller tree cleared the 3 GiB compressed preflight of the postflop-solver reference but timed out and wrote no archive. The chart shows structure, not time to solve or actual memory. [JSON](results/srp-capacity-summary.json) · [Acceptance notes](../docs/research/SRP-DEPTH-WIDTH-ACCEPTANCE.md)

### CUDA: how much device time does batching save?

![CUDA terminal microbenchmark: eight independent rows versus one batch per seat](figures/hu-3bet-cuda-terminal-batch-20261211.svg)

**Why:** Separate device work from the rest of execution. Compare eight separate row launches against an eight-row batch, per seat, on the RTX 4060 Laptop GPU.

**Readout:** Median device time fell on both sides. This does not measure training, transfer, initialization, or end-to-end latency. [JSON: host and device times, device bytes and error](results/hu-3bet-cuda-terminal-batch-20261211.json) · [Harness](hu_3bet_cuda_terminal_batch.py)

## All measurements, figures and raw data

| Experiment and chart | Raw evidence | Why run it / what to watch |
|---|---|---|
| [postflop-solver reference flop convergence](figures/legacy-flop-convergence.svg) | [CSV](results/legacy-flop-convergence.csv) | Observe convergence versus iteration on the archived CPU flop. Half-NashConv / root pot is converted to percent; logarithmic Y. Audit and cumulative update timings are preserved in the CSV. Not independent-engine convergence. |
| [postflop-solver reference flop update timing](figures/legacy-flop-update-times.svg) | [CSV](results/legacy-flop-update-times.csv) | Check if update cost is stable rather than inferring it from cumulative times; use `update_ms`, not the separate audit cost. |
| [Legacy-family product paired](figures/legacy-product-paired.svg) | [JSONL](results/legacy-product-paired.jsonl) | Detect whether analysis is usable after persistence, not just finished in memory. Both labels are historical Riverline builds around postflop-solver, not current independent versus old. Failed saves retain stop time; no fabricated query time or acceptance. See [product paths](flop-product-paths.json) and [head-to-head notes](HEAD-TO-HEAD.md). |
| [Matched river pilot](figures/matched-river-pilot-20261211.svg) | [CSV](results/matched-river-pilot-20261211.csv) | Split fresh-process solve + artifact from root-ready latency for the same toy tree. Seven paired runs per absolute cbb threshold; cold processes, ordinary OS file cache; independent audit separate. Signature/launch/artifact differences matter on such a short run. [Harness](matched_river_pilot.py). |
| [Matched river rule ablation](figures/matched-river-ablation-20261211.svg) | [CSV](results/matched-river-ablation-20261211.csv) | Isolate simultaneous vs alternating scheduling, then test CFR+ as a combined clipping + averaging change. Plot rounds on a logarithmic scale. Time/output data in CSV; reference old DCFR holds fixed. Don't infer wide-tree performance. [Harness and holdout](HEAD-TO-HEAD.md#paired-six-node-cpu-pilot-separate-from-the-six-locked-cases). |
| [Matched river memory](figures/matched-river-memory-20261211.svg) | [JSON](results/matched-river-memory-20261211.json) | Measure actual Windows solve-process memory instead of treating requested budget as usage. Separate working set from commit charge, seven samples for old DCFR vs independent CFR+ at 0.2 cbb. Excludes host and separate querying. [Harness](matched_river_memory.py). |
| [Restricted legacy CUDA rule ablation](figures/restricted-cuda-ablation.svg) | [CSV](results/restricted-cuda-ablation.csv) | Compare wall time for DCFR and CFR+ in each restricted river/turn profile. Raw rows preserve rounds, update time, transfer volume and memory to separate convergence from overhead. This is not independent CUDA or general three-street support. |
| [Wide HU 3-bet CUDA terminal batch](figures/hu-3bet-cuda-terminal-batch-20261211.svg) | [JSON](results/hu-3bet-cuda-terminal-batch-20261211.json) | Compare eight separate rows with one eight-row launch per seat. Seven measurements after setup on an RTX 4060 Laptop GPU; raw includes host clock, device-array bytes and numerical error. No private weights are in the file. [Harness](hu_3bet_cuda_terminal_batch.py). |
| [Wide turn convergence](figures/wide-turn-convergence.svg) · [active-seat ablation](figures/wide-turn-focus.svg) | [Curve CSV](results/wide-turn-training.csv) · [summary JSON](results/wide-turn-summary.json) | Separate the update rule from the traversal. CFR+ missed the threshold; the two discounted runs emitted byte-identical snapshots, with different time spent in training. No 10× claim; independent replay and old native-format sizes have different boundaries. [Harness](hu_wide_turn_trial.mjs) · [checks](../src/cpu/TURN.md#full-two-street-turn-trial-on-576--407-intact-combinations). |
| [Wide turn elapsed quality](figures/wide-turn-time-quality.svg) | [CSV](results/wide-turn-training.csv) | Compare quality by training seconds rather than matched round. The chart only plots observed checkpoints; missed runs are not extrapolated. |
| [Wide turn saved bytes](figures/wide-turn-artifact.svg) | [JSON](results/wide-turn-summary.json) | Byte-identical DCFR output was not smaller. CFR+ missed the target and did not emit a file; missing is not a zero-size solve. |
| [Three-street SRP capacity](figures/srp-capacity.svg) | [JSON](results/srp-capacity-summary.json) | Isolate structural size from preflight, measured peak memory and time to an actual saved solution. |

## Map from research questions to harnesses

| Question | Where to look | What this proves |
|---|---|---|
| Are weighted reaches, blockers, raises and chance values correct? | [`verify.py`](verify.py), [`cases.json`](cases.json), [exact oracles](../tests/oracle/), [river pilots](new_river_pilot.py) and [legacy crosscheck](legacy_river_pilot.py) | Pin and verify small exact fixtures, not real wide-flop performance. |
| Can we construct and inspect real candidate trees? | [3-bet example](hu_3bet_multisize_example.mjs), [theory preset](hu_3bet_theory_preset.mjs) and [preset tests](hu_3bet_theory_preset.test.mjs), [two-size one-raise example](hu_3bet_two_size_one_raise.mjs), [wide river proof](hu_3bet_wide_river_proof.mjs), [full-flop capacity](hu_3bet_full_flop_capacity.mjs) | Use explicit presets to measure the cost of tree shape and range separately; a preset cap is not a universal solver cap. |
| Are past CPU shape and acceptance paths reproducible? | [Practical CPU baseline](cpu_practical_full_flop_baseline.mjs), [stdin capacity](flop_capacity_stdin.mjs), [shape check](flop_shape_check.py), [medium review](flop_medium_review.mjs), [flop product acceptance](flop_product_accept.mts) | Structural count, runtime job, persisted result and product read are different gates. |
| Do turns cut over through the same contract? | [Cutover cases](turn-cutover-cases.json) and [matrix test](test_turn_cutover_matrix.mjs), [job probe](turn_job_probe.mjs) and [test](test_turn_job_probe.mjs), [study probe](turn_study_probe.mjs) and [test](test_turn_study_probe.mjs), [acceptance](turn_product_accept.cjs), [bridge](turn_product_bridge.py) | Cold/reopened/queryable product-path checks; use the declared product environment and matching executable. |
| How much do guardrails and scope cost? | [SRP harness](hu_srp_acceptance.mjs), [SRP notes](../docs/research/SRP-DEPTH-WIDTH-ACCEPTANCE.md), [protection matrix](solver_protection_matrix.mjs) | Retain timeout and budget records; the 4.93M-node census is not trained. Private input weights are intentionally not shipped. |
| Can CUDA reproduce CPU terminal values efficiently? | [Smoke](hu_3bet_cuda_terminal_smoke.py), [terminal batch](hu_3bet_cuda_terminal_batch.py), [PTX](hu_3bet_terminal_batch.ptx), [CUDA lab](../cuda/README.md) | Isolated correctness and elapsed time; VRAM accounting of declared arrays does not imply full process or full solver memory. |

Historical reports: [original research results](RESEARCH-RESULTS.md), [head-to-head measurements and sample caveats](HEAD-TO-HEAD.md), [GPU acceptance and what is still missing](PERFORMANCE-GPU-ACCEPTANCE.md) and [predeclared protocol](PROTOCOL.md). Harnesses that depend on archived binaries or private range fixtures cannot be reproduced from this source checkout alone. For comparisons, hold input/tree/output/quality fixed and always preserve failed trials.

[Read the CPU engineering lessons](ENGINEERING-LESSONS.md): paired wide-turn audit data, rejected optimizations, f32 precision checks and wide-flop capacity limits.
