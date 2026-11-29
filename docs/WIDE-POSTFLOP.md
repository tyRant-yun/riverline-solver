# 宽范围当前街显式树 profile 7

2026-11-29。新增独立 `schemaVersion:7` / `hu-wide-postflop/7`，不改变版本1–6。固定上游commit、Rust1.85.1、单线程、不压缩和原算法不变。

## 固定合同

三张翻牌最多1176、四张转牌最多1128个正权重组合/方；输入完整范围，保留低概率组合。当前街的 `treeLines` 采用 `check/fold/call/bet/raise/all-in` 显式路径，按拓扑顺序添加攻击动作，最多128条、每条16步、每个决策最多16动作。金额为当前街总投入的精确整数centibb，不是加注增量。原尺寸必须原样存在；拒绝隐式all-in转换、跨街树线和非法加注。

`turnBets` / `riverBets` 为后续街逐方单个固定centibb下注，无后续街再加注。转牌起点必须 `turnBets:[0,0]`，以当前街显式树为唯一来源。每个当前街匹配分支都检查后续固定下注是否超过剩余筹码，拒绝隐式clamp；`[0,0]` 表示后续街过牌摊牌。无抽水、bunching或多人。

`locks` 最多128、每路径最多16步，仅当前街index路径；每组合完整动作概率列最多16。已按公开pending动作条件化的范围，可以将该历史前缀全部组合锁定为观察动作的one-hot，走到待决策点时不会再乘求解器动作频率。组合映射、路径与动作列由最终树验证。部分组合未列出时继续由上游求解，不表示全节点锁定。

预算上限2GiB、600秒、100000轮；预检不足拒绝，计算超时失败，迭代上限保留 `iteration-limit`。只有实际达到目标才记录 `quality-target`。不缩范围、不静默缩树。宽范围加深后续街仍可能超过预算。

入口为 `preflight-wide-postflop-page INPUT`、`worker-wide-postflop-page DIRECTORY`；有界查询沿用 `query-turn-page NATIVE REQUEST OUTPUT`、请求版本7。memo为 `riverline-wide-postflop/7:<exactInputSha256>`，原生摘要、输入摘要和读入内存预算都校验。每页最多100组合，组合索引0–1175；转牌实际计数不超过1128。机会路径采用现有typed action/deal。

报告增加 `valueModel:exact-postflop-runouts-current-street-tree`、`targetModel:hu-wide-postflop/7`。无锁质量范围仍为 `unraked-two-player-zero-sum-half-nashconv`；有锁固定为 `fixed-constraints-half-constrained-nashconv`，表示固定约束游戏的半NashConv。极小负数可能来自上游f32舍入。节点EV保持上游原义：含玩家已投入筹码的退款基准，跨节点比较应扣各自 `invested`。

## 实际验证

[原始收据](validation/wide-postflop-2026-11-29.json)包含输入/输出/二进制/manifest摘要、迭代、实际质量、时间和Windows峰值工作集。

- 四个独立小范围问题：翻牌/转牌双尺寸、公开条件范围one-hot锁、混合锁。Python标准库另写五张牌评估器，精确枚举全部未知公共牌，逐私牌计算双方受约束BR。最大动作EV误差0.00002350centibb；独立权益最大误差0.000000044；半NashConv与独立BR一致在0.02centibb门内。
- 完整1176×1176翻牌：Check、七个下注125/250/333/375/500/750/1000、AllIn9750，pot500、后续过牌摊牌。200轮、34.385秒，半NashConv0.238526centibb≤0.25，估算473417568字节，峰值工作集488689664字节。
- 完整1128×1128转牌，同一当前街模型：200轮、0.701秒，半NashConv0.244959centibb≤0.25，估算9815456字节，峰值工作集16691200字节。
- 两个宽范围问题保留全部组合，交换对称权益与0.5误差小于0.000000002。该宽度门验证完整计数、对称性、质量和资源，并非独立穷举认证所有私牌对的价值；完整独立runout/BR门用于上述冻结小问题。
- Rust新增精确多尺寸/再加注、typed发牌、后续街配置、越界/静默变更拒绝、公开前缀权重保持、真实worker/精确输入绑定/锁定原生分页及旧版本隔离测试。旧合同保持原字节。
- 本轮22项Rust测试、fmt/clippy、19份schema一致性检查及release构建通过。Windows增量缓存出现硬链接不可用提示，编译器采用文件复制；不是数值或测试失败。

复现（新的artifact目录，禁止覆盖既有数值输出）：

```powershell
npm run solver:build
npm run solver:check
npm run contracts:check
python benchmarks/solver/verify_wide_postflop.py .artifacts/af/wide-postflop-new-run --wide
```

该记录使用测量CLI；产品范围来源、作业持久化、生产原生大文件分页、取消/恢复及UI旅程由产品集成另验。
