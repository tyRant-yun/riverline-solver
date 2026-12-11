# Riverline Solver

**English** · [简体中文](README.zh-CN.md)

**A Rust research solver for heads-up no-limit hold’em (HUNL / HU NLHE) postflop.** This is the standalone solver research repository, not the Riverline desktop client or a consumer download. The CPU path covers river, turn-to-river and bounded three-street solves. CUDA code tests selected execution paths; it is not a complete three-street GPU solver.

[Design](#design) · [Measured results](#measured-results) · [Reproduce](#reproduce) · [Benchmark atlas](benchmarks/README.md) · [Documentation map](docs/README.md)

**Benchmark reference:** the historical CPU comparison is a Riverline build using [`b-inary/postflop-solver@9d1509f`](https://github.com/b-inary/postflop-solver/tree/9d1509fe5077d019825f833eed04b16d342dfda1), not a stock upstream binary. [Build identities](benchmarks/BASELINES.md) distinguish the archived CPU baseline, historical CUDA experiments, and independent Riverline. The active crate does not link it.

The [historical solver and protocol reference](https://github.com/tyRant-yun/riverline-solver/tree/eb4f40fb2e6e2343ba2e4d23f3dae454961c8717) is preserved at its last pre-transition commit.

## Design

1. **Freeze the game before comparing algorithms.** The [betting-tree IR](docs/research/ir-protocol.md) encodes streets, actions and chance transitions separately from regret and average-strategy storage. Chance and terminal values depend on weighted private ranges, card removal and legal runouts; identical bet labels alone do not establish that two implementations solve the same game.
2. **Use exact reference paths before optimizing.** The [Python oracles](tests/oracle/RIVER-CROSSCHECK.md) independently check betting, card compatibility, payoffs and best responses. On the CPU, [terminal mass aggregation](src/cpu/terminal_mass.rs) uses hand ranks and per-card corrections to avoid scanning every opposing combination for each hero hand. [Factored flop training](src/cpu/flop_factored_train.rs) is compared against the explicit path with frozen replays.
3. **Separate per-iteration speed, convergence and usable output.** CFR, CFR+ and DCFR differ in regret and strategy averaging; compare rules at matched output quality, not just equal iterations. [Algorithm comparison](docs/research/ALGORITHMS.md) distinguishes the independent implementation, legacy-backed measurements and primary-paper definitions. Export, reopening and the first query are separate cuts through the pipeline.
4. **Treat capacity as an independent result.** Count legal action cells and bound memory before allocating. Counting a tree is not training it; a timeout or refused allocation is data, not an omitted sample. [SRP acceptance log](docs/research/SRP-DEPTH-WIDTH-ACCEPTANCE.md).

## Measured results

| Workload | Observed result | What it does not show |
|---|---|---|
| Six-node frozen river, seven fresh-process pairs per target | At 0.5 cbb, solve + artifact: reference 6.50 ms, independent 7.54 ms; first usable root: 17.38 vs 8.36 ms. | These are fixed costs on a tiny game, not full-tree throughput. The 0.2 cbb cut is slower on the new path. |
| Separate six-node memory pilot, 0.2 cbb | Reference DCFR vs independent CFR+: 5.94 vs 4.78 MiB median peak working set across seven pairs. | Solve subprocess only; no product host, query process, or full tree. |
| Wide HU 3-bet river, 551 × 386 starting combos | postflop-solver reference about 23–30 ms vs independent about 0.54 s in the recorded comparison; reached 0.06093% vs 0.08165% of root pot respectively. | The new wide river did not beat the legacy baseline on this workload. |
| Wide HU 3-bet turn, 576 × 407 combos | Experimental DCFR reached 0.09988% after 180 rounds; active-seat traversal gave the byte-identical candidate in 47.38 s vs 68.22 s. | The postflop-solver reference wrote its native archive in about 6.05 s on the matched request. The new 138.6 MB TSV is not a storage win or a desktop release. |
| Three-street HU single-raised pot, 730 × 1,004 input combos | Two opening sizings per street and up to one raise: 4,929,966 nodes in the structural census. The smaller BB-first-check variant timed out before reaching the gate or writing an archive. | No complete baseline or independent solve for this workload; no speedup figure. |
| CUDA terminal-row batch, 8 rows per seat | Median device span fell from 0.246 to 0.031 ms (seat 0) and 0.365 to 0.049 ms (seat 1) on one RTX 4060 Laptop GPU. | This times terminal batch execution, not CFR training, uploads or end-to-end solve. |

![Paired river pilot: different conclusions for solve time and first usable root across precision gates](benchmarks/figures/matched-river-pilot-20261211.svg)

![Wide turn: training time against pot-normalized exploitability, with a 0.1% target](benchmarks/figures/wide-turn-time-quality.svg)

See the [benchmark atlas](benchmarks/README.md) for raw datasets and corresponding charts, [head-to-head protocol and limitations](benchmarks/HEAD-TO-HEAD.md), and [GPU acceptance criteria](benchmarks/PERFORMANCE-GPU-ACCEPTANCE.md). The 10× and 100× targets are not achieved results.

## Reproduce

From the repository root, using Rust 1.85.1 and Python 3:

```sh
cargo +1.85.1 test --offline --locked
export RIVERLINE_INDEPENDENT_SOURCE_COMMIT="$(git rev-parse HEAD)"
cargo +1.85.1 test --offline --locked --manifest-path src/cpu/Cargo.toml
python -B benchmarks/verify.py
python -B benchmarks/generate_figures.py --check
cargo +1.85.1 build --offline --locked --release --manifest-path src/cpu/Cargo.toml --bin river-export
```

On Windows PowerShell, replace the Bash export with `$env:RIVERLINE_INDEPENDENT_SOURCE_COMMIT = (git rev-parse HEAD)`. The identifier is embedded at build time and is required for the guarded native CLI tests.

Install the Rust toolchain and cache any required dependencies before using offline mode. The Rust suites and Python verifier use small development fixtures; they do not rerun the historical comparative campaigns. Consult [CPU export](src/cpu/EXPORT.md), [turn support](src/cpu/TURN.md), [the CUDA lab](cuda/README.md) and the [atlas](benchmarks/README.md) for environment requirements, fixture availability and rerun scope.

## Repository map

| Path | Start here |
|---|---|
| [`src/`](src/) | Cards and [two-/three-street IR](src/ir/); Rust library. |
| [`src/cpu/`](src/cpu/) | [CPU code map](src/cpu/README.md): training, verification, runtime checks, export and query. |
| [`cuda/`](cuda/) | CMake reference and CUDA Driver API/PTX experiments, with separate precision and timing scope. |
| [`tests/oracle/`](tests/oracle/) | Independent Python small-game and persisted-strategy checks. |
| [`benchmarks/`](benchmarks/) | Manifests, harnesses, immutable raw results, figure generator, and reproducibility/acceptance notes. |
| [`docs/`](docs/) | Stage notes, [research architecture](docs/research/architecture.md), [source provenance](docs/research/source-provenance.md) and [SRP gate](docs/research/SRP-DEPTH-WIDTH-ACCEPTANCE.md). |
| [`Cargo.toml`](Cargo.toml), [`Cargo.lock`](Cargo.lock) | Top-level Rust package and pinned dependencies; the CPU crate has its own manifest and lockfile. |

Before reusing or distributing the code, read the [source provenance](docs/research/source-provenance.md) and verify the applicable permissions. The provenance notes are not a license.
