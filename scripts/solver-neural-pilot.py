"""Bounded real-hold'em policy/value experiment, numpy only for learning.

Exact labels come from the isolated source probe. Independent physical-card
evaluation and separable best responses assess published and predicted policies.
No network result is promoted to a trusted poker strategy.
"""
import os
os.environ['OPENBLAS_NUM_THREADS'] = '1'
os.environ['OMP_NUM_THREADS'] = '1'
import argparse
import hashlib
import itertools
import json
from pathlib import Path
import subprocess
import sys
import time
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[1]/'benchmarks/solver'))
from verify_river import rank5, cards

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT/'.artifacts/performance100x/native/release/performance-probe.exe'
DECK = [r+s for r in '23456789TJQKA' for s in 'cdhs']
BOARDS = ['2c3d7h9sJc','AcKd7h4s2c','QhJhTh3c3d','Ks9s6s2d2h',
          '8c8d5h4s2c','AhAdTc7h3s','Qc9d8h6s2c','KhQh8h5c4d',
          'JsTs9c6h2d','Ad8d4d3h2s','AsKsQs7d2c','7c7d7hJc2s']
LIMITS = dict(maxIterations=10000,targetExploitability=0.005,maxMemoryBytes=268435456,maxSeconds=3)

def digest(data): return hashlib.sha256(data).hexdigest()
def packed(data): return json.dumps(data,sort_keys=True,separators=(',',':')).encode()
def canonical(combo): return frozenset(cards(combo))

def problems():
    rng = np.random.default_rng(20261209)
    out = []
    for b, text in enumerate(BOARDS):
        board = [text[i:i+2] for i in range(0,10,2)]
        deck = [c for c in DECK if c not in board]
        combos = [y+x for x,y in itertools.combinations(deck,2)]
        hands = [[combos[int(i)] for i in rng.choice(len(combos),12,replace=False)] for _ in range(2)]
        held_weights = [rng.uniform(.05,1,12) for _ in range(2)]
        for family in range(4):
            weights=[]
            for p in range(2):
                strength=np.array([sum('23456789TJQKA'.index(c[0]) for c in cards(h)) for h in hands[p]])/24
                w = [np.ones(12), .1+.9*strength, .1+.9*(strength>.6), held_weights[p]][family]
                weights.append(dict(zip(hands[p],map(float,w))))
            for bet in [50,100]:
                split = ('board-test' if b>=10 else 'validation' if b>=8 else 'train') if family<3 else ('joint-test' if b>=10 else 'range-test' if b<8 else 'unused')
                if split=='unused': continue
                item=dict(schemaVersion=1,caseId=f'nn-river-b{b}-r{family}-bet{bet}',board=board,pot=200,stack=1000,ranges=weights,sizes=[[f'{bet}%',''],['','']],limits=LIMITS,locks=[])
                out.append(dict(input=item,split=split,boardFamily=b,rangeFamily=family))
    return out

def geometry(report):
    d=report['input']; h=report['privateCards']
    # Physical seven-card rankings are independent of the solver's evaluator.
    ranks=[[max(rank5(c) for c in itertools.combinations([*d['board'],*cards(a)],5)) for a in hp] for hp in h]
    compatible=np.array([[not (cards(a)&cards(b)) for b in h[1]] for a in h[0]])
    eq=np.array([[(1 if a>b else 0 if a<b else .5) for b in ranks[1]] for a in ranks[0]])
    source=[{canonical(k):v for k,v in r.items()} for r in d['ranges']]
    w=[np.array([source[p][canonical(a)] for a in h[p]]) for p in range(2)]
    joint=w[0][:,None]*w[1][None,:]*compatible; joint/=joint.sum()
    equities=[np.divide((eq*joint).sum(1),joint.sum(1),out=np.zeros(len(h[0])),where=joint.sum(1)>0),
              np.divide(((1-eq)*joint).sum(0),joint.sum(0),out=np.zeros(len(h[1])),where=joint.sum(0)>0)]
    return h,w,joint,eq,equities,ranks

