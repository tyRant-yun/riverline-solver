# HU cash / 常规 MTT 终态价值基座

2026-12-01。用户将目标收敛为原生HU优先；六人原桌单挑在缺少合格数据时冻结正式升级，不要求多人同时求解。本增量提供**离线数值工具**，不把旧worker改成ICM求解器，也不将研究候选接入正式评分。

## 算法与单位

[utility_model.rs](../engines/postflop/crates/riverline-solver/src/utility_model.rs)提供：

- `exact_icm`：Malmuth–Harville ICM子集DP，计算全场1–20名存活玩家的各名次概率和奖金权益。必须提供全场正筹码、覆盖全部剩余名次的非增奖金（未获奖位置显式填0）及`completeField:true`。最多2^20个子集，主DP数组约16MiB，O(n·2^n)；拒绝更大场次，不截取当前桌或随机填外桌筹码。
- `cash_terminal_values`：对已结算的2–6席现金桌终态检查`末筹码+明确已扣rake=初始筹码`，输出手牌起点的筹码/BB变化。它不生成底池、抽水、边池、奇数筹码规则；调用方须先完成规则结算。能验证六席账本不表示六人策略求解。
- `tournament_terminal_values`：完整场次的手前/手后筹码、2–6个本手参与席索引与调用方裁定的淘汰顺序。外桌筹码不许改变；零筹码者必须显式列入从最差名次起的分组，并列者平分占据名次奖金。先对存活者和剩余奖金计算ICM，再加入已确定淘汰奖金；保留全场权益变化，不能只存当前在池两人的权益。
- `hu_icm_action_values`：**全场恰剩两人**的常规非赏金MTT，ICM为`第二名奖金+(第一名−第二名奖金)×筹码/全场筹码`。同一节点合格的chipEV相对行动值可乘以`(第一名−第二名奖金)×BB/全场筹码`精确换成奖金价值差，最优策略可复用。要求来源已合格、行动EV齐全、`current-node/sunk`原点；只算相对行动值和差距，不伪造绝对ICM权益。当前仅底池两人而全场更多人时明确拒绝。

ICM模型与非线性价值依据：[Gilbert 2009，第3–4节](https://arxiv.org/html/0911.3100v1)。本模块按该数学模型独立实现，未复制商业软件。ICM不是完整赛事动态模型；不含PKO、FGS、技能/位置未来优势或多桌同步淘汰裁定。CLI中`sourceQualified`是调用者的前置断言，工具不审计数据来源；产品真正使用仍须业务来源接纳，不能由该布尔量升级候选资格。

## 协议与复现

[utility-model.rs](../engines/postflop/crates/riverline-solver/src/bin/utility-model.rs)是独立JSONL程序，schema=`riverline-utility/1`，每行最多64KiB，不接受未知字段。操作为`icm`、`cash-terminal`、`tournament-terminal`、`hu-icm-actions`；每次成功均返回`strategySolved:false`。旧原生解/schema1–7、旧worker、固定上游、Rust1.85.1、Cargo.lock和单线程不变。

根目录执行：

```powershell
node scripts/solver-tool.mjs utility-test
node scripts/solver-tool.mjs utility-build
python -X utf8 benchmarks/solver/utility_model_oracle.py --binary engines/postflop/target/release/utility-model.exe --output .artifacts/utility-model-20261201/oracle-final.json
node scripts/solver-tool.mjs fmt
node scripts/solver-tool.mjs clippy
```

示例请求（输入终端标准输入的一行）：

```json
{"schema":"riverline-utility/1","requestId":"hu-example","command":{"operation":"hu-icm-actions","input":{"field":{"stacks":[7500,12500],"payouts":[1000,600],"completeField":true},"bigBlind":100,"actionEvBb":[0,-2.5,1.25],"chosenIndex":1,"sourceQualified":true,"metricOrigin":"current-node","metricInvested":"sunk"}}}
```

每BB对应2个奖金单位，行动相对值`[0,-5,2.5]`，选择第二项的差距7.5个奖金单位。这里是**标注的合成算例**；不代表任何真实手牌或已接纳参考。

## 实际验证与接入边界

本次先跑既有22项Rust及新增8项终态测试，共30项通过；补最终两人精确换算后只重跑受影响的9项utility测试通过。fmt/clippy通过，release工具构建通过。独立标准库Fraction对完整名次排列枚举，与原生DP逐项比对：82请求（71成功、11拒绝）、1848个值，最大绝对误差`4.0182e-12`，包含20人容量边界、同手淘汰/并列、未参战者权益变化、缺EV/未合格/非最终两人拒绝以及64KiB行门。收据在忽略目录`.artifacts/utility-model-20261201/`，不提交日志或二进制。

数值库与工具通过不表示ICM策略求解/MTT练习UI接入通过。最终两人换算可以在后续产品任务中接入已合格HU来源；全场更多人时，即使只两人在池，ICM可能改变未参战者权益，不能复用旧HU零和质量保证。抽水策略求解也需要明确房间规则及独立质量门；本增量只验证已结算rake账本。

固定组件应先提交本源仓精确版本，再按明确产品接入范围更新锁/快照。当前产品仍固定原有源提交，不能因为本工具完成而自动将实验效用加入正式评分。
