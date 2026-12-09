# Native query session (internal protocol riverline-query/1)

S1 source-only increment. No native format, solver algorithm, quality target or old CLI changes.
Build with `node scripts/solver-tool.mjs query-build`. Start `query-session BUDGET_BYTES`.
The minimum executable consumer is `scripts/solver-query-client.py` (`QuerySession`).
One newline-delimited JSON request produces one response `{ok,result}` or `{ok:false,error}`.
Call `capabilities` before use; the capability response declares the protocol version.

- `open`: `file` and `query` with the existing TurnQuery identity, schema, empty path and memory limit. Verifies SHA and embedded input/model identity with the existing loader. Reopening always releases the previous instance before loading. Errors leave the reader unopened.
- `node`: `path` only, at most 24 steps. Returns the identity and existing complete TurnNode for both sides (at most 1176 combinations each); action-major actor strategy and action EV retain upstream ordering. This is bounded full-node transport, never a whole-tree export.
- `close`: releases the resident game. EOF releases all process resources.

Exactly one resident game is admitted. Its declared memory ceiling plus 32MiB response/query reserve must fit the process budget. Requests are capped at 64KiB, responses at 16MiB. This is application admission control, not an OS working-set hard limit. Upstream allocation/deserialization overhead contributes to actual measured process memory. Callers must account for multiple reader processes globally. There is no result cache. Every `node` performs real upstream strategy, EV and equity queries and serialization.

The mutable upstream cursor is confined to one thread and each node navigation resets to root. Concurrent calls on one client are forbidden. Cancel by terminating this isolated process; reopen and reverify to resume. There is no promise of in-process preemption. A product adapter must bind the process to solution identity, serialize requests, terminate it on cancellation and reject responses from superseded processes. File replacement after open does not mutate the resident immutable snapshot; close/open performs a new identity check. Persisted/imported artifacts still require existing boundary verification.

Node semantics remain those of the legacy reader: `weights` are current reach weights; `compatibleWeights` are blocker-compatible normalized weights used by legacy page aggregates; EV/equity are conditional values, strategy is current actor action probability. Neither positive combination counts nor maximum normalization is a probability denominator. Action names retain explicit native amount labels; `invested` is cumulative investment. Original input ranges are obtainable at root, and must remain distinguished from later reach weights. Missing/zero arrival semantics are unchanged. No invented EV or fallback source is introduced.

`python scripts/solver-query-benchmark.py` reuses the exact existing 1176/side profile6 CPU artifact. Three serial pairs compare cold process/open/full node, warm full node, adjacent node and return with 24 legacy page invocations. Every combination's weights, compatible weights, equity, EV, strategy and action EV is compared exactly. OS cache is not flushed; cold means process cold. Artifact bytes read are logical SHA+decoder stream bytes (twice file size), not physical disk counters. Source timings include native process IPC but are not product UI timings. Results are ignored artifacts under `.artifacts/query-session/benchmark.json`.

## S1 measured source result (2026-12-09)

Three paired trials on the fixed full-range artifact passed exact field comparisons. Cold first complete node: median 2.095s (2.063–2.419), legacy both-side 24 pages median 52.644s (52.644–52.860), paired median speedup 25.13x (21.85–25.52). Warm actual complete node median 10.806ms (10.592–10.945); adjacent median 11.331ms (10.846–11.737). No result cache is used. Returned bytes: legacy 629,909 vs new Python JSON representation 222,555 (representation sizes differ). Each legacy complete node does 24 loads vs one session load; logical SHA+decode stream bytes 38,779,934,112 vs 1,615,830,588. OS cache state is uncontrolled. Observed process peak working set 1,743,028,224 bytes; declared tree memory 1,734,630,688. Resource sample recorded separately in ignored artifacts. This is not a complete product research-journey benchmark and does not establish the overall 100x goal.

## S2 bounded chance report

