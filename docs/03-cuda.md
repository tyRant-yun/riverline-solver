# Codex 03：CUDA 内核和资源调度

> 历史研究决策摘要，不是当前能力声明。[工程导航](README.md) · [原始记录](https://github.com/tyRant-yun/riverline-solver/blob/287cbc3074efff77e893c0eeae0b76d18754cced/docs/03-cuda.md)

## 工程问题

设备上某段计算更快不等于更早读到策略；初始化、拷贝、同步和独立审计可能比迭代本身更贵。

## 方法与取舍

同一 IR 上先验证 FP32 路径和独立高精度复算，再分别试验访存合并、批处理、图回放、内核融合和异步重叠。优先量显存常驻；显存不足时需要可验证的分块、显式回退或拒绝，不改原问题。设备和驱动就绪也不等于编译工具链就绪。

## 当前证据入口

[CUDA 实验实现](../cuda/README.md) · [GPU 验收](../benchmarks/PERFORMANCE-GPU-ACCEPTANCE.md)
