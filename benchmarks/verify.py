"""Reproduce task 04 small gates and print a Markdown summary."""
import argparse
import hashlib
import json
from pathlib import Path
from statistics import median
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "benchmarks/cases.json"
DIGEST = "013ef3e9e49ffc8d42238d06ca214608cc539e6280022de587bbac7d444ff60a"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--historical-dir", type=Path)
    args = parser.parse_args()
    cases = json.loads(MANIFEST.read_bytes())
    canonical = json.dumps(cases, sort_keys=True, separators=(",", ":")).encode()
    if hashlib.sha256(canonical).hexdigest() != DIGEST:
        raise SystemExit("Frozen manifest SHA-256 mismatch")
    subprocess.run([sys.executable, "-B", "-m", "unittest", "discover", "-s", "tests/oracle", "-v"],
                   cwd=ROOT, timeout=15, check=True)
    sys.path.insert(0, str(ROOT / "tests/oracle"))
    from exact import audit

    ev, oop, ip, gap = audit(cases["river"])
    print("# Riverline benchmark 04")
    print(f"\nManifest SHA-256: {DIGEST}")
    print(f"\nRiver OOP EV {ev}; BR OOP {oop}; BR IP {ip}; half NashConv {gap} centibb.")
    print("\nHeavy acceptance: unmeasured (6 registered cases).")
    if args.historical_dir:
        for name, digest in cases["historical_sha256"].items():
            data = (args.historical_dir / f"{name}.json").read_bytes()
            if hashlib.sha256(data).hexdigest() != digest:
                raise SystemExit(f"Historical input or evidence changed: {name}")
        rows = json.loads((args.historical_dir / "comparison.json").read_bytes())
        print("\n| Archived fixture | Backend | Cold runs (ms) | Median (ms) |")
        print("|---|---|---|---:|")
        for fixture in ("river", "turn"):
            for backend in ("cpu", "cuda"):
                group = [r for r in rows if (r["fixture"], r["backend"]) == (fixture, backend)]
                if len(group) != 3 or any(r["halfNashConvCentibb"] > 0.5 for r in group):
                    raise SystemExit("Historical group incomplete or above threshold")
                times = [r["wallMs"] for r in group]
                print(f"| {fixture} | {backend} | {times} | {median(times)} |")


if __name__ == "__main__":
    main()
