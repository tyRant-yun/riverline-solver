"""Small deterministic acceptance for the experiment boundary and local worker."""
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import time

ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('worker',ROOT/'scripts/solver-local-worker.py')
worker=importlib.util.module_from_spec(spec);spec.loader.exec_module(worker)
tag=sys.argv[1] if len(sys.argv)>1 else 'worker-check'
if not tag or any(c not in 'abcdefghijklmnopqrstuvwxyz0123456789-_' for c in tag):raise ValueError('invalid acceptance tag')
root=ROOT/'.artifacts/compute-routes'/tag
if root.exists():raise RuntimeError('acceptance root exists; retain evidence and use a new root')
root.mkdir(parents=True)
label_dir=Path(sys.argv[2]) if len(sys.argv)>2 else ROOT/'.artifacts/compute-routes/nn-v1'
input_path=label_dir/'labels/nn-river-b10-r0-bet50.input.json'
start=time.perf_counter();submitted=worker.submit(root,input_path);submit_ms=(time.perf_counter()-start)*1000
assert worker.submit(root,input_path)['jobId']==submitted['jobId']
finished=worker.work(root)
assert finished['state']=='qualified-result' and finished['qualityCentibb']<=.005
start=time.perf_counter();page=worker.page(root,finished['jobId'],0,0,5,[]);cold_page_ms=(time.perf_counter()-start)*1000
assert len(page['rows'])==5 and page['totalCombos']==12 and not page['cacheHit']
start=time.perf_counter();hot=worker.page(root,finished['jobId'],0,0,5,[]);hot_page_ms=(time.perf_counter()-start)*1000
assert hot['rows']==page['rows'] and hot['cacheHit']
facing=worker.page(root,finished['jobId'],1,0,4,[{'kind':'action','index':1}]);assert facing['actions']==['Fold','Call'] and len(facing['rows'])==4
try:worker.page(root,finished['jobId'],0,0,101,[]);raise AssertionError('oversized page accepted')
except ValueError as e:assert 'page bounds' in str(e)
# Cached page receipt protects small transported artifacts without re-reading the
# full native tree on every cache hit. The original native hash stays explicit.
p=root/finished['jobId'];rid=worker.sha(worker.packed({'player':0,'indices':list(range(5)),'path':[]}));cached=p/(rid+'.page.json');old=cached.read_bytes();cached.write_bytes(old+b' ')
try:worker.page(root,finished['jobId'],0,0,5,[]);raise AssertionError('tampered page accepted')
except ValueError as e:assert 'cached page identity mismatch' in str(e)
cached.write_bytes(old)
queued_input=root/'queued.input.json';data=json.loads(input_path.read_bytes());data['caseId']='queued-cancel-check';queued_input.write_bytes(worker.packed(data))
queued=worker.submit(root,queued_input);assert worker.cancel(root,queued['jobId'])['state']=='cancelled'
assert worker.work(root)['state']=='idle'
# A short cancellation during real full-range computation; no long solve.
wide=json.loads((ROOT/'.artifacts/performance100x/flop-convergence.json').read_bytes());wide['caseId']='running-cancel-check'
wide_path=root/'wide.input.json';wide_path.write_bytes(worker.packed(wide));running=worker.submit(root,wide_path)
child=subprocess.Popen([sys.executable,str(ROOT/'scripts/solver-local-worker.py'),'--root',str(root),'work'],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
deadline=time.perf_counter()+5
while time.perf_counter()<deadline:
    if worker.read(root/running['jobId']/'state.json')['state']=='running':break
    time.sleep(.01)
else:child.terminate();raise AssertionError('worker did not start')
worker.cancel(root,running['jobId']);stdout,stderr=child.communicate(timeout=10)
assert child.returncode==0,(stdout,stderr)
cancelled=worker.read(root/running['jobId']/'state.json');assert cancelled['state']=='cancelled'
try:worker.page(root,running['jobId'],0,0,1,[]);raise AssertionError('cancelled job published page')
except ValueError as e:assert 'no published result' in str(e)
seed=label_dir/'nn-river-b10-r0-bet50.seed.json';bad=root/'bad.seed.json';value=json.loads(seed.read_bytes());value['inputSha256']='0'*64;bad.write_bytes(worker.packed(value))
out=root/'bad-result.json';r=subprocess.run([str(worker.BINARY),str(input_path),str(out),'10',str(bad)],capture_output=True,text=True)
assert r.returncode and 'identity mismatch' in r.stderr and not out.exists()
value=json.loads(seed.read_bytes());value['nodes'][0]['probabilities'][0]=-.5;bad.write_bytes(worker.packed(value))
r=subprocess.run([str(worker.BINARY),str(input_path),str(out),'10',str(bad)],capture_output=True,text=True)
assert r.returncode and 'probability simplex' in r.stderr and not out.exists()
result={'schema':'compute-worker-acceptance/1','submitMs':submit_ms,'inputBytes':submitted['inputBytes'],'completed':finished,
        'coldPageMs':cold_page_ms,'coldPageBytes':page['transportBytes'],'cachedPageMs':hot_page_ms,'cancelled':cancelled['state'],
        'checks':['identity-idempotence','quality-status','root-page','non-root-page','page-bound','page-receipt','queued-cancel','running-cancel','no-cancelled-result','seed-input-rejection','seed-simplex-rejection']}
(root/'acceptance.json').write_bytes(worker.packed(result));print(json.dumps(result))
