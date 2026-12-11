# Riverline Solver：HU NLHE 翻后求解器

[English](README.md) · **简体中文** · [Benchmark 图集](benchmarks/README.zh-CN.md) · [文档导航](docs/README.md)

**Rust 实现的单挑无限注德州扑克（HUNL / HU NLHE）翻后研究求解器。** 本仓库是独立内核研究，不是 Riverline 桌面客户端，也不提供正式安装包。CPU 路径覆盖河牌、转牌到河牌及受限的三街求解；CUDA 只验证了选定计算环节。

**Benchmark 对照组：** 历史 CPU 对照是基于 [`b-inary/postflop-solver@9d1509f`](https://github.com/b-inary/postflop-solver/tree/9d1509fe5077d019825f833eed04b16d342dfda1) 的 Riverline 构建，不是上游原版可执行文件。[对照组身份](benchmarks/BASELINES.md)区分 CPU 对照、历史 CUDA 试验和自研内核。当前自研 crate 不链接上游。

[历史内核和协议参考](https://github.com/tyRant-yun/riverline-solver/tree/eb4f40fb2e6e2343ba2e4d23f3dae454961c8717)保留在切换前的固定提交。

## 设计与取舍

1. **冻结游戏再比算法。** [下注树中间表示（IR）](docs/research/ir-protocol.md)把街、行动和发牌与遗憾值、平均策略分开。加权范围、阻断和合法发牌同样决定游戏；下注按钮相同不等于树相同。
2. **先独立验算，再提速。** [Python 参考验算器](tests/oracle/RIVER-CROSSCHECK.md)核对下注、牌面兼容性、收益与最佳回应。[终局质量聚合](src/cpu/terminal_mass.rs)利用牌力顺序和逐牌阻断修正，避免对每手牌扫描所有对手组合；[翻牌因子化训练](src/cpu/flop_factored_train.rs)和显式路径做冻结回放对照。
3. **看同精度的完成时间。** [CFR、CFR+ 和 DCFR](docs/research/ALGORITHMS.md)在遗憾值更新和策略平均上不同。比较时分开训练、导出、重开和首次查询，不能只看每轮。
4. **容量是独立指标。** 分配前统计合法策略单元并校验预算；结构清点不等于实际训练。[深宽 SRP 验收](docs/research/SRP-DEPTH-WIDTH-ACCEPTANCE.md)保留拒绝和超时记录。

## 实测结果

| 用例 | 结果 | 边界 |
|---|---|---|
| 六节点河牌，每档 7 组冷进程配对 | 0.5 cbb：postflop-solver 对照 / 自研求解并落盘 6.50 / 7.54 ms；首个可查询根节点 17.38 / 8.36 ms | 体现小树固定开销；收紧到 0.2 cbb 后，自研端到端更慢 |
| 六节点河牌，0.2 cbb | postflop-solver DCFR / 自研 CFR+ 的峰值工作集中位数 5.94 / 4.78 MiB | 不含产品宿主和查询进程 |
| 宽范围 HU 3-bet 河牌，551 × 386 | postflop-solver 对照约 23–30 ms，自研约 0.54 s；分别达底池的 0.06093% / 0.08165% | 本用例自研未胜出 |
| 宽范围 HU 3-bet 转牌，576 × 407 | 同策略、同精度，实验版 DCFR 68.22 → 47.38 秒；180 轮达到 0.09988% | postflop-solver 对照同请求约 6.05 秒写出原生档；自研 138.6 MB TSV 不代表节省空间或产品可用 |
| 宽范围 HU 单加注底池三街，730 × 1,004 | 两尺度、每街至多一次加注：全开 4,929,966 节点；BB 先过牌的变体仍超时 | 主用例未完成求解，不能报提速 |
| CUDA 终局：每方 8 行，RTX 4060 Laptop GPU | 单行启动改批处理，设备耗时中位数：座位 0 为 0.246 → 0.031 ms，座位 1 为 0.365 → 0.049 ms | 仅设备终局计算，不含训练、传输或端到端 |

![六节点河牌：达到相同门槛时，落盘和可查询时间有不同结论](benchmarks/figures/matched-river-pilot-20261211.svg)

![宽转牌收敛：耗时与底池归一化可剥削度，虚线为目标](benchmarks/figures/wide-turn-time-quality.zh-CN.svg)

去 [Benchmark 图集](benchmarks/README.zh-CN.md)看原始数据、复现方法、[公平对照协议](benchmarks/HEAD-TO-HEAD.md)和 [GPU 验收条件](benchmarks/PERFORMANCE-GPU-ACCEPTANCE.md)。10× 和 100× 是研究目标，不是已实现的结果。

## 复现

在仓库根目录，使用 Rust 1.85.1 和 Python 3：

```sh
cargo +1.85.1 test --offline --locked
export RIVERLINE_INDEPENDENT_SOURCE_COMMIT="$(git rev-parse HEAD)"
cargo +1.85.1 test --offline --locked --manifest-path src/cpu/Cargo.toml
python -B benchmarks/verify.py
python -B benchmarks/generate_figures.py --check
cargo +1.85.1 build --offline --locked --release --manifest-path src/cpu/Cargo.toml --bin river-export
```

Windows PowerShell 把 `export` 那一行换成 `$env:RIVERLINE_INDEPENDENT_SOURCE_COMMIT = (git rev-parse HEAD)`。原生 CLI 测试需要这个编译时源码标识。离线前先安装工具链并缓存依赖。常规测试只运行小规模固定用例，不会重跑历史实验。详见 [CPU 导出](src/cpu/EXPORT.md)、[转牌支持](src/cpu/TURN.md)和 [CUDA 实验](cuda/README.md)。

## 仓库结构

| 路径 | 内容 |
|---|---|
| [`src/`](src/) | 牌面、组合及[两街/三街下注树 IR](src/ir/) |
| [`src/cpu/`](src/cpu/) | [CPU 源码图](src/cpu/README.md)：训练、资源校验、CLI、导出和查询 |
| [`cuda/`](cuda/) | CMake 参考与 CUDA Driver API / PTX 实验 |
| [`tests/oracle/`](tests/oracle/) | 独立 Python 小局验算和存档策略检查 |
| [`benchmarks/`](benchmarks/) | 用例、实验脚本、原始数据、可重绘图表和验收说明 |
| [`docs/`](docs/) | [架构](docs/research/architecture.md)、[来源](docs/research/source-provenance.md)、[SRP 验收](docs/research/SRP-DEPTH-WIDTH-ACCEPTANCE.md) |
| [`Cargo.toml`](Cargo.toml)、[`Cargo.lock`](Cargo.lock) | 主库依赖；CPU crate 有独立配置和锁文件 |

复用或分发前请阅读[来源说明](docs/research/source-provenance.md)。代码可见、实验通过及可正式分发是不同的判断。
