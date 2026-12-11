# Riverline 自研高性能 HU Solver · Codex 任务总控

> 历史计划摘要，不是产品放行记录。[工程导航](README.md) · [原始计划的完整版本](https://github.com/tyRant-yun/riverline-solver/blob/287cbc3074efff77e893c0eeae0b76d18754cced/docs/CODEX-PLAN.md)

## 目标和范围

研究对象是无抽水 HU 翻后：固定范围、行动树与精度，比较从输入到策略可查询的时间与内存。100× 是早期冻结重型组的研究目标，不是公开结果。

## 本机 / 旧生产参照

历史 CPU/GPU 测量用于定位初始化、传输、训练和审计的成本，不直接当作当前速度基线。具体机器和计时见[计时溯源](research/ENGINEERING-REFERENCE-NUMBERS.md)与[对照组身份](../benchmarks/BASELINES.md)。

## 同一结果合同（任务 01 定稿，02/03/04 先以合成向量并行）

绑定牌面、具体组合权重、整数筹码、合法行动和树指纹；输出要能核验策略、EV、质量和路径。执行设备可以改变数据布局，却不能改变发牌概率或退款语义。见[树与结果合同](research/ir-protocol.md)。

## 架构和性能分段

公共拓扑与可变训练状态分离，CPU 保留可独立执行的基线；GPU 常驻、分块或回退必须单独核验。建树、训练、验算、存档和首次查询分别计时。见[架构](research/architecture.md)及 [CUDA](../cuda/README.md)。

## 交付节奏与依赖

早期四条线分别解决[算法与契约](01-research.md)、[CPU 与数学验证](02-cpu-oracle.md)、[GPU 与资源](03-cuda.md)、[基准与复现](04-benchmark.md)。已有能力请以[实测图集](../benchmarks/README.zh-CN.md)和[验收规格](research/acceptance.md)判断，不以旧计划代替。

## 工作区开法

早期多工作树的目录和命令留在原始记录。当前应核对共同的目标提交；产品、研究内核和实验工作区不可互替，公开结论不依赖已归档工作区。

## 原始资料

[论文和公开实现](OPEN-IMPLEMENTATIONS.md) · [来源与边界](research/source-provenance.md)

## 冻结数据前必须采纳的测试门

逐层核验小局规则、冻结策略的收益与响应、合法机会层、资源拒绝、取消与重开。性能实验保留未完成样本，不把过预算当作无限提速。历史容差和样本细节见固定快照，当前口径见[基准协议](../benchmarks/PROTOCOL.md)。
