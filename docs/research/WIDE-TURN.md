# Wide HU turn: discounted training and active-seat traversal

**宽范围 HU 转牌：折扣训练与单席遍历**

**Report ID / 报告编号:** `WT-01` · **Status / 状态:** measured, exploratory / 已测，探索性 · [Research index / 研究索引](README.md)

## Question / 问题

A real turn-to-river study expands the public tree through both future river cards and betting decisions. With hundreds of weighted hands per player, each additional node can add substantial value propagation work. The engineering question is whether the CPU can reach a fixed quality target without removing hands or branches, and whether it can do less work per traversal after the update rule is fixed.

宽范围转牌的成本由两部分叠加：公共树还要展开河牌与后续行动，每个决策节点又携带大量手牌状态。这里分两步检验。第一步固定博弈，比较不同更新规则能否达到同一精度；第二步固定 DCFR，只对照常规遍历与当前席位遍历。后者以候选档逐字节一致为要求，因为它没有改算法和求解对象。

## Controls / 控制条件

The fixture used 576 × 407 weighted physical combinations, board `8h 7d 2c 9s`, a 20 bb starting pot, 90 bb behind, and an 11,115-public-node turn-to-river arena on the independent path. The menus preserve both opening sizes (33% and 75%) and up to one raise to 2.5× the facing wager. The published control is 220 rounds with a 2 cbb absolute threshold (0.1% of this pot). The independent executions had a 1 GiB configured process cap, not a measured peak. These are reconstructed from the recorded protocol and receipts, not claimed as a timestamped preregistration.

用例保留 576 × 407 个加权实体组合，牌面 `8h 7d 2c 9s`，初始底池 20 bb、身后 90 bb。自研路径的转牌至河牌树含 11,115 个公共节点，保留 33% / 75% 两档开注，最多一次加注至面对下注的 2.5 倍。上限 220 轮，门槛 2 cbb，即本例底池的 0.1%。自研进程配置 1 GiB 上限，不等于测得峰值。这些是现有实验记录中的控制条件，不是事前登记的证明。

## Method / 方法

1. Change the update rule first: alternating CFR+ versus experimental alternating DCFR (α=1.5, β=0, γ=3, no strategy-average restart). Do not attribute this comparison to data layout.
2. Hold DCFR fixed and compare the original walk to a walk that retains only the active seat’s returned value vector. Check both round count and candidate bytes, not only final quality.
3. Time fresh native processes to exit. Training-only points are a separate clock. The independent direct-pair NumPy audit reopened the DCFR artifact, checked 2,033,827 policy rows, reproduced both EVs and both best responses, and verified the two root bets and first raise branch; its approximately 22.25 s cold replay is outside the native times below.

先比较交替 CFR+ 与实验交替 DCFR（α=1.5、β=0、γ=3，平均策略不重启）；这一步更换的是规则。再固定 DCFR，只切换常规与单席遍历，核对迭代数和候选文件字节。表内时钟从新原生进程启动到退出，图中的训练时间另计。独立 NumPy 验算器重开 DCFR 存档，检查 2,033,827 行策略，复算双方 EV 和最佳回应，并核对根节点两档下注与首个加注分支。该冷回放约 22.25 秒，不记入表内耗时。

## Results / 结果

| Route / 路线 | Rounds / 轮 | Half-NashConv (cbb) | Native wall / 原生耗时 | Artifact / 产物 |
|---|---:|---:|---:|---|
| Alternating CFR+ / 交替 CFR+ | 220 | 4.935558 | 81.050 s | None; target missed / 未达标，无存档 |
| Experimental DCFR / 实验 DCFR | 180 | 1.997577 | 68.222 s | 138,638,748 B TSV |
| Same DCFR, active-seat walk / 同规则，单席遍历 | 180 | 1.997577 | 47.375 s | Same TSV bytes and SHA-256 / 同一字节与 SHA-256 |
| Archived postflop-solver reference / 历史包装构建 | 210 | 1.864474 | ≈6.05 s to native save / 原生落盘 | 21,341,653 B native binary / 原生二进制 |

