"""Independent numeric and artifact/cancellation acceptance for GPU backend."""
import importlib.util
import itertools
import json
from pathlib import Path
import queue
import random
import shutil
import subprocess
import sys
import threading
import numpy as np
ROOT=Path(__file__).resolve().parents[1];DIR=ROOT/'.artifacts/cpu-gpu'
sys.path.insert(0,str(ROOT/'scripts'));spec=importlib.util.spec_from_file_location('gpu',ROOT/'scripts/solver-gpu-dcfr.py');gpu=importlib.util.module_from_spec(spec);spec.loader.exec_module(gpu)
tag=sys.argv[1] if len(sys.argv)>1 else 'gpu-check'
if any(c not in 'abcdefghijklmnopqrstuvwxyz0123456789-_' for c in tag):raise ValueError('invalid tag')
out=DIR/tag
if out.exists():raise RuntimeError('fresh acceptance tag required')
out.mkdir();rng=random.Random(20261209)
boards=[['Ac','Kc','Qc','Jc','Tc'],['As','Ah','Ad','Ac','2c'],['Kh','Kd','Kc','2h','2d']]+[rng.sample(gpu.DECK,5) for _ in range(45)]
hands=[''.join(rng.sample(gpu.DECK,2)) for _ in range(40)];request={'boards':boards,'hands':[hands,hands[::-1]]}
rank_binary=DIR/'single/release/gpu-ranks.exe';r=subprocess.run([str(rank_binary)],input=json.dumps(request).encode(),capture_output=True)
assert r.returncode==0,r.stderr;got=json.loads(r.stdout)['ranks'];checked=0
for p in range(2):
    for b,board in enumerate(boards):
        for i,hand in enumerate(request['hands'][p]):
            hole=[hand[:2],hand[2:]];score=0
            if not set(hole)&set(board):
                rank=max(gpu.rank5(c) for c in itertools.combinations(board+hole,5))
                for d in list(rank)+[0]*(6-len(rank)):score=score*15+d
            assert score==got[p][b][i],(p,b,hand,score,got[p][b][i]);checked+=1
# Full physical enumeration on the frozen128 turn input, not just random cards.
value=json.loads((DIR/'gpu-turn-128.input.json').read_bytes());fast=gpu.plan(value);reference=gpu.plan(value,rank_backend='python')
assert all(np.array_equal(a,b) for a,b in zip(fast['ranks'],reference['ranks']))
checks=['3840-physical-ranks','12288-turn-physical-ranks'];comparisons=[]
for case,variant in [('gpu-river-multi-control','pilot'),('gpu-turn-small','prefix-corrected'),('gpu-turn-128','prefix-corrected'),('gpu-turn-full','prefix-vectorized')]:
    result_path=DIR/(case+'.gpu.'+variant+'.json');result=json.loads(result_path.read_bytes());p=gpu.plan(result['input']);a=np.load(str(result_path)+'.npz')
    receipt=gpu.native_independent(result['input'],p,a['p0'],a['p1']);assert abs(receipt['halfNashConvCentibb']-result['independentHalfNashConvCentibb'])<.001
    assert result['qualityReached'] and receipt['halfNashConvCentibb']<=.5
    for player in [0,1]:
        n=p['n'+str(player)];P=a['p'+str(player)];L=p['L'+str(player)];actions=p['K']+1 if player==0 else 2
        assert np.isfinite(P).all() and np.min(P)>=0 and np.max(P)<=1
        local=P[:L].reshape(-1,actions,n);assert np.max(abs(local.sum(1)-1))<1e-5
        if p['turn']:assert np.max(abs(P[L:].reshape(2,n).sum(0)-1))<1e-5
    cpu=json.loads((DIR/(case+'.single.'+('product' if case=='gpu-turn-full' else 'pilot')+'.json')).read_bytes())
    assert abs(receipt['centeredRootEvCentibb'][0]-cpu['centeredRootEv'][0])<=receipt['halfNashConvCentibb']+cpu['exploitability']+.001
    comparisons.append({'case':case,'qualityCentibb':receipt['halfNashConvCentibb'],'rootEvDifferenceCentibb':abs(receipt['centeredRootEvCentibb'][0]-cpu['centeredRootEv'][0])})
checks+=['gpu-policy-simplex','projected-upstream-br','cpu-root-value-bound']
final_path=DIR/'gpu-turn-full-multi.gpu.final-identity.json';final=json.loads(final_path.read_bytes());p=gpu.plan(final['input']);a=np.load(str(final_path)+'.npz');dense,ev=gpu.independent(final['input'],p,a['p0'],a['p1'])
assert abs(dense-final['independentHalfNashConvCentibb'])<.001 and abs(ev-final['centeredRootEvCentibb'])<.001
checks.append('full-multi-independent-f64-dense-br')
gpu.query(Path(str(final_path)+'.npz'),out/'root.page.json',0,-1,0,0,5);page=json.loads((out/'root.page.json').read_bytes());assert page['identityVerified'] and all(r['reachStatus']=='available' for r in page['rows'])
gpu.query(Path(str(final_path)+'.npz'),out/'river.page.json',0,0,0,0,2);page=json.loads((out/'river.page.json').read_bytes());assert all(r['strategy'] is None and r['cfvCentibb'] is None for r in page['rows'])
artifact=out/'bad.json.npz';data=bytearray(Path(str(final_path)+'.npz').read_bytes());data[-1]^=1;artifact.write_bytes(data);(out/'bad.json').write_bytes(final_path.read_bytes())
try:gpu.query(artifact,out/'must-not-exist.json',0,-1,0,0,1);raise AssertionError('bad artifact accepted')
except ValueError as e:assert 'identity mismatch' in str(e)
try:gpu.query(Path(str(final_path)+'.npz'),out/'oversized.json',0,-1,0,0,101);raise AssertionError('page bound ignored')
except ValueError:pass
bad={**final['input'],'board':final['input']['board'][:3]}
try:gpu.plan(bad,prepare=False);raise AssertionError('flop silently accepted')
except ValueError as e:assert 'uncovered' in str(e)
checks+=['cold-root-page','blocked-private-null','artifact-identity-rejection','page-bound','unsupported-flop']
# Cooperative cancellation after actual device allocation, including Windows
# venv launcher behavior: request the real solver to stop, do not kill a shim.
cancel_input={**final['input'],'limits':{**final['input']['limits'],'maxIterations':100000,'targetExploitability':1e-10}}
(out/'cancel.input.json').write_text(json.dumps(cancel_input));flag=out/'cancel.flag';cancel_output=out/'cancel.result.json';messages=queue.Queue()
process=subprocess.Popen([sys.executable,str(ROOT/'scripts/solver-gpu-dcfr.py'),'solve',str(out/'cancel.input.json'),str(cancel_output),'--cancel-file',str(flag)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
def drain():
    for line in process.stderr:messages.put(line)
thread=threading.Thread(target=drain,daemon=True);thread.start();line=messages.get(timeout=8);ready=json.loads(line);assert ready['phase']=='gpu-ready';flag.write_text('cancel')
process.wait(timeout=10);thread.join(2);assert process.returncode!=0 and not cancel_output.exists() and not Path(str(cancel_output)+'.npz').exists();checks.append('cancel-after-device-ready-no-artifact')
receipt={'schema':'gpu-dcfr-acceptance/1','randomRanks':checked,'frozenTurnRanks':sum(x.size for x in fast['ranks']),'comparisons':comparisons,'fullMultiDenseHalfNashConvCentibb':dense,'checks':checks}
(out/'acceptance.json').write_text(json.dumps(receipt));print(json.dumps(receipt))
