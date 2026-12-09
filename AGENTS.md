# Solver 开发约定

换环境先读[接续入口](docs/HANDOFF-2026-12-04.md)，再查[状态](docs/STATUS.md)、[队列](docs/DEVELOPMENT.md)、[职责](docs/REPOSITORY-RESPONSIBILITIES.md)、[验证](docs/VALIDATION.md)及[依赖记录](engines/postflop/THIRD_PARTY.md)。历史文档只作追溯，不作为当前指令。

本仓拥有求解算法、CPU/GPU 优化、benchmark、数值核、引擎预检/计算/取消/查询、原生格式和导出。策略数据目录/版本及通用读取入口由 Bot/策略库仓拥有；产品拥有产品设计、UI、业务作业、工作区、保存和权限。研究读取策略库不要求启动 Bot，也不受 Bot 强度门阻挡；新正式 Bot 仍须独立验收。

固定上游 commit、Rust1.85.1 和 Cargo.lock；用脚本加载工具链，不用默认 cargo 绕过。源仓默认构建/未指定线程仍单线程，可选 `parallel` 构建与受控 `RIVERLINE_SOLVER_THREADS`；产品已接纳 CPU 切片并自行管理并行构建和线程配置，见[实测与边界](docs/PERFORMANCE-CPU-GPU.md)。不把执行线程选择改称新策略型号，不改变旧 profile/算法/原生解语义。

新增范围、街道、树或算法先有独立 oracle、质量和资源门；不只放开上限、不剪范围、不把预算结束当达标。GPU 独立后端/制品不得冒充已接入产品的原生 worker。组件先在源仓验证提交，再由产品按精确提交/摘要集成，不双处任意编辑。

代码变更跑受影响 Rust/schema/数值门；产品升级由产品验进程/恢复/MCP旅程。纯文档只查链接、命令和差异，复用既有数值证据，不重复重型求解。历史通过不冒充本轮结果。

大型策略制品、原生解、大树、target、私人牌谱、日志与凭据不进 Git；可追溯清单、生成器和小样本可入库。保留旧格式、来源、旧解和第三方许可；不随文档整理搬迁大数据，不自动安装、部署、推送或移动旧标签。
