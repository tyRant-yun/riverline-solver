# GPU-first solver improvement: four implementation lanes

## Research question

For which heads-up no-limit hold’em postflop workloads does a resident GPU backend reduce time to a **verified, reopened, queryable solution**? The comparison is against tuned CPU and the eligible historical [reference builds](../../benchmarks/BASELINES.md), not against an untuned CPU loop or a different tree. Small trees may favor CPU because context setup, dispatch, transfers and archive I/O can dominate. Wider trees offer more parallel work, but irregular branching, blocker calculations and the footprint of persistent state can limit that benefit.

## Evidence and limits

The [CUDA audits](../../cuda/README.md) establish three narrower results on an RTX 4060 Laptop: driver-loaded PTX executed synthetic terminal calculations; repeated FP32 regret updates kept their mutable state resident; one specialized six-node river tree completed a simultaneous update and agreed with independent enumeration. None establishes a general GPU scheduler, convergence on arbitrary trees, a supported GPU product path, or complete turn/flop solving. Historical terminal-batch timings in the [benchmark atlas](../../benchmarks/README.md) measure a different experiment; a faster terminal span does not imply a faster solve. An end-to-end 100× speedup is a stretch target, not a result.

## A. Research and architecture (task 01)

Freeze [the game contract](ir-protocol.md): weighted private combos, legal public runouts, actual actions and amounts, stacks, raises, units and payoffs. Record an input fingerprint and a topology fingerprint, then compare first divergence with the historical reference. A tree-shape hash alone does not show identical weights or payouts.

Count bytes and traffic by lifetime: persistent topology, rank indices, regret and average strategy; temporary reach, counterfactual values and staging buffers. Measure both host and device high-water marks. Preflight must consider simultaneously live allocations, current available capacity and reserve, not advertised VRAM.

| Candidate | Why test it | What could make it lose |
| --- | --- | --- |
| CPU traversal | Avoid GPU initialization and transfers; useful as a control and exact fallback | Wide, regular batches may exceed CPU throughput |
| GPU traversal by depth | Batch independent work and keep state resident; start with one exclusive job | Uneven branching and small levels can leave the device idle |
| Exact subtree tiles | Reduce peak temporary buffers and group similar work | Extra boundary reductions, launches and data movement may offset savings |
| CUDA graph replay or kernel fusion | Reduce launch overhead or intermediate global-memory traffic, respectively | Replay may not address bandwidth; fusion can increase register pressure or shrink occupancy |

Use a simple control before changing the execution plan. Compare data movement and event timings using [NVIDIA’s best-practices guide](https://docs.nvidia.com/cuda/cuda-c-best-practices-guide/). Changes to CFR updates, such as [DCFR](https://arxiv.org/abs/1809.04040), require a separate comparison of iterations to quality. [GPU-CFR](https://arxiv.org/abs/2609.11923) motivates data-parallel formulations, not Riverline performance claims. Do not silently introduce suit abstractions, compression with loss, or approximate leaves.

## B. CPU reference and fallback (task 02)

Use independent small-game oracles to compare values, action probabilities, blockers, chance and best responses, including counterexamples that detect accidental exchange of private information. Keep independent audits outside the GPU training loop. Use the same frozen game on both backends; an unavailable device may change the execution route, never the game or numeric acceptance gate.

Document the CPU baseline’s thread count, wall time and peak memory. Forced CPU and fallback must provide the same result schema and covered fields: input and tree fingerprints, actual backend, average strategy, reach, action EV and a queryable root. If neither backend can admit the job, return a structured refusal without a success artifact.

## C. CUDA implementation (task 03, main path)

1. **General river step.** Compare forward reach, blocker-aware fold/showdown, backward values, regret and strategy updates with the independent CPU reference on every relevant node and action. Start with deterministic FP32 state and independent higher-precision checks. The present six-node fixture does not substitute for this test.
2. **Resident river solve.** Upload topology and ranges once. Keep update state on the device across batched iterations; transfer only audit checkpoints and output. Count launches and bytes, then verify solve, persistence, reopening and a root query. Test graph replay or fusion only where phase measurements identify a bottleneck.
3. **Turn and flop.** Batch legal runouts while preserving blockers and posterior reach; do not merge policies of distinct public histories. Test scratch reuse or tiling on admitted cases, including capacity limits on the reference 8 GiB class device. Do not page full mutable state through PCIe each iteration.
4. **Routing and recovery.** Record the actual backend, device/runtime, resource peaks, cancellation and refusal reason. Forced GPU must fail clearly without fallback. Automatic routing may retry a recoverable GPU failure once on CPU after cleanup and RAM admission; cancellation never starts another backend.

## D. Independent validation and comparison (task 04)

Use the [head-to-head cases](../../benchmarks/HEAD-TO-HEAD.md) and [performance, capacity and GPU acceptance protocol](../../benchmarks/PERFORMANCE-GPU-ACCEPTANCE.md). First validate a canonical river pilot on identical input and action tree. Then run the frozen matched matrix, with two heavy cases per street. Report cold and warm results separately. Record build, allocation, transfers, training, accuracy checks, archive writing and first query. Record refusals and timeouts; do not compute speedup for missing pairs, different games, incomplete outputs or unmatched quality.

| Gate | Required result | Scope of a pass |
| --- | --- | --- |
| G1 | Independent correctness and actual topology parity | Same-game eligibility |
| G2 | Forced real-device river solve, independent audit, save and reopen | General river only |
| G3 | Verified turn/flop solutions and capacity outcomes | Tested deeper cases only |
| G4 | Matched six-case evidence against eligible tuned baselines, including failures and tails | Benchmark claim bounded to the reported suite |

## Operating order

Establish parity before optimizing. Keep the independent correctness work and CUDA implementation separable, but run scored heavy experiments exclusively. Publish the reference identity, hypotheses, negative results and remaining failure modes with the measurements. A passing primitive should move the next gate forward, not expand the supported-product claim.