On this fixture, DCFR crossed the gate and CFR+ did not within the specified round cap. Changing only the retained seat vectors reduced the observed native wall time by 20.847 s (30.6%), with byte-identical exports. The archive comparison uses an older Riverline build around postflop-solver, a different file format and a different timing boundary. It does not establish equivalent product-query performance, and the independent TSV is not smaller.

本例中 DCFR 达标、CFR+ 未达标。保持 DCFR 不变时，单席遍历少用 20.847 秒（30.6%），输出字节完全一致。历史对照是围绕 postflop-solver 构建的旧 Riverline，文件格式和计时边界不同，不能据此给出同口径产品首查速度，自研 TSV 也没有更小。

![Training time versus pot-normalized quality for three measured paths](../../benchmarks/figures/wide-turn-time-quality.svg)

## Validity limits / 有效性边界

One board, one range pairing and one sequential cold observation per independent route. No variance estimate, independent reruns, whole-flop claim, memory-peak claim, GPU claim or release approval. The private weighted range file and saved wide TSV are not distributed; the aggregate results and plotting are reproducible from this repository, but a strict timing rerun requires identical inputs, builds and host conditions.

只有一块牌面、一对范围、每条自研路线一次顺序冷启动，不能估计波动，也不能外推到翻牌整树、内存峰值、GPU 或正式版可用性。私有范围权重和宽转牌 TSV 未随仓库分发。可用公开数据重画图；重跑同口径计时需要原始权重、构建和主机条件。

## Follow-up / 后续实验：WT-02

**Proposal, not measured / 拟议，未测。** Freeze the accepted active-seat DCFR rule, public tree, original ranges, seed if applicable, audit target and artifact format. Compare A = current implementation, B = scratch-buffer reuse or removal of redundant copies, with one change per pair. First verify regrets, average strategy, both seats’ EV/BR and reopened policy with public oracle fixtures; require identical artifact bytes on the frozen case unless a numerical tolerance was published before timing. Then alternate A/B fresh processes and report individual observations, medians, failed runs, training and solve-to-artifact clocks, allocation count and independent peak memory when available. Do not count this proposal as the measured active-seat ablation.

冻结当前单席 DCFR、原始树和范围、如适用的随机种子、门槛及输出格式。A 为现有实现，B 每对只改一处：缓冲复用或消除冗余拷贝。先用公开小局核对遗憾值、平均策略、双方 EV/BR 和重开；除非计时前预设了数值容差，冻结用例要求候选字节一致。再做交错冷进程配对，保留每次记录、中位数、失败、训练与落盘时间，以及能独立测量的分配数和峰值内存。此提案与上面的单席实测不是同一实验。

## Source and data / 代码与数据

- [Pinned public evidence snapshot `81f64232` / 公开证据快照](https://github.com/tyRant-yun/riverline-solver/tree/81f64232a3d99354a5b6b312a77cee13110ff964). This is the report’s source checkout, not a claim that all measured binaries were built from it. / 这是整理所用快照，不代表所有实测二进制都由此提交构建。
- [Trial runner / 试跑入口](../../benchmarks/hu_wide_turn_trial.mjs), [factored trainer / 训练实现](../../src/cpu/flop_factored_train.rs), [original acceptance and audit record / 原验收和验算](../../src/cpu/TURN.md#full-two-street-turn-trial-on-576--407-intact-combinations), [identity of archived baseline / 历史对照身份](../../benchmarks/BASELINES.md).
- [Run summary JSON / 运行汇总](../../benchmarks/results/wide-turn-summary.json), [training trace CSV / 训练轨迹](../../benchmarks/results/wide-turn-training.csv), [benchmark atlas / 图集](../../benchmarks/README.md).