`report` takes `path` to a chance node, `offset`, and `limit` in 1..4. It traverses legal next public cards on the same game, returning stable keys (native/input/path/card), exact legacy chance probabilities, both players' compatible-weighted EV/equity and actor frequencies. A nonactor frequency is null, not zero. Zero arrival is labeled `zero-reach` with null averages. Per-card failures remain explicit. `total`, `nextOffset`, `complete` support progress and resumable chunk consumption; resume requires reopening the same identities. This is a native calculation primitive, not a persistent product job service. Cancellation terminates the process.

`python scripts/solver-query-report-check.py` generates one deterministic tiny two-combination turn fixture with current-street checkdown and actual future river betting (no large solve), enumerates all 48 legal public rivers, and compares both-side aggregates to direct full node queries. 48/48 matched; legal-card probability sum 1.0; report chunks completed in 1.749ms in this run. This tiny timing is an absolute functional result, not a full-range performance claim or an independent oracle for the existing EV kernel. S1 checks and format gate remain passing after S2.

## S3 experimental locked-game primitive

`node scripts/solver-tool.mjs locked-build` builds `locked-general INPUT OUTPUT_PREFIX`.
Its input is `{protocolVersion:"riverline-locked-general-experimental/1",base:<unchanged schema8 or9 input>,constraints:[{path:Step[],player:0|1,allocations:{combo:[action probabilities]}}]}`. Base locks must be empty. The full wrapper bytes form a new input SHA, and output native memo is `riverline-locked-general-experimental/2:<embedded metadata JSON>` (updated during A closeout below). This is a deliberately separate experimental identity; schema10 is only a proposal, and this is not a release-model upgrade. Native outputs use a new prefix and never overwrite an original solution. The caller must provide an unused output prefix.

Each constraint targets an actual decision by its actor. Absent combinations remain unlocked; duplicate node constraints, combo aliases, absent/blocked/zero-own-reach combinations, wrong actors, incomplete columns and invalid/nonunit probabilities are rejected (sum tolerance 1e-6). Normalization is validated, never silently changed. Paths can contain explicit public deals; upstream fixed strategies are installed before genuine DCFR solving. General menu limits and resource limits are reused unchanged, with no implicit all-in size. Result quality is labeled `constrained-game-upstream-half-nashconv`, never original unrestricted GTO. The source library accepts a cancellation callback; the standalone executable can be terminated. The experimental native identity remains rejected by old page CLI/session `open`. The explicit `openLocked` entry now loads format/2 as described below; public release contracts and product integration remain owner decisions. Original experimental /1 artifacts lack recoverable constraints/quality and are explicitly not admitted by this new entry.

Seven narrow tests (`node scripts/solver-tool.mjs locked-test`) verify river and turn locks, independent terminal cashflows, opponent constrained best responses, duplicate aliases/wrong actor rejection, exact attribution, and explicit future-river-card mixed locking. In the independent oracle Hero KK vs Villain AA, pot200/bet100, forced Hero strategy25% check/75% bet: river BR calls and Hero EV=-75; turn44 compatible rivers contain exactly two winning kings, yielding EV=-59.090909. The unconstrained opponent actually solves to the enumerated BR and quality target; fixed-both-strategies cases separately verify exact mixing. No large solve or quality reduction was used.

## S4 exact EV attribution

`attribution` takes `path` and traversal `limit` in 1..4096 on an open unchanged profile4..9 solution. Supports river and same-solution turn; flop explicitly returns unsupported. It traverses actual decision and legal chance branches, bounded by a node budget; insufficient budget returns an error without fabricated partial totals. Every reachable combination returns six mutually exclusive terminal probabilities, probability-weighted contribution in centibb, their total and the existing node EV. Zero arrival yields an explicit unavailable row. Cancellation terminates the isolated reader.

Categories are own fold; opponent folds on its first decision since the queried origin; opponent folds on a later decision; showdown with no new own investment; showdown with own calls; showdown after any own bet/raise/all-in. Aggression has priority over passive investment when both occur. Opponent first/later refers to decision order from this node, not a subjective poker interpretation. Branches with no own investment but opponent bets that are refunded remain no-own-investment for Hero.

