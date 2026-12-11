# 求解器算法与工程选型 | CFR, CFR+, DCFR

> 历史对照组定义见 [Benchmark 基线](../../benchmarks/BASELINES.md)。当前独立内核与 `postflop-solver` 是两套实现。

这三类算法在同一个扩展式博弈上更新策略。反事实遗憾的增量是某动作的反事实价值减当前策略价值；计算该差时使用对手与机会的到达权重，而不是把本方没选这条路当作没有遗憾。训练时的当前策略和最后用于验收的平均策略是不同对象。

| 规则 | 更新与平均策略 | 工程取舍 |
|---|---|---|
| [CFR（Zinkevich 等）](https://proceedings.neurips.cc/paper/2007/hash/08d98638c6fcd194a4b1e6992063e944-Abstract.html) | 累加正负遗憾；regret matching 用正遗憾归一化；标准平均策略还要计入本方到达率。 | 更新简单、方便做正确性基线；在当前基准上不能据此推断所需轮数或运行时间。 |
| [CFR+（Tammelin）](https://arxiv.org/abs/1407.5042) | 每轮累积后截断到零；经典实现采用交替更新和加权/可延迟平均。 | 避免较早的大负遗憾长时间拖住动作；但调度、加权起点和公平的残差口径都影响实际结果。 |
| [DCFR（Brown 与 Sandholm）](https://arxiv.org/abs/1809.04040) | 正负遗憾以不同速率折扣；平均策略也可降低早期迭代的权重。 | 多一些更新规则与参数，可能减少达到目标质量的轮数；不能从 restricted CUDA 的几个案子推断跨牌面排名。 |

**为什么不能仅凭算法名字做选型？** 两个版本可能都写“CFR+”，却使用不同的 OOP/IP 更新时序、平均策略、审计步频，甚至求解不同下注树。这个仓库的 [paired river ablation](../../benchmarks/HEAD-TO-HEAD.md) 把运行口径和规则标签分开。在 [restricted CUDA ablation](../../benchmarks/results/restricted-cuda-ablation.csv) 里，DCFR 的达标轮次较少，但那是旧系列受限河牌/转牌路径，不能据此把独立 CPU 三街求解称为同一个 DCFR 实现。按路径读 [turn trainer](../../src/cpu/turn_train.rs)、[flop trainer](../../src/cpu/flop_train.rs) 和 [factored flop trainer](../../src/cpu/flop_factored_train.rs)。

**为什么不能只看迭代耗时？** 总时间包含输入、建树、更新、质量检查、输出和首次查询；同一个更新核更快也可能无助于端到端。CPU 路线优先使用精确终局聚合和结构复用；GPU 目前适合验证常驻缓冲与批量终局，不从 kernel 微基准推算完整 CFR。两条路线都应记录独立 BR、树语义、线程/设备、资源峰值，以及未通过的样本。

**统一质量：** 两方 BR 改进量之和是 NashConv，本项目通常报告其一半（half-NashConv）。1 cbb = 0.01 BB。若底池是 500 cbb，0.5 cbb 阈值对应底池的 0.1%；换底池时先归一化。比较时固定精度目标和首次可用结果定义。真实宽树尚未跑通时，10× 只列作目标，不填成速度比。
