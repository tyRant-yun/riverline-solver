# 验证方式

2026-12-05：[schema8](GENERAL-POSTFLOP.md)新增6项独立数值/进程/原生身份/预算门通过；原有测试兼容门、Clippy与新旧schema检查另见该增量的实际命令。产品端接入另验，不外推完整扑克或Bot强度。

2026-12-02：[S1 CFR蓝图](CFR-BLUEPRINT.md)33项Rust、fmt/Clippy及旧19个schema门通过；两真实来源逐169行/完整范围/双按钮PokerKit、确定性导出、损坏拒绝、17源能力与暖查询门通过。最终制品回验及198个行动菜单PokerKit合法性通过。原有109项Python、98转牌和4666权益证据复用，未重新认证原始频率或运行S2大树。

2026-12-01：[终态/ICM离线工具](UTILITY-MODELS.md)新增9项utility Rust门；全工作区既有22项与初版8项已通过，最终HU换算后仅重跑受影响9项。独立Fraction完整名次排列对照82请求/1848值，最大误差`4.0182e-12`；不表示MTT策略求解通过。详见上述文档的命令、环境与边界。

2026-11-29新增[宽范围当前街显式树 profile7](WIDE-POSTFLOP.md)：四个小范围精确runout/受约束BR门、完整1176翻牌与1128转牌的多尺寸/后续过牌资源门，见[收据](validation/wide-postflop-2026-11-29.json)。旧schema边界保留；产品集成另验。

本轮新增[宽范围 profile6](WIDE-FLOP.md)：16 Rust、旧12+新3 schema检查通过；独立宽度数值门及600秒完整条件范围三街记录分别保留，产品集成尚待验收。

2026-11-27 新增独立公开候选的 [HU 四深度翻前初版与复现方法](PREFLOP-REFERENCE.md)：固定原件、独立算例、实体组合阻断及有限权益抽检。它不改变下述固定原生引擎，不证明完整全街扑克均衡。

```powershell
npm ci
npm run solver:build
npm run solver:check
npm run contracts:check
py -m venv .artifacts/solver/oracle-venv
.artifacts/solver/oracle-venv/Scripts/python.exe -m pip install -r benchmarks/solver/requirements.txt
npm run benchmark:solver:small
npm run benchmark:solver:tree
npm run benchmark:solver:turn
npm run benchmark:solver:flop
```

四组分别检查4个受限河牌、6个一般河牌、6个转牌、4个翻牌问题；独立枚举、LP/BR与固定私牌三街反向递推不使用引擎评估器作为真值。既有oracle自测2+5+4项。门槛由冻结manifest及脚本定义，质量目标、迭代/时间限制与独立数值通过分别记录。

输出在忽略的 `.artifacts/solver` 或 `.artifacts/af`，不提交原生大树/日志。Windows资源runner只代表相应环境；容量采样保留64/128深树超预算失败，1176组合简化树不等于三街深树通过。

最近实际功能验证见[状态](STATUS.md)和[历史验收](archive/2026-11-27/BASELINE-ACCEPTANCE-2026-11-27.md)。文档变更只检查引用、归档和组件一致性，不把历史结果写成重新执行。

2026-11-27 接续开发：容量脚本增加独立输入生成和完整输入/二进制摘要记录，禁止覆盖已有原生输出。两次独立进程的七组输入逐字节及 SHA-256 一致；[本机原生收据](validation/round3-capacity-2026-11-27.json)保留峰值内存、实际耗时、质量停止与 128 组合三街超时结果。1176 组合仅为翻牌下注后 check-down 模型，不代表完整三街容量。该脚本需要本机 CIM 读取 CPU/物理内存信息。
