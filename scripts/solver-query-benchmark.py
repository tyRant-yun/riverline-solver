"""Same immutable full-range solution, three serial paired measurements; no solving."""
import importlib.util,json,time,subprocess,statistics
from pathlib import Path
spec=importlib.util.spec_from_file_location('client',Path(__file__).with_name('solver-query-client.py'));client=importlib.util.module_from_spec(spec);spec.loader.exec_module(client)
root=Path(__file__).resolve().parents[1];art=root/'.artifacts/cpu-gpu/main.parallel.primary';out=root/'.artifacts/query-session';out.mkdir(exist_ok=True)
bin=root/'engines/postflop/target/release';query=json.loads((art/'page-request.json').read_text());query.pop('player');query.pop('indices')
results=[]
for trial in range(3):
    started=time.perf_counter()
    with client.QuerySession(bin/'query-session.exe') as session:
        opened=session.call('open',file=str(art/'solution.bin'),query=query)
        cold=session.call('node',path=[]);cold_time=time.perf_counter()-started
        n=cold['node'];counts=list(map(len,n['privateCards']));assert counts==[1176,1176]
        start=time.perf_counter();warm=session.call('node',path=[]);warm_time=time.perf_counter()-start
        assert warm==cold
        start=time.perf_counter();adj=session.call('node',path=[{'kind':'action','index':0}]);adj_time=time.perf_counter()-start
        assert session.call('node',path=[])==cold
        # Compare every old page numerical field to new full snapshot.
        start=time.perf_counter();returned=0;pages=0
        for player,count in enumerate(counts):
            for offset in range(0,count,100):
                req={**query,'player':player,'indices':list(range(offset,min(offset+100,count)))}
                (out/'request.json').write_text(json.dumps(req))
                subprocess.run([str(bin/'riverline-solver.exe'),'query-turn-page',str(art/'solution.bin'),str(out/'request.json'),str(out/'page.json')],check=True,capture_output=True)
                b=(out/'page.json').read_bytes();returned+=len(b);page=json.loads(b);pages+=1
                for row in page['rows']:
                    i=row['index']
                    for field,key in [('weight','weights'),('compatibleMass','compatibleWeights'),('equity','equity'),('ev','ev')]:assert row[field]==n[key][player][i],(field,i)
                    assert row['combo']==n['privateCards'][player][i]
                    if player==n['player']:
                        for field,key in [('strategy','strategy'),('actionEv','actionEv')]:assert row[field]==[n[key][a*count+i] for a in range(len(n['actions']))]
        old=time.perf_counter()-start
        results.append(dict(trial=trial,counts=counts,coldSeconds=cold_time,warmSeconds=warm_time,adjacentSeconds=adj_time,oldFullBothSeconds=old,coldSpeedup=old/cold_time,warmSpeedup=old/warm_time,oldProcesses=pages,newProcesses=1,oldFileReadBytes=2*opened['verifiedFileBytes']*pages,newFileReadBytes=2*opened['verifiedFileBytes'],oldReturnedBytes=returned,newReturnedBytes=len(json.dumps(cold).encode()),open=opened))
        print(json.dumps(results[-1]),flush=True)
(out/'benchmark.json').write_text(json.dumps(results,indent=2))
print('median cold speedup',statistics.median(r['coldSpeedup'] for r in results))
