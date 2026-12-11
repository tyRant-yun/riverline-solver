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


def svg(name, title, subtitle, groups, scale="linear", independent_scales=False, missing="not observed"):
    """Groups are (label, [(value, series)]); missing observations use None."""
    vals = [v for _, group in groups for v, _ in group if v is not None]
    ceiling = max(vals)
    low = min(vals) if scale == "log" else 0
    if low == ceiling:
        low = low / 2
    height = 109 + sum(31 + 24 * len(g) for _, g in groups)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="920" height="{height}" viewBox="0 0 920 {height}" role="img" aria-labelledby="t d">',
           f'<title id="t">{esc(title)}</title><desc id="d">{esc(subtitle)}. ' +
           esc("; ".join(f"{label}: " + ", ".join(f"{series} {v:.6g}" if v is not None else f"{series} {missing if missing != 'not observed' else 'not available'}" for v, series in g) for label, g in groups)) + "</desc>",
           f'<rect width="920" height="{height}" fill="#f5f8f7" rx="18"/>',
           '<g font-family="system-ui,sans-serif" fill="#172b32">',
           f'<text x="32" y="40" font-size="25" font-weight="700">{esc(title)}</text>',
           f'<text x="32" y="66" font-size="14" fill="#39505a">{esc(subtitle)}</text>']
    y = 102
    for label, group in groups:
        group_ceiling = max(v for v, _ in group if v is not None) if independent_scales else ceiling
        out.append(f'<text x="32" y="{y}" font-size="15" font-weight="700">{esc(label)}</text>')
        y += 17
        for i, (v, series) in enumerate(group):
            out.append(f'<text x="32" y="{y + 12}" font-size="12">{esc(series)}</text>')
            if v is None:
                width, value = 0, missing
            else:
                width = (max(4, int(530 * v / group_ceiling)) if scale == "linear" else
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


def elapsed_turn_chart(observations, zh):
    name = "wide-turn-time-quality" + (".zh-CN" if zh else "")
    title = "宽范围转牌：单位时间能降到多少可剥削度？" if zh else "Wide turn: time to solution quality"
    note = "576 × 407 组合 · 仅训练时间 · 越低越好" if zh else "576 × 407 combinations · training only · lower is better"
    axis = "累计训练（秒）" if zh else "Cumulative training time (s)"
    quality = "Half-NashConv / 根底池（%） · 对数刻度" if zh else "Half-NashConv / root pot (%) · log scale"
    label = "0.1% 目标" if zh else "0.1% target"
    alt = ("CFR+ 未达 0.1%，两条 DCFR 实验路径均达标。"
           if zh else "CFR+ missed the 0.1% target; both experimental DCFR paths met it.")
    styles = [
        ("cfr-plus", "CFR+", "#a44c24", ""),
        ("dcfr", "DCFR", "#4f62a1", "10 5"),
        ("dcfr-focus", "DCFR · 仅遍历行动方" if zh else "DCFR · active-seat traversal", "#116a67", "2 4"),
    ]
    # The matched turn request has a 20 bb (2,000 cbb) root pot.
    points = {rule: [(float(r["train_ms"]) / 1000, float(r["half_nashconv_cbb"]) / 20)
                     for r in observations if r["rule"] == rule] for rule, *_ in styles}
    xmax = 20 * math.ceil(max(x for series in points.values() for x, _ in series) / 20)
    x = lambda t: 76 + 618 * t / xmax
    y = lambda q: 293 - 190 * (math.log10(q) + 1.1) / 2.1
    out = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="760" height="422" viewBox="0 0 760 422" role="img" aria-labelledby="t d">',
        f'<title id="t">{esc(title)}</title><desc id="d">{esc(note)}. {esc(alt)}</desc>',
        '<rect width="760" height="422" fill="#f5f8f7" rx="16"/>',
        '<g font-family="system-ui, Noto Sans CJK SC, Microsoft YaHei, sans-serif" fill="#172b32">',
        f'<text x="28" y="35" font-size="23" font-weight="700">{esc(title)}</text>',
        f'<text x="28" y="61" font-size="14">{esc(note)}</text>',
        f'<text x="76" y="86" font-size="13">{esc(quality)}</text>',
    ]
    for value in (0.1, 0.3, 1, 3, 10):
        v = y(value)
        stroke = 'stroke="#6b452e" stroke-width="1.7" stroke-dasharray="6 5"' if value == .1 else 'stroke="#c3d2d0"'
        out.extend([f'<path d="M76 {v:.2f} H694" {stroke}/>',
                    f'<text x="64" y="{v+4:.2f}" text-anchor="end" font-size="12">{value:g}</text>'])
    baseline = y(0.1)
    out.append(f'<text x="690" y="{baseline-7:.2f}" text-anchor="end" font-size="13">{esc(label)}</text>')
    for step in range(0, xmax + 1, 20):
        u = x(step)
        out.append(f'<text x="{u:.2f}" y="321" text-anchor="middle" font-size="12">{step}</text>')
    out.append(f'<text x="385" y="342" text-anchor="middle" font-size="13">{esc(axis)}</text>')
    for i, (rule, series_label, color, dash) in enumerate(styles):
        path = " ".join(f"{x(t):.2f},{y(q):.2f}" for t, q in points[rule])
        l = (76, 230, 373)[i]
        stroke = f'stroke="{color}" stroke-width="2.4"' + (f' stroke-dasharray="{dash}"' if dash else "")
        out.extend([
            f'<polyline points="{path}" {stroke} fill="none" stroke-linecap="round"/>',
            *[f'<circle cx="{x(t):.2f}" cy="{y(q):.2f}" r="2.6" fill="{color}"/>' for t, q in points[rule]],
            f'<path d="M{l} 379 h28" {stroke}/>',
            f'<text x="{l+37}" y="384" font-size="14">{esc(series_label)}</text>',
        ])
    return name, "\n".join(out + ["</g></svg>", ""])


