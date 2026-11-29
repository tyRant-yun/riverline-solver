# HU 翻前近似模型初版

2026-11-27。用户授权缺少商业 Solver 原件时，以可复现公开 Solver 生成初版，之后替换。此工具生成独立的 100/50/30/20BB、无 ante、无抽水 HU 参考；不改变现有 postflop-solver 引擎或 Rust1.85.1 固定依赖。

## 固定来源与性质

[GTOpen](https://github.com/MatthewPDingle/GTOpen/tree/b589576b2ee19b9ca7ed188d25571c5e49e6a805)，提交 `b589576b2ee19b9ca7ed188d25571c5e49e6a805`，Apache-2.0。原始许可证随外部源码保留。未使用其私有 Range Lab 图表。

翻前使用 169 类 DCFR、精确 HU 类级阻断和 Leafnet v4 近似翻后价值，并不遍历完整翻后扑克。明确启用上游的无抽水总值约束 `pin=exact, sum=dealt`；额外 leaf blocking 关闭，因为 HU terminal 已按兼容组合加权。此模型和默认未约束模型不是同一版本，禁止混合。

资产 SHA256：

| 原件 | SHA256 |
| --- | --- |
| `cache/leaf_net_v4.bin` | `59e53db4909e8c13777f891d3c4de3d2faf0157b7158d564a1776b55ee8d9658` |
| `cache/preflop_eq169.bin` | `78b4656ddace5efdb84c77811e9e7891982fb9180d9909a770e7ca4a28fd27ad` |
| `cache/realization_fit.json` | `3f3040ca917930fafa0c9ab8982c44d31513321f3e63d44f39b3d2157673bf18` |

动作树：SB 首入 2.5BB/limp/弃牌/全下；BB 对 limp 的 iso 为 3BB；3bet 为 SB 3倍、BB 4倍；4bet 及以后为 2.2倍；超过起始筹码67%的常规加注转为全下，始终有全下选项，总加注次数上限5。每档单独求解，绝不缩放 100BB 策略。

## 复现

在独立目录取得上述固定提交。只需根 `Cargo.toml`/`Cargo.lock`、`crates/`、上表资产、`cache/contextual/ignition-nl10-reraise-v1.json`、`tools/datagen/mixes.json`、`research/preflop-evolution/behavior/pass3/evidence-metadata.json`、`research/ignition-reraise/examples.json`，以及许可证。避免下载无关研究输出。也可用 GitHub API 按 Git blob 校验恢复；本机326个源码/设置文件逐字节校验收据在外部目录 `riverline-source-receipt.json`，生成器会重验。

将 [导出器](../benchmarks/solver/gtopen_export.rs) 复制为外部源码的 `crates/solver/examples/riverline_export.rs`。在已加载 MSVC x64 的开发终端内、外部源码根目录执行：

```powershell
cargo +stable build --release --locked -p solver --example riverline_export
cargo +stable test --release --locked -p solver --example riverline_export -- --test-threads=1
```

本机外部构建工具链为 Rust1.98.0/MSVC；该工具链用于此独立公开候选，产品原生引擎继续固定 Rust1.85.1。回到本仓库：

```powershell
python benchmarks/solver/gtopen_generate.py --checkout E:\poker\.baseline-recovery\external\GTOpen-source-b589576 --output .artifacts/hu-reference-20261127 --iterations 2000 --repeat-depth 100
```

输出目录须为空。脚本记录原件/导出器/二进制/输入/结果摘要，完整策略保存在忽略目录；独立进程重复100BB必须原始JSON字节与哈希一致。运行计时放在收据和日志，不污染策略原件身份。进程中的模型环境覆盖会被拒绝，只有导出器声明的总值约束被设置。

产品的 `scripts/convert-gtopen-reference.ts` 转换为策略 v3；需传入原件、外部源码、此导出器和新的输出路径。转换后仍是候选，必须经过实际接纳门；不从目录发现或编译成功推断数据可用。

## 已运行的门与限制

本机已运行：导出器的独立实体组合/锁定全下行动EV算例1项，上游行动EV/抽水/尺寸15项，HU阻断6项、叶子总值7项。未宣称完整上游测试套件通过。

[生成收据](validation/hu-preflop-generation-2026-11-27.json)记录四档各2000轮；100BB独立进程重复原件 SHA256 相同。[权益抽检](validation/hu-preflop-equity-2026-11-27.json)使用 PokerKit0.7.8 和独立随机兼容发牌，对 AA/KK、AKs/QQ、76s/AKo 各取10000个样本，最大差0.00315。该抽检不认证整个169×169蒙特卡洛权益表。可用产品已有的 `.venv-rules` Python 执行 `benchmarks/solver/gtopen_equity_audit.py CACHE NEW-RECEIPT.json` 复查。

上游诊断行动EV在启用阻断时含反事实到达质量。导出器在加回当前沉没成本前，逐类除以兼容的对手到达质量；零分母保持未知。独立算例核对全部169类，验证弃牌EV为0和查询不修改策略。产品转换另核对根行动EV的平均值与求解器原点一致。

接纳门预先固定：模型内双方 BR gap 总和 ≤0.02BB/手，最后三次测量的最大叶子漂移 ≤0.001pot，无抽水根价值总和绝对残差 ≤0.0001BB。节点实体联合到达率 <0.0001，或历史某行动频率 <0.001，保持未覆盖，不提供策略答案/EV差，也不继续条件范围链。

收敛只是该有限模型的数值门。续街价值近似误差、树外尺寸、未收敛罕见分支和对真实 Bot 的整体最优性都未由此证明。完整范围三街的容量与质量另行验收，禁止裁剪范围凑产品上限。
