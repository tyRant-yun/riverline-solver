"""Single-worker local rehearsal for a remote compute service; no listener/cloud.

The product remains owner of real business jobs. This private experiment queue
binds input bytes, backend executable and final quality; no broker/framework.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT=Path(__file__).resolve().parents[1]
BINARY=ROOT/'.artifacts/performance100x/native/release/performance-probe.exe'
DEFAULT=ROOT/'.artifacts/compute-routes/worker-v1'

def packed(v): return json.dumps(v,sort_keys=True,separators=(',',':'),allow_nan=False).encode()
def sha(data): return hashlib.sha256(data).hexdigest()
def file_sha(path):
    h=hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda:stream.read(1024*1024),b''):h.update(block)
    return h.hexdigest()
def write(path,value):
    temp=path.with_suffix(path.suffix+'.tmp');temp.write_bytes(packed(value));os.replace(temp,path)
def read(path): return json.loads(path.read_bytes())
def directory(root,job):
    if len(job)!=64 or any(c not in '0123456789abcdef' for c in job):raise ValueError('invalid job identity')
    p=root/job
    if not p.is_dir():raise ValueError('unknown job')
    return p

def submit(root,input_path):
    raw=input_path.read_bytes()
    if len(raw)>1024*1024:raise ValueError('input exceeds 1MiB')
    value=json.loads(raw);limits=value['limits']
    if not math.isfinite(limits['targetExploitability']) or not 0<=limits['targetExploitability'] or not 0<limits['maxSeconds']<=120:raise ValueError('invalid prototype quality/time budget')
    raw=packed(value)
    identity={'schema':'solver-compute-task/1','inputSha256':sha(raw),'backendSha256':file_sha(BINARY),
              'backend':'dcfr-rayon-experiment/1','qualityTargetCentibb':limits['targetExploitability'],'inputSchema':value['schemaVersion']}
    job=sha(packed(identity));p=root/job
    if p.exists():
        state=read(p/'state.json')
        if state['identity']!=identity:raise ValueError('job identity collision')
        return state
    p.mkdir();(p/'input.json').write_bytes(raw)
    state={'jobId':job,'identity':identity,'state':'queued','createdNs':time.time_ns(),'inputBytes':len(raw)}
    write(p/'state.json',state);return state

def work(root,once=True):
    lock=root/'worker.lock'
    handle=os.open(lock,os.O_CREAT|os.O_EXCL|os.O_WRONLY)
    os.write(handle,str(os.getpid()).encode());os.close(handle)
    try:
        queued=sorted((read(p/'state.json') for p in root.iterdir() if p.is_dir() and (p/'state.json').exists()),key=lambda s:s['createdNs'])
        for state in queued:
            if state['state']!='queued':continue
            p=directory(root,state['jobId'])
            if (p/'cancel.request').exists():state['state']='cancelled';write(p/'state.json',state);continue
            identity=state['identity']
            if file_sha(BINARY)!=identity['backendSha256'] or file_sha(p/'input.json')!=identity['inputSha256']:
                state.update(state='failed',error='input/backend identity changed');write(p/'state.json',state);continue
            state.update(state='running',startedNs=time.time_ns());write(p/'state.json',state)
            start=time.perf_counter()
            with (p/'stderr.log').open('wb') as log:
                child=subprocess.Popen([str(BINARY),str(p/'input.json'),str(p/'result.json'),'10'],stdout=subprocess.DEVNULL,stderr=log,env={**os.environ,'RAYON_NUM_THREADS':'16'})
                budget=read(p/'input.json')['limits']['maxSeconds']+30
                timed_out=False
                while child.poll() is None:
                    if (p/'cancel.request').exists():child.terminate();break
                    if time.perf_counter()-start>budget:timed_out=True;child.terminate();break
                    time.sleep(.01)
                child.wait(timeout=10)
            state.update(wallMs=(time.perf_counter()-start)*1000,finishedNs=time.time_ns())
            if (p/'cancel.request').exists():state['state']='cancelled'
            elif timed_out:state.update(state='failed',error='outer time budget')
            elif child.returncode:state.update(state='failed',error=f'backend exit {child.returncode}')
            else:
                result=read(p/'result.json');native=p/'result.json.native';check=time.perf_counter();native_sha=file_sha(native)
                state.update(state='qualified-result' if result['qualityReached'] else 'research-result',iterations=result['iterations'],qualityCentibb=result['exploitability'],
                             nativeSha256=native_sha,nativeBytes=native.stat().st_size,nativeIdentityMs=(time.perf_counter()-check)*1000,
                             phasesMs=result['phasesMs'],peakWorkingSetBytes=result['peakWorkingSetBytes'])
            write(p/'state.json',state)
            if once:return state
        return {'state':'idle'}
    finally:lock.unlink()

def cancel(root,job):
    p=directory(root,job);state=read(p/'state.json')
    if state['state'] in ['queued','running']:
        (p/'cancel.request').write_text('cancel')
        if state['state']=='queued':state['state']='cancelled';write(p/'state.json',state)
    return state

def page(root,job,player,offset,limit,path):
    p=directory(root,job);state=read(p/'state.json')
    if state['state'] not in ['qualified-result','research-result']:raise ValueError('job has no published result')
    if player not in [0,1] or offset<0 or not 1<=limit<=100:raise ValueError('invalid page bounds')
    request={'player':player,'indices':list(range(offset,offset+limit)),'path':path}
    rid=sha(packed(request));out=p/(rid+'.page.json')
    receipt=p/(rid+'.page-receipt.json')
    if out.exists():
        expected={'nativeSha256':state['nativeSha256'],'requestSha256':rid,'pageSha256':file_sha(out)}
        if not receipt.exists() or read(receipt)!=expected:raise ValueError('cached page identity mismatch')
        return {**read(out),'cacheHit':True,'transportBytes':out.stat().st_size}
    start=time.perf_counter()
    if file_sha(BINARY)!=state['identity']['backendSha256'] or file_sha(p/'result.json.native')!=state['nativeSha256']:raise ValueError('backend/native identity mismatch')
    inp=p/(rid+'.page-request.json');inp.write_bytes(packed(request))
    r=subprocess.run([str(BINARY),'page',str(p/'result.json.native'),str(inp),str(out)],capture_output=True,text=True,timeout=30)
    if r.returncode:raise ValueError(r.stderr[-500:])
    write(receipt,{'nativeSha256':state['nativeSha256'],'requestSha256':rid,'pageSha256':file_sha(out)})
    return {**read(out),'cacheHit':False,'wallMs':(time.perf_counter()-start)*1000,'transportBytes':out.stat().st_size}

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--root',type=Path,default=DEFAULT)
    sub=parser.add_subparsers(dest='command',required=True)
    s=sub.add_parser('submit');s.add_argument('input',type=Path)
    sub.add_parser('work')
    for name in ['status','cancel']:
        s=sub.add_parser(name);s.add_argument('job')
    s=sub.add_parser('page');s.add_argument('job');s.add_argument('--player',type=int,default=0);s.add_argument('--offset',type=int,default=0);s.add_argument('--limit',type=int,default=10);s.add_argument('--path',default='[]')
    args=parser.parse_args();root=args.root.resolve()
    if not root.is_relative_to((ROOT/'.artifacts').resolve()):raise ValueError('prototype root must stay under this source .artifacts')
    root.mkdir(parents=True,exist_ok=True)
    if args.command=='submit':result=submit(root,args.input)
    elif args.command=='work':result=work(root)
    elif args.command=='cancel':result=cancel(root,args.job)
    elif args.command=='status':result=read(directory(root,args.job)/'state.json')
    else:result=page(root,args.job,args.player,args.offset,args.limit,json.loads(args.path))
    print(json.dumps(result,allow_nan=False))
