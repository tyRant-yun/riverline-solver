# Research index / 研究索引

[Documentation map / 文档导航](../README.md) · [English benchmark atlas](../../benchmarks/README.md) · [中文图集](../../benchmarks/README.zh-CN.md) · [Machine-readable catalog / 机器可读索引](catalog.json)

This index distinguishes measured results, capacity estimates, and proposed experiments. / 这里区分实测、容量估算与待做实验。

| ID | Status / 状态 | Question / 问题 | Evidence / 证据 |
|---|---|---|---|
| `WT-01` | Measured, one cold run per route / 已测，各路线单次冷启动 | Can discounted updates reach the target on a wide turn? Can active-seat traversal reduce the work without changing its output? / 宽转牌的折扣更新能否达标？单席遍历能否在不改变结果的前提下减少工作？ | [Report / 报告](WIDE-TURN.md), [summary / 汇总](../../benchmarks/results/wide-turn-summary.json), [curve / 曲线](../../benchmarks/results/wide-turn-training.csv) |
| `WT-02` | Proposed, unmeasured / 拟议，未测 | Does reusing traversal buffers and avoiding redundant copies reduce cost at identical policies? / 复用缓冲、避免冗余拷贝能否在相同策略下减少耗时？ | [Proposed controls / 拟定控制条件](WIDE-TURN.md#follow-up--后续实验wt-02); no data / 无数据 |
| `SRP-CAP` | Census and guarded legacy attempt / 结构普查与旧版受限试跑 | How much does first-check reduce a three-street single-raised tree? / 首次过牌能把三街单加注底池缩小多少？ | [Acceptance notes / 验收](SRP-DEPTH-WIDTH-ACCEPTANCE.md), [summary / 汇总](../../benchmarks/results/srp-capacity-summary.json) |
| `GPU-TERM` | Measured kernel only / 仅终局核已测 | Does batching terminal rows reduce device time? / 批量终局行能否减少设备时间？ | [Figure / 图](../../benchmarks/figures/hu-3bet-cuda-terminal-batch-20261211.svg), [raw / 数据](../../benchmarks/results/hu-3bet-cuda-terminal-batch-20261211.json) |

For every report, start with the game and quality target, then read the timing boundary. Compare routes only after matching the tree, precision and outputs. / 先读博弈设置、质量门槛和计时边界，再判断不同路线能否比较。树、精度或输出不一致时，不报端到端速度比。

## Report structure / 报告结构

A report should state its question before its result. Write the method so another reader can identify the control, the changed factor, the fixture, the quality gate, the number of runs, and the timing boundary. Give observed values and counterexamples separately from limitations. Link the source commit, implementation or diff, runner, and raw data. Mark unavailable inputs and failed runs explicitly.

每项研究先提出问题，再交代对照与方法：哪一项变化、什么输入、什么精度、跑了几次、从哪里计时。结果只写观测，失败记录和适用边界单列。附固定提交、实现或 diff、复现入口和原始数据。给程序读取的字段用目录 JSON 表示；不在正文制造新的指标名或补写并未观测的数字。
