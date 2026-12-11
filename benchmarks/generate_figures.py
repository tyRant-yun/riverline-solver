"""Regenerate the benchmark atlas SVGs from checked-in measurements (stdlib only)."""
import argparse
import csv
import html
import json
import math
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
COLORS = ("#116a67", "#ac4d23", "#4f62a1", "#73577b")


def esc(v):
    return html.escape(str(v))


def svg(name, title, subtitle, groups, scale="linear"):
    """Groups are (label, [(value, series)]); missing observations use None."""
    vals = [v for _, group in groups for v, _ in group if v is not None]
    ceiling = max(vals)
    low = min(vals) if scale == "log" else 0
    if low == ceiling:
        low = low / 2
    height = 109 + sum(31 + 24 * len(g) for _, g in groups)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="920" height="{height}" viewBox="0 0 920 {height}" role="img" aria-labelledby="t d">',
           f'<title id="t">{esc(title)}</title><desc id="d">{esc(subtitle)}. ' +
           esc("; ".join(f"{label}: " + ", ".join(f"{series} {v:.6g}" if v is not None else f"{series} not available" for v, series in g) for label, g in groups)) + "</desc>",
           f'<rect width="920" height="{height}" fill="#f5f8f7" rx="18"/>',
           '<g font-family="system-ui,sans-serif" fill="#172b32">',
           f'<text x="32" y="40" font-size="25" font-weight="700">{esc(title)}</text>',
           f'<text x="32" y="66" font-size="14" fill="#39505a">{esc(subtitle)}</text>']
    y = 102
    for label, group in groups:
        out.append(f'<text x="32" y="{y}" font-size="15" font-weight="700">{esc(label)}</text>')
        y += 17
        for i, (v, series) in enumerate(group):
            out.append(f'<text x="32" y="{y + 12}" font-size="12">{esc(series)}</text>')
            if v is None:
                width, value = 0, "not observed"
            else:
                width = (max(4, int(530 * v / ceiling)) if scale == "linear" else
                         4 + int(526 * math.log(v / low) / math.log(ceiling / low)))
                value = f"{v:,.4g}"
                out.append(f'<rect x="205" y="{y}" width="{width}" height="15" rx="3" fill="{COLORS[i % len(COLORS)]}"/>')
            out.append(f'<text x="{215 + width}" y="{y + 12}" font-size="12">{esc(value)}</text>')
            y += 24
        y += 14
    return name, "\n".join(out + ["</g></svg>", ""])


def curve(name, title, subtitle, points, log=False):
    measure = lambda y: math.log10(y) if log else y
    lo, hi = min(measure(y) for _, y in points), max(measure(y) for _, y in points)
    start, end = points[0][0], points[-1][0]
    to_x = lambda x: 104 + 765 * (x - start) / (end - start)
    to_y = lambda y: 320 - 218 * (measure(y) - lo) / (hi - lo)
    coord = " ".join(f"{to_x(x):.2f},{to_y(y):.2f}" for x, y in points)
    out = ['<svg xmlns="http://www.w3.org/2000/svg" width="920" height="400" viewBox="0 0 920 400" role="img" aria-labelledby="t d">',
           f'<title id="t">{esc(title)}</title><desc id="d">{esc(subtitle)}. Raw values in the linked CSV.</desc>',
           '<rect width="920" height="400" fill="#f5f8f7" rx="18"/>',
           '<g font-family="system-ui,sans-serif" fill="#172b32">',
           f'<text x="32" y="40" font-size="25" font-weight="700">{esc(title)}</text>',
           f'<text x="32" y="65" font-size="14">{esc(subtitle)}</text>']
    levels = ([lo, *[i for i in range(math.ceil(lo), math.floor(hi) + 1) if lo < i < hi], hi] if log else
              [lo + (hi-lo)*i/4 for i in range(5)])
    for level in levels:
        value = 10**level if log else level
        p = to_y(value)
        out.extend([f'<path d="M104 {p:.2f} H869" stroke="#c3d2d0"/>',
                    f'<text x="94" y="{p + 4:.2f}" text-anchor="end" font-size="12">{value:.4g}</text>'])
    out.append(f'<polyline points="{coord}" fill="none" stroke="{COLORS[0]}" stroke-width="2"/>')
    for i in range(5):
        it = round(start + (end-start)*i/4)
        out.append(f'<text x="{to_x(it):.2f}" y="344" text-anchor="middle" font-size="12">{it}</text>')
    out.append('<text x="486" y="370" text-anchor="middle" font-size="13">Iteration</text>')
    return name, "\n".join(out + ["</g></svg>", ""])


def read_csv(name):
    with (HERE / "results" / (name + ".csv")).open(newline="", encoding="utf-8") as h:
        return list(csv.DictReader(h))


def read_json(name):
    return json.loads((HERE / "results" / (name + ".json")).read_text(encoding="utf-8"))


