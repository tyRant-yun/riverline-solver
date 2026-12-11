<a name="公开实现阅读记录"></a>

# 外部实现观察、设计决策与验证记录

2026-12-10 从公开仓库的固定提交读取以下模块。观察只适用于列出的版本和材料；最后两列区分 Riverline 的设计选择与能推翻该选择的验证。发行说明不是对私有代码的源码审阅。

|项目与版本|阅读模块|观察|Riverline 决策|验证|
|---|---|---|---|---|
|postflop-solver 9d1509f|[求解](https://github.com/b-inary/postflop-solver/blob/9d1509fe5077d019825f833eed04b16d342dfda1/src/solver.rs)、[终局](https://github.com/b-inary/postflop-solver/blob/9d1509fe5077d019825f833eed04b16d342dfda1/src/game/evaluation.rs)|按迭代配置折扣；求值接收对手反事实 reach，聚合时跟踪单卡排除量。|用物理牌对定义支付，再独立设计分组扫描；折扣只作可选算法。|全平、同 combo、单卡重叠分别与枚举对照，测稀疏阈值。|
|OpenSpiel 4956843|[best_response.py](https://github.com/google-deepmind/open_spiel/blob/4956843d7375e29a4c986425c66f897d7ac15340/open_spiel/python/algorithms/best_response.py)|机会枚举与信息集反事实加权共同决定最佳行动。|根双 BR 由独立 evaluator 计算。|以隐藏状态偏好相反的两行动例子检测逐状态 argmax。|
|GPU-CFR 4524b72|[公开 Triton 对照](https://github.com/lbn187/GPU-CFR/blob/4524b727642ffc99055d7c51d9eff11744155c27/gpu_cfr/kernels/triton_fused.py)、[实验入口](https://github.com/lbn187/GPU-CFR/blob/4524b727642ffc99055d7c51d9eff11744155c27/README.md)|对照内核按层做前后传播，含正遗憾聚合与策略生成；迭代支持 eager/graph。主 solver 分发含编译扩展。|同一 IR 按 launch、图捕获、重放拆计。|固定 GPU 地址与尺寸，比较一轮、十六轮及首次达标端到端。|
|TexasSolver 00f4f16|[PCfrSolver.cpp](https://github.com/bupticybee/TexasSolver/blob/00f4f16d1c11af53d3b32d04f27432616d50cdde/src/solver/PCfrSolver.cpp)|公共树配双方私牌范围，各方分别形成 reach 向量。|以板面合法 combo 列定义本地行索引。|非对称范围换座位并比较符号与索引映射。|
|TexasSolverGPU 02b4e03|[发行说明](https://github.com/bupticybee/TexasSolverGPU/blob/02b4e03f7f3ef1dbdefc2884e82ffcaa5b99033d/README.md)|仓库提供发行材料，私有求解内核未公开。|只考虑输出合同可核对的独立黑盒。|逐项核对树、范围、BR 单位和计时边界，缺项列不可比。|

书面决策依据见[算法选择](architecture.md)和[预算与验收](acceptance.md)。此记录仅覆盖规格阶段：引用定位观察，不表示引入上游代码、表、二进制或依赖。后续合并时对实现开展来源相似性、依赖与许可审计，产品发布权利由 owner 单独确认。
