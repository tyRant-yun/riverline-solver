# Compute routes: bounded neural and worker prototypes

2026-12-09. Base584a034, source-only experiment on codex/solver-performance-100x. The 100x same-quality cold-solve objective remains unachieved. Existing CPU/GPU baseline evidence is reused from [PERFORMANCE-100X.md](PERFORMANCE-100X.md).

## Frozen experiment before candidate results

Owner: one performance agent. Files: this report; isolated probe seed adapter; numpy neural experiment; local queue/worker wrapper and checks. No product, user library, service, cloud account, upload or deployment changes.

Neural pilot domain: actual Texas hold'em river schema1, unraked HU, OOP check/one percentage bet, IP fold/call, no raises, pot200 centibb, stack1000, bet50% or100%; 12 positive private combos/player drawn without public blockers. Label quality target0.005centibb, max10000 iterations/3 seconds/game. Fixed seed20261209. First short pilot then at most96 independently identified games; stop generation after60 seconds rather than unbounded labels. Board families and one range-weight family are held out at game level; rows from one input never cross splits. Predictions are experimental, not Bot/scoring sources.

Targets: per-combo legal two-action probabilities and normalized conditional EV, with public board/private hand/both ranges/bet/stack/position/tree/rake context. Policy prediction is not equilibrium certification. Exact independent hand evaluation and both-player best response will measure held-out strategy cost; final warm-start comparisons use the same upstream exact-model BR target, not training loss. Minimal seed import is input-hash-bound, validates legal simplex/card order and remains separate from old release identities.

Worker pilot: local process/manifest experiment only, one compute worker, explicit input/binary/model/quality identity; queued/running/cancelled/failed/research-result/qualified-result states; native artifacts and bounded node pages. Cancellation terminates this experiment's child process. The wrapper does not take ownership of product business jobs or user workspaces. Cloud speed/cost remain unmeasured.

## Six routes to compare

| 路线 | 单局冷等待与热查询 | 批吞吐 | 质量/泛化 | 离线成本与显存/网络 | 实施与当前证据 |
| --- | --- | --- | --- | --- | --- |
| GPU常驻整树/分层 | 可能降低每轮成本；本轮复用旧探针，尚无整局GPU时间。已有固定原生热查询仍适用 | 多树/同层可批处理，但受显存约束 | 应保持同树、精度和最终BR；整核尚未验证 | 本机8GiB，须装下regret/strategy/reach/CFV/scratch，不能只看3.3GB压缩树；尽量不逐叶传输 | 高复杂度；已有真实PTX原语，未有GPU扑克求解器 |
| 神经warm-start+精确续算 | 本轮4个留出输入均未加速；含冷特征/模型14–18ms，冷精确解7–9ms；0.029ms仅网络计算 | 本轮92个小河牌标签串行1.56s，训练0.309s | 原始策略远未达标；精确续算后独立BR通过。不能把预测速度称收敛速度 | 模型100892B，推断特征需要双方范围与实体牌评估；当前牌面/范围特征有损 | 最小身份绑定种子导入和输入专用推断已实现；现有朴素种子不接纳为优化 |
| 深度限制CFV网 | 有望减少在线树；本轮无深限求解时间 | 适合离线生成多范围边界标签 | 当前网络学的是条件EV，不是可安全续算的CFV；留出EV严重失败，不能接边界 | 多街范围条件标签成本未实测；模型小不代表训练数据廉价 | 高复杂度，须另模型身份/误差与范围传播门；当前拒绝上线 |
| 场景库/同身份缓存/相近复用 | 同身份页缓存本机5.12ms/1040B，小河牌；未命中仍冷解。相近输入不能套旧答案 | 常见输入可离线生成；容量受每项树大小限制 | 本轮同身份hash/页收据有效；近邻只能作为种子后重新验质 | 每项均要预先求解/存档；完整树可达GB。只传当前页 | 队列幂等与页面缓存已实现；不是新输入冷求解100x |
| 云端强单机worker | 本地包装已跑通；云端开机/排队/算时/RTT/费用全部待验证。云部署不会自动改变算法 | 单实例可承载独立作业，但须控制CPU/RAM，非无限并行 | 同输入、固定binary/质量身份和最终门；仍是原模型 | 原生树留服务器，客户端只发输入/接页；本轮小输入533B，原生11181B，页1040B | 中等；单worker、取消、制品/分页可本地演练；没有容器/云实测 |
| 分布式批处理/标签生成 | 对一局没有已证加速；不把任务数当单局倍数 | 最适合互不依赖的牌面/范围、评估与训练集 | 各标签独立达标、身份和留出族固定；不拼独立子博弈为全局解 | 可增量回传标签摘要，原生大树留worker；集群费用未测 | 本轮串行标签管线和单worker均可运行；未安装Ray/未跑集群 |

