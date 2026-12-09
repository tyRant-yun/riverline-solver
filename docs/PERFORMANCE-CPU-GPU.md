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
