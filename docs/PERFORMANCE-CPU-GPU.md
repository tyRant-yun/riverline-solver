# CPU worker / GPU CFR

2026-12-09, baseceb54fe, source experimental branch. NN/cloud development paused. 100x not achieved.

Owner: performance agent, source only. CPU slice first: optional `parallel` feature, explicit bounded `RIVERLINE_SOLVER_THREADS`, same worker commands/riverline-engine/1 frames and original model/native identities. Default threads1; binary without parallel rejects larger counts. Execution metadata is additive; serialized-format `features:[bincode]` and algorithm remain unchanged. Product owns acceptance/snapshot/service.

Frozen CPU primary: prior full1176/1176 flop uniform input, board2c7dJh, pot200/stack2000, per-side fixed100/150/225, now explicitly product target0.5centibb=0.005BB, max5000 steps/120s/2GiB. Old0.005centibb track stays separate. True-worker cold start -> save/reload -> completed -> first bounded node page; compare single vs16 threads. Supplementary product-shaped compressed proxy retains prior declared uniform/raised tree; no historical conditioned asset claim. CPU implementation/quality/protocol/cancel/native results will be appended.

## CPU可接纳切片（2026-12-09实际验收）

不是替换为performance-probe：运行现有`riverline-solver worker-flop-wide-page DIR` / `worker-compressed-postflop-page DIR`及其原始JSON行协议。`--features parallel`才编译rayon，`RIVERLINE_SOLVER_THREADS=16`选择线程，未设置仍1；超本机逻辑核数/0/错误文本拒绝，不含parallel的binary拒绝请求多线程。原algorithm、模型/schema、帧顺序、取消、原生memo均不变；hello/summary增加`execution:{backendId,threads,parallelCompiled}`，summary增加`executionTimingsMs`。hello的`features:[bincode]`仍标记序列化格式，旧产品握手可通过；产品可额外验读execution元数据，无须新增策略profile。

源仓发现两个schema9内部容量不一致并修复：worker保存后重载仍限制2GiB，而9允许4GiB；原生分页文件上限也错误沿用2GiB，现仅9改为4GiB。未扩大其他型号、未改变存储格式。实际压缩代理内存估计3.295GB/文件1.568GB，已触发并验证前一个重载修复；没有将该文件说成超过2GiB，也没有宣称实测过大于2GiB文件的后一个上限。

冻结主输入SHA256 `79999f4f667b17b802e25bd6c86da0586aedd73d921b99699c0bffa66fd51efc`；程序生成uniform研究输入，非用户牌谱/旧条件范围。标签单位始终centibb。原有严格0.005轨道没有被删改，本表是本轮预先冻结的产品0.5轨道。

| 实际worker端到端 | 单线程发行路径 | parallel/16线程 |
| --- | ---: | ---: |
| 80轮达到0.43813324centibb（目标0.5） | 83.324s | 11.859s |
| 到第一个独立冷进程有界页（含native身份SHA） | 86.017s | 13.577s |
| 保存native | 700.66ms | 901.51ms |
| worker保存后的冷恢复 | 1641.30ms | 665.06ms |
| 恢复后首节点查询 | 7.37ms | 8.75ms |
| 外部冷分页进程（含自身native验证/加载） | 2131.57ms | 1141.39ms |
| 峰值工作集采样 | 1744494592B | 1756966912B |

真实求解到worker完成**7.03x**，到用户可查询页**6.34x**；不是固定轮数吞吐或超时推断。两侧均实际达到共同目标，80轮质量逐位相同；采样页的浮点策略/权益/EV/加权聚合逐位相同。native807915294B，5组合页9777B。一次单线程/一次并行串行运行，不重做线程矩阵；保存/文件系统噪声不单独宣称加速。

补充schema9压缩代理2轮：worker5.506s、冷页就绪8.797s、工作集3318210560B、文件1567509617B、保存1311.06ms、冷恢复1297.02ms、查询8.89ms。质量2185.81567centibb，**未达到0.5**；这条仅是现有4GiB能力的真实协议/保存/重载/分页验收，不是达标时间证据。

