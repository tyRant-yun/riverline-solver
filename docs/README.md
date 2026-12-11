# Documentation map / 文档导航

[English home](../README.md) · [中文首页](../README.zh-CN.md) · [Benchmark atlas](../benchmarks/README.md) · [中文图集](../benchmarks/README.zh-CN.md) · [Research index / 研究索引](research/README.md)

## Start with your question / 按问题查阅

| I want to… / 我想… | Start here / 从这里读 |
|---|---|
| Understand the solver design / 理解设计 | [Architecture](research/architecture.md) → [betting-tree IR and units](research/ir-protocol.md) → [CPU code map](../src/cpu/README.md). |
| Compare algorithms and the old reference / 对照算法与旧内核 | [CFR / CFR+ / DCFR](research/ALGORITHMS.md) → [benchmark identities](../benchmarks/BASELINES.md) → [postflop-solver source review](research/postflop-source-review.md). |
| Reproduce a result / 复现实验 | [Atlas and harness map](../benchmarks/README.md) → [locked comparison protocol](../benchmarks/HEAD-TO-HEAD.md) → [oracle contract](../tests/oracle/RIVER-CROSSCHECK.md). Start with the public small fixtures before looking for optional local ranges or archived binaries. |
| See what the CPU actually supports / 查 CPU 当前边界 | [River export](../src/cpu/EXPORT.md), [turn path](../src/cpu/TURN.md), and [three-street capacity/acceptance](research/SRP-DEPTH-WIDTH-ACCEPTANCE.md). A tree census, a quality-approved candidate, and a product-reopened result are distinct. |
| Read the CUDA experiments / 查 CUDA | [CUDA lab](../cuda/README.md) → [GPU acceptance](../benchmarks/PERFORMANCE-GPU-ACCEPTANCE.md). Microbenchmarks do not certify full-tree solve. |
| Review sources and reuse restrictions / 查来源 | [Reference implementations](OPEN-IMPLEMENTATIONS.md) and [source provenance](research/source-provenance.md). Provenance is not a license grant. |

## Historical plans / 历史记录

The [coordination plan](CODEX-PLAN.md), [research task](01-research.md), [CPU/oracle task](02-cpu-oracle.md), [CUDA task](03-cuda.md), [benchmark task](04-benchmark.md) and [GPU-first proposal](research/GPU-FIRST-EXECUTION.md) are dated design records. Read current capability from the home page and evidence from the atlas rather than treating old task assignments as active requirements. [Research results](../benchmarks/RESEARCH-RESULTS.md) preserves older campaign measurements alongside newer linked evidence.
