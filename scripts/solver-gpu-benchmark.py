"""Freeze actual holdem GPU/CPU comparisons and charge cold process costs."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import threading
import importlib.util
ROOT=Path(__file__).resolve().parents[1];DIR=ROOT/'.artifacts/cpu-gpu';DECK=[r+s for r in '23456789TJQKA' for s in 'cdhs']
spec=importlib.util.spec_from_file_location('cpu_benchmark',ROOT/'scripts/solver-cpu-worker-benchmark.py');cpu=importlib.util.module_from_spec(spec);spec.loader.exec_module(cpu)

def generate():
    def menu(bet):return [{'bet':bet,'raise':''},{'bet':'','raise':''}]
    def full(board):
        c=[x for x in DECK if x not in board];return {b+a:1. for i,a in enumerate(c) for b in c[i+1:]}
    limits={'maxIterations':3000,'targetExploitability':.5,'maxMemoryBytes':2147483648,'maxSeconds':30}
    wide_board=['2c','7d','Jh','9s','4c'];r=full(wide_board)
    wide={'schemaVersion':8,'caseId':'gpu-full-river-multi','board':wide_board,'pot':200,'stack':2000,'ranges':[r,r],
          'streetMenus':{'flop':menu(''),'turn':menu(''),'river':menu('50%,100%,200%')},'limits':limits,'locks':[]}
    turn_board=['2c','7d','Jh','9s'];r=full(turn_board);items=list(r.items());ranges=[dict(items[:128]),dict(items[400:528])]
    turn={**wide,'caseId':'gpu-turn-128-future-bet','board':turn_board,'ranges':ranges,'streetMenus':{'flop':menu(''),'turn':menu('50%'),'river':menu('50%')}}
    small={**turn,'caseId':'gpu-turn-small-independent','ranges':[{'AcAd':.7,'5c4c':.3},{'KhKd':1.,'8c8d':.4}]}
    multi={**wide,'caseId':'gpu-river-multi-independent','ranges':[{'AcAd':1.,'QcQd':.5},{'KhKd':1.}]}
    full_turn={**turn,'caseId':'gpu-turn-full-1128','ranges':[r,r]}
    pilot={**full_turn,'limits':{**limits,'maxIterations':10}}
    full_multi={**full_turn,'caseId':'gpu-turn-full-multi','streetMenus':{'flop':menu(''),'turn':menu('50%'),'river':menu('50%,100%,200%')}}
    for name,x in [('gpu-river-wide',wide),('gpu-river-multi-control',multi),('gpu-turn-small',small),('gpu-turn-128',turn),('gpu-turn-full-pilot',pilot),('gpu-turn-full',full_turn),('gpu-turn-full-multi',full_multi)]:
        (DIR/(name+'.input.json')).write_text(json.dumps(x,sort_keys=True,separators=(',',':')));print(name)

def run(case,backend,tag):
    out=DIR/f'{case}.{backend}.{tag}.json';inp=DIR/(case+'.input.json')
    if out.exists():raise RuntimeError('fresh tag required')
    if backend=='gpu':cmd=[str(ROOT/'.artifacts/solver/oracle-venv/Scripts/python.exe'),'scripts/solver-gpu-dcfr.py','solve',str(inp),str(out)]
    else:cmd=[str(DIR/backend/'release/riverline-solver.exe'),'measure-general-postflop',str(inp),str(out)]
    start=time.perf_counter();process=subprocess.Popen(cmd,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,env={**os.environ,'RIVERLINE_SOLVER_THREADS':'16' if backend=='parallel' else '1'});memory=cpu.Peak(process.pid);received={}
    def drain():received['streams']=process.communicate()
    thread=threading.Thread(target=drain,daemon=True);thread.start()
    while thread.is_alive():
        memory.sample();thread.join(.005)
        if time.perf_counter()-start>65:process.kill();thread.join(10);raise RuntimeError('outer process deadline')
    memory.sample();memory.close();wall=(time.perf_counter()-start)*1000;stdout,stderr=received['streams']
    (Path(str(out)+'.log')).write_text(stdout+stderr)
    if process.returncode:raise RuntimeError(f'backend exit{process.returncode}: {stderr[-1000:]}')
    result=json.loads(out.read_bytes())
    summary={'case':case,'backend':backend,'coldProcessWallMs':wall,'peakMainProcessWorkingSetBytes':memory.peak,'iterations':result['iterations'],'qualityCentibb':result.get('independentHalfNashConvCentibb',result.get('exploitability')),
             'qualityReached':result.get('qualityReached',result.get('stopReason')=='quality-target'),'solverElapsedMs':result.get('wallMs',result.get('elapsedMs'))}
    if backend=='gpu':
        summary.update(phasesMs=result['phasesMs'],gpuBufferBytes=result['allocatedGpuBytes'],cudaFreeMemoryDeltaBytes=result['cudaFreeMemoryDeltaBytes'])
        child_peak=max(result.get('rankerPeakWorkingSetBytes')or 0,result.get('checkerPeakWorkingSetBytes')or 0);summary['peakLaunchProcessWorkingSetBytes']=memory.peak;summary['peakMainProcessWorkingSetBytes']=result.get('peakHostWorkingSetBytes');summary['peakAllProcessesUpperBoundBytes']=(result.get('peakHostWorkingSetBytes')or 0)+memory.peak+child_peak
        page=Path(str(out)+'.page.json');limit=min(5,len(result['input']['ranges'][0]));start=time.perf_counter()
        q=subprocess.run([str(ROOT/'.artifacts/solver/oracle-venv/Scripts/python.exe'),'scripts/solver-gpu-dcfr.py','query',str(out)+'.npz',str(page),'--limit',str(limit)],capture_output=True,text=True,timeout=30)
        if q.returncode:raise RuntimeError(q.stderr)
        summary.update(coldPageProcessMs=(time.perf_counter()-start)*1000,pageBytes=page.stat().st_size)
    Path(str(out)+'.benchmark.json').write_text(json.dumps(summary));print(json.dumps(summary),flush=True)

if __name__=='__main__':
    if sys.argv[1]=='generate':generate()
    else:run(*sys.argv[1:])
