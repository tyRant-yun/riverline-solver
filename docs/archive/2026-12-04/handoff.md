# 换环境接续：Solver源仓

2026-12-04。新环境使用本仓`main`。汇总源链3309e97（CFR读取、候选蓝图、索引缓存修复及独立B3 oracle）和7476237（独立终态/ICM工具）。合并保留两组文档与`test-cfr-index`/`utility-test`/`utility-build`命令。不是将ICM接入产品，也不是一般未来多尺度树已经完成。

唯一新版设计和任务在产品仓：[完整设计](https://github.com/tyRant-yun/poker_coach/blob/main/docs/task-packs/bot-vnext-equilibrium-design-2026-12-04.md)、[10项任务](https://github.com/tyRant-yun/poker_coach/blob/main/docs/task-packs/bot-vnext-plan-2026-12-04.json)、[接续入口](https://github.com/tyRant-yun/poker_coach/blob/main/docs/handoff-2026-12-04.md)。下一步先产品N01合同/数值与发布门；本源仓后续负责N02多深度翻前资格、N03未来树/安全续算及价值模型生成与验证，不把旧profile7的checkdown树改名强策略。六人升级重新纳入总设计，但不能拿本HU引擎声明已支持多人均衡。

产品当前Solver快照仍固定5c67486；main含oracle工具与utility功能不触发产品锁自动升级。旧profile1–7/原生解语义、Rust1.85.1与固定上游保留。新schema8等一般续街合同只是设计输入，须按新profile独立oracle/资源门实现；不放宽旧范围/内存/时间门，不剪范围凑容量。

本次本地合并验收：固定脚本fmt、Clippy通过；全Rust工作区45项通过（含9项utility），19份JSON schema对照通过。相关命令：

```powershell
node scripts/solver-tool.mjs fmt
node scripts/solver-tool.mjs clippy
node scripts/solver-tool.mjs test
npm run contracts:check
```

上述不是重新跑全部真实CFR/大树或策略强度实验。源原件、蓝图发行、B3生成oracle与原生解不在Git，历史绝对路径仅作追溯；源码/生成器和小收据可从Git取得。新机器按README安装依赖/固定工具链并构建，Windows MSVC/SDK及其他平台需分别验证；无原件仍可开始N01与独立小模型合同工作。产品UI/作业/答案权限和总状态由产品拥有，源仓不另开第二业务服务。
