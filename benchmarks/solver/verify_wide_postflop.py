"""Independent v7 gate, using only Python's standard library.

Enumerate unseen runouts with a separate 5-card evaluator. The frozen small
games have OOP multiple bets and IP fold/call, so both constrained best responses
are exact per-hand maximizations: no native evaluator, CFR or BR is reused.
Full-range records additionally test symmetry, full cardinality and resource
budgets; symmetry is not an exhaustive certification of every hand pair.
"""
import argparse
import ctypes
import functools
import hashlib
import itertools
import json
import os
from pathlib import Path
import subprocess
import time

DECK = [r + s for r in "23456789TJQKA" for s in "cdhs"]
ROOT = Path(__file__).resolve().parents[2]
BINARY = ROOT / "engines/postflop/target/release" / ("riverline-solver.exe" if os.name == "nt" else "riverline-solver")


def cards(combo):
    return frozenset((combo[:2], combo[2:]))


def key(combo):
    return tuple(sorted(cards(combo)))


def rank5(hand):
    ranks = sorted(("23456789TJQKA".index(c[0]) + 2 for c in hand), reverse=True)
    counts = sorted(((ranks.count(r), r) for r in set(ranks)), reverse=True)
    flush = len({c[1] for c in hand}) == 1
    distinct = sorted(set(ranks), reverse=True)
    straight = distinct[0] if len(distinct) == 5 and distinct[0] - distinct[4] == 4 else 0
    if distinct == [14, 5, 4, 3, 2]:
        straight = 5
    if flush and straight:
        return 8, straight
    if counts[0][0] == 4:
        return 7, counts[0][1], counts[1][1]
    if [n for n, _ in counts] == [3, 2]:
        return 6, counts[0][1], counts[1][1]
    if flush:
        return (5, *ranks)
    if straight:
        return 4, straight
    if counts[0][0] == 3:
        return (3, counts[0][1], *(r for _, r in counts[1:]))
    if [n for n, _ in counts[:2]] == [2, 2]:
        return 2, counts[0][1], counts[1][1], counts[2][1]
    if counts[0][0] == 2:
        return (1, counts[0][1], *(r for _, r in counts[1:]))
    return (0, *ranks)


@functools.lru_cache(None)
def equity(board, a, b):
    remaining = [c for c in DECK if c not in board and c not in cards(a) | cards(b)]
    wins = []
    for runout in itertools.combinations(remaining, 5 - len(board)):
        final = [*board, *runout]
        aa = max(rank5(h) for h in itertools.combinations([*final, *cards(a)], 5))
        bb = max(rank5(h) for h in itertools.combinations([*final, *cards(b)], 5))
        wins.append(((aa > bb) - (aa < bb) + 1) / 2)
    return sum(wins) / len(wins)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def execute(data, directory):
    source = directory / (data["caseId"] + ".input.json")
    output = directory / (data["caseId"] + ".output.json")
    assert not source.exists() and not output.exists(), "use a fresh artifact directory"
    source.write_text(json.dumps(data, separators=(",", ":")), encoding="utf8")
    preflight = subprocess.run([str(BINARY), "preflight-wide-postflop-page", str(source)], capture_output=True, text=True, timeout=45)
    assert preflight.returncode == 0, preflight.stderr
    estimated = json.loads(preflight.stdout)["estimatedBytes"]
    stderr_path = directory / (data["caseId"] + ".progress.log")
    start = time.monotonic()
    peak = 0
    with stderr_path.open("w", encoding="utf8") as stderr:
        process = subprocess.Popen([str(BINARY), "measure-wide-postflop", str(source), str(output)], stdout=subprocess.DEVNULL, stderr=stderr)
        while process.poll() is None:
            if os.name == "nt":
                class Counters(ctypes.Structure):
                    _fields_ = [("cb", ctypes.c_ulong), ("faults", ctypes.c_ulong)] + [(n, ctypes.c_size_t) for n in ("peakWorkingSet", "workingSet", "peakPaged", "paged", "peakNonpaged", "nonpaged", "pagefile", "peakPagefile", "private")]
                counters = Counters()
                counters.cb = ctypes.sizeof(counters)
                if ctypes.windll.psapi.GetProcessMemoryInfo(ctypes.c_void_p(int(process._handle)), ctypes.byref(counters), counters.cb):
                    peak = max(peak, counters.peakWorkingSet)
            if time.monotonic() - start > data["limits"]["maxSeconds"] + 60:
                process.kill()
                process.wait()
                raise AssertionError("native measurement deadline")
            time.sleep(0.05)
    assert process.returncode == 0, stderr_path.read_text()
    report = json.loads(output.read_text())
    assert report["input"] == data, "frozen input changed"
    assert report["stopReason"] == "quality-target", report["stopReason"]
    assert report["memoryBytes"] == estimated <= data["limits"]["maxMemoryBytes"]
    assert report["exploitability"] <= data["limits"]["targetExploitability"]
    assert report["valueModel"] == "exact-postflop-runouts-current-street-tree"
    assert report["targetModel"] == "hu-wide-postflop/7"
    record = {"caseId": data["caseId"], "inputSha256": digest(source), "outputSha256": digest(output), "iterations": report["iterations"], "halfNashConvCentibb": report["exploitability"], "stopReason": report["stopReason"], "memoryBytes": estimated, "peakWorkingSetBytes": peak if peak else None, "elapsedMs": report["elapsedMs"], "processWallMs": round((time.monotonic() - start) * 1000)}
    return report, record