## 神经实验：真实输入、负结果与边界

实际92个Texas hold'em river输入：48训练、12验证牌面、12留出牌面、16留出范围权重族、4同时留出。它们是**程序生成的合法德州研究局面**，不是用户真实牌谱或已接纳翻前来源；EV/策略标签由真实引擎计算，并未合成答案。固定12组完整公共牌面各5张实体牌，正权重范围每方12组合；没有用Kuhn/Leduc/Liar's Dice代替扑克主证据。每个输入的完整JSON、SHA256、源binary SHA256、精确结果SHA256和split都在`.artifacts/compute-routes/nn-v1/manifest.json`与`labels/`。92/92精确标签达到0.005centibb，未拒收标签，生成墙钟1559.48ms。这里0.005**centibb**沿用上一阶段严格门，比历史产品0.5centibb/0.005BB严格100倍；没有换单位凑结果。

标签binary SHA256 `66496794013478060f37b7d839e4b1594c3d05af828f7b16a741aae52dd3e932`，固定上游`9d1509fe5077d019825f833eed04b16d342dfda1`。随后增加分页/计时字段得到的worker binary是另一身份，不反写旧标签来源。已有标签若binary改变，生成器要求新目录，避免给旧标签改记新来源。

模型为numpy235维输入→48 ReLU→策略sigmoid/条件EV双头，Adam160轮，以整个验证牌面族选择checkpoint。模型100892字节、训练308.81ms。模型SHA256 `a4bcff3f0524e45c0e31daf6e2ee8e288c8ae363f69b4acefeeb68b1687587af`。1042条有效训练行，288条验证行；零到达/无定义条件EV的110条训练行不参与损失。没有从测试牌面选epoch或调阈值。

特征：公共牌52位、自己私牌52位、双方范围各52个带权card marginal、双方各8个范围权益分箱、自己对原始对手范围的实体牌权益/成牌类、自己归一化权重/兼容质量、底池/下注/SPR、位置、固定树/无再加注/无费用上下文。它保留双方范围条件，但card marginal/分箱**有损**，不是完整1326维范围表示。权益和手牌类别由独立实体牌枚举计算，网络不读取精确策略、答案、未来牌或最终BR。范围族和牌面在game级隔离，同输入不改名混进训练。推断只读合法输入和模型；已实测其输出种子与评估时预测完全一致。

所有策略均使用明确的合法二动作掩码/逐手simplex；超出schema1、街道、200/1000金额、50%/100%树、无锁/无费用、12组合/权重域的输入返回`uncovered`，不会静默套模型。域内也返回`experimental-unqualified`，`qualityCertified:false`、`valueApproved:false`。原始条件EV不作为CFV或质量证据。

独立评估使用本仓原有`verify_river.rank5`枚举物理七张牌的21个五张子集，不用引擎手牌排名。由不相交私牌联合权重计算每手最佳回应，直接得到双方half NashConv，非regret/loss自报。精确标签与此BR一致。以下为**原始预测、未经续算**：

| 留出集 | NN策略MAE | NN条件EV MAE/底池 | NN平均/95%/最大half NashConv centibb | ridge平均 | uniform平均 |
| --- | ---: | ---: | --- | ---: | ---: |
| 新牌面12局 | 0.2052 | 1.4456 | 7.934 /19.213 /19.646 | 13.504 | 35.597 |
| 新范围族16局 | 0.1043 | 0.2039 | 5.619 /15.240 /19.203 | 8.878 | 33.669 |
| 同时留出4局 | 0.2841 | 1.4509 | 9.948 /13.427 /13.911 | 11.825 | 35.310 |

训练均值策略还作为基线，新牌面平均40.458centibb。NN策略均值优于这些简单基线，但仍远差于0.005门；验证牌面NN平均39.825centibb，甚至差于uniform33.958。不能凭一个测试均值将其接纳。

坏例：`As Ks Qs 7d 2c`、范围族1、50%下注，NN half NashConv19.646centibb，精确标签0.004776，ridge12.807；网络并非稳定优于线性模型。留出`7c 7d 7h Jc 2s`的uniform/50%输入，24个原始条件EV均越过非负收益边界，范围-2.732到-0.733个底池。推断元数据明确记录24个`valuePayoffBoundViolations`，价值头拒绝用于答案。小样本原始牌面one-hot/标准化外推是需要修复的设计缺口；不能靠截断预测数值掩盖失败。

### 真实种子导入与共同质量续算

