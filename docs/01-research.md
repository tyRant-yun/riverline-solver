# Codex 01：调研与算法设计

> 历史任务记录。当前入口、能力与复现方式见[文档导航](README.md)。

你负责独立 Solver 的技术路线，不写产品。读 `docs/CODEX-PLAN.md` 和 `docs/OPEN-IMPLEMENTATIONS.md`，直接阅读列出的公开实现，也用论文、NVIDIA 官方文档和既有 Runner 的黑盒结果。输出 `docs/research/architecture.md`、`source-provenance.md`、IR/资源预算草案。

1. 比较 CFR、CFR+、DCFR、线性加权；给出 regret 与平均策略公式、交替更新、reach 约定和收敛验收。选一种可审计首实现、两种可切换替代；神经估值/抽象/MCCFR 可研究但先不纳入和精确树相同的 100× 组。
2. 从 terminal rank/blocker sweep、分层 CSR/SoA、公共牌同构、FP32/FP64、CUDA Graph 与分块给出 N、G、T、H 随规模的计算和内存估算。拆出每个优化预期作用的瓶颈，不相乘外部论文里的倍数。给出并行块的冲突与写回顺序。
3. 比较 CPU SIMD/多线程与 CUDA 常驻/分页，说明何时 CPU 更快，以及 8 GiB VRAM / 实际可用内存的安全边界。只查询工具链、硬件与旧测量，不装工具、不改系统或覆盖仓库。
4. 定一份共享协议草案（准备输入、树、预检、求解、查询、归档、取消、错误），列出关键数值不变量、热路埋点、验收 case 组和需要 owner 决策的风险。
验收：必须有论文链接、决策与反例、可执行的接口和性能假设；不得把别的游戏或数据中心卡上的速度贴为 Riverline 的结果。
