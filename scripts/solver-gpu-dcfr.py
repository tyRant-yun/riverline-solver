"""Full GPU alternating DCFR for declared real-hold'em river/turn subtrees.

No toolkit, NN, synthetic terminal utilities or CPU fallback. Physical hand
ranks/preparation and final independent BR run on CPU and are charged to wall
time. All iterative reach, terminal CFV, regret and strategy work runs on CUDA.
"""
import os
os.environ['OPENBLAS_NUM_THREADS']='1'
os.environ['OMP_NUM_THREADS']='1'
import argparse
import ctypes as C
import hashlib
import itertools
import json
from pathlib import Path
import sys
import subprocess
import struct
import time
import numpy as np
from solver_gpu.kernels import compile_kernels,PARAMS
from solver_gpu.driver import Device
from solver_gpu.prefix import prepare as prepare_prefix,NAMES as PREFIX_NAMES
from solver_gpu.resources import peak_working_set
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'benchmarks/solver'))
from physical_cards import rank5

DECK=[r+s for r in '23456789TJQKA' for s in 'cdhs']
BACKEND='riverline-gpu-dcfr-weighted-average/1'

def parse_sizes(text,pot):
    result=[]
    for word in text.split(','):
        word=word.strip()
        if not word:continue
        if word.endswith('%'):value=float(word[:-1])*pot/100
        elif word.endswith('c'):value=float(word[:-1])
        else:raise ValueError('uncovered: only explicit additive/percentage bets, no raises/all-in syntax')
        if not np.isfinite(value) or value<1 or abs(value-round(value))>1e-8:raise ValueError('uncovered: non-integer/invalid bet')
        result.append(int(round(value)))
    if not 1<=len(result)<=3 or result!=sorted(set(result)):raise ValueError('uncovered: requires1..3 ascending distinct river bets')
    return result