`performance_probe/seed.rs`验证输入**原始字节**SHA256、模型身份、schema1、两个精确动作路径、双方私牌顺序和合法概率，才写入当前regret matching及累计策略；它不是锁定策略。仍从原DCFR t=0开始，没有伪造虚拟迭代龄或跳过最终BR。t=0正regret折扣会冲淡朴素概率先验，已知是本次最小适配的限制，不宣称论文级warm-start实现。

| 留出输入 | 冷解轮数 | 种子轮数 | 冷解墙钟ms | 种子总ms（含冷特征、模型加载、推断） |
| --- | ---: | ---: | ---: | ---: |
| b10/r0/50% | 180 | 210 | 8.440 | 18.489 |
| b10/r0/100% | 30 | 40 | 7.255 | 16.110 |
| b10/r1/50% | 130 | 440 | 7.189 | 15.272 |
| b10/r1/100% | 140 | 140 | 9.249 | 13.955 |

这4对均达到相同0.005centibb，最终策略独立BR复核通过，但本轮warm-start **无性能收益**。网络矩阵计算均值0.029ms不包含实体牌/范围特征、加载和精确续算，不能拿它除冷解时间。输入专用预测例的冷特征约2.45ms、模型加载1.31ms、网络0.119ms；从输入生成的种子实际续算210轮通过。当前不扩大到1176组合翻牌、更不承诺100倍。

## 本地worker原型与云端边界

`solver-local-worker.py`是计算任务文件包装，不是第二套产品业务服务，无HTTP监听、云凭据或外部写入。root只能落本源仓`.artifacts`。`submit`复制规范输入并绑定input/binary/schema/quality到job SHA256；同身份幂等。`work`用排他worker锁每次串行领取一个；状态queued/running/cancelled/failed/qualified-result/research-result明确分开。研究结果仍可分页但不被改写为合格。`cancel`终止该实验子进程；取消后不发布可查询结果。`page`用共享`query_turn`与`turn_page::Row`返回指定玩家/路径/最多100行，完整树不发客户端。冷页验证native/binary身份，缓存页绑定原native哈希、请求哈希和页收据。

最终本机演练，binary SHA256 `683730bc4008d78f6fec59bf882250f705919e8763de6e94dfc4819cdb9968b6`，见`.artifacts/compute-routes/worker-check-final/acceptance.json`：小river输入533B，提交1.873ms；worker墙钟28.035ms（包含10ms轮询粒度），180轮、quality0.00375748centibb；native11181B，身份校验0.451ms；5行页面1040B，冷页18.148ms，缓存页5.118ms。量小的页/状态文件读取仍受本机文件系统影响，这不是常驻服务或云网络延迟测量。前一次同机演练为worker13.201ms/冷页15.465ms/缓存3.638ms，避免把毫秒噪声夸大成性能倍数。

11项真实检查通过：身份幂等、quality状态、根页、非根fold/call页、页界限、页收据拒绝改动、排队取消、运行取消、取消后拒绝查询、种子输入身份拒绝、种子概率simplex拒绝。另实际验证输入专用神经预测不读标签、域外返回uncovered、Clippy/fmt/diff检查。第一次worker测试脚本选中了另一路径的页做损坏，误报未拒绝；修正测试定位到请求对应页后检查通过，旧失败目录保留，未作为通过证据。

Docker客户端存在，但daemon pipe不可用；没有启动daemon、拉镜像或构建容器。不写“容器通过”。只有本机Windows/MSVC/Rust1.85.1运行证据，Linux打包与任何云硬件速度/账单都待验证。

传输只做可审计成本模型：若假设RTT50ms、吞吐100Mbps，小输入533B上传约0.043ms、1040B页约0.083ms，**这只是字节/带宽算术**，还要加真实RTT、握手、排队、worker启动/求解与验证，绝不是云实测。GB级native留worker；不能把本轮11KB river native外推为宽翻牌成本。上一阶段3.3GB压缩代理的冷恢复1.18s/根查询9.51ms证据直接复用。

### 单局跨设备与独立批处理

单局机会子树可在同一冻结策略/到达范围下分区，但每个交替玩家更新都需要正确的范围下发和CFV归并；同构牌面的置换/概率、双方金额和共享节点不能丢。1176手的一个f32向量4704B，两方约9408B只是边界下限，不包含树、动作CFV或scratch。举例500轮、每轮两次同步、每次20ms，即有20秒同步项，尚未算计算与传输；这是说明依赖的成本模型，不是实测/算法保证。跨机通信更不能靠独立局部解拼接宣称全局均衡。多GPU/同机分区需要先有驻留数据布局、分区归并数值对照和显存实测，本轮未实现。

独立牌面/范围作业、留出评估和标签生成没有上述跨迭代依赖，更适合简单任务列表/单worker多实例分片。每个输出保留输入、binary、质量、split来源；聚合器只合并数据，不合并策略。Ray可作为以后批推断/检查点基础设施，但本轮未安装；现有标准库原型足够验证边界。

