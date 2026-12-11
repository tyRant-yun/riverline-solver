"""Run and reopen the new half-pot pilot. Reporting only; no speedup claim."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from time import perf_counter_ns

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests" / "oracle"))
from compare_rust import compare


def reopen(path):
    text = path.read_text(encoding="utf-8")
    records = [line.split("\t") for line in text.splitlines()]
    # Query only the two positive-weight OOP combos after reopening from disk.
    live = {x[2] for x in records if x[0] == "hand" and x[1] == "0" and float(x[3]) > 0}
    result = {hand: {} for hand in live}
    for x in records:
        if x[0] == "policy" and x[1] == "0" and x[2] in live:
            result[x[2]][x[3]] = {"strategy": float(x[4]), "ev_centibb": float(x[5])}
    if set(result) != {"AcAd", "QcQd"} or any(set(r) != {"check","bet-100"} for r in result.values()):
        raise ValueError("root output coverage mismatch")
    return text, result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("--iterations", default="100000")
    parser.add_argument("--target", default="0.5")
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    target = ROOT / "target"
    target.mkdir(exist_ok=True)
    output = Path(tempfile.mkdtemp(prefix="cpu-pilot-", dir=target)) / "solution.tsv"
    start = perf_counter_ns()
    with output.open("wb") as out:
        subprocess.run([binary,"half-pot",args.iterations,args.target], cwd=output.parent, stdout=out,
                       check=True, timeout=15)
    snapshot, queried = reopen(output)
    persisted_to_query_ns = perf_counter_ns() - start
    audit_start = perf_counter_ns()
    case, nodes, comparisons, discrepancy, summary = compare(snapshot)
    actual_iterations = int(snapshot.splitlines()[0].split("\t")[3])
    if case != "half-pot" or nodes != 6 or summary[-1] > float(args.target):
        raise ValueError("not an admissible half-pot snapshot")
    receipt = dict(stage="pilot", ratio_claim=False, iteration_limit=int(args.iterations), actual_iterations=actual_iterations,
                   target_centibb=float(args.target),
                   binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                   snapshot_sha256=hashlib.sha256(output.read_bytes()).hexdigest(),
                   persisted_to_query_ns=persisted_to_query_ns,
                   separate_audit_ns=perf_counter_ns()-audit_start, query=queried,
                   compared_fields=comparisons, max_difference=discrepancy,
                   independent_half_nashconv_centibb=summary[-1])
    receipt_path = output.parent / "receipt.json"
    receipt_path.write_text(json.dumps(receipt, indent=2), encoding="utf-8")
    print(f"New CPU solve/save/reopen: {comparisons} fields verified; half NashConv {summary[-1]:.8f} centibb")
    print(f"Receipts: {receipt_path}; quality-stop prototype, no speedup comparison")


if __name__ == "__main__":
    main()
