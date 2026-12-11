# Benchmark identities / 对照组身份

[Benchmark atlas](README.md) · [中文图集](README.zh-CN.md) · [Paired protocol](HEAD-TO-HEAD.md)

## Question / 问题

What implementation produced each benchmark row, and which parts of the pipeline were measured? / 每组结果由哪个实现产生，计时包含哪些环节？

## Implementation and provenance / 实现与来源

**The historical CPU comparison is a Riverline build powered by [b-inary/postflop-solver](https://github.com/b-inary/postflop-solver/tree/9d1509fe5077d019825f833eed04b16d342dfda1), engine revision `9d1509fe5077d019825f833eed04b16d342dfda1`.** The project wrappers handle input, limits, artifact writes and queries. Timings that include those steps are not timings from a stock upstream executable. This reference is retained for comparison; it is not a dependency of the active independent Rust crates. See the [archived Riverline workspace manifest](https://github.com/tyRant-yun/riverline-solver/blob/eb4f40fb2e6e2343ba2e4d23f3dae454961c8717/engines/postflop/Cargo.toml) for the source pin.

**文中的“旧版 / 对照组”指基于上述固定版本 `postflop-solver` 的历史 Riverline 构建。** 产品包装、进程启动和存档协议都可能影响结果，不能把端到端数字署名为上游原版跑分。

## Evidence map / 证据表

| Display name / 展示名 | Where to verify the identity / 核对位置 |
|---|---|
| **postflop-solver reference (historical Riverline CPU build)** | Six-node river pilots pin the historical CPU runner SHA-256 in [HEAD-TO-HEAD](HEAD-TO-HEAD.md#legacy-runner-discovery-observed-not-a-matched-run). The separate wide turn record names its own archived baseline binary in [TURN.md](../src/cpu/TURN.md#full-two-street-turn-trial-on-576--407-intact-combinations). Same engine family does not mean same executable. |
| **Historical Riverline family A/B** | Both [product-path rows](results/legacy-product-paired.jsonl) are older integration builds; the candidate is not the independent solver. Read build IDs from the raw record. |
| **Restricted historical CUDA experiment** | The [restricted CUDA results](results/restricted-cuda-ablation.csv) compare rule options on an older experimental path, not stock upstream CUDA and not the current independent solver. |
| **Independent Riverline** | Current Rust implementation. Each experiment identifies its backend and rule; simultaneous CFR, alternating CFR+, and experimental DCFR are distinct configurations. See the [algorithm guide](../docs/research/ALGORITHMS.md). |

## Reporting limits / 比较边界

Archived CSV/JSON labels such as `old`, `new`, and `legacy` are stable machine-readable IDs, not product names. Keep the raw evidence unchanged. Use the explicit display names above in new prose and figures. More about [source provenance](../docs/research/source-provenance.md) and [upstream implementation](../docs/research/postflop-source-review.md).

Match cards, both weighted ranges, actual legal actions and payoffs, stop quality, and output coverage before making a performance claim. Cold process, warm process, training only, native archive, and reopened query are different timing scopes.
