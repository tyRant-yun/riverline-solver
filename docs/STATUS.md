# Solver 当前状态

更新：2026-12-09。代码基线 `a12ac3c`；当前职责与集成界线见[三仓职责](REPOSITORY-RESPONSIBILITIES.md)。以下区分源仓能力、既有实测和产品接入，本轮文档整理未重新运行功能或数值测试。

| 能力 | 当前范围与证据 |
| --- | --- |
| 旧 HU profile1–5 | 有限河牌/转牌/翻牌给定范围模型及有界原生查询；旧身份/上限不变 |
| 宽范围 profile6/7 | 6 翻牌1176/方；7 当前街显式多尺度翻牌1176/转牌1128/方，未来街受限；[6](WIDE-FLOP.md)、[7](WIDE-POSTFLOP.md) |
| 每街离散菜单 profile8 | 真实未来街下注/加注及机会节点，2GiB/600秒；无安全续算/节点锁，非任意大树容量；[证据](GENERAL-POSTFLOP.md) |
| 压缩研究 profile9 | 独立 u16 存储型号，4GiB/600秒，保留完整声明范围/菜单；不放宽旧型号；[证据](COMPRESSED-POSTFLOP.md) |
| CPU 并行 worker | 可选 parallel、显式有界线程，原协议/算法/原生身份不变；切片 `d6e762e` 已接产品本地 `00bf4a0` |
| CPU 实测 | 同输入/目标0.5centibb、单线程与16线程均80轮达标；完成7.03x，首有界页6.34x；一次串行对照，不承诺线性收益 |
| GPU 独立原型 | 完整设备迭代/质量/保存/有界读取闭环；无抽水 HU 有限河牌/转牌，完整范围1081/1128双方；未接产品，主负载冷端到端比并行CPU慢 |
| CFR 来源/候选蓝图 | 原件有界查询、来源绑定、候选范围与缓存；[CFR](CFR-SOURCE.md)、[蓝图](CFR-BLUEPRINT.md)，不自动取得新策略资格 |
| utility | cash结算/费用守恒、精确ICM工具；[证据](UTILITY-MODELS.md)，不是多人/ICM策略求解 |

CPU/GPU 精确输入、时间、内存、数值门、GPU 独立制品与未覆盖树集中于[实测记录](PERFORMANCE-CPU-GPU.md)。GPU 页的 CFV 定义与产品条件 EV 不等价；完整翻牌、IP主动下注/再加注等显式未覆盖。100倍目标未达，神经/云路线暂停。

固定上游 `9d1509fe5077d019825f833eed04b16d342dfda1`、Rust1.85.1 与锁文件保留。源仓默认单线程；可选 parallel 不改变旧序列化格式，产品按受控线程构建/启动。`engines/postflop` 拥有引擎/数值，`contracts/solver` 为引擎合同，`benchmarks/solver` 为独立问题，`scripts` 为构建/benchmark 入口；产品业务合同不在此维护。

未证明通用精确翻前、多人均衡、任意完整整手 GTO、任意大树容量、安全局部续算或正式 Bot 强度。历史基线/既有命令见[验证](VALIDATION.md)与[归档](archive/README.md)，不将旧通过计作本轮通过。
