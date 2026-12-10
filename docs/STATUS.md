# Solver当前状态

本页描述本分支源仓；产品支持、默认引擎和发布版本须另查产品固定提交。给定范围和离散树不等于完整扑克 GTO。

| 能力 | 源仓范围 |
| --- | --- |
| HU河牌 / 转牌 | schema1–2 受限及显式河牌；schema3–4 固定转牌，分别 16 / 128 组合每方，单尺寸、无再加注 |
| HU翻牌 | schema5 至多 16 组合每方、三街单尺寸；[schema6](WIDE-FLOP.md) 放宽到 1,176 组合，仍是单尺寸 |
| 当前街显式树 | [schema7](WIDE-POSTFLOP.md)：多尺寸及有界再加注，后续单尺寸；翻牌至多 1,176、转牌 1,128 组合每方 |
| 各街真实离散菜单 | [schema8](GENERAL-POSTFLOP.md) 未压缩研究版（2 GiB）；[schema9](COMPRESSED-POSTFLOP.md) 同树 u16 压缩研究版（4 GiB）；同时遵守预算和质量门 |
| 解算生命周期 | 固定输入、预检、worker/取消、原生校验、有界查询 |
| 翻前数据 | [HU CFR读取](CFR-SOURCE.md)、[候选蓝图](CFR-BLUEPRINT.md)、[四深度翻前参考](PREFLOP-REFERENCE.md)；不是通用翻前解算 |
| 离线终态 | [抽水结算、1–20 人 ICM、最终两人换算](UTILITY-MODELS.md)；不是 ICM 策略求解 |
| 未验收 | 任意大树容量、安全子博弈重求解、多人均衡、产品 Bot 强度；无系统级硬内存隔离保证 |

组织责任：Rust 位于 engines/postflop，合同与示例在 contracts/solver，独立基准在 benchmarks/solver，运行入口在 scripts。锁定的上游提交、Rust 与许可证见[依赖记录](../engines/postflop/THIRD_PARTY.md)；验证见[验证指南](VALIDATION.md)。
