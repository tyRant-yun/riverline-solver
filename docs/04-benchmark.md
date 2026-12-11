# Codex 04：独立验证、Benchmark 与 100× 门禁

> 历史研究决策摘要，不是当前能力声明。[工程导航](README.md) · [原始记录](https://github.com/tyRant-yun/riverline-solver/blob/287cbc3074efff77e893c0eeae0b76d18754cced/docs/04-benchmark.md)

## 工程问题

仅按退出时间排序，会把错误、超时或无法重开的产物误算作提速。对照必须交付同一游戏且达到同一精度的可核验策略。

## 方法与取舍

小树用独立精确枚举保护规则和数值；中树看双方多尺度；大树按起始街和牌面冻结多个样本。分别记录建树、训练、审计、存档、首查、RAM/VRAM 峰值与实际执行路线。保留失败和未达标，不用单个热点或对照 OOM 宣传早期 100× 目标。

## 当前证据入口

[公开小局](../tests/oracle/RIVER-CROSSCHECK.md) · [实验协议](../benchmarks/PROTOCOL.md) · [配对对照](../benchmarks/HEAD-TO-HEAD.md)
