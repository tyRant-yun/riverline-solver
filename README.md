# Riverline Solver

独立真实 Solver 源仓，拥有求解算法、CPU/GPU 优化、benchmark、数值核及原生格式/导出。换环境从[接续入口](docs/HANDOFF-2026-12-04.md)开始，能力与限制以[当前状态](docs/STATUS.md)为准。

三仓分工见[职责说明](docs/REPOSITORY-RESPONSIBILITIES.md)：[产品](https://github.com/tyRant-yun/poker_coach)拥有设计/UI/业务作业/保存；[策略库与 Bot](https://github.com/tyRant-yun/riverline-bot)拥有翻前表、预制策略包目录/版本及通用读取入口，供研究和 Bot 分别消费。Solver 提供计算与导出，不另建产品业务服务。

## 构建与检查

需要 Node24、固定 Rust1.85.1；Windows 需要 MSVC x64 C++ 工具。新环境依赖按需准备，勿将安装当作文档检查步骤。

```powershell
npm ci
npm run solver:build
npm run solver:check
npm run contracts:check
```

源仓默认构建和未指定线程仍为单线程；可选并行构建：

```powershell
node scripts/solver-tool.mjs build-parallel
$env:RIVERLINE_SOLVER_THREADS='16'
```

线程数须在本机逻辑核数内；无 parallel 的 binary 拒绝多线程。产品已按 CPU 切片 `d6e762e` 接入并行构建和受控线程；此处示例不替代产品配置。完整实测见[CPU/GPU记录](docs/PERFORMANCE-CPU-GPU.md)：冻结翻牌负载到首有界页约 6.34x，100x 未达；GPU 为窄域独立原型，当前无冷端到端收益，未接产品。

- [当前能力/目录](docs/STATUS.md) · [开发队列](docs/DEVELOPMENT.md) · [验证](docs/VALIDATION.md)
- [依赖许可](engines/postflop/THIRD_PARTY.md) · [来源](provenance/baseline.json)
- [历史记录](docs/archive/README.md) · [文档索引](docs/README.md)

保留旧模型、来源和原生解；大型制品不进 Git，清单与小样本可入库。有限给定范围模型不等于通用全街/多人 GTO 或 Bot 强度资格。
