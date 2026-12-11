# Benchmark protocol (historical and predeclared)

## Question and scope

Separate two tests: do small engine outputs match exactly derived answers, and can stronger benchmarks compare implementations without changing the game or stopping rule? This document gives test methods, not evidence that a performance target was met.

For engine names and historical run identities, see [baseline identities](BASELINES.md); for measured results, start with the [atlas](README.md).

## Reproduce the exact checks

From the repository root run `python -B benchmarks/verify.py`. The standard-library entry point checks the canonical manifest hash, runs tiny tests with a 15 s timeout and prints Markdown. Add `--historical-dir PATH_TO_ARCHIVED_NATIVE_BACKENDS` to verify the two input hashes and summarize the archived Runner measurements. The verifier needs only the Python standard library. The historical check reads synthetic fixtures and records from the archived Runner; it neither rebuilds the Runner nor resolves dependencies.

## Exact development trees

Amounts are centibb. Choose the private pair with probability proportional to the product of compatible combo weights. Each ordered public runout is uniform conditional on that private pair. In the turn fixture the three surviving pair masses are 3/4, 1/8 and 3/8. The 44 river cards depend on both private hands. The flop prefix has 45 times 44 ordered continuations per pair; no suit merging.

In the polar river, check ends at showdown. A bet of 100 into 200 permits fold or call. Check wins or loses 100, a called bet wins or loses 200 and a fold pays the bettor 100. OOP knows its pair. IP sees only KK and the bet, so its call decision is shared across both OOP hands. For the frozen policy AA earns 125, QQ earns -50, giving 75/2 overall. Against half calls AA always bets and QQ bluffs, giving BR OOP = 50. Against the frozen bettor IP always calls (conditional on a bet AA:QQ = 1:2), giving BR IP = 25 at the root. At equilibrium AA bets, QQ bluffs 1/3, KK calls 2/3; OOP value is (500/3 - 100)/2 = 100/3. The independent targets come from these payoff calculations. Raise tests cover the separate open-street action menu including clipped short all-ins and exhausted caps.

## Registered performance protocol

The six heavy boards in [cases.json](cases.json) form the acceptance cohort. Use its menus at each remaining street for both seats. Round to nearest centibb (half up), omit subminimum sizes except short all-in, cap at effective stack and deduplicate identical totals. Check/check or call closes the street; a matched all-in deals remaining public cards without decisions. No rake, locks or antes. No suit reduction or compression. Batch 1, 8 and 32 independent games separately. Small archived fixtures serve as latency controls. Use the first turn board and small turn ranges with the heavy menus as the medium development tree.

Compare best reproducible CPU with each declared route on identical inputs and observable outputs (average strategy, action and combo EV and first reachable node query). Pin/report executable and input hashes, thread counts, numerical precision and route. Record three cold and seven warm paired alternating runs per case and batch, separately. Start before submission/build and stop after first usable query, including transfers, solve, independent audit and export. Record stages, save/reopen, RSS/VRAM peaks, device clocks and temperature. Preserve raw times, failures, median, nearest-rank P90/P95 and small sample counts. Report actual precision at 1, 0.5 and 0.1 centibb and percent of root pot. Verify both BR values and path normalization. Fixed-policy small EV tolerance 1e-10 bb; larger reachable combo EV tolerance max(1e-4 bb, 1e-5 times root pot in bb), probability tolerance 1e-5.

## Limits and open gates

The original 100× target uses 0.50 centibb and the geometric mean of the six paired per-case median E2E ratios for the same cold/warm and batch stratum. Any missing, OOM, failed audit or over-budget case blocks that claim. Record capacity separately. The archived three-run cold measurements excluded preliminary tree estimation. This record does not report a completed six-case heavy comparison. See the [comparison protocol](HEAD-TO-HEAD.md) and [GPU acceptance criteria](PERFORMANCE-GPU-ACCEPTANCE.md) for separate later gates.
