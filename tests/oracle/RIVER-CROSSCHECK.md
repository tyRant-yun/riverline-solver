# River cross-check

From task 04, with task 02 checked out separately:

```powershell
cargo build --release --offline --manifest-path src/cpu/Cargo.toml --target-dir src/cpu/target --bin river-export
python -B tests/oracle/compare_rust.py src/cpu/target/release/river-export.exe
```

Rust exports a public tree and average strategy. Python independently enumerates compatible physical hands, evaluates five-card combinations, and backs up expected values and both best responses. The comparison checks root EVs, BRs, half NashConv, combo and node reach, and each action EV, including NA for impossible or zero-weight reaches. Malformed or inconsistent records are rejected. The neutral tree adapter validates terminal contributions and action legality along supplied edges; it does not derive missing legal bet sizes from the original rule menus.

Local checks: analytic half-pot (6 nodes; 32 comparisons), asymmetric multi-size with blockers (45 nodes; 332 comparisons). At 20,000 iterations: half-pot half NashConv 0.18548648 centibb, asymmetric 0.58677828 centibb. At 100,000 iterations: asymmetric 0.23637824 centibb. Largest absolute discrepancy between backends across these synthetic audits was about 1.02e-13. A 0.50 centibb convergence assertion covers half-pot at 20,000 and asymmetric at 100,000, not the asymmetric 20,000 run. No end-to-end product timing, GPU validation, or production-size quality claim.
