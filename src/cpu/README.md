# Independent CPU implementation / 自研 CPU 内核

[Repository home](../../README.md) · [文档导航](../../docs/README.md) · [对照组身份](../../benchmarks/BASELINES.md)

The CPU crate is standalone and does not link the historical comparison engine. Follow the data, from the request to the verified result:

| Step / 环节 | Start reading / 入口 |
|---|---|
| Request, arithmetic, memory guard | [CLI and capability IDs](independent_cli.rs), [parsed postflop request](postflop_args.rs), [native process guard](native_memory.rs). |
| Public tree and legal private hands | [Shared IR and topology](../ir/), [flop policy model and arena](flop_policy.rs), [turn policy](turn_policy.rs). Public action history and logical chance labels must survive storage changes. |
| Fixed-strategy evaluation | [River reference](river_reference.rs), [prepared traversal](frozen_flop.rs), [blocked terminal aggregation](terminal_mass.rs). Keep evaluator and best-response checks independent of training where possible. |
| Training | [Factored trainer](flop_factored_train.rs); [guarded wide-turn trial](turn_factored_trial.rs) exposes research CFR+/DCFR variants. Not every research mode is a production capability. |
| Read the output | [River TSV contract](EXPORT.md) and [turn-to-river contract and trial notes](TURN.md). File format, quality gate and supported commands are separate concepts. |
| Verify changes | [CPU tests](tests/), [independent Python oracle](../../tests/oracle/RIVER-CROSSCHECK.md), [pinned benchmarks](../../benchmarks/README.md). Fit and coverage matter more than a successful process exit. |

From the repository root, run the commands in [Reproduce](../../README.md#reproduce) with the exact build identifier for Windows native tests.
