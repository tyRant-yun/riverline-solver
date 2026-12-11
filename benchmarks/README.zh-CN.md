# Benchmark 图集：Riverline Solver

[English](README.md) · **简体中文** · [返回项目首页](../README.zh-CN.md) · [对照组身份](BASELINES.md)

文中的 **postflop-solver 对照组**是 Riverline 历史 CPU 构建，使用 `b-inary/postflop-solver@9d1509f`，不是上游原版可执行文件。不同包装和 CUDA 试验见[对照组身份](BASELINES.md)。

## 研究问题

在不改变博弈的前提下，自研 HU 翻后求解器能否更快或用更少内存交付同等精度、可独立复核的策略？下文按工程依赖组织：确认游戏一致，验证策略与收敛，定位 CPU 热点，再分别考察内存、存档和查询，最后验证 GPU 是否适合卸载。树结构清点、诊断验算、可用存档不是同一种结果。

## 背景和方法

两条求解路线先对齐牌面、加权实体组合、有效筹码、合法行动、加注语义和发牌规则，同时记录拒绝和超时。半 NashConv 是双方各自改用最佳回应后，能够增加的收益之和的一半；1 cbb = 0.01 bb，因此 20 bb 底池的 0.1% 是 2 cbb。单轮更新、训练到门槛、原生落盘、独立重开验算、首次查询分开计。[锁定的对照协议](HEAD-TO-HEAD.md)规定比较条件；[研究索引](../docs/research/README.md)区分实测、容量清点与拟议工作。

## 先看四张图

### 1. 博弈对齐与结构容量

#### 3. 三街单加注底池：树到底有多大？

![BB 先过牌前后，节点数和合法策略单元规模](figures/srp-capacity.zh-CN.svg)

- **为什么测：** 以真实 SB open / BB call 宽范围冻结翻牌树，检查两下注尺度和一次加注的结构成本。两个版本使用相同 730 × 1,004 组合和发牌；变体只移除 BB 主动下注，保留 BB 加注。
- **结果：** 全开约 493 万节点；BB 先过牌变体约 86 万。postflop-solver 对照在全开时拒绝 2/3 GiB；变体在 postflop-solver 对照 3 GiB 压缩模式下预检通过，但实际约 123 秒超时，**没有存档**。柱形图只画结构数量，不画假想的训练时间。
- [结构与验收摘要 JSON](results/srp-capacity-summary.json) · [完整记录](../docs/research/SRP-DEPTH-WIDTH-ACCEPTANCE.md) · [用例脚本](hu_srp_acceptance.mjs)

### 2. 正确性与达标时间

#### 1. 宽转牌：求到目标精度要多长时间？

![576×407 宽转牌：时间对可剥削度收敛](figures/wide-turn-time-quality.zh-CN.svg)

- **为什么测：** 区分每轮更轻与收敛更快。横轴是累计训练耗时（不含独立复算和导出），纵轴是 half-NashConv 占根底池比例（对数刻度，越低越好）；虚线是 0.1%。
- **结果：** 576 × 407、两尺度及一次加注。同输入的 CFR+ 到 220 轮仍未达标；两条实验 DCFR 到 180 轮达标。聚焦行动方的版本与原实验 DCFR 输出 SHA-256 相同。原生进程从启动到退出为 **68.22 → 47.38 秒**，每路线只有一次冷启动观测。Postflop Solver 的历史封装在同一请求下约 **6.05 秒**写出自己的原生档。新 TSV 不是产品存档，不能把这组数据当成完整的端到端对比。
- [每轮观测 CSV](results/wide-turn-training.csv) · [结束状态/大小/校验值 JSON](results/wide-turn-summary.json) · [拆分训练和落盘的图](figures/wide-turn-focus.svg) · [实验脚本](hu_wide_turn_trial.mjs) · [转牌实验说明](../src/cpu/TURN.md)

### 3. CPU 热点、冻结策略验算与未采纳优化

[CPU 工程复盘](ENGINEERING-LESSONS.zh-CN.md)从宽转牌热点定位讲到精确牌力扫描和共享最佳回应工作。冻结 352 × 416 合成用例的策略后，M14 的验算耗时中位数下降 48.4%，M15 下降 34.0%；每阶段各六组配对且基线不同。双方收益和最佳回应逐位一致，但两项百分比不能相加，也不是训练或产品提速。缓冲复用和布局调整在对照中没有稳定收益。

![M14 与 M15 各六组候选验算耗时与各自基线的比值](figures/wide-turn-audit-pairs.svg)

[配对原始 CSV](results/wide-turn-audit-pairs.csv) · [绘图脚本](generate_audit_pairs_figure.py)

同一报告还区分两件事：f32 将两张持久训练表合计的每单元字节数减半，但改变部分动作概率；宽翻牌的平均策略分块减少的是逻辑读写，该次试跑未达质量门槛，没有产档。

### 4. 内存、存档与首查

#### 2. 六节点河牌：更早拿到策略，还是更快落盘？

![六节点河牌：落盘和首次根节点查询的配对中位数](figures/matched-river-pilot-20261211.svg)

