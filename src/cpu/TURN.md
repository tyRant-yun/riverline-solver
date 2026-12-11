# HU turn chance reference

> [CPU code map](README.md) · [Benchmark identities](../../benchmarks/BASELINES.md) · [Guarded wide-turn DCFR trials](#full-two-street-turn-trial-on-576--407-intact-combinations). “Old” CPU rows mean the historical Riverline build using `b-inary/postflop-solver`. Earlier measurements retain their original scope and build IDs.

`turn::checkdown` is a small exact-enumeration CPU reference with f64 range weights. It does not solve turn betting. Condition on an observed public line by supplying each player's original hand weight multiplied by that player's reach along that line; the board and action observations then remove incompatible private deals before normalization.

There are 48 publicly possible rivers, but each legal private deal admits 44. A river's probability is compatible pair mass for that card divided by 44 times total legal pair mass. A blocked public candidate has probability zero and no equity. The weighted average of each river's equity equals root checkdown equity. For a pot P the zero-sum centered OOP payoff is P times (equity - 1/2).

Independent analytic and Fraction checks: AA versus KK on 2c 3d 7h 9s has two losing rivers and centered OOP EV 100*(42-2)/44 centibb with a 200 centibb pot. For weighted AA:1, QQ:2 versus KK:1, AcKs:1/2, Rust and the independent task-04 five-card oracle give -50/11 centibb. Ac conflicts with one AA combo, so its physical deal mass is excluded; card probabilities vary with the posterior private pair range.

Run `cargo test --release --offline --manifest-path src/cpu/Cargo.toml --target-dir src/cpu/target`. This reference currently enumerates all legal pairs and runouts. It is not intended as a full-range performance path or as proof of turn strategy convergence.

## Two-street betting topology

The public turn tree now expands checked-through and called branches onto independent river cards. A fold terminates immediately. Effective all-in deals the river but skips further betting. A called wager rolls the matched contributions into the river pot, subtracts them from stacks and uses the river menus and raise rules, with OOP first. Card edges distinguish 48 public candidates from 44 private-deal outcomes. Matching pot/stack topology can be reused; a strategy must still key by the whole action path and river card. The node limit counts the expanded public nodes conservatively and rejects rather than pruning. This is a structure and chance milestone, not a complete turn solve.

Next task: add a fixed-policy two-street evaluator then independent best response using an oracle fixture with a turn bet/call and a real conditional river menu. Verify zero-sum centered EV from the original turn pot, weight the opponent's posterior for each private combo before maximizing, and check all-in, blockers, no information leakage, reweighting, and a river action difference after distinct turn histories. Favor validating these before CFR iterations or measuring speed.

The fixed-policy evaluator is now in turn_policy.rs. A deterministic lookup exposes only public location, acting seat, own physical combo and legal actions. The evaluator applies the opponent's probabilities before summing child values, filters zero-compatible river branches, and selects one best action per observable information set. Verified analytic checkdown and bet/call then river bet/fold, plus an exact oracle where the proper IP BR is 75/11 and a clairvoyant BR improperly reaches 50 centibb. Independent fixture script: task 04 tests/oracle/turn_best_response.py.

Next: add the asymmetric mixed two-street acceptance fixture (weighted history, actual bets on both streets), then use the fixed-profile evaluator to independently check convergence of the turn CFR trainer.

## Bounded turn solving (2026-12-10)

The new `TurnTrainer` iterates from an empty profile across turn and river betting and all 44 legal rivers per private deal. It uses simultaneous regret matching+ with linearly weighted own-reach averaging. Both players' updates derive from the same frozen per-round profile, and regrets are clamped only after reducing all compatible private deals. It is deliberately a bounded exact-deal reference, not the production fast path. The separate Rust evaluator and independent Python Fraction/five-card oracle audit the learned average, not the trainer's last iteration. The policy key includes public turn history, river card, river node and acting physical combo; the shared river shape never implies shared policy.

Verification: 2c 3d 7h 9s, 2bb initial pot, 3bb effective, one 50% OOP size on both streets, weight AA:1/QQ:0.5 vs KK:1/AcKs:0.25, with Ac collision. 582 expanded public nodes, 582 policy rows. Half NashConv 34.74650350 to **0.173317619659 cbb (0.08666% of initial pot)** in 200 rounds. Both EV/BR pairs independently matched after re-opening the same TSV. Budget-rejection test refuses a one-pair-node cap rather than changing the tree.

```powershell
$dir = New-Item -ItemType Directory -Path "target/turn-reference-$([guid]::NewGuid().ToString('N'))"
$env:RIVERLINE_TURN_RECEIPT = Join-Path $dir.FullName 'weighted.tsv'
cargo +1.85.1 test --release --offline --locked --manifest-path src/cpu/Cargo.toml --test turn_policy -- --nocapture
python -B tests/oracle/turn_best_response.py $env:RIVERLINE_TURN_RECEIPT
```

The neutral artifact covers decision/chance/terminal topology and learned policies, with centered EV/BR checks. It does not yet include all production projection metadata (e.g. canonical action amount labels, invested amounts, per-combo view data), does not accept arbitrary inputs through the product, does not prove all-range performance or solve a real flop, and is not a portable product archive. Next verify the product data contract for this same turn result before expanding sizes and range.

### Product query contract probe

Snapshot TSV version 2 adds the starting pot and ordered, typed action labels. The offline Python bridge derives real compatible weighted mass, chance posteriors, equity and EV from the saved policy for both seats. It does not author a new strategy and it is restricted to small diagnostic trees. The unchanged product `completeNodePage`, schema 8, `turnSelection` and `projectTurnPage` then verify both seats on 582 nodes: 1,164 pages, 2,328 rows (2,184 live, 96 board-blocked, 48 other unreachable), and two chance nodes with all 48 public candidates and normalized probabilities at each reachable node. The assertion verifies that live actor action-EVs average to the displayed combo EV, and that blocked combinations do not expose strategy or equity.

Reuse the snapshot generation command above, then run from the independent solver root:

```powershell
$view = Join-Path $dir.FullName 'view.json'
python -B benchmarks/turn_product_bridge.py $env:RIVERLINE_TURN_RECEIPT $view
& "$product\node_modules\.bin\tsx.cmd" benchmarks/turn_product_accept.cjs $product $view
```

Set `$product` to the existing Riverline product checkout with its dependencies installed. This confirms the display-data contract for one bounded weighted turn tree. It does not install an importer, exercise product solve/persistence endpoints, certify EV convention parity against the old core, or prove unrestricted turn/flop/CUDA performance.

### Independent turn process interface

The test-only environment variable is no longer required to get a turn snapshot. Build the `turn-export` binary from this crate. Example arguments:

```text
turn-export 2c,3d,7h,9s 200 300 10 AcAd:1,QcQd:0.5 KcKd:1,AcKs:0.25 0/5000/-/-/- 0/5000/-/-/- 1000 0.2
```

Amounts and the half-NashConv target are centibb; street sizes are pot basis points. Each street argument is `raise_cap/oop_bets/ip_bets/oop_raises/ip_raises`; use comma-separated sizes or `-` for an empty list. The effective stack is shared. Use positive physical combo weights; omit zero weights. The hard reference caps reject work instead of changing the tree. This interface is intentionally bounded and does not claim full-range speed.

Progress on stderr has fields `progress TAB rounds TAB half_nashconv_centibb`. Only an audited target hit emits the TSV to stdout and exits zero. Invalid input, a rejected budget, and an unachieved target exit 2 and emit no TSV. Write stdout to a caller-owned temporary file and validate the entire artifact and successful exit before moving it into the study library. A canceled or interrupted process can leave a partial temporary file; do not consume or publish it. Cancel/drain, product job dispatch, input identity and save/reopen are still product adapter work.

Release-mode acceptance: the binary emitted a real 200-round snapshot at 0.173317619659 cbb. The separate Python oracle audited EV and BR values and the existing product projection accepted 1,164 pages and 2,328 rows. Process tests also check duplicate board, nonfinite weight, duplicate size, over-budget input and nonconvergence. Next connect this process in an isolated new-only tester and validate canceled/failed outputs never commit, successful solve saves/opens, and an absent independent executable never starts the old core. Do not ship as full-street support.

### Independent process lifecycle and cutover matrix

Run these with the release-mode turn-export built above (PowerShell):

```powershell
$exe = (Resolve-Path src/cpu/target/release/turn-export.exe).Path
$python = (Get-Command python).Source
$product = 'PATH_TO_PRODUCT_CHECKOUT'
node benchmarks/test_turn_job_probe.mjs $exe $python
& "$product\node_modules\.bin\tsx.cmd" benchmarks/test_turn_study_probe.mjs $product $exe $python
node benchmarks/test_turn_cutover_matrix.mjs $product $exe $python
```

The isolated runner checks the selected executable's SHA, holds stdout pending complete exit plus audit, binds the result to the requested board, initial pot and normalized ranges, and commits a same-directory snapshot only after independent EV/BR verification and product-view conversion. Reopening verifies the request and saved bytes. Tested missing/wrong engine, failed quality target, cancellation on child start, pre-run deadline, tampered bytes and cross-process reopen. The saved solve can query turn root, response, chance and a selected river through the product's existing projection (without reading/writing a product store or invoking the legacy worker).

Three additional exact small synthetic turn cases pass the independent oracle and product projection:

| Case | Round count | Half-NashConv centibb | Product pages |
| --- | ---: | ---: | ---: |
| On both seats on As 9c 6d 2h | 1,600 | 0.1284060 | 2,610 |
| Two opening sizes | 600 | 0.1582245 | 1,746 |
| A legal turn raise | 400 | 0.1165274 | 1,266 |

This is a compatibility probe with Python audit, not a production importer or a desktop runtime. Product store integration must preserve exact menu semantics (absolute chip and all-in controls are not the same as a fraction), settings and active-run cancellation/drain, and distinguish centered root EV from current-node display EV. Full flop topology/strategy and wide ranges are still outside this bounded engine. Do not publish a reduced-function build as full parity.

### Flop topology foundation

The bounded exact reference now enumerates public flop-to-turn continuations, preserving ordered public cards, amount roll-forward, all-in runouts and separate street menus. It rejects a full public-node budget mismatch rather than dropping runouts. For a fixed compatible private deal, 45 of 49 public turn choices are reachable. The exact weighted checkdown reference sees 5,940 ordered legal runouts on the test case and agrees with the independent Fraction oracle: centered OOP EV 4200/143 centibb. This is a topology and checkdown check only. A three-street strategy with betting, independent best response of its learned average, and wide-range performance are outstanding.

### Bounded exact three-street training

The independent reference now runs simultaneous regret-matching+ on the actual three-street arena. Chance is conditioned on each physical pair (45 turn cards then 44 river cards); regrets aggregate over all compatible opponent deals before clamping. The frozen, linearly averaged policy is measured by a separate information-set best-response walker. A further Python oracle reopens the TSV, reconstructs public path and payouts from labeled actions and chance edges, uses a separate five-of-seven rank evaluator, and recalculates both EVs and best responses. It is an audit, not the release runtime.

Weighted two-by-two ranges, flop 2c 3d 7h, 200 cbb pot and 300 cbb effective stack, with continuation betting allowed on all three streets: 57,042 public nodes, 300 rounds, half-NashConv **0.113609141442 cbb** (0.056805% of initial pot). Python reopened and matched both EV/BR values across 57,042 policy rows. All-in controlled fixture independently verifies both BRs; fixed-profile test exercises a bet on each street and checks its centered payout.

```powershell
$env:RIVERLINE_FLOP_RECEIPT = Join-Path $env:TEMP ("flop-" + [guid]::NewGuid().ToString("N") + ".tsv")
cargo +1.85.1 test --release --offline --locked --manifest-path src/cpu/Cargo.toml --test flop_policy -- --nocapture
python -B tests/oracle/flop_snapshot.py $env:RIVERLINE_FLOP_RECEIPT
```

The pair-node cap is intentional. This doesn't certify wide-range solving, product EV projection, asynchronous stop/retry, or release packaging. Next expose a bounded flop process interface, verify complete artifact/study contract without placeholder EV, then measure expanded ranges and budgets.

The standalone bounded `flop-export` executable now accepts the same amount/range/size rules as `turn-export` with a three-card board and an additional flop menu:

```text
flop-export 2c,3d,7h 200 300 10 AcAd:1,QcQd:0.5 KcKd:1,AcKs:0.25 0/5000/-/-/- 0/2500/-/-/- 0/2500/-/-/- 1000 0.2
```

Actual release-mode process replay matched the 57,042-node reference at 300 rounds. With one round and an exact zero target it exited 2 and produced zero stdout bytes. The new process uses no legacy binary. It has not been wired into the product job store or claimed compatible with wide ranges.

### Selected-path flop product contract

From the exact accepted flop TSV, project only named public paths (up to 32), not the entire tree as a massive derived JSON. Reconstruct actor/action, full board, invested chips, own and compatible reach, chance posterior, equity, current-node EV and per-action EV from the committed policy and independent rank evaluator. Blocked/unreachable rows are unavailable in the product, never zero-EV claims. The acceptance traverses root → bet → call → turn card → bet/call → river card → bet/fold, and verifies the terminal refund. An invalid action index produces no view file.

```powershell
python -B tests/oracle/flop_snapshot.py $snapshot benchmarks/flop-product-paths.json $view
& "$product\node_modules\.bin\tsx.cmd" benchmarks/flop_product_accept.mts $product $view
```

The version-8 product page contract validated the seven saved paths for both seats (14 pages), including 49 public turn outcomes and 48 public river outcomes. Weighted actor action EV reconstructs displayed EV, and the root expected payouts sum to the initial pot. This is an offline read-only acceptance probe. The active application still needs nonexperimental, new-only job and study dispatch, versioned artifacts and packaged end-to-end verification.

### Width stress result, not a performance comparison

On the same 57,042-public-node topology and 0.20 cbb target, broadening the synthetic ranges to 4 × 4 combinations did not converge within the admissible 400 rounds. The independent evaluator reached 0.634216865692 cbb (0.3171% of the 200 cbb initial pot), and the process exited 2 with no snapshot. At 8 × 8 the same topology exceeded the 1,000,000 pair-node reference cap before training and wrote no snapshot. Neither counts as a successful solve or a measured speedup.

Reproduction: use the flop-export example above and replace OOP with AcAd:1,QcQd:0.5,9c9d:0.4,8h8s:0.9; IP with KcKd:1,AcKs:0.25,JcJd:0.5,6h6s:0.6; rounds 400. For 8 × 8 append AhKh:0.6,ThJh:0.4,5c5d:0.8,4h4s:0.8 to OOP and AsQs:0.7,TcTd:0.2,8c8d:0.4,5h5s:0.3 to IP, and set rounds to 100. Do not lift caps or lower precision to classify these as passed.

### Same-artifact allocation ablation

Reusing scratch probability/regret buffers across a batch and keeping common small action values on the stack changed no policy math. On the same 57,042-node 2 × 2 fixture, alternating before/after process launches to first audited TSV took 3059/1112 ms, 2846/1051 ms, 2832/1088 ms. Median 2846 ms → 1088 ms (2.62× versus our prior reference on this specific small case, not versus retired engine). All six saved TSV SHA-256 values were identical and an after-run snapshot passed the independent Python replay at 300 rounds. This reduces allocations but does not increase the deliberate pair-node cap or certify production widths.

### Accuracy diagnosis outside the normal process work envelope (2026-12-10)

`cargo +1.85.1 test --release --offline --locked --manifest-path src/cpu/Cargo.toml --test flop_policy weighted_four_by_four_flop_diagnostic -- --ignored --nocapture` runs an offline-only repeat of the 4-by-4 fixture to 2,000 rounds without changing CLI admission limits. Observed quality (cbb, lower is better): 400 rounds 0.634216865692; 1,600 rounds 0.258594673736; 1,800 rounds 0.202122422189 (best recorded); 2,000 rounds 0.212756118807. None of the sampled checkpoints passes 0.20 cbb. All are the same 200 cbb pot and action topology. Timings here are not a benchmark, and the diagnostic produced no receipt. This shows that only extending the time envelope would not make this fixture a verified pass; 8-by-8 still fails the separate pair-node admission gate.

The executable regression tests exercise three different outcomes: success contains all 57,042 arena nodes and a final values footer matching the stopping audit; a 1-round quality miss writes no snapshot bytes; an 8-by-8 rejected case never emits a progress event or snapshot bytes. Keep these checks when changing the trainer or production process boundary.

### Canonical runout rank memoization

The fixed-policy evaluator now caches seven-card rank by unordered final two cards and exact private holding, within one audit only. Every terminal in that arena shares the same flop. Hand reach, legal branches, returned chips and best-response decisions remain line-specific. Three alternating process pairs measured median 1,036 to 939 ms for the 2-by-2 success, same TSV SHA-256 DA737A718DE2669F35B1CE0E4410C895B25494E6CA653F892DE19D77D2BCFA3E and matching Python replay. The 4-by-4 failure run measured 7,669 to 6,216 ms; return codes, progress quality and zero stdout were unchanged. These are small local samples, not product or retired-engine comparisons. A trainer-side rank cache showed no clear small-case process gain and was not kept. The audited width and convergence gates are unchanged.

### Matched-work alternating CFR+ experiment

The optional `flop-export --alternating-reference` performs an OOP and IP traversal per round. It refreshes each side after the other's update, accumulates one seat at a time, and counts two full passes in the unchanged process work cap. Default simultaneous mode is unchanged (same 2-by-2 SHA-256/progress). On the exact 4-by-4 fixture above, alternating reached 0.074882347431 cbb (0.037441% of the initial pot) at 200 rounds/400 passes, versus 0.634216865692 cbb for 400 simultaneous rounds/400 passes. This is a matched pass-count comparison, not a fixed-wall-time benchmark. The accepted release-mode CLI TSV SHA-256 is 51B45096E12B615C73F33944EB4D546B06D0BA61BA840E4368F69252F42A7316. Python independently replayed all 57,042 public nodes and 114,084 policy rows; the seven selected paths passed the 14-seat/page contract.

Reproduce with the existing 4-by-4 CLI command, prefix the options with `--alternating-reference` and set the round cap to 200. The 8-by-8 fixture with 50 alternating rounds still fails pair-node admission before training and writes zero snapshot bytes. The accepted 4-by-4 is still synthetic; not a demonstration of production ranges, actual job/store integration or a distributed desktop build.

### Separate terminal winner from street investment

The trainer no longer allocates one terminal value per compatible pair and public node. It stores one signed byte per possible final-card pair, then applies the exact line-specific matched pot at showdown or the original fold refund directly from the public node. For the 57,042-node fixture, the terminal/outcome payload per compatible pair is 456,336 to 2,704 bytes (about 169x smaller, excluding other trainer memory and allocator costs). Both arena and conservative admission limits are unchanged. Three alternating process pairs on the accepted same-work 4-by-4 CLI fixture had median 4,428 to 4,016 ms, same TSV SHA on all six; all regular CPU tests passed. This creates headroom for a later revisited work/storage estimator, not permission to remove budget protection or claim that 8-by-8 solves.

### Shape and process peak: separate the work and memory gates

`flop-export --diagnose-shape BOARD POT STACK MIN OOP IP FLOP TURN RIVER ROUNDS TARGET_CBB` reports `flop-shape/1` with no training or policy export. It uses the same bounded public tree, counts only compatible private pairs, and counts decision, chance and terminal visits per complete trainer pass after blocked public cards. It does not count branch checks, non-traversal policy work, rank preparation, or best-response/audit work. The reporter is bounded to 32 positive validated hands per seat and 250,000 public nodes. It does not affect solving, limits or admission. The arena, four policy banks and showdown byte values are selected payloads, not allocator totals or full-process peaks.

| Hands per seat | Compatible pairs | Cartesian pair-node bound | Exact pair-node visits per pass | Arena + four banks + runout payload |
| --- | ---: | ---: | ---: | ---: |
| 2 by 2 | 3 | 228,168 | 144,198 | 14,965,304 B |
| 4 by 4 | 15 | 912,672 | 720,990 | 18,039,992 B |
| 8 by 8 | 63 | 3,650,688 | 3,028,158 | 24,254,264 B |

Run `python -B benchmarks/flop_shape_check.py path/to/flop-export.exe path/to/accepted-flop.tsv` against the 4-by-4 above. The Python check independently walks the public TSV once per exact compatible private pair and reproduced all three counts. The 4-by-4 solve on Windows independently replays the same policy and logged about 45.2 MiB sampled process peak working set on all three launches (47,403,008 to 47,419,392 bytes; poll PeakWorkingSet64 every 20 ms while the child is alive). The 8-by-8 row is preflight-only and cannot be interpreted as its measured peak or a solve; even its exact work is above the 1-million admission cap.

Next: distinguish genuine choices from the 9,507 one-action nodes in this 57,042-node tree. Keep their public nodes and policy rows, but avoid filling/accumulating regret and average scratch for a forced probability-one action. Prove byte-identical output for simultaneous 2-by-2 and alternating 4-by-4, independent replay, and separately track actual pass time. Redesign wider traversal/admission only after measuring work; changing the threshold alone is not a success.

### Forced responses retain topology but not regret buffers

A node with one legal action always has probability 1. The trainer passes reach unchanged through it and keeps it in the public topology and snapshots (one probability-one row per hand); no regret, average, or action-mix payload is allocated for it. The independent evaluator still checks the whole public tree against those probabilities. In the 57,042-node fixture, there are 9,507 forced nodes. The selected four-bank memory payload for 4 by 4 is 11,560,512 to 10,343,616 bytes. Visit counts and both admission protections are unchanged. For the 2-by-2 simultaneous and 4-by-4 alternating fixtures, three alternating release-mode process pairs measured median 909 to 683 ms and 4,342 to 2,870 ms, respectively. Same bytes, training progress, tree, precision, and independent replay in both; not a comparison with the old engine or full-size trees.

Next wide-run unit: compute exact terminal counterfactual values for one physical river board using two-card inclusion/exclusion and rank prefix sums, independent of the per-pair scan. Index total opponent mass and mass by each physical card, remove blocked card groups, and add back double-counted identical holdings for compatible mass (zero sign at showdown). Use strict rank-less/greater groups so ties stay zero. Check dense, blocker-heavy, disjoint, ties, asymmetric and zero-weight cases against a fresh direct pair oracle, before reusing it in an integrated wider traversal. Keep full pair scan as a test oracle. A smaller forced-node payload does not make the 8-by-8 fixture an accepted solve.

### Rank-and-blocker aggregation for a single river terminal

The isolated `terminal_mass` primitive computes compatible, strict winning, and strict losing opponent reach without scanning all pairs in ordinary inputs. Rank-ordered prefix/suffix masses for all opponent hands and for each of the 52 physical cards support inclusion/exclusion. The identical private holding is added back once to compatible mass; it is never in a strict winning/losing bucket on the same board. Structural zero remains zero; a nonempty bucket close to the floating-point cancellation bound uses a direct scan rather than losing tiny valid reach. Board-blocked and zero reach do not contribute, and malformed hands, duplicates and invalid reach are rejected.

The fresh direct pair-loop oracle (same card ranker, independent blocker/accounting loop) exactly matched 7,230 rows on three physical boards with asymmetric, dense, dyadic weights including zeros, ties, extreme blockers and a separate tiny positive reach fixture. This checks terminal accounting rather than independently verifying the card evaluator. An opt-in seven-pair A/B on one 1,081 by 1,081 river board (rank preprocessing included in both paths) measured medians of 18,865 to 3,279 microseconds per 12 terminal batches, about 5.75x for this unit only. No full-tree solver, shipped limits, or native product paths changed.

Next: split the immutable rank/card lookup from dynamic reach weights, then integrate the cached primitive in a separate frozen-policy river traversal. Compare every per-hand action counterfactual value and conserved EV against the fixed pair scan, including blocked reaches and fold refunds, before replacing the flop traversal. Same-quality whole-tree evidence is still required.

### Frozen river public-tree cross-check

The independent river terminal plan now validates/sorts each board/range pairing once and accepts new reach vectors in stable caller order. A separate frozen-policy river walker reuses both seat plans at every terminal, preserves distinct actor/opponent reach, and exposes per-hand, per-action unnormalized counterfactual values. Fold payoffs return unmatched chips: only matched investment and the half starting pot count in centered units. This remains entirely separate from the installed runtime and does not train.

On two boards (mixed winner and forced ties), four frozen strategy profiles per board, unequal stacks, multiple bet/raise sizes, shared/board-blocked combos, fractional weights and zero reach, a fresh recursive per-pair oracle matched all 3,912 action/node CFVs within 1e-9 cbb and checked joint EV conservation on every node. All locked CPU tests passed. Extend the validated public traversal into turn chance next: remove both players' blocked hands at each deal; denominator 44 compatible river cards per private pair; preserve action-specific reach and paid offsets. Validate each card and unconditional turn total with the separate pair oracle before enabling training or broader admission.

## Frozen turn factored-reach check

`evaluate_frozen_turn` uses the live two-street public topology for a fixed policy only. It carries opponent action reach, masks both hands on every public river, keeps conditional river CFVs separate, and weights each legal compatible private-deal river by 1/44 (48 cards are public options). River subtrees start with the matched turn pot; unmatched chips are refunded before the fold/showdown payoff. All-in runouts retain their own no-betting river rows. Inputs with invalid hands, invalid policies or excessive diagnostic shape return an error.

The release-mode independent check walks exact compatible hidden deals through the same frozen profile. It compared 50,995 per-hand node/action CFVs including 1,920 all-in river values (absolute error < 1e-9 cbb), and checked weighted root EV against the existing fixed-policy evaluator. This is no change to training, build admissions or proven width. Next: lift the same design to physical flop turn/river checkpoints (45 then 44 legal outcomes per compatible private deal) against the existing exact flop evaluator; after that compare regret/average updates before admitting wider cases.

## Frozen flop factored-reach check

The new isolated evaluator reuses the exact public arena and board/card terminal plans, carries per-hand action reach, and masks both seats before weighting each ordered chance branch (45 compatible turns, then 44 compatible rivers). River ranks are reused by unordered runout; node strategy, reach and action values are kept separate by public path. Fold values still use exact compatible mass and matched investment.

The 57,042-node three-street betting fixture and a 19,165-node short-stack fixture with all-in continuations produce 646,476 and 201,360 independently recomputed per-hand node/action CFVs (absolute error < 1e-9 cbb), including weighted root EV parity. This is not trainer parity, acceptance for wider solve, or a release. Next: share forward/backward evaluator with trainer increment, and prove regret, averages and paired audit parity on existing cases before widening.
## Frozen flop training-increment parity (test only)

Against the same 57,042-node 4-by-4 fixture, nine frozen replay passes (simultaneous and individual OOP/IP, including mixed strategies after CFR+ updates) compared 1,369,008 pairs of regret and average-bank cells. Maximum absolute differences were 3.98e-13 and 1.78e-15 respectively. 85,563 forced-node visits preserved implicit probability-one rows without adding scratch cells. Current trainer, audit, default CLI and admission stay unchanged.

Use opponent action reach for CFV but opponent base compatible range for average weighting, after all public runout blockers. The comparison applies reference updates to keep both next inputs identical; it is not an independent multi-round convergence comparison or a benchmark. Next extract a reusable factored pass and a no-pair-table best-response reducer with max only after aggregating compatible opponent reach, then compare a full bounded baseline-vs-factored round sequence before 8-by-8.

## Bounded independently advanced factored flop trainer

The separate engineering harness applies the tested recurrence to its own state, with at most 8 hands per seat, 1,000,000 expanded hand/node slots and 400 rounds (at most 800 traversals). Default trainer and CLI admissions are untouched. On the complete 57,042-node 4-by-4 tree the independently advanced factored and scalar states agree in EV, both best responses and half-NashConv to 1e-8 cbb across four mixed simultaneous/alternating rounds. The new factored best response maximizes only after opponent integration; on a fixed 8-by-8 policy it agrees with the independent pair oracle (75.410384931495 cbb, not a trained result). The ignored 8-by-8 integration test performs actual alternating training under the matched fixture and compares qualified output separately to the original pair evaluator. Training snapshots/packaged import are not added here.

Matched 8-by-8 training run (Windows, local source a999348): preserved the complete 57,042-node, same-pot/same-menu fixture. The alternating factored trainer reached 0.163413677794 cbb at 140 rounds (280 passes; 0.081706838897% of the 200 cbb initial pot), from 0.230274766358 at 120. Independent exact pair audit agreed to the test tolerance, with EV [27.829221597020517, -27.82922159702052] and BR [28.0270672206884, -27.700239865100894]. This was a single bounded run; 122.23s to trained audit and 123.10s test wall time, not an official performance comparison. Existing CLI still rejects 8-by-8. No export, save/reopen, broad tournament-ready HU case, installer or public release from this fixture. Next: share immutable arena/terminal preparation across passes and add explicitly tagged factored candidate export; verify 8-by-8 output is persisted, independently reopened and projected before broader realistic input readiness.

## Small-range exact fast path and representative width gate

At up to 8 opponents, the terminal evaluator no longer allocates per-card rank buckets. It preserves the order of the original prefix/suffix arithmetic and residual fallback; explicit bitwise tests across blocked cards, ties and tiny reaches pass. Pinned source 3ac42d8 delivered the same exact 8x8 reopened TSV SHA 5ae698b80bfd1f2a42164d4d1bc9f7eb4d457f54f0daa91cad154151996c0d19 in 27.740s under a 120s host deadline (previous isolated candidate single run 122.781s against a 240s safeguard). These are individual comparable research runs, not a general speed claim.

The deterministic synthetic 8h 7d 2c HU workload fixes 498 OOP and 712 IP positive combos, 322,218 compatible pairs, pot 500 cbb, stack 9,750 cbb and loss threshold half-NashConv <=0.50 cbb (0.1% pot). A restricted-menu range pressure fixture has 57,042 public nodes and ~69.0M potential hand-node slots before blocker-aware packing. A second fixture uses both seats and 33/50/75/100% bets plus two raises through one non-jam raise; its intact topology exceeds existing preflight. Neither realistic-width input was solved; there was no range or menu pruning. These are synthetic workload fixtures, not equilibrium preflop tables or product defaults.

The independent Windows x64 executable supports an opt-in hard commitment limit via a native Job Object, installed and read back before allocation of the solve. It fails closed if the host cannot assign/verify it. This limits process committed memory, not total application or GPU memory and not Win11 clean-install proof. A disposable test child under 32 MiB rejected a 96 MiB reservation while allowing 2 MiB; real native 64 MiB bounded turn succeeds, and 1 MiB is denied before solving. API reference: [Microsoft Job Object limit fields](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_extended_limit_information), [assignment and nesting](https://learn.microsoft.com/en-us/windows/win32/api/jobapi2/nf-jobapi2-assignprocesstojobobject).

## Streaming training regret and exact wide storage census

The training traversal now streams deltas only at multi-action decision points. It no longer retains the FrozenNode vector (including terminal and chance traces) for every pass; the separate review evaluator still supports a complete trace. Card/chance weighting, average updates and solve bounds are unchanged. The dense-vs-live storage census on the preregistered 498x712 restricted-menu HU model found 57,042 public nodes, 9,507 forced decisions, 69,020,820 theoretical all-node per-hand slots, 23,006,940 dense action slots and 21,158,060 board-compatible action slots. These are logical slot counts, not a measured process memory figure or new admission. One dense f64 action bank is 184,055,520 bytes; four dense banks would be 736,222,080 bytes before any topology/reach/allocator cost. Next remove per-pass duplicate banks and pack decision cells by public-card legality, then demonstrate actual wider solves with explicit budgets while preserving all hands and sizes.

## In-place updates under a frozen strategy

The experimental factored trainer now holds regret, average and the frozen per-pass mix instead of two additional full per-decision update banks. Postorder decisions update regret only after their values are computed; average accumulation still uses the same frozen mix and pure reach. A traversal error poisons the session: advance, audit and snapshot cannot reuse partially applied updates. Admissions remain unchanged. In the wider restricted-menu census, two dense f64 payload banks would be 368,111,040 bytes, a prospective storage saving, not measured wide peak or proof of a wide solve.

### Medium short-stack research fixture

Preregistered CPU-only 12x12 synthetic weighted HU example in benchmarks/flop_medium_review.mjs: 2c 3d 7h, pot 200 cbb, stack 70 cbb, minimum 10 cbb, OOP pot-size on all three streets, IP no bets, no raises, unchanged 0.20 cbb target, <=400 rounds; Windows process 128 MiB commit and 120s host deadline. This is an intact short-stack shape, not a wider solve on the frozen 57,042-node tree. The separate guarded engineering mode bounds both the factored hand-node work and the independent pair audit; ordinary and 8x8 modes stay unchanged.

Pinned 3f3b524: the 19,165-node fixture reached 0.1803296849277003 cbb at 60 alternating rounds, in 24.320s with the 128 MiB process cap and 120s deadline. Native exact pair audit agreed, and a separate Python replay of the completed TSV verified 86,472 strategy rows and 0.1803296849276954 cbb. SHA-256 f3e1716ecb05778a83607392acdcffe3da6e180f4b6ae17839868cffc7edffff. No-guard, ordinary 8x8-review admission and impossible one-round target all refused without output. This does not validate a dense/deep HU range or the app installation.

### Guarded full-width input preflight
The isolated flop-capacity-stdin accepts a versioned, 256 KiB maximum ASCII stdin frame including two 96 KiB maximum range fields and exact street menus. It requires the native memory guard, emits only a census after complete validation, and is not a solve or product mode. It bypasses the command-line string limit without weakening the existing tree/solver limits. The Windows real-process test uses both intact 498x712 fixtures; the rich menu still fails closed on topology.

### Board-compatible factored action banks
The experimental trainer stores regret, average and frozen mix only for hands legal under each public board. Public node and canonical private identifiers do not change. Multi-action nodes for the same board mask and acting seat share one canonical-to-packed map. Numeric traversal keeps original canonical ordering; snapshot output reconstructs the required uniform blocked rows without allocating a full dense strategy. For the 498x712 census the potential gross reduction from three packed action payloads is 44,373,120 bytes before index-map and topology costs. This is not a measured full-range process peak or new solve admission.

### Cache immutable compatible base-range mass per board and seat
The packed multi-action layout stores one mass per legal row, shared by all action histories on the same public mask. It uses the exact same weighted opponent scan and addition order as the previous update, never substitutes action reach, and does not drop tiny positive contributions. Cost moves from every iteration and decision to one construction scan per board/actor/hand. Current experimental admissions are unchanged.

### Preregistered medium profile
The explicit guarded research command now accepts up to 14 combos per seat only if the unchanged 1M hand-node and 4M exact pair-audit bounds pass. The separate 14x14 input appends two weighted combos to each side of the intact short-stack 12x12 fixture; pot, stack, all menus, iterations and 0.20 cbb quality remain the same. Ordinary solver admission stays unchanged. The medium profile reports construction after the public tree exists, total training passes, interval factored audits, and final verification plus export separately, with no per-node timer perturbation.

Pinned f25bc1e actual 14x14: 19,165 nodes, 100,884 policy rows, 60 rounds at 0.17826001520130408 cbb under 128 MiB and 120s. Separate Python replay of the final 4,808,499 bytes matched exactly; SHA-256 2d0bee97d378748107afa6f0f75216250c8148cdeced3ddb05ad25ba0b94ae9b. Host wall 26.578s: trainer construction 0.0034s after public-tree build, training 22.3566s, interval audits 2.5393s, final verification/export 1.6506s. The profile identifies the dominant phase, not how much of it is terminal evaluation, and is not a full-width result.

### Pass-boundary training profile
Pinned 0e4b7e0 used the identical guarded 14x14 input. Scheduler-to-output was 27.757s; exact result, stopping round, size and SHA above were unchanged. Training took 22.902847s: mixing 0.243467s, counterfactual-value traversal with streamed regret 22.368978s, and average-strategy traversal 0.258589s. The combined counterfactual/regret pass accounts for 97.7% of measured training time on this fixture. This pass still includes reach propagation, terminal calculation, branching, policy decoding and regret updates. It does not establish the share of any one of them or a speed improvement. Only the guarded medium CLI profiles at half-pass boundaries; the normal trainer has no clock sampling. Next isolate terminal calculation from the remaining hot-pass work with sampling or same-fixture attribution before optimizing the largest contributor; use byte-for-byte output and the independent audit as acceptance.
### Sampled terminal attribution
Pinned 278d629 measured only guarded medium training. The opt-in timer samples a deterministic hash of public node ID and half-pass ordinal, one bin in 64, and treats folds and showdowns separately. No timer per ordinary terminal or default training. The byte-identical 14x14 case ran in 27.561s; the CFV/regret pass took 22.340017s. The 17,641 showdown samples totalled 0.3178133s and the 4,513 fold samples 0.0044376s. Extrapolating by 64 gives approximately 20.34s (91%) and 0.28s (1.3%) of that pass, including showdown-plan access, terminal evaluation and result allocation. This is a single deterministic sample estimate; it does not isolate allocation vs arithmetic, prove a broad-range proportion, or establish a speed improvement. The separate exact replay verified 100,884 rows and unchanged quality and SHA.

First ablation: one reusable showdown scratch per sequential pass (not one per tree node or river plan). Fill ranks/prefix/suffix in the current stable order, retaining positive-weight filtering, reverse suffix summation, and tiny-residual fallback. Check alternating sparse/dense reaches on the same scratch against the original evaluator and independent pair oracle, then rerun the frozen 14x14 and broader terminal microcase before claiming any speed change.
### Reuse showdown bucket storage
At 68bf231 each frozen flop pass reuses the storage of one scratch object across histories and across seats; normal fresh-bucket evaluator remains for other callers and comparisons. Positive opponent weights, rank order, reversed suffix and small residual fallback are unchanged. Locked Rust tests compare bit patterns against fresh buckets and independent pair enumeration for 100 hero combinations and opponent widths 9 to 318, interleaving dense, all-zero and tiny reach. The exact saved 14x14 artifact and independent 100,884-row replay remain unchanged.

On the same Windows host, same 128 MiB/120s guarded short-stack case, six sequential alternating trials (before/after, after/before, before/after), comparing 278d629 against 68bf231: host wall before 26.864/27.052/27.601s, after 4.011/4.088/3.617s. Median 27.052 to 4.011s (6.74x) to the completed snapshot; training median 22.400 to 2.670s (8.39x). Every artifact matched the same SHA, stopping at 60 rounds and 0.17826001520130408 cbb. This compares two independent CPU revisions on one restricted fixture, not the retired solver, a full-width test, or a GPU result. Next measure wide river terminals with exact reused scratch on the registered 498x712 ranges, and quantify which part of the untouched full-width flop remains blocked by tree, hand-node versus independent pair-verification cost; do not waive the release gate by raising a single cap.
### Frozen wide weighted terminal, both seats

Fixed board 8h 7d 2c / 9s / Jc; both positive weighted preflop-free ranges are exactly those of the existing 498x712 flop capacity recipe. Do not delete hands blocked by the two later public cards. Feed all 498 and 712 entries to each board-bound plan and verify explicit zero rows. This yields 455/646 board-legal hands and 266,031 compatible private pairs. Dense original reaches, every-fourth-zero reaches, all-zero reaches, then dense again check buffer reinitialization and both seat directions. Reused vs fresh comparison is bitwise for all three mass fields. Rust direct legal-pair aggregation with integer hundredths checks all rows and all four rounds. A separately executed Python five-of-seven ranking implementation regenerates the fixture from the canonical deck, enumerates all compatible pairs using integer weights in both directions, checks all 3,630 dense fields from the Rust dump, and measured maximum wire-to-exact discrepancy 2.30e-12 (including structural zero checks).

Windows i7-14700HX timing: nine paired, serial, alternating groups of 96 jobs each, with already built immutable plans and scratch warmed; one job calls both seats with the original dense input. Fresh bucket median 78.09 us/job, reused 42.61 us/job (1.83x). Fresh samples in paired order: 83.60, 80.74, 81.18, 75.35, 75.36, 75.97, 77.24, 78.09, 79.82. Reused samples: 42.54, 42.68, 45.19, 42.22, 42.61, 42.57, 44.24, 44.64, 42.37. Includes per-job result allocations; excludes preparation, iterations, any tree traversal, quality checks and persistence. This does not prove full-width training capacity or speed.

To reproduce, set the optional RIVERLINE_WIDE_TERMINAL_WIRE environment variable to a fresh non-existing output path. Run cargo +1.85.1 test --release --offline --locked --manifest-path src/cpu/Cargo.toml benchmark_frozen_498x712_terminal -- --ignored --nocapture. Run python -B tests/oracle/wide_terminal.py PATH on the resulting wire. Neither test runs during ordinary release admission.

Next terminal ablation: precompute immutable all-opponent/by-card rank boundaries for each board plan and hero rank; fill reach prefix/suffix sums in the original ascending/descending order, plus live-count prefixes to distinguish an empty strict-rank bucket from a small difference. This avoids repeated searches on the same rank ordering without copying the archived implementation. Zero reach must not count, ties must enter neither strict bucket, and the existing positive small-residual direct replay remains. Quantify per-board precomputation memory separately, retain independent pair and bitwise tests, and benchmark both widths before use in a tree. Do not trade policy-bank or verifier memory for a large per-node cache.
### HU 3-bet pot, four turn sizes, stricter convergence
The selected six positive BB 3-bet hands and six positive SB call hands retain their original weights from the local reference V1 action branches, without redistributing the source. The demonstration is turn-start after hypothetical flop check/check: BB OOP, 8h 7d 2c 9s, starting pot 20bb, remaining effective 90bb, no rake, BB four open sizes 33/50/75/100% pot, IP on missed lead 50/100%, both river 50%, no raises. It has 3,045 public nodes and 8,112 policy rows, not full HU range or a released profile.

Native 68bf231 synchronous reference: at 300 rounds 8.902632740149 cbb (0.445% of pot), passes an explicit 0.5% example threshold but refuses 0.1% without snapshot. Native 3ba8214 exact research mode turn-alternating-review: no default or advertised capability change, Windows memory guard required, original 50M pair-node work bound charges both traversals per round. With identical tree and weights under 128 MiB, 160 rounds reached 1.669985343096 cbb (0.0835%); independent Python reopened and reproduced EV/BR and 8,112 rows. SHA-256 a88c16be32f74c366d7e3b7da02000443bd8491e8f41e649d321ace779f38d18. Distinct checking intervals and per-round costs: not an elapsed-speed ratio. Both caps and the negative tests refuse output when miss/unguarded/excessive. Full locked Rust passed, including the stock turn regression and exact root action labels. Reproduce with benchmarks/hu_3bet_multisize_example.mjs NATIVE_EXE LOCAL_HU_REFERENCE_JSON --strict, then python -B tests/oracle/turn_best_response.py SNAPSHOT 2.
### Product-size acceptance fixture: full weighted HU 3-bet flop
Local reference-only V1: SB opens 2.5bb, BB 3-bets to 10bb, SB calls. 8h 7d 2c, pot 20bb, stacks 90bb behind, no rake. Unconditioned original branch 682 BB / 466 SB positive combos, 607/427 after only public blockers, 236,209 compatible private deals. Preserve exact weights; no study data copied into the repository. Freeze independently reproducible local input with benchmarks/hu_3bet_full_flop_capacity.mjs NATIVE_EXE LOCAL_HU_REFERENCE_JSON.

On all three streets both players have 33/50/75/100% opening sizes; one raise per street with 50/100% pot-increment options (legal cap and deduplication apply). Existing expanded 250k capacity route rejected in two-street topology and returned no output. Both ranges exceed the older 4096-character CLI per-field limit, but stdin parses all. New guarded compact census keeps exact per-street monetary shapes and counts all 49*48 ordered public runouts without allocating expanded strategy or weakening any solver cap. For the raise case 11,015,226 public nodes, 4,871,939,160 board-legal action cells, current layout 108.90 GiB just for three f64 banks; a hypothetical two-f32 layout needs 36.30 GiB before caches/arena/runtime. Removing raises as a distinct diagnostic keeps four sizes but still yields 3,744,558 nodes and 37.75 GiB for three f64 banks. Neither variant was solved, no strategy advertised. Logical header fingerprints d0039e058126a6c22b356601400691f4b3b753c3582a312d3d2438ba5eb14b6a and e60d44939f078c88a1d410002254275f617679861f51739b799691121b28e743 respectively.

Exact partition sizing for the same full raised tree: 38,258 flop live action cells; maximum 484,025 turn-local cells, 102,153,731 cells for one turn card plus all descendants, and 2,179,845 per ordered river tile (all betting histories at that runout). At current 24 bytes per action cell these partitions are roughly 0.88 MiB flop, 11.08 MiB turn-local, 2.28 GiB worst turn subtree, and 49.89 MiB largest river tile. These are array payload limits, not a measured peak. Tile totals independently sum to the compact 4,871,939,160 count, and compact live/forced/dense/public totals match materialized board-mask evaluation on bounded optional-all-in examples. This does not permit independent solvers per public runout: exact upstream opponent reach, averaged own reach, CFR half-pass order and continuation values must couple the tiles. Next milestone: frozen-strategy tiled hand-vector CFV/BR pass, first matching the full existing small exact oracle, then processing every public runout of this fixed full fixture with no strategy banks materialized; separately budget persistent regret/strategy state and I/O before any training. Do not iterate or write a 109 GiB bank merely to bypass a cap.
### Theory-guided per-street sizing and opt-in defender check
Board-specific candidates, not strategy recommendations or the default: on 8h 7d 2c at SPR 4.5, BB 3-bettor retains 33% flop, 66% turn, 75% river; SB defender retains 50% flop, 66% turn, 75% river in the balanced no-raise control. Selectable defender-check is off by default, keyed by defender seat and street, and removes only that seat's opening bet choices if legally able to check. It never changes a facing-bet fold/call/raise menu. This palette is an inference based on [OOP 3-bet pot flop texture study](https://blog.gtowizard.com/crush-3-bet-pots-oop-in-cash-games/) and [turn geometric-sizing analysis](https://blog.gtowizard.com/mastering-turn-play-in-3-bet-pots-oop/), not a claim those sources solved this exact HU line.

Intact 607/427 weighted ranges: balanced control 191,844 public nodes / 81,065,600 board-legal action cells (~1.81 GiB three f64 action banks), flop-only defender check 127,896 / 54,043,044 (~1.21 GiB), all streets check-only 57,042 / 18,080,524 (~0.40 GiB); an explicitly distinct all-streets check with river jam-raise migration control has 85,266 / 32,271,892 (~0.72 GiB). All pass bounded public topology census. In the flop-only option the defender can still bet turn and river. Do not conflate explicit tree restrictions with invisible pruning.

Guarded flop-uniform-review-stdin walks the entire exact reduced game with the uniform policy and reports both EV and BRs. It consumes no regret, average, or strategy banks, and has no output policy or training. The 607x427 flop-check/pot20bb case ran with a 512 MiB committed-memory guard, returning 127,896 nodes, EV ±641.1497048474 cbb, BR 1580.9704661305 and 802.1572117732 cbb, half NashConv 1191.5638389519 cbb. One CPU cold wall observation 63.225s. Zero-sum accounting held and the uniform experimental entry point matches the independent direct-deal BR on the bounded test. This full fixed-policy computation is not convergence, publishable strategy, measured 512 MiB footprint, or GPU performance.
### CUDA starting point on the actual HU line
Pinned CPU compact-result reproduction 44a3991: 127,896-node full-range fixed-uniform audit returned identical EV and BR in 63.590s. On the same host, RTX 4060 Laptop / driver 596.36 / 8,188 MiB total, 7,245 MiB free at check. The unrestricted 108.90 GiB strategy-bank layout does not fit. The reduced 54,043,044-cell flop-only check fixture would nominally use ~0.60 GiB for three f32 action banks (or 1.21 GiB for three f64), before reach scratch, masks, ranks, context, and reserve. This is a sizing estimate, not actual GPU admission or permission to reduce precision. Per [NVIDIA CUDA best practices](https://docs.nvidia.com/cuda/cuda-c-best-practices-guide/index.html#what-runs-on-a-cuda-enabled-device), keep arrays resident between kernels and measure host transfers.

First actual new GPU verification on the complete reference ranges: fixed river 8h 7d 2c 9s Qs, physical blockers only, 546/384 legal combos, 190,367 compatible pairs. Own preexisting independent PTX reference primitive (cuda/driver-audit.ptx at CUDA worktree 5c75baa) kept uploaded inputs and outputs resident for 128 warm launches per seat. Both sides' 2,790 mass/weighted-showdown/fold fields matched Python exact integer-weight enumeration within absolute 0.000132 raw weight units. Device labels use local 5-of-7 rank preprocessing. Reproduce with benchmarks/hu_3bet_cuda_terminal_smoke.py DRIVER_AUDIT_PY LOCAL_HU_REFERENCE_JSON. This kernel is an O(hero*opponent) reference, not the target batched segmented implementation, and no large-tree timing, convergence or speed claim follows.

GPU next: versions on a shared flat CPU/GPU graph with action-layer batches, reuse board-constant ranks, prefix/card blocker segments, starting mass and action reach separately; maintain per-half-pass dependencies so CFV/BR are never computed using a player's hidden opponent hand or newly mutated out-of-order policy. Test fused aggregation/weighted strategy in a batch drawn from the same real tree, compare against f64 CPU per row under dense/sparse/tiny reach, and only then attempt resident multi-round solve. Measure transfers, peak allocated VRAM, iteration, 0.1% stop-quality, save, restart-read separately for exactly the same fixture. Keep old solver and fallback out of the production route; never count CPU fallback as a GPU result.
### GPU resident two-dimensional reach batch control
Independent CUDA driver PTX control maps one dimension to every legal hero combo and the other to each of eight distinct same-board reach rows. Fixture uses all 546/384 reference branch combos legal on 8h 7d 2c 9s Qs. The controlled reach masks/weights are not from a trained strategy. Initial masks/ranks, all rows and output stay resident. Both directions, 22,320 returned fields: batched output is bit-for-bit identical to issuing eight CUDA launches on the same rows, and direct Python pair arithmetic independently verifies dense, sparse, all-zero, tiny, single-supported and repeated rows. Worst FP32 absolute raw-weight error 0.000132, tiny reach remains positive where structurally legal (largest tiny error ~7.83e-12). Owned array payload ~74 KiB for the larger direction, not peak process VRAM.

Seven alternating 32-replay medians on RTX 4060 Laptop, CUDA event span per equal work: 0.2457→0.0308 ms (BB rows), 0.3649→0.0490 ms (SB rows). This is parallel batching vs sequential launches of the same device control, not CPU, end-to-end, optimized rank segmentation, or iteration speed. Raw timings in benchmarks/results/hu-3bet-cuda-terminal-batch-20261211.json. Reproduce with python -B benchmarks/hu_3bet_cuda_terminal_batch.py DRIVER_AUDIT_PY LOCAL_HU_REFERENCE_JSON. Next change work complexity with a resident rank+card segmented terminal; then join same graph's chance/reach/decision reductions to cover more than a terminal.
### Exact fold blocker aggregation, same full CPU audit
Pinned d9d3613 changes only the guarded fixed-uniform pass: accumulate opponent reach globally and by single card; subtract each of the hero's blockers, then add the identical private combo back. Positive-support counts identify exact structural zero; any small residual replays the original direct sum. General training and the ordinary production-facing ABI are unchanged. The bounded direct-deal test plus explicit structural-zero and 1e-18 legal masses passed in the complete Rust suite.

Same 127,896-node 607x427 real-range flop-check-only input and 512 MiB guard: before 63.225/63.590s cold process, after 13.344/13.798s (4.67x ratio of two-run medians, not alternating). EV and both BR match every recorded field within 2e-12 cbb; half NashConv remains 1191.5638389519 cbb because no policy trained. Compare future GPU at this improved CPU baseline and the same quality/work, not the superseded 63s reference. No broad solve or acceleration ratio yet.
### Complete-range CPU training checkpoint (research, optional after product scope change)
Pinned 62ea964 on 127,896-node 607x427 SB-flop-check-only fixture ran two true alternating CFR+ rounds under the Windows 2 GiB guard. Total 62.565s (training 34.556s, CFV/regret 30.709s, factored replay audit 27.068s); an in-run observed peak working set was about 1.48 GiB, not a repeatable process-memory benchmark. Diagnostic half NashConv changed from uniform 1191.563839 to 958.324315 cbb, above 2 cbb target. No solution archive or public capability was produced, and the same-path factored audit is not an independent wide verifier.

Pinned 5bdd64e removes per-hand map lookups and heap vectors in the hot CPU policy access path (native node/hand indices and one contiguous row bank per visited decision). Same wide two-round output matched both EVs and BRs, with total 26.525s (training 13.969s, CFV 10.120s, audit 11.702s) under the same guard; one diagnostic run each, not a broad speed claim. Locked Rust passed; separate 14x14 accepted fixture retained the same snapshot SHA 2d0bee97d378748107afa6f0f75216250c8148cdeced3ddb05ad25ba0b94ae9b. Optional 12-round research run was cancelled when direction moved to CPU day-to-day usability; it was not a benchmark error or unfinished product release gate. No resource rentals, GPU work or package were started.
### Practical full-range CPU baseline, distinct from a wide tree stress test

The formal V1 workbench can run all three postflop entry streets but its packaged
flop uses the ≤8 combo/seat factored export. Do not interpret compile/GUI tests
as acceptance of ordinary weighted ranges. Freeze a realistic local HU 3-bet
case at the already defined board `8h,7d,2c`, pot 20 bb, 90 bb behind. Include
all 607 BB / 427 SB board-compatible combinations at their supplied weights.
Use only the explicitly chosen opening sizes 33% / 66% / 75% for BB with
the optional SB check-when-checked-to setting on all three streets, no raises
for this baseline. This 57,042-node minimal tree is distinct from the multi-size
stress graphs and is not the app's universal default. No private range data is committed.

Frozen local input and receipt: `benchmarks/cpu_practical_full_flop_baseline.mjs`.
Pinned e31403a on Windows with a 1,280 MiB process cap, two alternating rounds:
6.775 s cold process; preparation 0.580 s; training 3.519 s (CFV/regret 2.895 s);
factored replay audit 2.635 s; half-NashConv 814.541088790 cbb versus 2 cbb target.
Packed allocation recorded 433,932,576 bytes (not working-set peak).
This is a diagnostic only, no independent wide best-response gate or saved result.
The launch constraint is not simply RAM: widen the verified CPU admission and independent
audit, avoid expanded text and quadratically paired per-click evaluation, then verify
exact save/reopen and latency on a practical case. Keep the authored 4×4 and medium
fixtures for regressions; no silent selection of a subset or altered tree.

With the identical full-range frame, a separately launched twelve-round
diagnostic completed in 30.026 s under the same 1,280 MiB cap. Wide factored
replay reported 75.3969837964 cbb / 3.76985% of the 20 bb pot, still above
the 2 cbb / 0.1% gate. Training took 25.001 s, of which 20.727 s (~83%)
was counterfactual value/regret passes; replay took 4.393 s. Both runs are
single cold observations, not comparative timings or certified policies.
No archive was emitted. Exact receipt contains only input fingerprints
and aggregate counts, never the supplied weights.

### Width is not equivalent to RAM: two opening sizes + one raise

Same private source as the practical baseline, preserved exact weighted ranges,
20 bb pot / 90 bb stack / 1 bb minimum, both seats 33% and 75% opening bids and
one raise to 2.5× the facing wager, target half-NashConv 0.1% of pot, 2 GiB cap.
The optional defender check variant removes only the defender's first bets on
each street and retains both facing-bet raise menus. Freeze prior board plus
9s for turn and Jh for river. The legacy archived engine's @1 syntax is a cap;
the new engine has a separate cap plus explicit depth. Confirmed both raise
to 1650 cbb after Bet(660), with no second raise in the new public tree.

- Legacy SHA bd9205ec0b7c51456979d8fefd4de7d74535ce277f7dd2ae157309869e60ce0e:
  wide river 551×386 achieved 1.21866 cbb, 90 rounds, reopened; wide turn
  576×407 achieved 1.86447 cbb, 210 rounds, reopened. Observed cold runs
  respectively ~23 ms and ~6.05 s to save, not stable comparative rates.
- Full flop 607×427: old exact allocator reported 10,532,458,984 bytes
  uncompressed and estimated 5,353,706,984 compressed; denied at 2 GiB.
  Defender-check variant preflight estimated 2,142,120,556 B, then missed
  the 90 s timeout (60 rounds, last 5.6535797 cbb), no archive.
- New packaged solver e31403a rejected all three before building the tree:
  per-field 4096-byte input limit. Its small flop release path also hard-caps
  eight combos per seat. New analysis-only count of the full two-size flop
  tree: 2,624,418 nodes, 1,161,165,456 live action cells (~25.95 GiB for three
  f64 action banks alone). Defender-check retains 549,207 nodes and 213,224,661
  live cells (~4.77 GiB for three banks); this is not a whole-process peak.
- New guarded **experimental** fixed river frames carry the complete weighted
  ranges over stdin. Exact blocker-aware per-hand propagation trains alternating
  CFR+, and the existing direct-pair best-response audit checks its actual saved
  policy. The separate NumPy/Python QA oracle re-read the fixed river artifact,
  independently evaluated 4,685 rows and reproduced 1.63295753695 cbb (0.08165%)
  at 160 rounds for 551×386; 27 public states, all requested bet/raise actions intact.
  This is a tested native path, not product integration or a performance win over
  the archived binary. No turn/flop wide result has been implied.

### Full two-street turn trial on 576 × 407 intact combinations

The guarded `turn-factored-trial-stdin` research command uses a two-street arena
and the shared reach-factored traversal, with no fake flop or discarded range.
Match the earlier archived 3-bet workload (576 × 407; pot 20 bb; two opening
sizes per seat; one 2.5× raise; max 220 rounds; stop at 2 cbb). Actual new
arena has 11,115 public nodes. The following are sequential cold diagnostics,
not paired repeated speed estimates:

| CPU update rule | Last round | Half-NashConv | Native wall | Artifact |
|---|---:|---:|---:|---|
| Alternating CFR+ | 220 | 4.9355578631 cbb | 81.05 s | none; missed 2 cbb |
| Alternating DCFR trial (alpha 1.5, beta 0, gamma 3, no restart) | 180 | 1.9975773135 cbb | 68.22 s | 138,638,748 B TSV; independently replayed |
| Archived old engine on the matched request | 210 | 1.8644742966 cbb | about 6.05 s | 21,341,653 B native binary; reopened |

The independent direct-pair NumPy verifier re-read 2,033,827 policy rows,
matched both EVs and best responses, and checked the root 33%/75% bets and
first branch's 2.5× raise. Its separate cold replay took roughly 22.25 s.
The new research path solves the turn case, but is slower and currently writes a
larger, non-equivalent text format; this is not a speed or space win.
CFV/regret propagation dominates measured training. The focused traversal
retains only the active seat's returned vector during the training pass, with
a small paired fixture asserting byte-identical policies and matching BRs.
This is a separate ablation. No build enables these paths in the product.