取消：宽范围计算启动后0.6s发送原协议cancel，0.808s收到cancelled，无summary/native发布。9项相关Rust门全通过（不跳过），包括独立闭式mix/金额、未来公共牌、压缩、worker/native身份。parallel/main Clippy和默认全工作区Clippy/fmt通过；default single binary对16线程请求显式拒绝。

旧原生读取：用本机已有2026-12-02单线程binary（SHA256 `9e779992b0d301b0be625f2a8de86ba1774f6a3dcd2941f34a354dd084059244`，不冒称其适配仓源码提交已核验）通过旧worker产生schema6小原生，新parallel reader成功分页；原始帧/输入/原生/页在`legacy-small.legacy.compatibility`。未重做无关损坏矩阵或全Bot门。

精确构建/接入：

```powershell
$env:CARGO_TARGET_DIR='E:/riverline-solver/.artifacts/cpu-gpu/parallel'
node scripts/solver-tool.mjs build-parallel
# 等价固定工具链参数：cargo build --release --locked --features parallel --bin riverline-solver
$env:RIVERLINE_SOLVER_THREADS='16'
# 使用原有任意worker/preflight/query命令，目录/帧/模型不变
```

产品需在源提交接纳后按精确版本同步快照/锁，构建时显式选parallel，并在所启动的子进程环境传`RIVERLINE_SOLVER_THREADS=16`（不要只设RAYON_NUM_THREADS，执行池会按前者显式初始化）；需要时记录可选execution元数据。默认构建/未传线程仍单线程，未擅自替产品启用。产品不必改为实验probe或使用新job协议。CPU源码切片独立提交并先通知主Agent，GPU后续继续。

复现：`node scripts/solver-performance100x.mjs generate`；`py scripts/solver-cpu-worker-benchmark.py generate`；分别在独立target目录构建default/parallel后运行`py scripts/solver-cpu-worker-benchmark.py single main TAG`及`parallel main TAG`。日志、原生、输入与benchmark.json在`.artifacts/cpu-gpu`，同tag拒绝覆盖。

GPU scope: actual legal unraked HU river wager trees, then broad/multi-action, then turn chance. Independent backend identity, resident regret/strategy/reach/CFV/payoff arrays, complete iterations and final independent BR. Unsupported trees explicit. Measure all construction/transfer/launch/readback/save and compare same input/quality, not a synthetic primitive. Initial river controls before wider/turn pilots; do not start long unfounded runs.

## GPU完整扑克闭环：实现与支持域

本阶段新增`solver-gpu-dcfr.py`和职责分离的`solver_gpu/{driver,ptx,kernels,prefix,resources}.py`，不是调用CPU解再贴GPU标签。直接使用既有CUDA Driver API与本仓生成PTX，无CUDA toolkit/框架/驱动安装。整个迭代中的双方regret matching、范围到达、实体阻断/牌力终端CFV、子节点回传、交替regret更新、累计策略和GPU BR均在设备执行。只在检查点读取双方BR根向量，最终读取完整策略/CFV并独立复核。

后端身份`riverline-gpu-dcfr-weighted-average/1`：正/负regret折扣与gamma3/power-of4重置沿用DCFR规则，后续信息集平均策略明确乘自己的历史到达权重，与上游当前实现的累计平均方式有差异；不是承诺每轮策略逐位同源，使用同模型/共同最终BR门比较。设备状态f32，独立dense oracle使用f64；不是u16精度切换或CFR+。

当前合法德州支持域：无抽水HU河牌、OOP check/1–3个明确下注、IP fold/call；转牌OOP一个非全下下注，check或bet/call后进入全部48张公共river机会，再由OOP check/1–3个下注、IP fold/call。机会概率按给定两手私牌的44个合法runout，阻断通过实体私牌/公共牌处理，不按48直接平均。支持schema1的对应河牌、3/4的对应转牌以及8的上述子集。完整范围已实际覆盖河牌1081/方、转牌1128/方。

