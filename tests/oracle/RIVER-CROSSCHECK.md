# River cross-check

**Question.** Does the saved average strategy give the same values when a separate implementation reconstructs the weighted game? This checks the saved bytes, not agreement between two views of the Rust trainer.

## Method and reproduction

```powershell
cargo build --release --offline --manifest-path src/cpu/Cargo.toml --target-dir src/cpu/target --bin river-export
python -B tests/oracle/compare_rust.py src/cpu/target/release/river-export.exe
```

On a non-Windows host, pass the same binary path without `.exe`. The [v1 record layout](../../src/cpu/EXPORT.md) feeds the [tree adapter](river_export.py). The Python oracle constructs compatible private deals and uses its own five-card enumeration to rank a seven-card holding. It backs up the supplied policies, both best responses and effective payouts. A best response cannot see the opponent's cards. Compare root EV, BR, half NashConv, combo and node reach and each conditional action EV; unreachable actions use `NA`, not zero EV. Malformed records, inconsistent action histories and incorrect payments are rejected.

## Recorded checks

| Authored case | Scope | Rounds | Half NashConv (cbb) |
|---|---:|---:|---:|
| Analytic half-pot | Six public nodes; 32 comparisons | 20,000 | 0.18548648 |
| Asymmetric raises and blockers | 45 public nodes; 332 comparisons | 20,000 | 0.58677828 |
| Same asymmetric game | Same topology and weights | 100,000 | 0.23637824 |

The roughly 1.02e-13 maximum backend discrepancy across these synthetic checks is the numerical *agreement* between implementations, not the policy's exploitability. The 0.50 cbb assertion covers half-pot at 20,000 and the asymmetric game at 100,000; the 20,000-round asymmetric result misses that threshold.

## Limits and adjacent readers

The adapter validates supplied edges and terminal contributions. It does **not** independently regenerate the complete bet menu to discover an omitted legal edge; pair a policy audit with topology validation. Neither this test nor its tolerance certifies product timing, GPU training, arbitrary input size or a production launch. For other scopes see [turn BR replay](turn_best_response.py), [wide turn replay](wide_turn_snapshot.py), [flop snapshot audit](flop_snapshot.py), [wide river replay](wide_river_snapshot.py) and [terminal-only oracle](wide_terminal.py).
