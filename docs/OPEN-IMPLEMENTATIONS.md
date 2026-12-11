<a name="开源对照阅读实现独立交付"></a>

# 外部实现如何作为设计对照

这个目录的外部对照用来分辨性能差异从何而来：算法更新、树语义、终局计算、存储布局，还是计时边界。读取公开源码是为了记录观察，Riverline 的规格、表示、代码和测试独立撰写。不照搬或逐行翻译函数、独特的数据结构组织、实现专用查表、测试向量、内核或构建脚本。改语言、改变量名和重新排版不是独立实现。仅出于对照运行的软件与新实现分开，不进入新构建、锁定文件或发布包。若发现某段值得直接复用，先记录具体文件、版本、许可证、兼容性和分发义务，获得批准后才引入；项目采用何种发布许可证仍单独审核。

| 对照对象 | 优先读什么 | 做什么实验 |
|---|---|---|
| [postflop-solver：原产品锁定版本](https://github.com/b-inary/postflop-solver/tree/9d1509fe5077d019825f833eed04b16d342dfda1)，以及 [项目说明](https://github.com/b-inary/postflop-solver) | 树与状态如何表示；CFR 更新和平均策略的时序；终局、阻断和花色同构条件；压缩状态与 CPU 并行的成本 | 用同一合成牌树、范围和精度跑现有二进制；比较建树、每轮、审计、归档耗时。只把自己的测试和公开算法说明带进新树，不挪旧格式或数据表。 |
| [OpenSpiel](https://github.com/google-deepmind/open_spiel) | 通用 CFR／最佳响应接口、信息集与机会节点的边缘处理 | Kuhn/Leduc 作外部冒烟；它只作第三方校对，不能代替我们自己写的物理牌对/摊牌/发牌 oracle。 |
| [GPU-CFR 公开实现](https://github.com/lbn187/GPU-CFR) 与 [原论文](https://arxiv.org/abs/2609.11923) | 将树编译为静态数据流、分层并行、CUDA Graph 回放；关注延迟切分和 GPU/CPU 比较口径 | 在我们自己的 IR 分开比较逐层 launch、图回放和融合，不把论文基准数字贴到本机。 |
| [TexasSolver CPU](https://github.com/bupticybee/TexasSolver) 与 [TexasSolverGPU](https://github.com/bupticybee/TexasSolverGPU) | CPU 仓里的公开技术做横向对照；GPU 仓的公开说明和行为 | GPU 仓作者明确没有公开私有 GPU 内核；不写「读过其 GPU kernel」。仅在同树、同精度、同设备与可审计方式成立时纳入黑盒对比。 |

可复查的阅读记录至少保存五项：**项目和固定版本、看的模块、观察到的机制、Riverline 自己的实现选择、验证它的合成用例／benchmark**。把关键差异和成本写出来，而不是抄伪代码。实现中保留来源记录，合并前做源码相似性/依赖和许可证审计。单凭「没有复制粘贴」不能保证独立性或免除第三方许可。
