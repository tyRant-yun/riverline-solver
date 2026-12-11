# Engineering numbers: keep provenance and scope

## Question

Which part of one solve must improve before GPU acceleration can change the user-visible result? A kernel measurement is useful only when its workload and its place in the time budget are known. This note distinguishes published counters, historical local receipts, and prospective experiments; none substitutes for a matched Riverline end-to-end benchmark.

## Published reference, not a Riverline performance target

- [GPU-CFR, tables 3 and 4](https://arxiv.org/html/2609.11923v1#S7): on A100 and the authors' 83,040-infoset HU turn subgame, graph replay measures 0.397 ms/iteration, eager GPU 0.617, and their 8-thread CPU 5.360. Table 4 separately reports ~4.23 s build and ~301 ms capture including first replay. The headline is not the end-to-end speedup of our full-range solver, and is not a comparison with our Rust baseline or our RTX 4060. Using the paper's medians as an illustrative cold model only, 301 ms / (0.617 - 0.397) ms is about 1,370 iterations to amortize capture against eager. Real threshold needs matched local batches and the actual expected number of solves per topology. Explicitly distinguish same-topology reuse with updated ranges from reusing prior regrets.
- [Pinned GPU-CFR fused source](https://github.com/lbn187/GPU-CFR/blob/4524b727642ffc99055d7c51d9eff11744155c27/gpu_cfr/kernels/triton_fused.py#L1-L64): use it as a concrete level-scheduling/fusion experiment, not a kernel count or occupancy target for CUDA C++ or PTX. The promising measurement is launch count and wall time with identical work before and after fusion. Verify record timestamps and operations before equating captured graph submissions with device launches.
- [postflop-solver source](postflop-source-review.md) provides existing CPU terminal/card-strength behavior, range mass and per-node action semantics. [TexasSolverGPU runtime instructions](https://github.com/bupticybee/TexasSolverGPU#runtime-files) demonstrate versioned NVIDIA fallbacks as a packaging reference. Its public repo does not expose production GPU kernels, so don't infer kernel sizes, occupancy or relative speeds from it.

## Measured locally, but on earlier restricted fixtures

Read the six old CUDA phase receipts in the old solver benchmark folder, at the matching input hashes (details in the old PERFORMANCE-NATIVE-BACKENDS-2026-12-10.md). RTX 4060 Laptop:

| Worker scope, sample range (3 per group) | River | Turn |
| --- | ---: | ---: |
| Solve wall | 145-150 ms | 460-506 ms |
| Iterations | 10-13 ms | 58-65 ms |
| Prefix preparation | 15-17 ms | 134-140 ms |
| Driver/PTX init | 36-38 ms | 37-44 ms |
| Independent best response | 22-33 ms | 109-125 ms |

The old product-runner E2E numbers are different: CPU/CUDA medians 38/639 ms river and 147/1067 ms turn with a preliminary CPU size estimate outside the timer. Do not subtract one clock from the other or compare restricted cases with the new P1 suite. In the archived CUDA worker phase receipts, the formula T/(T - iterations) would cap the improvement from eliminating iterations alone at roughly 1.07-1.10x river and 1.14-1.15x turn, assuming timings do not overlap and everything else stays fixed. This is an upper bound illustration for those receipts, not an optimization estimate. Start by measuring topology build, rank/prefix setup and CPU audit; a faster kernel alone cannot fix this cold path.

Current original resident primitive (task 03, 74f78f9) has 1,081 action rows and 128 launches, one 30,268-byte H2D and one 17,296-byte D2H, max FP32-vs-f64 absolute accumulator error 4.81e-05. Payload bytes do not measure device memory traffic, graph use, exploitability or elapsed solver time.

## Decisions to measure, not assume

1. **Graph or eager:** test equal numbers of completed updates with the same tree and quality audit; measure first capture, eager per-update cost, replay cost, and whole cold solve. Evaluate one-shot and same-topology rebuild-free runs separately (1, 2, 10 solves). Compute local break-even from the measured incremental setup cost and per-update savings; if savings are <=0, skip capture. No borrowed iteration threshold.
2. **Stable topology / new ranges:** audit cache keys for board, effective stack, action/payoff rules and compatible combo indexing. Vary only range weights in reuse trials; reset regret and average accumulators before independent solves. Report host preparation per run and combined RAM/VRAM peak, not only persistent array bytes.
3. **VRAM and launch shape:** distinguish physical/display-free, requested, live allocated, reserved after capture and peak scratch. Do not use published A100 memory counters or the old smoke's 64 MiB margin as a production default. Exercise configured caps and admission/fallback under synthetic pressure. Benchmark candidate block sizes 64/128/256 and row groupings as trials, not tuning conclusions. Use real measured occupancy, spill counters and time to quality to justify changes.
4. **Progression:** first get a real river iteration with independent row audit and a phase/transfer ledger. Then test repeated solve with reuse and end-to-end quality before tuning dispatch or choosing a GPU/CPU routing threshold.