若主Agent选择一次云对照，建议只验证**单CPU worker**：一个Windows实例、至少32GiB RAM、最多1实例小时，跑同一冻结20轮翻牌和一次120秒共同目标，另测冷启动/首次页/RTT/峰值内存；全程与本地同输入/同源版本/同质量。供应商、区域、实际价格与金额上限尚未确定，费用需另行确认；本轮未创建实例/账号、未购买/上传/调用付费服务。无需先买GPU实例来证明部署形式。

## 路线选择与下一里程碑

建议下一主路线为**规范的策略warm-start初始化 + 保留精确续算**，由现在的简单worker离线生成有身份标签支撑；GPU驻留保持第二条直接加速路线，云先用于独立离线任务，而不是把部署当单局优化。选择依据是：网络已经学到优于均值/线性基线的部分策略结构，初始化接口和独立质量门已经可运行；朴素概率写regret及牌面外推失败已被具体定位。当前结果不支持直接扩大/上线这个NN，也不支持继续堆训练轮数。

下一可证伪里程碑：先实现一次策略价值遍历支持的regret初始化（而不是把概率当累计regret），增加牌面/花色等变或不变表示与完整范围相关性，再在**新冻结的留出牌面**比较同质量总等待；含特征/模型加载后必须优于冷解，独立BR/坏例均满足门，才进入较大river/转牌控制，再决定是否值得做1176翻牌数据。首批不超过512个小river标签、30秒生成预算；若没有净收益，停止扩充该NN路线并主攻驻留GPU。此处是下一阶段建议，尚未执行或证明有效。

深限CFV网络暂缓：本次条件EV头不是CFV、无zero-sum/安全边界保证且已失败，不可直接拿它切掉未来街。常用场景库/原生页缓存可独立改善研究体验，但缓存命中仍不计入新输入冷求解100倍。

## 来源、复现与最终状态

- [DeepStack原论文](https://kdub0.github.io/pdf/deepstack17.pdf)：深限搜索需要范围条件价值/反事实价值及其一致性机制。本实验条件EV头没有取得这种能力。
- [Strategy-Based Warm Starting for Regret Minimization in Games](https://www.cs.cmu.edu/~sandholm/warmStart.aaai16.withAppendixAndTypoFix.pdf)：策略warm start涉及策略价值遍历和regret构造；不能把本次概率种子称为该算法已实现。
- [ReBeL官方仓库](https://github.com/facebookresearch/rebel)：公开实现仅Liar's Dice，没有直接可用的德州模型可替代本轮训练/数值门。
- [NVIDIA CUDA最佳实践](https://docs.nvidia.com/cuda/cuda-c-best-practices-guide/index.html)：减少host/device传输支持驻留设计取舍，不提供本机整求解倍数。
- [Ray官方批推断文档](https://docs.ray.io/en/latest/data/batch-inference.html)：批处理/模型复用与检查点是吞吐基础设施，不能据此声称一局加速。

```powershell
node scripts/solver-performance100x.mjs generate
node scripts/solver-performance100x.mjs build native
# 选择新目录，保留旧标签/模型来源。全流程本机约数秒，无付费调用。
.artifacts/solver/oracle-venv/Scripts/python.exe scripts/solver-neural-pilot.py run --directory .artifacts/compute-routes/nn-reproduce
.artifacts/solver/oracle-venv/Scripts/python.exe scripts/solver-neural-pilot.py predict --input .artifacts/compute-routes/nn-reproduce/labels/nn-river-b10-r0-bet50.input.json --model .artifacts/compute-routes/nn-reproduce/model.npz --output .artifacts/compute-routes/reproduce.seed.json
.artifacts/solver/oracle-venv/Scripts/python.exe scripts/solver-compute-routes-check.py worker-reproduce .artifacts/compute-routes/nn-reproduce
node scripts/solver-tool.mjs performance-clippy
node scripts/solver-tool.mjs fmt
```

单任务接口：`python scripts/solver-local-worker.py submit INPUT`，复制返回jobId后用`work`、`status JOB`、`cancel JOB`或`page JOB --player 0 --offset 0 --limit 5 --path "[]"`。原型不启动网络监听，未来传输层只需转发这些输入/状态/有界页，产品仍拥有作业权限和事实权威。制品和权重均留忽略目录，不提交日志、数据或模型权重。

**100倍目标仍未达。** 本轮完成了真实德州神经训练/推断/精确续算与本地worker原型，没有把近似预测、缓存命中、独立批吞吐或云部署写成原全树同精度冷解100倍。旧宽范围CPU/GPU证据未重复重跑，未修改产品/服务/用户库/外部状态。
