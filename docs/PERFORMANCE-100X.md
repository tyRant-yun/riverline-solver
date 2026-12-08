# Solver 100x performance experiment

2026-12-09. Owner: performance agent; source only, no product snapshot or service changes.

Initial ability: fixed upstream DCFR with exact runouts, chance isomorphism, optional u16 storage. Initial gaps: measured phase costs, parallel qualification, GPU kernels and qualified learning initialization data. This increment implements an isolated parallel backend, reproducible timings, native restore/query, and a real CUDA primitive. **100x remains unachieved.**

Frozen primary journey: legal full-range flop input -> same discrete tree and half-NashConv target -> finalized, saved native strategy -> root query. Controls: 128-combination turn and existing independent flop-only wager control. Input generator records complete floating point ranges and SHA256; quality target is 0.005 centibb, pot 200 centibb. Throughput pilots have a fixed iteration cap and do not count as converged solves. No range pruning or model truncation.

Owned files: this report, isolated performance-probe binary, optional Cargo feature, performance runner and build entries. Default release profiles, worker contracts and stored identities retain their meanings. Experimental results have an independent backend identity.

Acceptance: compare identical input/quality; phase timings and actual convergence; root query and native save; independent small-game oracle after numerical changes. Short pilots first, heavy runs serial. Baseline timeout only provides a lower bound. Cached results do not count as cold solves.

Machine: i7-14700HX (20 cores/28 threads), RTX4060 Laptop 8188MiB, driver 596.36. nvidia-smi works; nvcc/system CUDA toolkit not found. Referenced product compressed9 resource directory absent on this machine, so workloads will be explicitly regenerated.

## Delivered source and isolation

Base source `c445d67`; branch `codex/solver-performance-100x`. Fixed upstream and Rust1.85.1 retained. Default crate features remain empty. `experimental-parallel` enables fixed upstream rayon; `experimental-allocator` selects mimalloc only in the new binary. The `native` build additionally uses target-cpu=native, thin LTO and one codegen unit. Its executable is machine-specific. The default product executable does not acquire a new allocator.

`performance-probe INPUT OUTPUT CHECK_INTERVAL` accepts bounded existing schema inputs, runs the unchanged exact DCFR model, measures phases, finalizes, queries root/immediate children and saves an experiment-only native artifact. Every exit with a time limit receives a current BR check; `qualityReached:false` and `stopReason:time-limit` remain visible. Budget/iteration exhaustion never becomes quality success. The probe uses a distinct memo/backend identity and refuses overwrite. `query NATIVE OUTPUT` loads only that experiment memo under a 4GiB bound and returns a root query. Process termination cancels an experiment; this binary does not implement the product's JSON worker protocol.

Product snapshots, UI, component locks, user solution libraries and services were not changed. New source is not a product release.

## Frozen workloads and actual results

All ranges are complete explicit floating point maps. Generator and artifacts are under `.artifacts/performance100x/` (ignored). Final measurement includes cold child startup, final strategy, native save and root/child query; no existing solution is loaded into a cold solve. Memory below is actual peak working set, not just the engine allocation estimate.

| Workload | Baseline wall | Candidate wall | Ratio | Final quality / status |
| --- | ---: | ---: | ---: | --- |
| Full 1176/1176 flop, 20 DCFR steps | 23.273s | 3.741s | 6.22x | Both 13.9241476 centibb; iteration cap, target **not** reached |
| 128/128 turn, target 0.005 centibb | 0.442s | 0.104s | 4.26x | Both 560 steps, 0.00486946 centibb; target reached |
| Small flop F02, target 0.005 centibb | 0.233s | 0.159s | 1.46x | Both 630 steps, 0.00224304 centibb; target reached |
| Supplementary compressed full-width proxy, 2 steps | 24.965s | 4.152s | 6.01x | Both 2185.81567 centibb; target 0.5 **not** reached |

Candidate in final rows uses 16 rayon threads. An earlier ordinary 8-thread rayon build completed the 20-step full flop in 4.567s (CFR 2.896s). Native/LTO/mimalloc at 8 threads took 4.497s (CFR 2.911s): no material full-width gain from allocator/vector compilation was established. This is why further allocator micro-optimization was not treated as the path to 100x.

Full flop input: board 2c7dJh, pot200, stack2000, uniform complete ranges, fixed per-side flop100/turn150/river225, no raises, exact all runouts; input SHA256 `22493309015a25f3a94716deeafdcd804a354271d11f6e7ea96fa161560c10c1`. Final baseline binary SHA256 `35a329cb83fda5ee0b1b8abb375cb9904e135e1ee01fc8488f53cdcb5a07cfd8`; candidate `6f3da5705f0cdcd8c47b31f0d560625972e4c00f7280d6e1d2413de046860d41`.

| Full flop phase | Baseline | Candidate 16 threads |
| --- | ---: | ---: |
| Input/build/terminal precomputation | 179.95ms | 163.24ms |
| Allocation | 0.25ms | 1.38ms |
| CFR 20 steps | 17805.83ms | 2227.38ms |
| BR quality checks | 2451.60ms | 353.35ms |
| EV + finalize | 1938.24ms | 193.22ms |
| Root/child queries | 22.79ms | 24.37ms |
| Native save | 696.92ms | 627.83ms |
| Peak working set | 1742082048 bytes | 1775038464 bytes |

The full flop CFR traversal improves 7.99x, but save/startup and other traversals limit end-to-end improvement. Construction is not the dominant cost. Upstream already uses chance isomorphism and O(hands) rank-ordered showdown passes; a naive pairwise GPU showdown matrix would increase work.