IP主动下注、再加注、锁、费用、flop及其他树明确`uncovered`，不静默CPU求解。默认快速独立checker额外要求机会节点无花色同构（本轮rainbow turn均满足）；可显式选`--independent-check dense`使用单独f64 BR，成本计入，不声称通用花色同构投影已实现。GPU产物有独立身份，不能伪装产品原生解或直接替换现有worker。

### 冻结负载与端到端主表

所有下列新比较预先固定产品目标0.5centibb=0.005BB。程序生成合法研究输入，不是用户牌谱或旧条件范围。`solver-gpu-benchmark.py generate`保存完整范围、板面、金额、菜单与预算；未重跑旧线程矩阵/NN/云路线。

第二主负载为`gpu-turn-full-multi`：2c7dJh9s，双方完整1128等权组合，pot200/stack2000，turn OOP50%，river OOP50%/100%/200%，IP无主动下注/再加注；所有未来街明确建模。输入SHA256 `b3b0e082e466ca881f15f47df97b14399351c3626b24f7cdcdcc149d5092ccd8`。

| 同输入/共同目标 | 单线程CPU | 16线程CPU | GPU原型 |
| --- | ---: | ---: | ---: |
| 用户主翻牌（1176双方、双方各街可下注）到worker完成 | 83.324s | **11.859s** | 未覆盖，显式拒绝 |
| 用户主翻牌到首个有界页 | 86.017s | **13.577s** | 未覆盖 |
| 完整1128双方转牌多动作，到保存后可查询结果 | 332.67ms | **133.82ms** | 540.62ms |
| 转牌多动作到独立冷进程首5行页 | 365.53ms | **161.70ms** | 692.05ms |
| 转牌完成轮数/最终half NashConv centibb | 50 /0.33987331 | 50 /0.33987331 | 50 /0.34092426（独立BR） |
| 转牌保存 | 1.22ms | 1.38ms | 8.05ms |
| 转牌冷恢复/节点查询 | worker19.56/0.62ms；外部页29.32ms | worker15.95/0.71ms；外部页24.15ms | NPZ验证/冷读取/有界查询约14ms；含Python进程151.44ms |
| 转牌主进程峰值RAM | 17977344B | 20250624B | 196571136B；含串行子进程及venv启动器峰值上界228974592B |
| 转牌VRAM | 不适用 | 不适用 | 常驻数组32935872B；创建context后的device-free差44040192B |

GPU主负载**没有端到端收益**，比并行CPU到首策略页约4.28倍更慢。CPU原生页包含EQ/条件EV等已有产品投影，GPU页仅真实策略/带到达定义的CFV，尚非完整产品展示合同；因此也不声称GPU查询与产品已完全等价。GPU热/冷进程测时包含Python启动、输入准备、CUDA初始化、全部迭代/质量、独立检查及保存；独立页另计，不拿纯kernel时间当端到端。

RAM由GPU进程内部读取真实峰值，避免把Windows venv启动shim的4.76MB误当solver；上界为主进程峰值加较大短命Rust子进程峰值及shim，非同时峰值实测。VRAM实际数组与CUDA free-memory差均已测，后者在context创建后采集，不含无法独立归因的context基数，不冒称全进程VRAM峰值。RTX4060 Laptop实际8GiB内运行，无OOM。

其他数值/覆盖项：多动作小河牌30轮0.10208893、全1081双方三尺寸河牌30轮约0.33601、小转牌20轮0、128双方转牌40轮约0.48156，均达0.5。它们是合法扑克完整闭环，不是合成regret向量。1128转牌10轮pilot仍为2.33318，明确标记未达；未把固定轮数当达标。

### 根据实测热点实施的优化账本

