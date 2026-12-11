# Codex 01：调研与算法设计

> 历史研究决策摘要，不是当前能力声明。[工程导航](README.md) · [原始记录](https://github.com/tyRant-yun/riverline-solver/blob/287cbc3074efff77e893c0eeae0b76d18754cced/docs/01-research.md)

## 工程问题

独立内核需要同时确定博弈语义、数值规则和执行结构。如果三者一起改，无法判断差异来自规则错误、收敛速度还是访存成本。

## 方法与取舍

先从 CFR、CFR+、DCFR 和线性加权中选择可独立验算的规则。再把公共拓扑与可变训练状态分开，估算行动单元、兼容手牌及存储字节，以实验比较终局扫描、分层布局和精度取舍。近似模型不进入精确树的性能分组。

## 当前证据入口

[架构与取舍](research/architecture.md) · [树与结果合同](research/ir-protocol.md) · [算法比较](research/ALGORITHMS.md)