One bounded 120-second candidate convergence experiment, same full flop and same strict target, performed 837 steps, final half-NashConv **0.0104167461 centibb**, wall121.300s including publication, peak1777016832 bytes. It did not reach the 0.005 target. Earlier checkpoints: step50=0.9866624, 100=0.2636993, 400=0.0446150, 650=0.0165172 centibb. These are measurements, not a time-to-convergence extrapolation. A first attempt was killed by an erroneous old 90-second outer runner timeout; it yielded only a log and is not counted as a completed result. The outer bound is now input budget +30 seconds. Only the affected run was repeated.

The strict primary target 0.005 **centibb** is 100x tighter than the historical product pilot's 0.5 centibb/0.005BB; neither timing nor input may be silently conflated. The supplementary schema9 proxy explicitly uses Ad3h7c, pot2000/stack9000, uniform full ranges and each street `50%` bet / `1000c1r` bounded raise, target0.5centibb, input SHA256 `a787524806e013c75459772d614fa2bcb4b46145aee94a328e8e837c8d990cef`. It is a different input from the absent historical conditioned ranges/menu. Compression estimate3295220704 bytes; actual peaks baseline3302662144/candidate3342016512 bytes. CFR2 steps improves 9347.84 ->832.96ms (11.22x), BR8010.50->953.60ms, finalize5893.27->594.65ms, save1266.26->1339.54ms. No 100x cold completion claim is supported by this proxy either.

## Real GPU experiment and neural route

`scripts/solver-cuda-regret-probe.py` runs an actual hand-written PTX regret-matching kernel through the installed CUDA driver. It requires Windows/nvcuda and numpy; no toolkit/torch, driver installation or downloaded model. Buffers are deterministic **synthetic regret arrays**, not a solved poker tree. Shape1024 nodes x4 actions x1176 hands; 19267584 bytes each input/output, total38535168 GPU bytes. Includes all-negative and all-zero uniform fallback. Compared with independently vectorized numpy: maximum absolute error0.

Isolated recorded run: cold context/PTX JIT74.39ms, HtoD3.0643ms, kernel0.191165ms, DtoH2.7614ms, numpy CPU13.684ms. Kernel-only ratio71.58x; transfer-inclusive primitive ratio2.27x. An earlier isolated run gave kernel0.16826ms/CPU15.9788ms (94.97x), illustrating why a near-100x primitive must not be called 100x solving. A measurement while the CPU convergence run was active is retained locally but excluded from the primary comparison.

The executable GPU primitive is a feasibility artifact, **not integrated CFR**, and provides no poker strategy quality claim. The next architectural work is a resident GPU tree/layer layout, fused regret/reach/CFV propagation and batched rank/blocker terminal passes, with the full same-game final BR gate. Per-leaf transfer from the existing recursive CPU solver would be slower. The 8GiB device budget must include all regret/strategy/reach/CFV/scratch buffers, not just the current compressed estimate.

No neural model was trained or substituted. Existing environment has numpy but no torch/cupy/numba and no qualified held-out full-model strategy/value dataset in this task. A learned initialization needs provenance-bound game/range/tree data and a way to import strategy/regret state (not currently exposed by this adapter), followed by the same final exact-model BR gate. Training/inference speed or approximate truncation cannot be reported as exact cold solve speed. This is an explicit remaining gap, not a dependency failure that blocked the CPU/CUDA work.

## Verification and reproduction

2026-12-09 Windows actual checks: optional-feature general_postflop suite9 passed,0 failed/ignored/filtered, including closed-form equilibrium, exact future runout values, cancellation, iteration-cap status and schema8 worker/native identity. Independent physical runout enumeration + normal-form LP/BR verified both final F02 strategies: LP value1.509068524BB, actual1.509068508BB, NashConv0.0000448655BB, action EV max error0.000000136256BB, equity max error0.000000015701BB. Both strategies/quality matched. CUDA primitive max error0. Native compressed proxy restored in a fresh process: load1180.96ms, root query9.51ms, root exactly equal to saved report. Process termination during the wide experiment exited and published no JSON/native. No storage format or numerical algorithm was changed; broad corruption matrices, Bot and product/browser gates were not rerun.

```powershell
node scripts/solver-performance100x.mjs generate
node scripts/solver-performance100x.mjs build baseline
node scripts/solver-performance100x.mjs build native
node scripts/solver-performance100x.mjs run baseline flop reproduce
$env:RAYON_NUM_THREADS='16'
node scripts/solver-performance100x.mjs run native flop reproduce
node scripts/solver-performance100x.mjs run baseline control reproduce
node scripts/solver-performance100x.mjs run native control reproduce
# Optional separate 120-second convergence experiment, not an expected pass:
node scripts/solver-performance100x.mjs run native flop-convergence reproduce 50
py scripts/solver-cuda-regret-probe.py
node scripts/solver-tool.mjs performance-test
node scripts/solver-tool.mjs performance-clippy
node scripts/solver-tool.mjs fmt
.artifacts/solver/oracle-venv/Scripts/python.exe benchmarks/solver/verify_performance100x.py .artifacts/performance100x/control.baseline.reproduce.json .artifacts/performance100x/control.native.reproduce.json
```

Use a fresh output tag; overwrite is refused. The independent oracle environment already existed and requires the existing requirements.txt; no package installation was needed for validation. Raw JSON, native files and logs remain local/ignored. Final status: **100x objective not achieved**. Strongest currently runnable exact candidate is opt-in CPU parallel; qualified complete turn/control speedups and incomplete full-width measurements are distinguished above. Product integration remains a main-agent decision and requires an explicit experimental backend contract; this binary is not a drop-in worker protocol replacement.
