#!/usr/bin/env python3
"""Riverline proposed offline generation gate. No private inputs or network required."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import statistics
import subprocess
import tempfile
import sys

def need(ok, message):
    if not ok:
        raise ValueError(message)

def valid_hash(s, size):
    return isinstance(s, str) and re.fullmatch(rf"[0-9a-f]{{{size}}}", s) and int(s, 16) != 0

def positive(v):
    return type(v) in (int, float) and math.isfinite(v) and v > 0

def finite(v):
    return type(v) in (int, float) and math.isfinite(v)

def file_sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()

def read_json(path):
    def unique(pairs):
        d = dict(pairs)
        need(len(d) == len(pairs), "duplicate JSON key")
        return d
    return json.loads(Path(path).read_text(encoding="utf-8"), object_pairs_hook=unique,
                      parse_constant=lambda value: need(False, f"non-finite literal: {value}"))

def execute(command, env):
    print("+", " ".join(command), flush=True)
    return subprocess.run(command, check=True, env=env, capture_output=True, text=True).stdout

def cloud(repo, lock):
    os.chdir(repo)
    env = os.environ.copy()
    sha = execute(["git", "rev-parse", "HEAD"], env).strip()
    need(valid_hash(sha, 40), "unrecognized build identity")
    env["RIVERLINE_INDEPENDENT_SOURCE_COMMIT"] = sha
    for path, digest in lock["fixtures"].items():
        need(file_sha(Path(path)) == digest, f"frozen fixture changed: {path}")
    for witness in lock["witnesses"]:
        cmd = ["cargo", "+1.85.1", "test", "--offline", "--locked", "--manifest-path",
               "src/cpu/Cargo.toml", "--test", witness["suite"], witness["name"], "--", "--exact"]
        out = execute(cmd, env)
        need(re.search(r"test result: ok\. 1 passed; 0 failed; 0 ignored;", out), f"missing/skipped: {witness['name']}")
        print(out.strip())
    cmds = [
        ["cargo", "+1.85.1", "test", "--offline", "--locked"],
        ["cargo", "+1.85.1", "test", "--offline", "--locked", "--manifest-path", "src/cpu/Cargo.toml"],
        [sys.executable, "-B", "benchmarks/verify.py"],
        [sys.executable, "-B", "benchmarks/generate_figures.py", "--check"],
    ]
    for cmd in cmds:
        print(execute(cmd, env).strip())
    # Public two-by-two weighted fixture; offline and independent of product inputs.
    cmd = ["cargo", "+1.85.1", "run", "--quiet", "--offline", "--locked", "--manifest-path",
           "src/cpu/Cargo.toml", "--bin", "turn-export", "--",
           "2c,3d,7h,9s", "200", "300", "10", "AcAd:1,QcQd:0.5", "KcKd:1,AcKs:0.25",
           "0/5000/-/-/-", "0/5000/-/-/-", "1000", "0.2"]
    with tempfile.TemporaryDirectory(prefix="riverline-synthetic-") as d:
        snap = Path(d) / "public.tsv"
        snap.write_text(execute(cmd, env), encoding="utf-8")
        oracle = [sys.executable, "-B", "-c",
                  "import sys;sys.path.insert(0,'tests/oracle');"
                  "from turn_best_response import audit_snapshot;"
                  "print(audit_snapshot(sys.argv[1]))", str(snap)]
        print(execute(oracle, env).strip())
        snap.write_text("".join(snap.read_text(encoding="utf-8").splitlines(keepends=True)[:2]), encoding="utf-8")
        need(subprocess.run(oracle, env=env, capture_output=True).returncode != 0,
             "independent oracle accepted a corrupted artifact")
    print("CLOUD_CORRECTNESS=PASS; PHYSICAL_WINDOWS_MEMORY=NOT_RUN; WIDE_TIMING=NOT_RUN; RELEASE=NOT_PROVEN")

LOCKED_CASE_KEYS = {
    "request_sha256", "tree_sha256", "weights_sha256", "rule_id",
    "precision", "audit_id", "audit_every", "pot_cbb", "target_cbb",
    "host_id", "pinned_threads", "memory_cap_bytes", "output_contract", "clock_boundary",
    "range_counts", "public_nodes",
}
PHASES = {"build", "train", "audit", "save", "reopen_query"}

def validate(record, contract, expected_head, expected_base):
    """Compare evidence; does not authenticate attestations or measure the host."""
    need(type(record.get("schema")) is int and record["schema"] == 1, "receipt schema")
    need(record.get("mode") == "matched-windows-acceptance", "requires Windows receipt")
    need(record.get("contract") == contract, "trusted contract mismatch")
    study = record["study"]
    for k in ("one_changed_factor", "mechanism", "predicted_tradeoff", "scope_and_exclusions"):
        need(isinstance(study[k], str) and len(study[k].strip()) >= 12, f"study field missing: {k}")
    need(set(contract) == LOCKED_CASE_KEYS, "contract fields missing/extra")
    for k in ("request_sha256", "tree_sha256", "weights_sha256"):
        need(valid_hash(contract[k], 64), k)
    for k in ("rule_id", "precision", "audit_id", "host_id"):
        need(isinstance(contract[k], str) and bool(contract[k].strip()), k)
    for k in ("audit_every", "pinned_threads", "memory_cap_bytes"):
        need(type(contract[k]) is int and contract[k] > 0, k)
    counts = contract["range_counts"]
    need(isinstance(counts, list) and len(counts) == 2
         and all(type(v) is int and 100 <= v <= 1326 for v in counts)
         and type(contract["public_nodes"]) is int and contract["public_nodes"] >= 1000,
         "matched wide lane cannot be replaced with a toy test")
    need(positive(contract["target_cbb"]) and positive(contract["pot_cbb"])
         and contract["target_cbb"] <= contract["pot_cbb"] * .001, "must meet 0.1% pot gate")
    for k in ("output_contract", "clock_boundary"):
        need(isinstance(contract[k], str) and bool(contract[k].strip()), k)
    need(valid_hash(expected_head, 40) and valid_hash(expected_base, 40)
         and expected_head != expected_base, "distinct pinned source commits required")
    runner = record["runners"]
    for side, ident in (("control", expected_base), ("candidate", expected_head)):
        need(runner[side]["revision"] == ident, side + " source SHA")
        need(valid_hash(runner[side]["binary_sha256"], 64), side + " binary SHA")
    need(runner["control"]["binary_sha256"] != runner["candidate"]["binary_sha256"], "identical binaries")
    need(record.get("host_preflight") == {"physical_windows": True, "job_object_cap_verified": True,
         "under_budget_reopens": True, "over_budget_no_output": True, "retry_reopens": True,
         "cancel_no_output": True, "timeout_no_output": True, "retry_after_cancel_reopens": True,
         "write_failure_no_output": True, "truncated_artifact_rejected": True}, "host preflight")
    pairs = record["pairs"]
    need(isinstance(pairs,list) and len(pairs) >= 3, "need at least three independent pairs")
    need(len(set(p["id"] for p in pairs)) == len(pairs) and all(p["id"] for p in pairs), "duplicate/missing run IDs")
    def check(run, side):
        for k in ("request_sha256", "tree_sha256", "weights_sha256", "output_contract", "clock_boundary"):
            need(run[k] == contract[k], f"{side} run changed {k}")
        need(run["binary_sha256"] == runner[side]["binary_sha256"], "wrong executed binary")
        need(run["status"] == "reopened" and run["independent_audit"] is True and run["first_query_ok"] is True, "unusable artifact")
        for key in ("wall_ms", "peak_private_bytes", "artifact_bytes"):
            need(positive(run[key]), key)
        for key in ("peak_private_bytes", "artifact_bytes"):
            need(type(run[key]) is int, key)
        need(run["peak_private_bytes"] <= contract["memory_cap_bytes"], "private commit exceeded pinned cap")
        need(set(run["phases_ms"]) == PHASES and all(positive(x) for x in run["phases_ms"].values()), "missing phase or invalid time")
        need(sum(run["phases_ms"].values()) <= run["wall_ms"] * 1.01, "overlapping phase clocks")
        need(valid_hash(run["artifact_sha256"],64) and valid_hash(run["canonical_policy_sha256"],64), "missing artifact or no canonical restored policy")
        e, b = run["ev_cbb"], run["br_cbb"]
        need(len(e) == len(b) == 2 and all(finite(v) for v in e+b), "finite two-seat EV/BR required")
        need(abs(sum(e)) <= 1e-7 and all(b[i] + 1e-7 >= e[i] for i in range(2)), "invalid zero-sum EV or BR")
        h = run["half_nashconv_cbb"]
        need(finite(h) and 0 <= h <= contract["target_cbb"] and abs(h-sum(b)/2) <= 1e-7, "quality miss or inconsistent BR")
    for i, p in enumerate(pairs):
        need(p["order"] == (["control","candidate"] if i%2 == 0 else ["candidate","control"]), "paired order must alternate")
        need(p.get("start") == "fresh-process", "not a cold-process pair")
        c,d = p["control"],p["candidate"]
        check(c,"control"); check(d,"candidate")
        need(c["canonical_policy_sha256"] == d["canonical_policy_sha256"], "exact optimization changed canonical policy")
        need(all(abs(x-y) <= 1e-7 for field in ("ev_cbb", "br_cbb") for x,y in zip(c[field],d[field])), "seat value changed")
    def med(side, field):
        return statistics.median(p[side][field] for p in pairs)
    control, candidate = (med(s, "wall_ms") for s in ("control", "candidate"))
    need(candidate < control, "no end-to-end wall improvement")
    for key in ("peak_private_bytes","artifact_bytes"):
        need(med("candidate", key) <= med("control", key), f"regression: {key}")
    speed = control/candidate
    claimed = record.get("claimed_wall_speedup")
    need(claimed is None or (positive(claimed) and claimed <= speed + 1e-9), "unsupported speedup claim")
    print(f"MATCHED_RECEIPT=CONSISTENT; speedup={speed:.3f}x; RELEASE_AUTHORIZATION=NOT_GRANTED")

def main():
    p=argparse.ArgumentParser(description=__doc__)
    subs=p.add_subparsers(dest="mode",required=True)
    a=subs.add_parser("cloud")
    a.add_argument("--repo",required=True)
    a.add_argument("--lock",required=True)
    a=subs.add_parser("receipt")
    a.add_argument("--receipt",required=True)
    a.add_argument("--trusted-contract",required=True)
    a.add_argument("--candidate",required=True)
    a.add_argument("--control",required=True)
    args=p.parse_args()
    try:
        if args.mode=="cloud":
            cloud(Path(args.repo).resolve(),read_json(args.lock))
        else:
            validate(read_json(args.receipt),read_json(args.trusted_contract),args.candidate,args.control)
    except subprocess.CalledProcessError as ex:
        print(ex.stdout, file=sys.stderr); print(ex.stderr, file=sys.stderr)
        return 1
    except (ValueError, TypeError, KeyError, AttributeError, OSError, OverflowError) as ex:
        print(f"REJECTED: {ex}", file=sys.stderr)
        return 1
    return 0

if __name__=="__main__":
    raise SystemExit(main())
