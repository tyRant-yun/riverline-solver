"""Real riverline-engine/1 worker benchmark; isolated artifacts, no service."""
import ctypes as C
import hashlib
import json
import os
from pathlib import Path
import queue
import subprocess
import sys
import threading
import time

ROOT=Path(__file__).resolve().parents[1]
DIR=ROOT/'.artifacts/cpu-gpu';DIR.mkdir(parents=True,exist_ok=True)

def raw(v):return json.dumps(v,sort_keys=True,separators=(',',':')).encode()
def sha(b):return hashlib.sha256(b).hexdigest()
def file_sha(path):
    h=hashlib.sha256()
    with path.open('rb') as f:
        for b in iter(lambda:f.read(1024*1024),b''):h.update(b)
    return h.hexdigest()

def generate():
    old=ROOT/'.artifacts/performance100x'
    main=json.loads((old/'flop.json').read_bytes());main['limits'].update(maxIterations=5000,maxSeconds=120,targetExploitability=.5)
    main['caseId']='cpu-worker-full-flop-product-quality'
    compressed=json.loads((old/'compressed-proxy.json').read_bytes())
    manifest=json.loads((ROOT/'benchmarks/solver/flop-cases.json').read_bytes())
    small={**next(x for x in manifest['cases'] if x['caseId']=='F02-flop-bet'),'schemaVersion':6,'limits':{**manifest['limits'],'targetExploitability':.5}}
    for name,value in [('main',main),('compressed-pilot',compressed),('legacy-small',small)]:
        (DIR/(name+'.input.json')).write_bytes(raw(value));print(name,sha(raw(value)))

class Peak:
    def __init__(self,pid):
        self.peak=0;self.handle=None
        if os.name=='nt':
            self.kernel=C.WinDLL('kernel32');self.psapi=C.WinDLL('psapi')
            self.kernel.OpenProcess.argtypes=[C.c_uint,C.c_int,C.c_uint];self.kernel.OpenProcess.restype=C.c_void_p
            self.kernel.CloseHandle.argtypes=[C.c_void_p]
            self.psapi.GetProcessMemoryInfo.argtypes=[C.c_void_p,C.c_void_p,C.c_uint]
            self.handle=self.kernel.OpenProcess(0x410,0,pid)
    def sample(self):
        if not self.handle:return
        class Counters(C.Structure):_fields_=[('cb',C.c_uint),('faults',C.c_uint),('sizes',C.c_size_t*9)]
        data=Counters();data.cb=C.sizeof(data)
        if self.psapi.GetProcessMemoryInfo(self.handle,C.byref(data),C.sizeof(data)):self.peak=max(self.peak,int(data.sizes[0]))
    def close(self):
        if self.handle:self.kernel.CloseHandle(self.handle)

def run(mode,case,tag,cancel=False):
    binary=ROOT/'engines/postflop/target/release/riverline-solver.exe' if mode=='legacy' else DIR/mode/'release/riverline-solver.exe';input_path=DIR/(case+'.input.json');input_bytes=input_path.read_bytes();value=json.loads(input_bytes)
    out=DIR/f'{case}.{mode}.{tag}'
    if out.exists():raise RuntimeError('refusing overwrite; use a new tag')
    out.mkdir();(out/'input.json').write_bytes(input_bytes)
    version=value['schemaVersion'];command={6:'worker-flop-wide-page',8:'worker-general-postflop-page',9:'worker-compressed-postflop-page'}[version]
    threads=1 if mode in ['single','legacy'] else 16
    identity={'requestId':'cpu-benchmark','jobId':'cpu-benchmark','attempt':1,'specHash':sha(input_bytes)}
    events=[];lines=queue.Queue();started=time.perf_counter();cancel_at=None;sent_cancel=False
    with (out/'stderr.log').open('wb') as err:
        p=subprocess.Popen([str(binary),command,str(out)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=err,env={**os.environ,'RIVERLINE_SOLVER_THREADS':str(threads)})
        memory=Peak(p.pid)
        def drain():
            for line in p.stdout:lines.put(line)
            lines.put(None)
        reader=threading.Thread(target=drain,daemon=True);reader.start()
        def send(op):p.stdin.write(raw({'protocolVersion':'riverline-engine/1','operation':op,'identity':identity})+b'\n');p.stdin.flush()
        while True:
            memory.sample()
            if time.perf_counter()-started>value['limits']['maxSeconds']+30:p.kill();raise RuntimeError('outer deadline')
            if cancel_at and not sent_cancel and time.perf_counter()>=cancel_at:send('cancel');sent_cancel=True
            try:line=lines.get(timeout=.02)
            except queue.Empty:continue
            if line is None:break
            event=json.loads(line);events.append(event)
            if event['kind']=='hello':
                assert event['payload']['features']==['bincode'] and event['payload']['algorithmId']=='upstream-dcfr-gamma3-v1'
                if mode!='legacy':assert event['payload']['execution']['threads']==threads
                send('solve')
            if event['kind']=='started' and cancel:cancel_at=time.perf_counter()+.6
        p.wait(timeout=10);memory.sample();memory.close();p.stdin.close()
    wall=(time.perf_counter()-started)*1000;(out/'events.json').write_bytes(raw(events))
    result={'case':case,'mode':mode,'threads':threads,'inputSha256':sha(input_bytes),'binarySha256':file_sha(binary),'terminal':events[-1]['kind'],'workerWallMs':wall,'peakWorkingSetBytes':memory.peak}
    if cancel:
        assert result['terminal']=='cancelled' and not (out/'summary.json').exists() and not (out/'solution.bin').exists()
    elif result['terminal']=='completed':
        report=json.loads((out/'summary.json').read_bytes());assert report['input']==value
        if mode!='legacy':assert report['execution']['threads']==threads
        result.update(iterations=report['iterations'],qualityCentibb=report['exploitability'],qualityReached=report['exploitability']<=value['limits']['targetExploitability'],timingsMs=report.get('executionTimingsMs'))
        start=time.perf_counter();native_sha=file_sha(out/'solution.bin');result['nativeHashMs']=(time.perf_counter()-start)*1000
        count=min(5,len(value['ranges'][0]));request={'schemaVersion':version,'nativeSha256':native_sha,'inputSha256':identity['specHash'],'path':[],'maxMemoryBytes':value['limits']['maxMemoryBytes'],'player':0,'indices':list(range(count))}
        request_path=out/'page-request.json';request_path.write_bytes(raw(request));start=time.perf_counter()
        page_binary=DIR/'parallel/release/riverline-solver.exe' if mode=='legacy' else binary
        q=subprocess.run([str(page_binary),'query-turn-page',str(out/'solution.bin'),str(request_path),str(out/'page.json')],capture_output=True,text=True,timeout=30,env={**os.environ,'RIVERLINE_SOLVER_THREADS':str(threads)})
        if q.returncode:raise RuntimeError(q.stderr)
        result['coldPageMs']=(time.perf_counter()-start)*1000;result['toFirstPageMs']=wall+result['nativeHashMs']+result['coldPageMs']
        page=json.loads((out/'page.json').read_bytes());assert len(page['rows'])==count and page['node']['board']==value['board']
        result['nativeBytes']=(out/'solution.bin').stat().st_size;result['pageBytes']=(out/'page.json').stat().st_size
    (out/'benchmark.json').write_bytes(raw(result));print(json.dumps(result),flush=True)
    return result

if __name__=='__main__':
    if sys.argv[1]=='generate':generate()
    else:run(sys.argv[1],sys.argv[2],sys.argv[3],cancel=len(sys.argv)>4 and sys.argv[4]=='cancel')