- **为什么测：** 小树常受启动、存档和读档拖累，结果不能从迭代速度外推。用两档 cbb 门槛，逐档配对七次冷进程，分开计「求解并写出」和「首次查询根节点」。
- **结果：** 0.5 cbb 下，自研写出稍慢但根查询更早；0.2 cbb 下不要复用这个结论。两档均不是深宽树。这里 **1 cbb = 0.01 bb**；想按底池归一化，须除以本用例的根底池。
- [CSV](results/matched-river-pilot-20261211.csv) · [脚本](matched_river_pilot.py) · [配对对照协议](HEAD-TO-HEAD.md)

### 5. GPU 证据

#### 4. CUDA：一次批处理能省多少设备时间？

![CUDA 终局核：逐行执行与 8 行批处理](figures/hu-3bet-cuda-terminal-batch-20261211.svg)

- **为什么测：** 分离 CUDA 设备计算和全流程开销。在 RTX 4060 Laptop GPU 上比较每座位 8 行独立启动与一次批量启动。
- **结果：** 设备区间中位数下降；无训练、启动、传输或首个策略页面的端到端结论。[JSON](results/hu-3bet-cuda-terminal-batch-20261211.json)记录主机计时、数组大小及数值误差。[脚本](hu_3bet_cuda_terminal_batch.py)

## 所有实验、图与原始数据

| 实验图 | 原始数据 | 为什么做 / 读图边界 |
|---|---|---|
| [三街 SRP 容量](figures/srp-capacity.zh-CN.svg) | [JSON](results/srp-capacity-summary.json) | 动作空间与运行内存分别验证；清点不是完成求解。 |
| [postflop-solver 对照的翻牌收敛](figures/legacy-flop-convergence.svg) | [CSV](results/legacy-flop-convergence.csv) | 观察旧 CPU 翻牌的逐轮收敛；纵轴为底池占比，对数刻度，不代表自研。 |
| [河牌更新规则消融](figures/matched-river-ablation-20261211.svg) | [CSV](results/matched-river-ablation-20261211.csv) | 分辨同时/交替更新，CFR+ 的裁剪与加权平均作为联合变动；横条为轮数、对数刻度。 |
| [宽转牌：时间/精度](figures/wide-turn-time-quality.zh-CN.svg) · [同轮精度](figures/wide-turn-convergence.svg) | [CSV](results/wide-turn-training.csv) | 区分同耗时和同轮数观察。曲线只画已观测检查点，没达标不会外推。 |
| [宽转牌：行动方遍历消融](figures/wide-turn-focus.svg) | [JSON](results/wide-turn-summary.json) | 等输出 SHA；原生启动至候选档与 180 轮训练分开。 |
| [postflop-solver 对照的翻牌更新耗时](figures/legacy-flop-update-times.svg) | [CSV](results/legacy-flop-update-times.csv) | 判断更新成本是否稳定；单轮与验算分开。 |
| [河牌进程峰值内存](figures/matched-river-memory-20261211.svg) | [JSON](results/matched-river-memory-20261211.json) | 区分工作集与进程提交量，0.2 cbb、各七次，只测求解进程。 |
| [六节点河牌配对](figures/matched-river-pilot-20261211.svg) | [CSV](results/matched-river-pilot-20261211.csv) | 两种精度下，分别看落盘及首次可查询；不外推宽范围。 |
| [两种旧产品路径](figures/legacy-product-paired.svg) | [JSONL](results/legacy-product-paired.jsonl) | 单看求解不足以判断能否重开。失败保留真实停止时间，缺少重开时间不填零。 |
| [受限旧 CUDA 规则消融](figures/restricted-cuda-ablation.svg) | [CSV](results/restricted-cuda-ablation.csv) | 对比旧环境 CFR+ 和 DCFR；结合迭代数和传输看墙钟，不能归到自研 CUDA。 |
| [宽河牌 CUDA 终局批处理](figures/hu-3bet-cuda-terminal-batch-20261211.svg) | [JSON](results/hu-3bet-cuda-terminal-batch-20261211.json) | 每座位八行；凸显设备批处理收益，非全树。 |
| [宽转牌：写出文件的大小](figures/wide-turn-artifact.zh-CN.svg) | [JSON](results/wide-turn-summary.json) | 两种遍历写出相同 TSV，耗时改善没有缩小文件；CFR+ 未产档，不能当作零字节的更小结果。 |

## 如何复现

在根目录运行 `python -B benchmarks/verify.py`（精确小用例）和 `python -B benchmarks/generate_figures.py --check`（确认图和原始数据一致）。去掉 `--check` 会重新绘图，不会启动 solver。历史引擎二进制和涉及私有范围的部分输入不随仓库分发。

- [全部实验脚本索引](README.md#map-from-research-questions-to-harnesses)
- [旧/新内核对照](HEAD-TO-HEAD.md)、[预注册协议](PROTOCOL.md)、[CUDA 验收](PERFORMANCE-GPU-ACCEPTANCE.md)
- [算法取舍（中文）](../docs/research/ALGORITHMS.md)、[三街 SRP 容量/限制](../docs/research/SRP-DEPTH-WIDTH-ACCEPTANCE.md)

[CPU 工程复盘](ENGINEERING-LESSONS.zh-CN.md)：宽转牌审计配对数据、未采纳的优化、f32 精度对照和宽翻牌容量边界。