def verify_small(report, tolerance):
    data, hands, samples = report["input"], report["privateCards"], report["sampleNodes"]
    n, m = map(len, hands)
    expected = [{key(c): w for c, w in r.items()} for r in data["ranges"]]
    weights = [[expected[0][key(a)] * expected[1][key(b)] if cards(a).isdisjoint(cards(b)) else 0 for b in hands[1]] for a in hands[0]]
    total = sum(map(sum, weights))
    weights = [[w / total for w in row] for row in weights]
    eq = [[equity(tuple(data["board"]), a, b) if weights[i][j] else 0 for j, b in enumerate(hands[1])] for i, a in enumerate(hands[0])]
    sizes = [line[0]["amount"] for line in data["treeLines"]]
    assert all(len(line) == 1 and line[0]["kind"] == "bet" for line in data["treeLines"])
    assert samples[0]["actions"] == ["Check", *(f"Bet({b})" for b in sizes)]
    x = [samples[0]["strategy"][a*n:(a+1)*n] for a in range(len(sizes) + 1)]
    y = [None] + [samples[a+1]["strategy"][m:] for a in range(1, len(sizes) + 1)]
    pot = data["pot"]
    payoff = [[[pot * eq[i][j] for j in range(m)] for i in range(n)]]
    for a, bet in enumerate(sizes, 1):
        payoff.append([[pot * (1-y[a][j]) + y[a][j] * (eq[i][j] * (pot+2*bet)-bet) for j in range(m)] for i in range(n)])
    action_values = [[sum(weights[i][j] * payoff[a][i][j] for j in range(m)) / sum(weights[i]) for i in range(n)] for a in range(len(sizes) + 1)]
    value = sum(weights[i][j] * sum(x[a][i] * payoff[a][i][j] for a in range(len(sizes)+1)) for i in range(n) for j in range(m))
    locks = {(tuple(lock["path"]), key(combo)): probs for lock in data["locks"] for combo, probs in lock["allocations"].items()}
    best_oop = 0
    for i, hand in enumerate(hands[0]):
        allocation = locks.get(((), key(hand)))
        best = sum(allocation[a] * action_values[a][i] for a in range(len(sizes)+1)) if allocation else max(values[i] for values in action_values)
        best_oop += sum(weights[i]) * best
    worst_oop = sum(weights[i][j] * x[0][i] * pot * eq[i][j] for i in range(n) for j in range(m))
    for a, bet in enumerate(sizes, 1):
        for j, hand in enumerate(hands[1]):
            fold = sum(weights[i][j] * x[a][i] * pot for i in range(n))
            call = sum(weights[i][j] * x[a][i] * (eq[i][j] * (pot+2*bet)-bet) for i in range(n))
            allocation = locks.get(((a,), key(hand)))
            worst_oop += allocation[0]*fold+allocation[1]*call if allocation else min(fold, call)
    conv = best_oop - worst_oop
    ev_error = max(abs(action_values[a][i] - samples[0]["actionEv"][a*n+i]) for a in range(len(sizes)+1) for i in range(n))
    equity_error = max(abs(samples[0]["equity"][0][i] - sum(weights[i][j]*eq[i][j] for j in range(m))/sum(weights[i])) for i in range(n))
    assert ev_error < tolerance["valueCentibb"], ev_error
    assert equity_error < tolerance["equity"], equity_error
    assert conv < tolerance["nashConvCentibb"], conv
    assert abs(conv/2-report["exploitability"]) < tolerance["metricCentibb"], (conv/2, report["exploitability"])
    assert abs(value - (report["centeredRootEv"][0]+pot/2)) < tolerance["valueCentibb"]
    if data["locks"]:
        assert report["qualityScope"] == "fixed-constraints-half-constrained-nashconv"
    return {"independentValueCentibb": value, "independentNashConvCentibb": conv, "actionEvMaxErrorCentibb": ev_error, "equityMaxError": equity_error}