def features(report,geo):
    d=report['input']; h,w,joint,eq,equities,ranks=geo
    board=np.array([float(c in d['board']) for c in DECK])
    marg=[]; hist=[]
    for p in range(2):
        normalized=w[p]/w[p].sum()
        marg.append(np.array([sum(v for hand,v in zip(h[p],normalized) if c in cards(hand)) for c in DECK]))
        hist.append(np.histogram(equities[p],bins=np.linspace(0,1,9),weights=normalized)[0])
    rows=[]
    for p in range(2):
        for i,hand in enumerate(h[p]):
            own=np.array([float(c in cards(hand)) for c in DECK])
            context=[equities[p][i],ranks[p][i][0]/8,w[p][i]/w[p].sum(),(joint.sum(1) if p==0 else joint.sum(0))[i],
                     d['pot']/200,float(d['sizes'][0][0][:-1])/100,d['stack']/d['pot'],p,1.,0.,0.]
            rows.append(np.concatenate([board,own,marg[p],marg[1-p],hist[p],hist[1-p],context]))
    return np.asarray(rows,dtype=np.float64)

def response(report): return next(n for n in report['sampleNodes'] if n['path']==[{'kind':'action','index':1}])
def policy(report):
    return [np.asarray(report['root']['strategy']).reshape(2,-1)[1],np.asarray(response(report)['strategy']).reshape(2,-1)[1]]

def independent_cost(report,geo,predicted):
    _,_,w,eq,_,_=geo; d=report['input']; pot=d['pot']; bet=pot*float(d['sizes'][0][0][:-1])/100
    x,y=predicted; show=pot*eq; called=(pot+2*bet)*eq-bet
    br0=np.maximum((w*show).sum(1),(w*((1-y)*pot+y*called)).sum(1)).sum()
    br1=np.minimum((w*((1-x[:,None])*show+x[:,None]*pot)).sum(0),
                   (w*((1-x[:,None])*show+x[:,None]*called)).sum(0)).sum()
    return float(max(0,br0-br1)/2) # centibb, half NashConv

def generate(directory,pilot):
    directory.mkdir(parents=True,exist_ok=True)
    labels=directory/'labels'; labels.mkdir(exist_ok=True)
    binary_sha=digest(BINARY.read_bytes()); source=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()
    existing=directory/'manifest.json'
    if existing.exists() and json.loads(existing.read_text())['labelBinarySha256']!=binary_sha:
        raise RuntimeError('label binary changed: preserve old provenance and choose a fresh directory')
    planned=problems(); planned=planned[:8] if pilot else planned
    start=time.perf_counter(); accepted=[]; rejected=[]
    for item in planned:
        d=item['input']; name=d['caseId']; inp=labels/(name+'.input.json'); out=labels/(name+'.output.json')
        raw=packed(d)
        if out.exists():
            old=json.loads(out.read_text())
            if packed(old['input'])!=raw: raise RuntimeError('existing label identity mismatch')
        else:
            if time.perf_counter()-start>60: raise RuntimeError('label generation exceeded preregistered 60s cap')
            inp.write_bytes(raw)
            r=subprocess.run([str(BINARY),str(inp),str(out),'10'],capture_output=True,text=True,timeout=8,env={**os.environ,'RAYON_NUM_THREADS':'1'})
            if r.returncode: raise RuntimeError(f'{name}: {r.stderr[-500:]}')
            old=json.loads(out.read_text())
        if not old['qualityReached']:
            rejected.append({'caseId':name,'quality':old['exploitability']}); continue
        accepted.append({**item,'inputSha256':digest(raw),'outputSha256':digest(out.read_bytes()),'output':str(out.relative_to(directory))})
    manifest={'schema':'river-neural-labels/1','seed':20261209,'scenarioOrigin':'deterministically-generated-legal-holdem-inputs-no-user-hands','labelBinarySha256':binary_sha,'sourceCommit':source,
              'upstreamCommit':'9d1509fe5077d019825f833eed04b16d342dfda1','qualityTargetCentibb':.005,
              'planned':len(planned),'accepted':accepted,'rejected':rejected,'generationWallMs':(time.perf_counter()-start)*1000}
    (directory/'manifest.json').write_bytes(packed(manifest))
    print(json.dumps({k:manifest[k] for k in ['planned','rejected','generationWallMs']}),flush=True)
    return manifest

def sigmoid(v): return 1/(1+np.exp(-np.clip(v,-30,30)))