def plan(value,prepare=True,rank_backend='rust'):
    if not isinstance(value,dict):raise ValueError('invalid GPU input object')
    version=value.get('schemaVersion');common={'schemaVersion','caseId','board','pot','stack','ranges','limits','locks'}
    extras={1:{'sizes'},3:{'turnBets','riverBets'},4:{'turnBets','riverBets'},8:{'streetMenus'}}
    if type(version) is not int or version not in extras or set(value)-common-extras[version]:raise ValueError('uncovered GPU input fields/model')
    if not isinstance(value.get('board'),list) or not isinstance(value.get('ranges'),list) or len(value['ranges'])!=2 or not all(isinstance(r,dict) for r in value['ranges']) or not isinstance(value.get('locks',[]),list):raise ValueError('invalid GPU board/range/lock types')
    if value.get('locks') or len(value['board']) not in [4,5] or len(set(value['board']))!=len(value['board']) or any(c not in DECK for c in value['board']):raise ValueError('uncovered: legal unlocked river/turn only')
    turn=len(value['board'])==4;version=value['schemaVersion'];pot=value['pot'];stack=value['stack']
    if type(pot) is not int or type(stack) is not int or pot<=0 or stack<=0:raise ValueError('invalid money')
    if version==1 and not turn:
        if value['sizes'][0][1] or value['sizes'][1]!=['','']:raise ValueError('uncovered: no IP lead or raises')
        turnbet=0;river_menu=value['sizes'][0][0];fixed=None
    elif version in [3,4] and turn:
        if value['turnBets'][1] or value['riverBets'][1]:raise ValueError('uncovered: no IP lead')
        turnbet=value['turnBets'][0];fixed=value['riverBets'][0];river_menu=None
    elif version==8:
        menus=value['streetMenus']
        for street in (['turn','river'] if turn else ['river']):
            if any(m['raise'] for m in menus[street]) or menus[street][1]['bet']:raise ValueError('uncovered: no raises/IP lead')
        river_menu=menus['river'][0]['bet'];fixed=None
        sizes=parse_sizes(menus['turn'][0]['bet'],pot) if turn else [0]
        if len(sizes)!=1:raise ValueError('uncovered: one turn bet only')
        turnbet=sizes[0]
    else:raise ValueError('uncovered: supported schemas1 river,3/4 turn,8 river/turn only')
    if turn and not 0<turnbet<stack:raise ValueError('uncovered: turn requires one non-all-in OOP bet')
    groups=2 if turn else 1
    branch_bets=[parse_sizes(river_menu,pot+2*b*turnbet) if fixed is None else [fixed] for b in range(groups)]
    if any(any(not 0<x<=stack-b*turnbet for x in sizes) for b,sizes in enumerate(branch_bets)):raise ValueError('uncovered: future bet outside effective stack, no clamping')
    hands=[];weights=[];masks=[]
    for source in value['ranges']:
        parsed={}
        for combo,weight in source.items():
            if len(combo)!=4 or combo[:2] not in DECK or combo[2:] not in DECK or type(weight) not in [int,float] or not np.isfinite(weight) or not 0<=weight<=1:raise ValueError('invalid range')
            ids=tuple(sorted([DECK.index(combo[:2]),DECK.index(combo[2:])]))
            if ids[0]==ids[1] or any(DECK[i] in value['board'] for i in ids) or ids in parsed:raise ValueError('range blocks board/repeats physical combo')
            parsed[ids]=weight
        positive=sorted((ids,w) for ids,w in parsed.items() if w>0)
        if not 1<=len(positive)<=1128:raise ValueError('uncovered:1..1128 positive combinations/player')
        hands.append([DECK[ids[1]]+DECK[ids[0]] for ids,_ in positive]);weights.append(np.array([w for _,w in positive],dtype=np.float32));masks.append(np.array([(1<<ids[0])|(1<<ids[1]) for ids,_ in positive],dtype=np.uint64))
    compatible=(masks[0][:,None]&masks[1][None,:])==0
    z=float(np.sum(weights[0].astype(float)[:,None]*weights[1].astype(float)[None,:]*compatible))
    if z<=0:raise ValueError('zero disjoint range mass')
    rivers=[c for c in DECK if c not in value['board']] if turn else [None]
    B=len(rivers);K=len(branch_bets[0]);G=B*groups;n0,n1=map(len,hands)
    result=dict(turn=turn,n0=n0,n1=n1,B=B,K=K,G=G,L0=G*(K+1)*n0,L1=G*K*2*n1,hands=hands,weights=weights,masks=masks,z=z,
                rivers=rivers,river_masks=np.array([0 if r is None else 1<<DECK.index(r) for r in rivers],dtype=np.uint64),
                half=np.array([pot/2+b*turnbet for b in range(groups) for _ in rivers],dtype=np.float32),
                bets=np.array([branch_bets[b] for b in range(groups) for _ in rivers],dtype=np.float32),root_half=pot/2)
    if prepare:
        if rank_backend=='rust':
            binary=Path(__file__).resolve().parents[1]/'.artifacts/cpu-gpu/single/release/gpu-ranks.exe'
            request={'boards':[value['board']+([r] if r else []) for r in rivers],'hands':hands}
            call=subprocess.run([str(binary)],input=json.dumps(request).encode(),capture_output=True,timeout=10)
            if call.returncode:raise RuntimeError(call.stderr.decode())
            received=json.loads(call.stdout);result['ranks']=[np.asarray(r,np.uint32) for r in received['ranks']];result['rankerPeakWorkingSetBytes']=received.get('peakWorkingSetBytes')
            return result
        ranks=[np.zeros((B,n),np.uint32) for n in [n0,n1]]
        for r,river in enumerate(rivers):
            board=value['board']+([river] if river else []);cache={}
            for player in range(2):
                for i,hand in enumerate(hands[player]):
                    hole=[hand[:2],hand[2:]]
                    if any(c in board for c in hole):continue
                    if hand not in cache:
                        rank=max(rank5(c) for c in itertools.combinations(board+hole,5));digits=list(rank)+[0]*(6-len(rank));score=0
                        for d in digits:score=score*15+d
                        cache[hand]=score
                    ranks[player][r,i]=cache[hand]
        result['ranks']=ranks
    return result

