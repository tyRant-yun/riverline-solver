# Codex 02：数学基线、CPU 实现及验证

> 历史研究决策摘要，不是当前能力声明。[工程导航](README.md) · [原始记录](https://github.com/tyRant-yun/riverline-solver/blob/287cbc3074efff77e893c0eeae0b76d18754cced/docs/02-cpu-oracle.md)

## 工程问题

规则与训练可以共同实现同一个错误，例如把被阻断的牌算入概率，或错误处理短码全下与退款。独立的规则和收益验算比比较两个共享代码路径更可靠。

## 方法与取舍

先验河牌支付和双边多尺度加注，再加转牌与翻牌机会层。朴素参考枚举兼容实体手牌；优化路径可改变终局聚合、arena、并行粒度及精度，但固定同一策略后应核对收益与最佳响应。最后验证产物能重开并读取行动 EV；CPU 基线不依赖 CUDA。

## 当前证据入口

[CPU 源码](../src/cpu/README.md) · [独立验算](../tests/oracle/RIVER-CROSSCHECK.md) · [导出合同](../src/cpu/EXPORT.md)