def full_case(street):
    board = ["2c", "7d", "Jh"] + (["3s"] if street == "turn" else [])
    deck = [c for c in DECK if c not in board]
    full = {a+b: 1 for a, b in itertools.combinations(deck, 2)}
    return {"schemaVersion": 7, "caseId": "W07-full-" + street, "board": board, "pot": 500, "stack": 9750, "ranges": [full, full], "treeLines": [[{"kind": "bet", "amount": n}] for n in [125, 250, 333, 375, 500, 750, 1000]] + [[{"kind": "all-in", "amount": 9750}]], "turnBets": [0, 0], "riverBets": [0, 0], "limits": {"maxIterations": 100000, "targetExploitability": 0.25, "maxMemoryBytes": 2147483648, "maxSeconds": 120}, "locks": []}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("directory", type=Path)
    parser.add_argument("--wide", action="store_true")
    args = parser.parse_args()
    args.directory.mkdir(parents=True, exist_ok=True)
    manifest = json.loads((ROOT / "benchmarks/solver/wide-postflop-cases.json").read_text())
    records = []
    for case in manifest["cases"]:
        report, record = execute({"schemaVersion": 7, **case, "limits": manifest["limits"]}, args.directory)
        record.update(verify_small(report, manifest["thresholds"]))
        records.append(record)
        print(json.dumps(record), flush=True)
    if args.wide:
        for street in ["flop", "turn"]:
            report, record = execute(full_case(street), args.directory)
            count = 1176 if street == "flop" else 1128
            assert list(map(len, report["privateCards"])) == [count, count]
            root = report["sampleNodes"][0]
            equities = []
            for p in [0, 1]:
                mass = sum(root["compatibleWeights"][p])
                eq = sum(w*e for w, e in zip(root["compatibleWeights"][p], root["equity"][p])) / mass
                assert abs(eq-0.5) < 1e-6, eq
                equities.append(eq)
            assert len(root["actions"]) == 9 and root["actions"][3] == "Bet(333)"
            assert abs(sum(report["centeredRootEv"])) < 0.02
            record.update({"counts": [count, count], "symmetryEquities": equities, "rootActions": root["actions"]})
            records.append(record)
            print(json.dumps(record), flush=True)
    summary = {"oracle": "stdlib-exact-unseen-runouts+constrained-per-hand-BR/1", "wideGate": "complete-cardinality+exchange-symmetry+quality+resources" if args.wide else None, "binarySha256": digest(BINARY), "manifestSha256": digest(ROOT / "benchmarks/solver/wide-postflop-cases.json"), "results": records}
    (args.directory / "independent-summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
