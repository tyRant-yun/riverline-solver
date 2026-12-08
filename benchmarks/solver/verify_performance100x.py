"""Independent exact runout enumeration + normal-form LP/BR on frozen control.

Uses the existing independent oracle, not the upstream hand evaluator or
upstream-reported exploitability as ground truth.
"""
import json
import sys
from pathlib import Path
from verify_flop import verify_small

manifest = json.loads(Path('benchmarks/solver/flop-cases.json').read_text())
control = next(c for c in manifest['cases'] if c['caseId'] == 'F02-flop-bet')
for path in sys.argv[1:]:
    report = json.loads(Path(path).read_text())
    actual = dict(report['input']); actual.pop('limits')
    assert actual == control, 'wrong control game'
    assert report['qualityReached'], 'control did not reach the frozen target'
    root = report['root']
    response = next(n for n in report['sampleNodes']
                    if n['path'] == [{'kind': 'action', 'index': 1}])
    independent = {**report, 'sampleNodes': [root, response]}
    result = verify_small(independent, manifest['thresholds'])
    print(json.dumps({'path': path, 'backend': report['backend'], **result}))