def localized_atlas(observations, summary):
    srp = read_json("srp-capacity-summary")
    for zh in (False, True):
        suffix = ".zh-CN" if zh else ""
        yield elapsed_turn_chart(observations, zh)
        labels = ("全开", "BB 先过牌") if zh else ("Full tree", "BB first check")
        yield svg("srp-capacity" + suffix,
                  "三街单加注底池：两种下注树有多大？" if zh else "Three-street SRP: how large is the tree?",
                  "各组单独缩放 · 730 × 1,004 组合 · 只计结构，未完成求解" if zh else
                  "Scale resets per group · 730 × 1,004 combos · census, not a completed solve",
                  [(label, [(srp[key][metric] / 10**6, name)
                            for key, name in zip(("full", "bb_check"), labels)])
                   for metric, label in zip(("public_nodes", "live_action_cells"),
                                            ("公共节点（百万）", "合法策略单元（百万）") if zh else
                                            ("Public nodes (millions)", "Live action cells (millions)"))],
                  independent_scales=True)
        yield svg("wide-turn-artifact" + suffix,
                  "宽转牌：写出候选档的文件大小" if zh else "Wide turn: saved candidate size",
                  "十进制 MB · 未达标不写文件 · 相同 TSV，不含产品存档" if zh else
                  "Decimal MB · no file when target is missed · identical TSV, not a product archive",
                  [("最终文件（MB）" if zh else "Final file (MB)",
                    [(None if summary[key]["code"] else summary[key]["bytes"] / 10**6, name)
                     for key, name in zip(("cfr-plus", "dcfr", "dcfr-focus"),
                                          ("CFR+", "DCFR", "DCFR · 行动方") if zh else
                                          ("CFR+", "DCFR", "DCFR · active seat"))])],
                  missing="未生成" if zh else "not emitted")


def chart_data():
    for suffix, label, column, multiplier, log in [
        ("convergence", "Half-NashConv / root pot (%) · log scale", "half_nashconv_per_pot", 100, True),
        ("update-times", "Iteration update time (ms) · audits excluded", "update_ms", 1, False),
    ]:
        name = "legacy-flop-" + suffix
        yield curve(name, "postflop-solver reference flop: " + suffix.replace("-", " "), label,
                    [(int(r["iteration"]), float(r[column]) * multiplier) for r in read_csv(name)], log)

    name = "legacy-product-paired"
    raw = [json.loads(line) for line in (HERE / "results" / (name + ".jsonl")).read_text(encoding="utf-8").splitlines()]
    yield svg(name, "Historical Riverline: paired product path",
              "Seconds per trial · save vs reopened root · no fabricated times for failed queries",
              [(f'{r["name"]} / replicate {r["rep"]} / exit {r["code"]}',
                [(r["save_wall_ms"]/1000, "Save or stop"), (r.get("reopened_wall_ms", 0)/1000 or None, "Reopened root")])
               for r in raw])

    name = "matched-river-pilot-20261211"
    raw = read_csv(name)
    yield svg(name, "Six-node river: fresh-process paired pilot",
              "Median milliseconds · 7 pairs per target · external audit excluded",
              [(f"{target} cbb · {label}", [(median(float(r[column]) for r in raw
                if r["target_cbb"] == target and r["implementation"] == side), ("postflop-solver" if side == "old" else "Independent Rust"))
                for side in ("old", "new")])
               for target in ("0.2", "0.5") for label, column in
               (("solve + artifact", "solve_artifact_ms"), ("first usable root", "usable_root_ms"))])

    name = "matched-river-ablation-20261211"
    raw = read_csv(name)
    groups = []
    for mode in dict.fromkeys(row["comparison_mode"] for row in raw):
        group = [r for r in raw if r["comparison_mode"] == mode]
        groups.append((mode, [(median(float(r["rounds"]) for r in group if r["implementation"] == side), ("postflop-solver" if side == "old" else "Independent Rust"))
                              for side in ("old", "new")]))
    yield svg(name, "Six-node river: training-rule ablation",
              "Median rounds at 0.2 cbb · reference holds DCFR fixed · logarithmic bars", groups, "log")

    name = "matched-river-memory-20261211"
    peaks = read_json(name)["peaks"]
    yield svg(name, "Six-node river: Windows process memory",
              "Median of seven OS peaks, MiB · solve subprocess only",
              [(label, [(peaks[side][key] / 2**20, ("postflop-solver" if side == "old" else "Independent Rust")) for side in ("old", "new")]) for label, key in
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


    yield from localized_atlas(observations, summary)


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