def train(directory,manifest):
    dataset=[]
    for item in manifest['accepted']:
        path=directory/item['output']; assert digest(path.read_bytes())==item['outputSha256']
        report=json.loads(path.read_text()); geo=geometry(report); x=features(report,geo)
        nodes=[report['root'],response(report)]
        target=np.column_stack([np.concatenate(policy(report)),np.concatenate([np.array(n['ev'][p])/report['input']['pot'] for p,n in enumerate(nodes)])])
        valid=np.concatenate([np.array(n['compatibleWeights'][p])>1e-10 for p,n in enumerate(nodes)])
        cost=independent_cost(report,geo,policy(report))
        assert abs(cost-report['exploitability'])<.0001,('independent label BR mismatch',cost,report['exploitability'])
        dataset.append((item,report,geo,x,target,valid))
    trainrows=[z for z in dataset if z[0]['split']=='train']; valrows=[z for z in dataset if z[0]['split']=='validation']
    if not trainrows or not valrows: raise RuntimeError('run full generation before training; pilot has no held-out boards')
    X=np.concatenate([z[3][z[5]] for z in trainrows]); Y=np.concatenate([z[4][z[5]] for z in trainrows])
    VX=np.concatenate([z[3][z[5]] for z in valrows]); VY=np.concatenate([z[4][z[5]] for z in valrows])
    mean=X.mean(0); std=np.maximum(X.std(0),.05); X=(X-mean)/std; VX=(VX-mean)/std
    rng=np.random.default_rng(20261209); width=48
    P=[rng.normal(0,np.sqrt(2/X.shape[1]),(X.shape[1],width)),np.zeros(width),rng.normal(0,np.sqrt(1/width),(width,2)),np.zeros(2)]
    M=[np.zeros_like(p) for p in P]; V=[np.zeros_like(p) for p in P]
    def forward(x):
        hidden=np.maximum(0,x@P[0]+P[1]); out=hidden@P[2]+P[3]; return hidden,np.column_stack([sigmoid(out[:,0]),out[:,1]])
    best=None; bestloss=float('inf'); step=0; start=time.perf_counter()
    for epoch in range(160):
        order=rng.permutation(len(X))
        for offset in range(0,len(X),128):
            ids=order[offset:offset+128]; x,y=X[ids],Y[ids]; hidden,pred=forward(x)
            grad=np.column_stack([pred[:,0]-y[:,0],.5*(pred[:,1]-y[:,1])])/len(ids)
            g2=hidden.T@grad; b2=grad.sum(0); gh=(grad@P[2].T)*(hidden>0)
            gradients=[x.T@gh,gh.sum(0),g2,b2]; step+=1
            for i,g in enumerate(gradients):
                M[i]=.9*M[i]+.1*g; V[i]=.999*V[i]+.001*g*g
                P[i]-=.003*(M[i]/(1-.9**step))/(np.sqrt(V[i]/(1-.999**step))+1e-8)
        vp=forward(VX)[1]; loss=float(np.mean((vp[:,0]-VY[:,0])**2)+.25*np.mean((vp[:,1]-VY[:,1])**2))
        if loss<bestloss: bestloss=loss; best=[p.copy() for p in P]
    P=best; training_ms=(time.perf_counter()-start)*1000
    ridge_x=np.column_stack([np.ones(len(X)),X]); penalty=np.eye(ridge_x.shape[1])*10; penalty[0,0]=0
    ridge=np.linalg.solve(ridge_x.T@ridge_x+penalty,ridge_x.T@Y)
    model=directory/'model.npz'; np.savez(model,mean=mean,std=std,w1=P[0],b1=P[1],w2=P[2],b2=P[3],ridge=ridge,average=Y.mean(0))
    model_sha=digest(model.read_bytes()); pergame=[]; predictions={}; feature_ms=[]; infer_ms=[]
    for item,report,geo,x,y,valid in dataset:
        start=time.perf_counter(); x=features(report,geo); feature_ms.append((time.perf_counter()-start)*1000)
        normalized=(x-mean)/std
        start=time.perf_counter(); pred=forward(normalized)[1]; infer_ms.append((time.perf_counter()-start)*1000)
        linear=np.column_stack([np.ones(len(x)),normalized])@ridge; linear[:,0]=np.clip(linear[:,0],0,1)
        average=np.tile(Y.mean(0),(len(x),1)); n=len(report['privateCards'][0])
        metrics={'caseId':report['input']['caseId'],'split':item['split'],'board':report['input']['board'],'rangeFamily':item['rangeFamily']}
        for name,p in [('network',pred),('ridge',linear),('mean',average),('uniform',np.tile([.5,.5],(len(x),1)))]:
            metrics[name]={'policyMae':float(np.abs(p[valid,0]-y[valid,0]).mean()),'conditionalEvMaePot':float(np.abs(p[valid,1]-y[valid,1]).mean()),
                           'halfNashConvCentibb':independent_cost(report,geo,[p[:n,0],p[n:,0]])}
        metrics['labelHalfNashConvCentibb']=report['exploitability']; pergame.append(metrics)
        predictions[item['input']['caseId']]=(report,pred)
    summary={}
    for split in ['train','validation','board-test','range-test','joint-test']:
        games=[g for g in pergame if g['split']==split]; summary[split]={'games':len(games)}
        for name in ['network','ridge','mean','uniform']:
            costs=[g[name]['halfNashConvCentibb'] for g in games]
            summary[split][name]={'policyMae':float(np.mean([g[name]['policyMae'] for g in games])),
                'conditionalEvMaePot':float(np.mean([g[name]['conditionalEvMaePot'] for g in games])),
                'meanHalfNashConvCentibb':float(np.mean(costs)),'p95HalfNashConvCentibb':float(np.quantile(costs,.95)),'maxHalfNashConvCentibb':float(max(costs))}
    warm=[]
    # Four truly held-out board inputs, budget predeclared; exact continuation,
    # identical algorithm iteration schedule and same final BR target.
    for item,_,_,_,_,_ in [z for z in dataset if z[0]['split']=='board-test'][:4]:
        name=item['input']['caseId']; report,pred=predictions[name]; n=len(report['privateCards'][0]); seedfile=directory/(name+'.seed.json')
        feature_started=time.perf_counter(); fresh_geo=geometry(report); fresh_features=features(report,fresh_geo)
        cold_features_ms=(time.perf_counter()-feature_started)*1000
        load_started=time.perf_counter()
        with np.load(model) as loaded: loaded_params={k:loaded[k] for k in ['mean','std','w1','b1','w2','b2']}
        model_load_ms=(time.perf_counter()-load_started)*1000
        infer_started=time.perf_counter(); h=np.maximum(0,((fresh_features-loaded_params['mean'])/loaded_params['std'])@loaded_params['w1']+loaded_params['b1']); raw=h@loaded_params['w2']+loaded_params['b2']
        pred=np.column_stack([sigmoid(raw[:,0]),raw[:,1]]); cold_inference_ms=(time.perf_counter()-infer_started)*1000
        seed={'schemaVersion':1,'inputSha256':item['inputSha256'],'modelSha256':model_sha,'nodes':[]}
        for p,(path,values) in enumerate([( [],pred[:n,0]),([1],pred[n:,0])]):
            values=np.clip(values,0,1); seed['nodes'].append({'path':path,'privateCards':report['privateCards'][p],'probabilities':np.concatenate([1-values,values]).tolist()})
        seedfile.write_bytes(packed(seed)); inp=directory/'labels'/(name+'.input.json')
        trials=[]
        for mode in ['cold','warm']:
            out=directory/(name+f'.{mode}.json')
            if out.exists(): raise RuntimeError('warm trial output exists; use a fresh directory')
            cmd=[str(BINARY),str(inp),str(out),'10']+([str(seedfile)] if mode=='warm' else [])
            start=time.perf_counter(); r=subprocess.run(cmd,capture_output=True,text=True,timeout=8,env={**os.environ,'RAYON_NUM_THREADS':'1'}); wall=(time.perf_counter()-start)*1000
            if r.returncode: raise RuntimeError(r.stderr[-500:])
            result=json.loads(out.read_text()); geo=geometry(result); cost=independent_cost(result,geo,policy(result))
            assert result['qualityReached'] and cost<=LIMITS['targetExploitability']+.00001
            trials.append({'mode':mode,'iterations':result['iterations'],'wallMs':wall,'solveMs':result['elapsedMs'],'independentHalfNashConvCentibb':cost})
        warm.append({'caseId':name,'coldFeaturesMs':cold_features_ms,'modelLoadMs':model_load_ms,'inferenceMs':cold_inference_ms,
                     'warmTotalIncludingColdFeaturesModelMs':trials[1]['wallMs']+cold_features_ms+model_load_ms+cold_inference_ms,'trials':trials})
    result={'schema':'river-neural-experiment/1','modelSha256':model_sha,'modelBytes':model.stat().st_size,'trainingMs':training_ms,
            'features':len(mean),'trainRows':len(X),'validationRows':len(VX),'featureMsMeanExcludingIndependentHandRanks':float(np.mean(feature_ms)),
            'inferenceMsMean':float(np.mean(infer_ms)),'summary':summary,'games':pergame,'warmStart':warm,
            'worstBoardCases':sorted([g for g in pergame if g['split']=='board-test'],key=lambda g:g['network']['halfNashConvCentibb'],reverse=True)[:3]}
    (directory/'results.json').write_bytes(packed(result)); print(json.dumps({k:v for k,v in result.items() if k not in ['games','worstBoardCases']}),flush=True)
    return result

