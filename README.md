# Riverline Solver

本仓负责预检、解算、取消、原生查询及独立数值验证。[当前模型和边界](docs/STATUS.md) · [开发队列](docs/DEVELOPMENT.md) · [文档索引](docs/README.md)

业务作业、数据、权限和界面由 [poker_coach](https://github.com/tyRant-yun/poker_coach) 管理；策略归 [riverline-bot](https://github.com/tyRant-yun/riverline-bot)。组件由产品按精确提交固定消费。

## 构建与检查

需要 Node 24、Rust 1.85.1；Windows 另需 MSVC x64。Python oracle 和运行证据见[验证指南](docs/VALIDATION.md)。

```powershell
npm ci
npm run solver:build
npm run solver:check
npm run contracts:check
```

[依赖与许可](engines/postflop/THIRD_PARTY.md) · [初始拆仓来源](provenance/baseline.json) · [旧交接和历史验收](docs/archive/README.md)