def independent(value,p,P0,P1):
    """CPU float64 physical-card BR, independent of generated CUDA kernels."""
    n0,n1,B,K,G=p['n0'],p['n1'],p['B'],p['K'],p['G'];w0,w1=[w.astype(float) for w in p['weights']]
    x=P0[:p['L0']].reshape(G,K+1,n0).astype(float);y=P1[:p['L1']].reshape(G,K,2,n1).astype(float)
    xt=P0[p['L0']:].reshape(2,n0).astype(float) if p['turn'] else np.ones((2,n0))
    yt=P1[p['L1']:].reshape(2,n1).astype(float) if p['turn'] else np.ones((2,n1))
    best0=np.zeros((2,n0));current0=np.zeros((2,n0));best1=np.zeros((2,n1));comp_root=(p['masks'][0][:,None]&p['masks'][1][None,:])==0
    for g in range(G):
        b=g//B;r=g%B;valid0=(p['masks'][0]&p['river_masks'][r])==0;valid1=(p['masks'][1]&p['river_masks'][r])==0
        comp=comp_root&valid0[:,None]&valid1[None,:]
        signed=((p['ranks'][0][r,:,None]>p['ranks'][1][r,None,:]).astype(float)-(p['ranks'][0][r,:,None]<p['ranks'][1][r,None,:]).astype(float))*comp
        q1=w1*(yt[1] if b else 1)/(44 if p['turn'] else 1)/p['z'];half=float(p['half'][g])
        values=[signed@q1*half]
        for k,bet in enumerate(p['bets'][g]):values.append(comp@(q1*(1-y[g,k,1]))*half+signed@(q1*y[g,k,1])*(half+float(bet)))
        values=np.array(values);best0[b]+=values.max(0);current0[b]+=(values*x[g]).sum(0)
        q0=w0*(xt[b] if p['turn'] else 1)/(44 if p['turn'] else 1)/p['z'];v1=-(signed.T@(q0*x[g,0]))*half
        for k,bet in enumerate(p['bets'][g]):
            fold=-(comp.T@(q0*x[g,k+1]))*half;call=-(signed.T@(q0*x[g,k+1]))*(half+float(bet));v1+=np.maximum(fold,call)
        best1[b]+=v1
    if p['turn']:
        root_fold0=comp_root@(w1*(1-yt[1]))*p['root_half']/p['z'];root_fold1=-(comp_root.T@(w0*xt[1]))*p['root_half']/p['z']
        br0=np.sum(w0*np.maximum(best0[0],best0[1]+root_fold0));br1=np.sum(w1*(best1[0]+np.maximum(best1[1],root_fold1)))
        current=float(np.sum(w0*(xt[0]*current0[0]+xt[1]*(current0[1]+root_fold0))))
    else:br0=np.sum(w0*best0[0]);br1=np.sum(w1*best1[0]);current=float(np.sum(w0*current0[0]))
    return max(0,float((br0+br1)/2)),current

def native_independent(value,p,P0,P1):
    binary=Path(__file__).resolve().parents[1]/'.artifacts/cpu-gpu/single/release/gpu-verify.exe'
    header={'input':value,'hands':p['hands'],'rivers':p['rivers'],'turn':p['turn'],'sizes':p['K'],'groups':p['G']}
    payload=json.dumps(header).encode()+b'\n'+b''.join(struct.pack('<I',a.size)+a.astype('<f4').tobytes() for a in [P0,P1])
    r=subprocess.run([str(binary)],input=payload,capture_output=True,timeout=30)
    if r.returncode:raise ValueError(r.stderr.decode())
    result=json.loads(r.stdout)
    return result