A terminal combination's probability is its blocker-compatible reach mass divided by the origin mass, multiplied by exact chance factors (1/44 for each specified turn-to-river outcome). Terminal gross returns are reduced by that player's investments after the queried origin, keeping the same current-node origin as the native EV. This includes uncalled-bet refund through the upstream terminal value; no separate refund approximation is added. No fees are fabricated: these declared general games are unraked. All probabilities must sum to1 within1e-4; all contributions must match native node EV within0.01centibb +1e-5 relative tolerance, otherwise an explicit numerical error is returned. The current implementation has no sampled mode.

Independent tiny river/turn cashflow oracles verify category probabilities25% no-new-investment /75% aggressive showdown, total EVs above and exact44-river traversal. A separate opponent-fold case verifies75% immediate-fold probability and150centibb contribution: the100centibb uncalled bet is correctly refunded. A node-budget exhaustion test verifies explicit failure. These establish the implemented small exact domain, not arbitrary large-tree latency or a product-delivered attribution panel.

## S5 bounded aggression tree pilot

`node scripts/solver-tool.mjs bounded-build` builds `bounded-pilot NEW_OUTPUT_JSON` (refuses output overwrite). `bounded_tree::tree` independently builds a finite upstream ActionTree with first bet=layer1, first raise=layer2, postflop3bet=layer3, and the fourth aggression restricted to shove. Earlier all-ins remain available and are deduplicated. Facing shove admits fold/call. Non-all-in call or check/check advances to the real next street, where the layer counter resets; it never substitutes a terminal leaf for a future street. The generator checks a 65,536 abstract-node budget.

First raise uses the explicitly proposed engineering presets, not a claim of optimal theory: SPR after call `(effective street stack - facing raise-to) / (initial pot + 2*cumulative investment after call)` selects40/67%,50/75%,67/100% for thresholds3 and8. A raise-to is facing amount plus the selected proportion of the pot after calling, rounded once and floored by the previous full raise increment; amounts at/above the effective street cap are represented once by explicit shove. The equal-effective-stack HU abstraction cannot represent an unequal-stack short all-in that fails to reopen betting; no such capability is claimed. Separate per-street/player overrides need the new public tree-spec proposal below, rather than modifying legacy menu semantics.

Two tests (`bounded-test`) check all river paths for passive responses and fourth-aggression-only-shove, and check that turn bet/call reaches a genuine chance node with river bet actions. The river-only exact solve pilot does not use depth-limited approximate leaf values. It compares four sampled bet pairs from20/33/50/75/100/120% and either50% or100% non-all-in3bet, eight subsets for each restricted player, with the other player's full menu retained. It then really resolves the jointly selected tree. Passive actions and all-in are never candidates for pruning. This is16 single-side re-solves plus baseline and final, not exhaustive search across all possible pairs or node-specific adaptive sizing.

Run result `.artifacts/query-session/bounded-pilot-final.json`: total0.074s for this tiny two-combination-per-side river; baseline150 iterations,0.008839centibb exploitability, centered EV[100.003433,-100.003441]. Differences across these subsets are below solver quality resolution. A fixed tie rule retains the first candidate unless a loss improvement exceeds twice the quality bound; therefore the provisional illustrative choice is20/50% bet,50%3bet for both players, not a claim that those sizes are better. The final simplified tree genuinely resolves to quality target (EV[100,-100], exploitability0). It has a distinct wrapper input SHA `c42d4d50c9762b9d6c6fd5ddb7e8b8d87aa720df2e8c3acaa339cb243432a554`. No cross-street solve matrix or full-range performance claim was made.

Public contract proposal, pending owner decision: new experimental tree version with each street/player's bet percentages, first-raise percentages or explicitly versioned SPR preset, non-all-in3bet percentages, maxAggression=4, fourthAggression=shoveOnly, earlyShove=true, effective-stack convention and rounding convention. Every generated tree and subset must form part of the input hash; adaptive selection evidence includes unilateral restriction loss, quality bounds, candidate identities and final re-solve. The existing schema8/9 menu contract must remain unchanged. Reliable depth-limited leaf values and GTO Wizard Dynamic Sizing2 equivalence are not implemented or asserted.

## A closeout: saved locked artifact → session → attribution → reopen

