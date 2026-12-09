import importlib.util,json,hashlib,time,subprocess
from pathlib import Path
spec=importlib.util.spec_from_file_location('client',Path(__file__).with_name('solver-query-client.py'));m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
r=Path(__file__).resolve().parents[1];a=r/'.artifacts/cpu-gpu';native=r/'.artifacts/query-session/report-fixture.json.native.bin';inp=r/'.artifacts/query-session/report-fixture.input.json'
if not native.exists():
 value=json.loads((a/'gpu-turn-small.input.json').read_text());value['caseId']='query-report-checkdown';value['streetMenus']['turn']=[{'bet':'','raise':''}]*2
 inp.write_text(json.dumps(value,sort_keys=True,separators=(',',':')))
 subprocess.run([str(r/'engines/postflop/target/release/riverline-solver.exe'),'measure-general-postflop',str(inp),str(native).removesuffix('.native.bin')],check=True,capture_output=True)
q=dict(schemaVersion=8,nativeSha256=hashlib.sha256(native.read_bytes()).hexdigest(),inputSha256=hashlib.sha256(inp.read_bytes()).hexdigest(),path=[],maxMemoryBytes=2*1024**3)
with m.QuerySession(r/'engines/postflop/target/release/query-session.exe') as s:
 s.call('open',file=str(native),query=q)
 pending=[[]]
 while pending:
  path=pending.pop();n=s.call('node',path=path)['node']
  if n['kind']=='chance' and any(c['probability'] is not None for c in n['chanceCards']):break
  if n['kind']=='decision':
   for i in range(len(n['actions'])):pending.append(path+[dict(kind='action',index=i)])
 else:raise AssertionError('no chance')
 start=time.perf_counter();rows=[];offset=0
 while True:
  chunk=s.call('report',path=path,offset=offset,limit=4);rows.extend(chunk['rows']);offset=chunk['nextOffset']
  if chunk['complete']:break
 elapsed=time.perf_counter()-start
 assert len(rows)==len(n['chanceCards']) and len({x['key']['card'] for x in rows})==len(rows)
 assert abs(sum(x['probability'] for x in rows)-1)<1e-6
 for row in rows:
  child=s.call('node',path=path+[dict(kind='deal',card=row['key']['card'])])['node']
  for side in row['result']['sides']:
   p=side['player'];mass=sum(child['compatibleWeights'][p]);assert abs(mass-side['compatibleMass'])<1e-6
   for field,key in [('ev','ev'),('equity','equity')]:
    expected=sum(v*w for v,w in zip(child[key][p],child['compatibleWeights'][p]))/mass if mass else None
    assert expected==side[field],(expected,side[field])
 attribution=s.call('attribution',path=[],limit=4096)['attribution']
 assert attribution['exact'] and len(attribution['sides'])==2
 result=dict(attributionVisitedNodes=attribution['visitedNodes'],cards=len(rows),seconds=elapsed,path=path,allRowsMatchDirectQueries=True,probabilitySum=sum(x['probability'] for x in rows))
 (r/'.artifacts/query-session/report-check.json').write_text(json.dumps(result,indent=2));print(result)