def solve(input_path,output,check_interval,checker,terminal,cancel_file):
    if output.exists() or Path(str(output)+'.npz').exists():raise ValueError('refusing overwrite')
    if cancel_file and cancel_file.exists():raise RuntimeError('cancelled')
    all_start=time.perf_counter();raw=input_path.read_bytes();value=json.loads(raw);limits=value['limits'];start=time.perf_counter();p=plan(value);prepare_ms=(time.perf_counter()-start)*1000
    if check_interval<1 or not 0<limits['maxSeconds']<=600 or not 0<limits['maxIterations']<=100000 or not np.isfinite(limits['targetExploitability']) or limits['targetExploitability']<0:raise ValueError('invalid limits')
    start=time.perf_counter();prefix=terminal=='prefix';prefix_data=prepare_prefix(p) if prefix else {};prefix_prepare_ms=(time.perf_counter()-start)*1000
    if cancel_file and cancel_file.exists():raise RuntimeError('cancelled')
    start=time.perf_counter();ptx=compile_kernels(p['n0'],p['n1'],p['B'],p['K'],p['turn'],prefix);device=Device(ptx);init_ms=(time.perf_counter()-start)*1000
    n0,n1,B,K,G=[p[k] for k in ['n0','n1','B','K','G']];N0=p['L0']+(2*n0 if p['turn'] else 0);N1=p['L1']+(2*n1 if p['turn'] else 0)
    host={'w0':p['weights'][0],'w1':p['weights'][1],'rank0':p['ranks'][0],'rank1':p['ranks'][1],'m0':p['masks'][0],'m1':p['masks'][1],'river':p['river_masks'],'half':p['half'],'bets':p['bets']}
    for name in ['p0','r0','s0','c0']:host[name]=np.zeros(N0,np.float32)
    for name in ['p1','r1','s1','c1']:host[name]=np.zeros(N1,np.float32)
    host.update(v0=np.zeros(G*n0,np.float32),v1=np.zeros(G*n1,np.float32),br0=np.zeros(n0,np.float32),br1=np.zeros(n1,np.float32))
    host.update(prefix_data)
    if sum(a.nbytes for a in host.values())>min(6*1024**3,limits['maxMemoryBytes']):raise ValueError('GPU allocation budget')
    start=time.perf_counter();buffers={name:device.upload(array) for name,array in host.items()};upload_ms=(time.perf_counter()-start)*1000
    print(json.dumps({'phase':'gpu-ready','pid':os.getpid(),'allocatedGpuBytes':device.bytes}),file=sys.stderr,flush=True)
    def cancellation():
        if cancel_file and cancel_file.exists():device.close();raise RuntimeError('cancelled')
    cancellation()
    scalar={name:C.c_float(0) for name in ['alpha','beta','gamma','invz','root_half']};scalar.update(invz=C.c_float(1/p['z']),root_half=C.c_float(p['root_half']),mode=C.c_uint(0))
    schema=PARAMS+[(x,'u64') for x in PREFIX_NAMES] if prefix else PARAMS
    params=[buffers[name] if kind=='u64' else scalar[name] for name,kind in schema]
    count0=G*n0+(n0 if p['turn'] else 0);count1=G*K*n1+(n1 if p['turn'] else 0)
    stage_ms={};profiling=False
    def launch(name,count):
        if prefix and name in ['values0','values1']:
            owner='1' if name=='values0' else '0';prefix_name='build_prefix'+owner
            if profiling:stage_ms[prefix_name]=stage_ms.get(prefix_name,0)+device.timed_launch(prefix_name,G*(K+1)*53,params)
            else:device.launch(prefix_name,G*(K+1)*53,params)
        if profiling:stage_ms[name]=stage_ms.get(name,0)+device.timed_launch(name,count,params)
        else:device.launch(name,count,params)
    def policies(average):scalar['mode'].value=int(average);launch('policy0',count0);launch('policy1',count1)
    def quality():
        policies(True);scalar['mode'].value=1;launch('values0',G*n0);launch('values1',G*n1);launch('best0',n0);launch('best1',n1)
        a=device.read(buffers['br0'],n0);b=device.read(buffers['br1'],n1)
        if not np.isfinite(a).all() or not np.isfinite(b).all():raise ValueError('nonfinite GPU best response')
        value=float((a.astype(float).sum()+b.astype(float).sum())/2)
        if value < -.001:raise ValueError('negative GPU NashConv beyond rounding tolerance')
        return max(0,value)
    start=time.perf_counter();quality_value=quality();quality_ms=(time.perf_counter()-start)*1000;iteration_ms=0.;iterations=0;trace=[]
    while iterations<limits['maxIterations'] and quality_value>limits['targetExploitability'] and time.perf_counter()-all_start<limits['maxSeconds']:
        cancellation()
        profiling=iterations==0
        begin=time.perf_counter();policies(False);scalar['mode'].value=0
        t=iterations;power=0 if t==0 else 1<<(2*((t.bit_length()-1)//2));a=max(t-1,0)**1.5;scalar['alpha'].value=a/(a+1);scalar['beta'].value=.5;scalar['gamma'].value=((t-power)/(t-power+1))**3
        launch('values0',G*n0);launch('update0',count0);launch('policy0',count0);launch('values1',G*n1);launch('update1',count1)
        device.sync();iteration_ms+=(time.perf_counter()-begin)*1000;iterations+=1
        profiling=False
        if iterations%check_interval==0:
            begin=time.perf_counter();quality_value=quality();quality_ms+=(time.perf_counter()-begin)*1000;trace.append({'iterations':iterations,'gpuHalfNashConvCentibb':quality_value,'elapsedMs':(time.perf_counter()-all_start)*1000})
    cancellation();begin=time.perf_counter();quality_value=quality();quality_ms+=(time.perf_counter()-begin)*1000
    start=time.perf_counter();P0=device.read(buffers['p0'],N0);P1=device.read(buffers['p1'],N1);read_ms=(time.perf_counter()-start)*1000
    if not np.isfinite(P0).all() or not np.isfinite(P1).all():raise ValueError('nonfinite GPU policy')
    start=time.perf_counter();checker_peak=None
    if checker=='upstream':
        receipt=native_independent(value,p,P0,P1);verified=receipt['halfNashConvCentibb'];root_ev=receipt['centeredRootEvCentibb'][0];checker_peak=receipt.get('peakWorkingSetBytes')
    else:verified,root_ev=independent(value,p,P0,P1)
    independent_ms=(time.perf_counter()-start)*1000
    scalar['mode'].value=0;launch('values0',G*n0);launch('values1',G*n1)
    if p['turn']:launch('root_current',max(n0,n1))
    start=time.perf_counter();C0=device.read(buffers['c0'],N0);C1=device.read(buffers['c1'],N1);read_ms+=(time.perf_counter()-start)*1000
    if not np.isfinite(C0).all() or not np.isfinite(C1).all():raise ValueError('nonfinite GPU counterfactual values')
    cancellation();free,_=device.memory();allocated=device.bytes;free_delta=device.free_before-free;device.close()
    metadata={k:p[k] for k in ['turn','n0','n1','B','K','G','L0','L1','hands','rivers']};metadata.update(initialInput=value,artifactSchema='riverline-gpu-strategy/1',backend=BACKEND)
    start=time.perf_counter();artifact=Path(str(output)+'.npz');np.savez(artifact,metadata=np.frombuffer(json.dumps(metadata).encode(),np.uint8),p0=P0,p1=P1,c0=C0,c1=C1);save_ms=(time.perf_counter()-start)*1000
    result={'backend':BACKEND,'inputSha256':hashlib.sha256(raw).hexdigest(),'input':value,'iterations':iterations,'gpuHalfNashConvCentibb':quality_value,'independentHalfNashConvCentibb':verified,
            'qualityReached':verified<=limits['targetExploitability'],'stopReason':'quality-target' if verified<=limits['targetExploitability'] else 'iteration-limit' if iterations==limits['maxIterations'] else 'time-limit' if time.perf_counter()-all_start>=limits['maxSeconds'] else 'independent-quality-rejected','centeredRootEvCentibb':root_ev,'independentChecker':checker,'precision':'f32 resident state, separate fixed-upstream BR or CPU f64 dense BR','ownReachWeightedAverage':True,
            'allocatedGpuBytes':allocated,'cudaFreeMemoryDeltaBytes':free_delta,'peakHostWorkingSetBytes':peak_working_set(),'rankerPeakWorkingSetBytes':p.get('rankerPeakWorkingSetBytes'),'checkerPeakWorkingSetBytes':checker_peak,'artifactBytes':artifact.stat().st_size,'artifactSha256':hashlib.sha256(artifact.read_bytes()).hexdigest(),
            'phasesMs':{'preparePhysicalRanks':prepare_ms,'prefixPrepare':prefix_prepare_ms,'coldCudaPtx':init_ms,'uploadAllocate':upload_ms,'iterations':iteration_ms,'gpuQuality':quality_ms,'download':read_ms,'independentBr':independent_ms,'save':save_ms},
            'wallMs':(time.perf_counter()-all_start)*1000,'firstIterationGpuStageMs':stage_ms,'terminalImplementation':terminal,'rankPreparation':'rust-bitset/1','trace':trace,'artifact':str(artifact),'support':'HU river/one-bet turn, OOP1..3 river bets, IP fold/call; no rake/raises/locks/flop'}
    output.write_text(json.dumps(result));print(json.dumps({k:v for k,v in result.items() if k not in ['input','trace']}))

def query(artifact,output,player,group,bet,offset,limit):
    if output.exists() or player not in [0,1] or offset<0 or not 1<=limit<=100:raise ValueError('invalid query/output')
    start=time.perf_counter()
    receipt_path=Path(str(artifact)[:-4])
    if artifact.stat().st_size>64*1024*1024 or not receipt_path.is_file():raise ValueError('GPU artifact size/receipt unavailable')
    receipt=json.loads(receipt_path.read_bytes())
    if receipt.get('backend')!=BACKEND or hashlib.sha256(artifact.read_bytes()).hexdigest()!=receipt['artifactSha256']:raise ValueError('GPU artifact identity mismatch')
    with np.load(artifact) as data:meta=json.loads(data['metadata'].tobytes());all_pol=[data['p0'],data['p1']];pol=all_pol[player];cfv=data['c'+str(player)]
    if meta.get('artifactSchema')!='riverline-gpu-strategy/1' or meta.get('backend')!=BACKEND or meta['initialInput']!=receipt['input']:raise ValueError('GPU artifact metadata identity mismatch')
    n=meta['n'+str(player)];K=meta['K'];board=meta['initialInput']['board'][:]
    if offset+limit>n:raise ValueError('page beyond private range')
    if group==-1 and meta['turn']:base=meta['L'+str(player)];actions=2
    else:
        if group==-1:group=0
        if not 0<=group<meta['G'] or not 0<=bet<K:raise ValueError('invalid node')
        if meta['turn']:board.append(meta['rivers'][group%meta['B']])
        base=group*(K+1)*n if player==0 else (group*K+bet)*2*n;actions=K+1 if player==0 else 2
    rows=[]
    initial=meta['initialInput'];weights=[]
    for p in range(2):
        source={frozenset([c[:2],c[2:]]):w for c,w in initial['ranges'][p].items()}
        weights.append(np.array([source[frozenset([h[:2],h[2:]])] for h in meta['hands'][p]]))
    own=weights[player].copy();opponent=weights[1-player].copy()
    if meta['turn']:
        root0=all_pol[0][meta['L0']:].reshape(2,meta['n0']);root1=all_pol[1][meta['L1']:].reshape(2,meta['n1'])
        if group==-1:
            if player==1:opponent*=root0[1]
        else:
            branch=int(group>=meta['B'])
            if player==0:own*=root0[branch];opponent*=root1[1] if branch else 1
            else:own*=root1[1] if branch else 1;opponent*=root0[branch]
    if group!=-1 and player==1:
        opponent*=all_pol[0][group*(K+1)*meta['n0']:(group+1)*(K+1)*meta['n0']].reshape(K+1,meta['n0'])[bet+1]
    opponent_hands=[set([h[:2],h[2:]]) for h in meta['hands'][1-player]]
    for i in range(offset,offset+limit):
        hand=meta['hands'][player][i];blocked=hand[:2] in board or hand[2:] in board
        private={hand[:2],hand[2:]};mass=sum(w for h,w in zip(opponent_hands,opponent) if not h.intersection(private) and not h.intersection(board))
        status='blocked-by-public-board' if blocked else 'zero-own-reach' if own[i]<=1e-12 else 'zero-opponent-reach' if mass<=1e-12 else 'available'
        rows.append({'index':i,'combo':hand,'reachStatus':status,'ownReachWeight':0 if blocked else float(own[i]),'compatibleOpponentReachMass':float(mass),'strategy':None if status!='available' else [float(pol[base+a*n+i]) for a in range(actions)],'cfvCentibb':None if status!='available' else [float(cfv[base+a*n+i]) for a in range(actions)]})
    result={'schema':'riverline-gpu-node-page/1','backend':BACKEND,'identityVerified':True,'qualityReached':receipt['qualityReached'],'player':player,'group':group,'betIndex':bet,'board':board,'totalCombos':n,'cfvMeaning':'opponent-reach/chance/global-range-normalized centibb, not conditional EV','rows':rows,'coldLoadAndQueryMs':(time.perf_counter()-start)*1000}
    output.write_text(json.dumps(result));print(json.dumps({'pageBytes':output.stat().st_size,'coldLoadAndQueryMs':result['coldLoadAndQueryMs']}))

if __name__=='__main__':
    parser=argparse.ArgumentParser();sub=parser.add_subparsers(dest='command',required=True)
    s=sub.add_parser('solve');s.add_argument('input',type=Path);s.add_argument('output',type=Path);s.add_argument('--check-interval',type=int,default=10);s.add_argument('--independent-check',choices=['upstream','dense'],default='upstream');s.add_argument('--terminal',choices=['dense','prefix'],default='prefix');s.add_argument('--cancel-file',type=Path)
    s=sub.add_parser('query');s.add_argument('artifact',type=Path);s.add_argument('output',type=Path);s.add_argument('--player',type=int,default=0);s.add_argument('--group',type=int,default=-1);s.add_argument('--bet',type=int,default=0);s.add_argument('--offset',type=int,default=0);s.add_argument('--limit',type=int,default=5)
    args=parser.parse_args()
    if args.command=='solve':solve(args.input,args.output,args.check_interval,args.independent_check,args.terminal,args.cancel_file)
    else:query(args.artifact,args.output,args.player,args.group,args.bet,args.offset,args.limit)