def chart_data():
    for suffix, label, column, multiplier, log in [
        ("convergence", "Half-NashConv / root pot (%) · log scale", "half_nashconv_per_pot", 100, True),
        ("update-times", "Iteration update time (ms) · audits excluded", "update_ms", 1, False),
    ]:
        name = "legacy-flop-" + suffix
        yield curve(name, "Legacy flop: " + suffix.replace("-", " "), label,
                    [(int(r["iteration"]), float(r[column]) * multiplier) for r in read_csv(name)], log)

    name = "legacy-product-paired"
    raw = [json.loads(line) for line in (HERE / "results" / (name + ".jsonl")).read_text(encoding="utf-8").splitlines()]
    yield svg(name, "Legacy family: paired product path",
              "Seconds per trial · save vs reopened root · no fabricated times for failed queries",
              [(f'{r["name"]} / replicate {r["rep"]} / exit {r["code"]}',
                [(r["save_wall_ms"]/1000, "Save or stop"), (r.get("reopened_wall_ms", 0)/1000 or None, "Reopened root")])
               for r in raw])

    name = "matched-river-pilot-20261211"
    raw = read_csv(name)
    yield svg(name, "Six-node river: fresh-process paired pilot",
              "Median milliseconds · 7 pairs per target · external audit excluded",
              [(f"{target} cbb · {label}", [(median(float(r[column]) for r in raw
                if r["target_cbb"] == target and r["implementation"] == side), side)
                for side in ("old", "new")])
               for target in ("0.2", "0.5") for label, column in
               (("solve + artifact", "solve_artifact_ms"), ("first usable root", "usable_root_ms"))])

    name = "matched-river-ablation-20261211"
    raw = read_csv(name)
    groups = []
    for mode in dict.fromkeys(row["comparison_mode"] for row in raw):
        group = [r for r in raw if r["comparison_mode"] == mode]
        groups.append((mode, [(median(float(r["rounds"]) for r in group if r["implementation"] == side), side)
                              for side in ("old", "new")]))
    yield svg(name, "Six-node river: training-rule ablation",
              "Median rounds at 0.2 cbb · old holds DCFR fixed · logarithmic bars", groups, "log")

    name = "matched-river-memory-20261211"
    peaks = read_json(name)["peaks"]
    yield svg(name, "Six-node river: Windows process memory",
              "Median of seven OS peaks, MiB · solve subprocess only",
              [(label, [(peaks[side][key] / 2**20, side) for side in ("old", "new")]) for label, key in
               (("Working set", "peak_working_set_bytes"), ("Commit charge", "peak_committed_bytes"))])

    name = "restricted-cuda-ablation"
    raw = read_csv(name)
    groups = []
    for case in dict.fromkeys((r["profile"], r["case"]) for r in raw):
        groups.append((" · ".join(case), [(float(r["median_wall_ms"]), r["rule"])
                       for r in raw if (r["profile"], r["case"]) == case]))
    yield svg(name, "Restricted legacy CUDA: rule ablation", "Median wall time (ms) by profile and street", groups)

    name = "hu-3bet-cuda-terminal-batch-20261211"
    yield svg(name, "Wide HU 3-bet river: terminal CUDA microbenchmark",
              "Median device span (ms) · 8 rows/seat · no whole-tree training",
              [(f'Seat {r["seat"]}', [(r["median"][side]["device_span_ms"], side) for side in ("serial", "batch")])
               for r in read_json(name)["seats"]])


    observations=read_csv("wide-turn-training")
    selected={}
    for row in observations:
        if int(row["iteration"]) in (20,80,140,180):
            selected.setdefault(int(row["iteration"]),[]).append((float(row["half_nashconv_cbb"]),row["rule"]))
    yield svg("wide-turn-convergence", "Wide turn: CFR+ vs discounted regret",
              "Half-NashConv (cbb) | target 2 cbb | same 576 x 407 shape | logarithmic bars",
              [(f"Round {step}", readings) for step,readings in sorted(selected.items())], "log")
    summary=read_json("wide-turn-summary")
    yield svg("wide-turn-focus", "Wide turn: same discounted policy, less work",
              "Seconds | sequential engineering runs | independent Python replay excluded",
              [("Native start to saved candidate",[(summary[rule]["ms"]/1000,rule) for rule in ("dcfr","dcfr-focus")]),
               ("Training up to 180 rounds",[(max(float(r["train_ms"]) for r in observations if r["rule"]==rule)/1000,rule) for rule in ("dcfr","dcfr-focus")])])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    directory = HERE / "figures"
    if not args.check:
        directory.mkdir(exist_ok=True)
    for name, picture in chart_data():
        p = directory / (name + ".svg")
        expected = picture.encode("utf-8")
        if args.check:
            if not p.is_file() or p.read_bytes() != expected:
                parser.exit(1, f"Stale or missing plot: {p.name}\n")
        else:
            p.write_bytes(expected)


if __name__ == "__main__":
    main()