1. 初版Python物理牌排名在128转牌占617.78ms。新增隔离Rust `gpu-ranks` 位集7牌评估器后约9.68ms；GPU迭代/结果不改。卡牌转换复用固定上游公共映射，牌力算法以独立21个五张子集oracle逐项核验。
2. 初版GPU脚本导入SciPy只为读取原有独立牌力函数，解释器/模块启动约427ms。将**未改变算法的**`rank5`提取成共享stdlib oracle后约135–150ms；旧oracle入口仍导出同一函数，两项自测通过。不是省略质量门。
3. 初版1128转牌最终独立dense BR占1410.79ms。新增`gpu-verify`，把GPU最终完整策略按公共历史/私牌/动作精确投影到固定上游树，**只计算BR/EV，不运行solve_step**；相同输入约30ms，多动作约49ms。与另一套独立f64 dense BR交叉验证后保留两种路径，未用CPU策略代替GPU策略。
4. 实际CUDA事件定位全宽dense终端约1.32/1.43ms，且读N²对手组合。实现紧凑的牌力排序/每张阻断卡稀疏前缀，包含同手牌inclusion-exclusion和同点数上下边界；每个combo仅出现在两张card list，全局/卡片前缀驻留设备。1128转牌30轮的整段迭代95.86→26.44ms，**3.63x迭代里程碑**；cold total约428→456ms，没有整体收益。前缀准备曾占1180.69ms，再将逐手searchsorted向量化至117.15ms。没有拿这一优化冒称已达到原Solver100倍。

最终多动作全宽GPU分账：牌力准备53.03ms、前缀准备119.26ms、冷CUDA/context/PTX70.57ms、上传7.24ms、50轮55.96ms、GPU质量8.33ms、读取2.84ms、独立BR49.14ms、保存8.05ms；solver内部401.43ms，加解释器启动等冷进程540.62ms。当前瓶颈已转为CPU元数据/启动，继续盲改小kernel/新线程数意义有限。原语/迭代、冷进程、最终独立BR和用户首策略页分别记账。

PTX按布局形状专化，进程每次新建context；驱动自身编译缓存可命中，未清理/更改全局驱动缓存。其缓存的是代码，不是策略结果。初版前缀PTX的函数/参数同名触发本机驱动JIT进程异常；改为唯一符号后所有控制/宽度门通过。失败未产出合格解，未作为性能成功证据。

### 数值、制品与取消门

`.artifacts/cpu-gpu/gpu-release-check/acceptance.json`：3840个随机及皇家同花顺/四条/葫芦等实体评估项，与独立21-subset oracle精确相同；另128转牌全部12288个物理排名精确相同。GPU策略有限/非负/各信息集和为1；独立上游BR投影与f64 dense实现一致。控制项CPU/GPU根EV最大差0.0005723centibb，远小于预登记质量。全1128转牌三尺寸GPU最终策略的f64 dense half NashConv0.340923613，与上游独立检查0.340924263差约6.5e-7centibb。

GPU产物`riverline-gpu-strategy/1`保存输入/后端及完整GPU策略/CFV，不含训练或合成参考答案；结果receipt含SHA256，query验证receipt/输入/后端及文件身份。根与后续river页支持最多100行；公共牌阻断或零到达明确reason并返回null策略/CFV，CFV标明全局范围/对手到达/机会归一化，**不伪装条件EV**。实际验证冷读取根页、后续牌阻断null、改动制品拒绝、页界限、flop显式拒绝。`--cancel-file PATH`在device-ready后迭代间协作取消、释放context，不发布JSON/NPZ；实际取消门通过，避免仅终止venv shim却留下GPU计算。

全部默认Rust Clippy/fmt、独立oracle两项及GPU数值/资源/恢复/取消小门通过。未重复全Bot、浏览器、旧SHA全库或大树恢复矩阵。GPU尚未接产品，不应被产品当完整schema8能力发布。

## JESolver与2015 CFR+论文对照

