"""Replay the paired timing figure, without rerunning a solver."""
from pathlib import Path
import csv
import statistics
import sys

root = Path(__file__).resolve().parent
with (root / "results/wide-turn-audit-pairs.csv").open(newline="", encoding="utf-8") as source:
    data = list(csv.DictReader(source))
items = []
for phase, label in [("M14", "Two-pass showdown sweep"), ("M15", "Shared best-response traversal")]:
    rows = [r for r in data if r["phase"] == phase]
    if [int(r["pair"]) for r in rows] != list(range(1, 7)):
        raise ValueError("Expected six ordered timings per phase")
    ratios = [float(r["candidate_ms"]) / float(r["baseline_ms"]) for r in rows]
    items.append((phase, label, ratios, statistics.median(ratios)))
svg = ['<svg xmlns="http://www.w3.org/2000/svg" width="800" height="250" viewBox="0 0 800 250" role="img" aria-labelledby="title desc">',
       '<title id="title">Frozen-policy wide-turn audit timing</title>',
       '<desc id="desc">Paired candidate and baseline timing ratios for two audit experiments; lower is better.</desc>',
       '<style>text{font-family:system-ui,sans-serif;fill:#183a35} .small{font-size:13px} .axis{stroke:#aab9b5}</style>',
       '<rect width="800" height="250" fill="#f7f8f4"/>',
       '<text x="24" y="35" font-size="24" font-weight="650">Wide-turn audit: time relative to its own baseline</text>']
for mark in range(0, 101, 25):
    x = 330 + 4 * mark
    svg.append(f'<line x1="{x}" x2="{x}" y1="60" y2="201" class="axis" stroke-dasharray="2 4"/>')
    svg.append(f'<text x="{x}" y="218" text-anchor="middle" class="small">{mark}%</text>')
for i, (phase, label, ratios, med) in enumerate(items):
    y = 101 + 66 * i
    svg.append(f'<text x="24" y="{y}" font-size="16">{phase} · {label}</text>')
    svg.append(f'<rect x="330" y="{y-17}" width="{400*med:.2f}" height="16" rx="3" fill="#347b6d"/>')
    svg.append(f'<text x="{330+400*med+12:.2f}" y="{y-4}" class="small">{med:.1%} median</text>')
    for j, v in enumerate(ratios):
        svg.append(f'<circle cx="{330+400*v:.2f}" cy="{y+7+(j%2)*4}" r="3" fill="#a94f27"/>')
svg.append('<text x="24" y="239" class="small">Six paired timings per phase · not end-to-end solve time · input weights are not distributed</text>')
svg.append('</svg>')
expected = '\n'.join(svg) + '\n'
target = root / 'figures/wide-turn-audit-pairs.svg'
if '--check' in sys.argv:
    if target.read_bytes() != expected.encode('utf-8'):
        raise SystemExit(f'Figure is stale: {target}')
else:
    target.write_bytes(expected.encode('utf-8'))