def predict(input_path,model_path,output):
    """Input-only inference: no solver report/strategy/label is read."""
    if output.exists() or Path(str(output)+'.metadata.json').exists():raise ValueError('refusing overwrite')
    raw=input_path.read_bytes();d=json.loads(raw)
    allowed_keys={'schemaVersion','caseId','board','pot','stack','ranges','sizes','limits','locks'}
    allowed=(isinstance(d,dict) and not set(d)-allowed_keys and type(d.get('schemaVersion')) is int and d.get('schemaVersion')==1 and isinstance(d.get('board'),list) and all(isinstance(c,str) and c in DECK for c in d['board']) and len(d['board'])==5 and len(set(d['board']))==5 and
             isinstance(d.get('ranges'),list) and len(d['ranges'])==2 and all(isinstance(r,dict) for r in d['ranges']) and
             d.get('pot')==200 and d.get('stack')==1000 and d.get('sizes') in [[['50%',''],['','']],[['100%',''],['','']]] and not d.get('locks'))
    if not allowed:
        output.write_bytes(packed({'status':'uncovered','reason':'requires declared unraked HU river schema1 domain, 200/1000, 50% or100%, no locks/raises'}));return
    hands=[]
    for source in d['ranges']:
        combos=[]
        for combo,weight in source.items():
            if not isinstance(combo,str) or type(weight) not in (int,float):
                output.write_bytes(packed({'status':'uncovered','reason':'range types outside experimental domain'}));return
            c=list(cards(combo))
            if len(combo)!=4 or len(c)!=2 or any(x not in DECK or x in d['board'] for x in c) or not np.isfinite(weight) or not .05<=weight<=1:
                output.write_bytes(packed({'status':'uncovered','reason':'range card/weight outside experimental domain'}));return
            ids=sorted(DECK.index(x) for x in c);combos.append((tuple(ids),DECK[ids[1]]+DECK[ids[0]]))
        if len(combos)!=12 or len(set(k for k,_ in combos))!=12:
            output.write_bytes(packed({'status':'uncovered','reason':'requires12 distinct positive combos/player'}));return
        hands.append([h for _,h in sorted(combos)])
    template={'input':d,'privateCards':hands}
    start=time.perf_counter();geo=geometry(template);x=features(template,geo);feature_ms=(time.perf_counter()-start)*1000
    start=time.perf_counter()
    with np.load(model_path) as loaded:P={k:loaded[k] for k in ['mean','std','w1','b1','w2','b2']}
    model_load_ms=(time.perf_counter()-start)*1000
    start=time.perf_counter();hidden=np.maximum(0,((x-P['mean'])/P['std'])@P['w1']+P['b1']);values=hidden@P['w2']+P['b2'];prob=sigmoid(values[:,0]);inference_ms=(time.perf_counter()-start)*1000
    seed={'schemaVersion':1,'inputSha256':digest(raw),'modelSha256':digest(model_path.read_bytes()),'nodes':[]}
    for p,path in enumerate([[],[1]]):
        pp=prob[p*12:(p+1)*12];seed['nodes'].append({'path':path,'privateCards':hands[p],'probabilities':np.concatenate([1-pp,pp]).tolist()})
    payoff_bound=1+float(d['sizes'][0][0][:-1])/100
    violations=int(np.count_nonzero((values[:,1]<0)|(values[:,1]>payoff_bound)))
    output.write_bytes(packed(seed));Path(str(output)+'.metadata.json').write_bytes(packed({'status':'experimental-unqualified','qualityCertified':False,'valueApproved':False,'valuePayoffBoundViolations':violations,'rawConditionalEvByPosition':values[:,1].reshape(2,12).tolist(),'featureMs':feature_ms,'modelLoadMs':model_load_ms,'inferenceMs':inference_ms}))
    print(json.dumps({'status':'experimental-unqualified','featureMs':feature_ms,'modelLoadMs':model_load_ms,'inferenceMs':inference_ms}))

if __name__=='__main__':
    parser=argparse.ArgumentParser(); parser.add_argument('mode',choices=['pilot','run','predict']); parser.add_argument('--directory',type=Path,default=ROOT/'.artifacts/compute-routes/nn-v1');parser.add_argument('--input',type=Path);parser.add_argument('--model',type=Path);parser.add_argument('--output',type=Path);args=parser.parse_args()
    if args.mode=='predict':
        if not all([args.input,args.model,args.output]):parser.error('predict requires --input --model --output')
        predict(args.input,args.model,args.output)
    else:
        manifest=generate(args.directory,args.mode=='pilot')
        if args.mode=='run': train(args.directory,manifest)