已实际阅读[JESolver作者页](https://jeskola.net/jesolver_beta/)、其明确关联的[Tammelin/Burch/Johanson/Bowling 2015限注论文](https://ijcai.org/proceedings/2015/0097.pdf)及[官方命令页](https://jesolver.com/cmdref.html)。作者给出技术谱系，不等于开放最新JESolver内核；限注Cepheus结论不能直接外推我们的无限注离散树，也不使用旧营销倍数作为本机证据。

| 技术 | 本仓状态与下一取舍 |
| --- | --- |
| CFR+/RM+、线性加权平均（论文） | **缺失**。当前是保留负regret并折扣的DCFR/gamma3；GPU另有own-reach平均，不是RM+截零/线性平均。可在收敛成为主要成本时做一个共同质量对照，不能把CFR族统称复现JESolver |
| 定点存储（论文） | **部分相关**。上游schema9固定16位宽/节点scale，GPU本轮f32；这不是论文完整压缩方案 |
| 分块按需解压、按牌面/手牌排序预测残差压缩（论文） | **缺失**。GPU紧凑card prefix是终端布局优化，不是regret预测压缩 |
| adaptive precision、SIMD/AVX、NUMA（命令页） | **部分/缺失**。有编译器自动向量化和固定宽量化，无精度控制器/显式SIMD/NUMA分配器；本机OS最高NUMA节点0，不能套多节点收益；不重复已无明显收益的native/LTO路线 |
| prefetch/compression设置（命令页） | 只证明公开参数存在，非内部源码；本轮已按测得终端热点实做稀疏前缀与布局，不声称实现JESolver预取器 |

本轮不插入整套算法竞赛：产品目标的GPU50轮仅55.96ms，而元数据/启动已主导。后续若较深输入显示迭代/收敛主导，**只优先测CFR+/线性平均这一项**，另立算法身份并复用同输入/质量/独立BR；当前不以论文或JESolver商业实现替代数值验收。

## 复现与接入结论

```powershell
$env:CARGO_TARGET_DIR='E:/riverline-solver/.artifacts/cpu-gpu/single'
node scripts/solver-tool.mjs gpu-ranks-build
node scripts/solver-tool.mjs gpu-verify-build
py scripts/solver-gpu-benchmark.py generate
# 每次用新tag，保留已有原生/日志。无需安装新包。
py scripts/solver-gpu-benchmark.py gpu-turn-full-multi gpu REPRODUCE
.artifacts/solver/oracle-venv/Scripts/python.exe scripts/solver-gpu-dcfr.py solve INPUT.json OUTPUT.json --terminal dense
.artifacts/solver/oracle-venv/Scripts/python.exe scripts/solver-gpu-dcfr.py query OUTPUT.json.npz PAGE.json --limit 5
# 现有检查脚本读取本机冻结pilot/最终制品；运行新tag验收目录：
.artifacts/solver/oracle-venv/Scripts/python.exe scripts/solver-gpu-check.py gpu-check-reproduce
node scripts/solver-tool.mjs clippy
node scripts/solver-tool.mjs fmt
```

Python控制原型需要现有numpy；学习/云均暂停，没有新安装、GPU驱动/服务变更或付费动作。GPU独立checker二进制只做投影与检查，CPU ranker只做牌力，不求策略。所有原生/NPZ/日志留忽略目录。

CPU可接入切片已提交`d6e762e`并先行回主Agent；产品快照/锁/默认选择由主Agent协调，本进程未修改。GPU当前可运行但**没有冷端到端收益，不建议产品启用**。下一个GPU收益点应是原生host/元数据构建与更大覆盖的布局复用，而不是继续宣传kernel或加云实例。完整翻牌GPU、双向主动下注/再加注、花色同构快投影及通用模型仍缺失。

**100倍仍未达。** 本轮兑现CPU真实用户等待约6.34倍改善，并完成/验证窄域完整扑克GPU闭环及多项针对热点的优化；GPU的负收益、覆盖与精度限制保留在主表，不以研究活动代替实际收益。
