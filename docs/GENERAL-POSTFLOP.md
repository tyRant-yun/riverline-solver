# 每街离散菜单模型 schema8

2026-12-05。固定上游 `9d1509fe5077d019825f833eed04b16d342dfda1`、Rust1.85.1、单线程/不压缩；新增独立身份 `hu-general-postflop/8`，不修改旧 schema1–7 的含义。

输入 `streetMenus` 为 flop/turn/river、OOP/IP 各自的下注和加注菜单，使用上游尺寸语法（百分比、绝对 centibb、加注倍数、有界次数、几何尺寸、全下）。留空明确表示该动作不提供。未来街由真实机会节点和相应街菜单继续，不能自动替换成 checkdown。当前版本不支持节点锁或安全子博弈重求解。

原生身份包含版本和输入 SHA256；读取同时验证原生 SHA256、输入 SHA256、路径、公共牌和组合映射。分页最多100行、16动作、128KiB。CLI 为 `preflight-general-postflop-page INPUT`、`worker-general-postflop-page DIR`、`query-general-postflop-page NATIVE QUERY OUTPUT`；旧通用分页入口也按请求版本和原生 memo 拒绝交叉读取。

资源上限2GiB/600秒。构树之前保守限制动作深度与分支，卡牌展开之前限制公共骨架估计，分配CFR存储之前检查引擎实际内存估计。预算不足拒绝，不删组合、不缩菜单；这是进程预算门，不是操作系统硬内存隔离。某些有效树会被保守拒绝，完整宽范围三街复杂树的容量尚未认证。

本轮命令（Windows，离线Cargo缓存）：`node scripts/solver-tool.mjs test`、`node scripts/solver-tool.mjs clippy`、`npm run contracts:check`。新增6项门：独立河牌价值/诈唬解析均衡（价值牌下注1、诈唬2/3、跟注2/3，绝对EV1600/9）；转牌44张真实runout与后续多尺寸/再加注；翻牌皇家同花顺独立确定价值与45/44两次机会分支；错误菜单/范围/预算/取消拒绝；迭代上限不冒充质量达标；真实worker及原生分页身份/概率/EV与错误版本/摘要拒绝。

这些证据支持给定范围、声明离散树的数值正确性，不证明完整扑克GTO、多人/ICM策略、任意大树容量或产品Bot强度。产品按精确源提交另行集成并验收恢复、权限、界面和真实策略执行。
