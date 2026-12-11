# GPU-first solver improvement: four implementation lanes

> Historical design proposal, not the current release gate. Start with the [documentation map](../README.md) and [measured results](../../benchmarks/README.md).

Success is a functionally comparable HU postflop solver and a measured improvement over the old core on the six locked same-tree cases. Verify real GPU solve/save/reopen and exact CPU fallback. The 100x stretch goal is end-to-end time at the same independently verified quality; never infer it from the number of lanes or an isolated CUDA kernel. Use the frozen benchmark matrix in task 04. No old product/checkout edits, remote push, global installs or framework migration in this phase.

## A. Research and architecture (task 01)

1. Freeze a tiny public DAG input contract: stable action/tree hashes, public-card and private-combo indexing, stable topology order, sizes/stacks/raise rules, units, root/terminal payoffs and quality. A tree-shape hash alone cannot conceal changed per-combo reach or altered payoffs. Produce a legacy/new first-divergence report on a materialized river tree; match actual action sets before timing.
2. Model memory and traffic per phase from actual counts. Permanent arrays: topology, rank indices, regret and average policy. Transient arrays: reach/CFVs/staging; identify lifetimes and permitted aliasing. Quote both host/device high-water. CPU/GPU admission includes available memory minus reserve and simultaneous allocations, not nominal VRAM. Start one job/device; increase overlap only after stable exclusive results.
3. Compare deterministic forward/backward level scheduling to subtree tiles, and graph replay versus measured launch overhead. Find the dominant section using measured wall/transfer/kernel evidence; keep an unoptimized control. DCFR/CFR+ candidates may be tested separately from vanilla CFR to distinguish iterations-to-quality from iteration throughput. Plane of suit isomorphism, lossy state or neural leaves stays separate and opt-in; no implicit game reduction.
4. Use source-review notes, Brown and Sandholm DCFR (https://arxiv.org/abs/1809.04040), Li and Huang GPU-CFR (https://arxiv.org/abs/2609.11923), and NVIDIA timing/data movement guidance (https://docs.nvidia.com/cuda/cuda-c-best-practices-guide/). Those results motivate experiments, not claims about Riverline.

## B. CPU reference and fallback (task 02)

1. Keep the small f64 oracle and frozen-policy fixtures independent of the GPU implementation. Complete weighted turn mixed strategies and CFR; extend the same public DAG to ordered flop runouts. Verify with the Fraction oracle and deliberate hidden-information counterexamples.
2. Build a credible CPU contender and exact fallback: cache card/rank topology and worker scratch, partition independent work with deterministic reductions, report 1/2/4/8/tuned threads and peak working set. Avoid starting OOM work or silently changing a tree; cancel/reject cleanly. CPU takes small jobs where GPU initialization and copy dominate.
3. Interchange artifact includes schema, input and tree fingerprints, actual backend, average policy, reach, action EV and queryable root. Forced CPU and fallback must produce equivalent output coverage, not just root EV. CPU only audits periodic frozen snapshots; never perform the GPU iteration redundantly on the CPU.

## C. CUDA implementation (task 03, main path)

1. **Resident river step**: independent device primitives for strategy normalization, forward reach, terminal blocker-aware aggregation, backward child values, and regret plus realization-weighted average update. First use deterministic FP32 math with narrow fixtures and f64 audits. Verify each primitive, then assemble one complete frozen-profile river iteration with per-action differences and no step-specific host copies.
2. **Resident river solve**: upload SoA topology and initial ranges once, keep persistent arrays on device, run batched iterations with explicit synchronization, pull only audit checkpoints and final results, write/reopen/query artifact. Add launch count and bytes. Compare a simple dispatch loop vs CUDA graph/replay using confirmed profile data, then try fusion/coalescing only at measured hot kernels. Do not lower precision or prune to obtain a performance win.
3. **Turn/flop**: batch runouts by topology/occupancy while respecting blockers and parent posterior; account for 44/45 actual outcomes per private deal. Reuse invariant topology/rank maps, never merge policies of different public histories. Fit scratch with level coloring or exact tiling, then model returns/reduction. Do not page full state over PCIe every iteration. Compare capacity boundaries on 8 GiB, use exact CPU fallback where GPU is unavailable, or refuse when neither can admit.
4. **Usability**: emit device, runtime, launch evidence, peak VRAM, route, reason, cancellation and recoverability. Forced GPU fails clearly; auto may retry CPU once if safe. No silent CPU-as-GPU, no partial success artifact. Do not treat the current driver-only PTX tests as production GPU support.

## D. Independent validation and comparison (task 04)

1. Freeze canonical river pilot, including legacy protocol, identical actual actions, ranges/cards and independent BR. Measure time to quality and first opened result on old/new CPU before attempting the full suite. GPU forced and auto are separate arms with actual-route receipts.
2. Freeze six heavy cases (two per street), include all results and memory rejections; P1 same-tree ratios never count unequal work. Use tuned legacy and tuned new, score cold/warm separately, time probe/build/H2D/iterations/D2H/audit/artifact/query, retain failure traces. Test small routing latency, GPU device/toolchain availability, synthetic OOM, recoverable device faults, and deterministic fallback against the prior acceptance contract.
3. Acceptance checkpoints: G1 before optimizing = exact reference and actual topology parity; G2 = full GPU river with real solve/save/reopen plus audit; G3 = two-street and flop scale/capacity; G4 = confirmed six-case benchmark above old core with quality, failure and tail data. Report no score for missing pairs.

## Operating order

Keep two concurrent lanes when available: CUDA resident primitives (C) and CPU/oracle or benchmark pilot (B/D). Architecture (A) supplies contracts and resolves discrepancies rather than opening a third quota-heavy model. Run heavy experiments exclusively. After each verified task, log the biggest remaining risk, choose the next bounded acceptance test, and continue without routine approvals or chat updates. Same half-hour schedule applies; independent work can proceed between wakes. Use low-cost local tests directly when Codex reports quota limits.