Implemented source-only on2026-12-09. S5 remains frozen pilot; no sizing preset is promoted to a product default. Original S1 performance evidence is reused without large-tree remeasurement.

New explicit `openLocked` accepts `file` and `query:{nativeSha256,inputSha256,maxMemoryBytes}`. It never routes experimental files through schema8/9. Capabilities now distinguish supported legacy schemas from `experimental.operation=openLocked`, format `riverline-locked-general-experimental/2`, input protocol/1, constrained quality scope and `trainingQualified:false`. The original input protocol/1 describes the unchanged locked-game semantics; experimental native format/2 upgrades persistence metadata only.

The format/2 memo embeds the exact input JSON bytes, their SHA256, typed constraints and native solve quality (scope, exploitability, iteration count, stop reason). These are inside the checksum-verified native artifact, not an unrelated sidecar. The loader verifies the file checksum, embedded input digest, exact experimental format, base storage mode, memory admission and decoded tree budget. Opening returns source format, base storage schema, constraints and constrained quality; every node/report/attribution response retains those fields. A close/reopen repeats validation and recovers them identically. Initial unadmitted experimental/1 files contained only an input hash and cannot recover constraints or quality from the native file; they receive an explicit format error. No old file is rewritten or silently accepted as schema8/9.

Commands for the narrow gate:

```powershell
node scripts/solver-tool.mjs query-build
node scripts/solver-tool.mjs locked-build
python scripts/solver-query-closeout-check.py
node scripts/solver-tool.mjs query-clippy
node scripts/solver-tool.mjs fmt
```

The gate uses only the existing tiny river/turn oracle specifications. Hero KK locks25% check/75% bet; Villain AA remains free, so the native solver really iterates to its constrained best response. Each new solution is saved, opened in one process, queried for strategy/EQ/EV and exact terminal attribution, then reopened in a second process with exact node/source/attribution equality. River EV=-75centibb; turn EV=-59.090909centibb. The same native files are rejected by the old schema8 page CLI and ordinary `open`; the existing small schema8 artifact remains readable and byte-identical. A dedicated native checksum mismatch check is kept narrow. Results and exact input/native hashes are in `.artifacts/query-session/closeout-check.json`, with newly generated small native files under its recorded isolated directory. This is source closure, not proof of completed product integration.

Minimal executable consumer (run from source root, after writing an input of the S3 wrapper shape):

```powershell
engines/postflop/target/release/locked-general.exe INPUT.json NEW_PREFIX
```

```python
from pathlib import Path
import hashlib, runpy
QuerySession = runpy.run_path('scripts/solver-query-client.py')['QuerySession']
native = Path('NEW_PREFIX.bin')
input_file = Path('INPUT.json')
query = {
    'nativeSha256': hashlib.sha256(native.read_bytes()).hexdigest(),
    'inputSha256': hashlib.sha256(input_file.read_bytes()).hexdigest(),
    'maxMemoryBytes': 268435456,
}
with QuerySession('engines/postflop/target/release/query-session.exe',
                  budget=300*1024**2, timeout=5) as session:
    source = session.call('openLocked', file=str(native), query=query)['source']
    node = session.call('node', path=[])
    attribution = session.call('attribution', path=[], limit=4096)
# A new context can reopen the same immutable file and identities.
```

The client now has a positive finite default call deadline (30s), overridable per session or per call (`timeout=...`). Timeout or cancellation marks the entire session invalid, kills/reaps its isolated process and rejects later calls; pending cancelled responses are discarded. Calls are serialized and concurrent access is explicitly rejected. Context exit and a finalizer release the process. Deterministic transport-only tests use a sleeping child to establish deadline/cancellation behavior; numerical results still come from the real native solver. Product code must still manage job deadlines, solution generations and global memory across sessions.

Necessary public contract proposal (owner decision): distinct experimental artifact format/version plus original input hash/native hash; explicit open operation; full lock constraints and constrained quality fields; source classification disallowing training/Bot promotion; legacy8/9 remain unchanged. No shared contract, product component lock, release profile number or product persistence schema was edited in A.
