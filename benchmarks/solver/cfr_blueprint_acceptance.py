"""Real S1 export/query/handoff acceptance. Writes only to an explicit new run.

Uses the native strict reader, the shared schema and existing PokerKit helper.
Source CFRs and prior receipts are read-only. No source-strategy certification.
"""
import argparse
import copy
import ctypes
from ctypes import wintypes
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import time
import jsonschema

SCHEMA_SHA='fe41b81d8b10b354956d98a32096ff63b8044b5f85899143700c573ba732ca3d'
NATIVE_FLAGS={'creationflags':getattr(subprocess,'CREATE_NO_WINDOW',0)}


def read(path):return json.loads(Path(path).read_text(encoding='utf-8'))
def digest(path):
    h=hashlib.sha256()
    with Path(path).open('rb') as stream:
        for block in iter(lambda:stream.read(1024*1024),b''):h.update(block)
    return h.hexdigest()
def compact(value):return json.dumps(value,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode('utf-8')
def atomic(path,value):
    temp=path.with_suffix('.tmp')
    with temp.open('x',encoding='utf-8') as stream:
        json.dump(value,stream,ensure_ascii=False,indent=2,allow_nan=False);stream.write('\n');stream.flush();os.fsync(stream.fileno())
    os.replace(temp,path)
def p95(values):return sorted(values)[math.ceil(len(values)*.95)-1]
def class_of(combo):
    a,b=combo[:2],combo[2:];ranks='23456789TJQKA'
    if ranks.index(a[0])<ranks.index(b[0]):a,b=b,a
    return a[0]*2 if a[0]==b[0] else a[0]+b[0]+('s' if a[1]==b[1] else 'o')


class Indexed:
    def __init__(self,binary):
        self.process=subprocess.Popen([str(binary),'serve-cfr-index'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,encoding='utf-8',**NATIVE_FLAGS)
    def call(self,value,ok=True):
        start=time.perf_counter();self.process.stdin.write(json.dumps(value)+'\n');self.process.stdin.flush()
        text=self.process.stdout.readline()
        assert text,'native indexed process stopped: '+self.process.stderr.read()
        result=json.loads(text);elapsed=(time.perf_counter()-start)*1000
        assert result['ok']==ok,result
        return (result.get('data') if ok else result,elapsed)
    def memory(self):
        if os.name!='nt':return None
        class Counters(ctypes.Structure):
            _fields_=[('cb',wintypes.DWORD),('PageFaultCount',wintypes.DWORD)]+[(n,ctypes.c_size_t) for n in ['PeakWorkingSetSize','WorkingSetSize','QuotaPeakPagedPoolUsage','QuotaPagedPoolUsage','QuotaPeakNonPagedPoolUsage','QuotaNonPagedPoolUsage','PagefileUsage','PeakPagefileUsage']]
        kernel=ctypes.windll.kernel32;psapi=ctypes.windll.psapi
        kernel.OpenProcess.argtypes=[wintypes.DWORD,wintypes.BOOL,wintypes.DWORD];kernel.OpenProcess.restype=wintypes.HANDLE
        kernel.CloseHandle.argtypes=[wintypes.HANDLE]
        psapi.GetProcessMemoryInfo.argtypes=[wintypes.HANDLE,ctypes.POINTER(Counters),wintypes.DWORD]
        handle=kernel.OpenProcess(0x0410,False,self.process.pid)
        assert handle
        try:
            data=Counters();data.cb=ctypes.sizeof(data)
            assert psapi.GetProcessMemoryInfo(handle,ctypes.byref(data),data.cb)
            return {'workingSetBytes':data.WorkingSetSize,'peakWorkingSetBytes':data.PeakWorkingSetSize}
        finally:kernel.CloseHandle(handle)
    def close(self):
        self.process.stdin.close();self.process.wait(timeout=10)
        assert self.process.returncode==0,self.process.stderr.read()


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary',type=Path,required=True)
    parser.add_argument('--receipt',type=Path,required=True)
    parser.add_argument('--schema',type=Path,required=True)
    parser.add_argument('--rules-python',type=Path,required=True)
    parser.add_argument('--rules-helper',type=Path,required=True)
    parser.add_argument('--output',type=Path,required=True)
    parser.add_argument('--run-id',default='s1-v1')
    args=parser.parse_args();binary=args.binary.resolve();root=args.output.resolve()
    assert digest(args.schema)==SCHEMA_SHA
    assert root.is_dir(),'owner directory must already exist'
    assert not (root/'handoff.json').exists(),'handoff already published; use a new owner directory/version'
    run=root/args.run_id;run.mkdir()
    atomic(run/'STATUS.json',{'status':'incomplete'})
    records=read(args.receipt)['files'];assert len(records)==17
    schema=read(args.schema);validator=jsonschema.Draft202012Validator(schema)
    summary={'schemaSha256':SCHEMA_SHA,'binarySha256':digest(binary),'scriptSha256':digest(__file__),
             'nativeBase':'1bd0fcc2c467fe263e5d99e880e486de060be7fe','sources':[],
             'originalCertificationRepeated':False,'actionEVExported':False}
    def invoke(arguments,success=True):
        start=time.perf_counter();r=subprocess.run([str(binary)]+list(map(str,arguments)),capture_output=True,text=True,encoding='utf-8',timeout=90,**NATIVE_FLAGS)
        assert (r.returncode==0)==success,(arguments,r.returncode,r.stderr[:600])
        return r,(time.perf_counter()-start)*1000
    indexed=Indexed(binary)
    try:
        all_rules=[];rule_expect=[]
        for identity,label in [('100bb_25x_Limp.cfr','old-limp'),('HU_NoRake/100bb_HU.cfr','new-no-rake')]:
            source=next(row for row in records if row['identity']==identity)
            request={'expectedSha256':source['sha256'],'schemaSha256':SCHEMA_SHA,'id':label,'label':identity,'sourceKind':'cfr-candidate','zeroRakeAssumed':True}
            req=run/(label+'-request.json');atomic(req,request)
            output=run/label;first,cold_export=invoke(['export-cfr-blueprint',source['source'],req,output])
            value=read(output/'blueprint.json');validator.validate(value)
            assert value['source']['sha256']==source['sha256'] and value['source']['kind']=='cfr-candidate'
            assert (output/'blueprint.json').stat().st_size<=16*1024*1024
            shape={'contract':value['contract'],'rules':value['rules'],'nodes':[{k:n[k] for k in ['sourceOffset','path','actor','actions']} for n in sorted(value['nodes'],key=lambda n:n['sourceOffset'])]}
            assert hashlib.sha256(compact(shape)).hexdigest()==value['treeHash']
            assert len({frozenset([c[:2],c[2:]]) for c in value['comboOrder']})==1326
            assert all(len(set([c[:2],c[2:]]))==2 for c in value['comboOrder'])
            assert set(map(class_of,value['comboOrder']))==set(value['classOrder']) and len(value['classOrder'])==169
            assert all(sum(class_of(c)==name for c in value['comboOrder'])==(6 if len(name)==2 else 4 if name[-1]=='s' else 12) for name in value['classOrder'])
            repeat=run/(label+'-repeat');invoke(['export-cfr-blueprint',source['source'],req,repeat])
            for name in ['blueprint.json','manifest.json','STATUS.json']:assert (output/name).read_bytes()==(repeat/name).read_bytes(),name
            sha=digest(output/'blueprint.json');invoke(['verify-cfr-blueprint',output,sha])
            opened,cold_call=indexed.call({'operation':'open','sourcePath':source['source'],'expectedSha256':source['sha256']})
            assert opened['blueprintV1Available']
            representatives={name:next(c for c in value['comboOrder'] if class_of(c)==name) for name in value['classOrder']}
            columns=0;actions=0
            for node in value['nodes']:
                assert node['policy']['status']=='candidate',node
                hands=list(representatives.values())
                for start in range(0,169,64):
                    queried,_=indexed.call({'operation':'query','sourceSha256':source['sha256'],'queries':[{'offset':node['sourceOffset'],'hand':h} for h in hands[start:start+64]]})
                    for ci,result in enumerate(queried['queries'],start):
                        assert result['ok'];native=result['node'];assert native['kind']==('BB/OOP' if node['actor']=='BB' else 'SB/IP')
                        assert native['childCount']==len(node['actions']);assert native['nextChildStart'] is None
                        for ai,(a,c) in enumerate(zip(node['actions'],native['children'])):
                            native_kind='call' if c['action']=='limp' else c['action']
                            assert a['kind']==native_kind
                            if a['kind']=='raise':assert a['raiseTo']==c['contributions'][0 if node['actor']=='BB' else 1]*100/opened['bigBlindSourceChips']
                            probability=c['strategy']['candidateProbability']
                            assert probability is not None and abs(probability-node['policy']['rows'][ci][ai])<1e-15
                            assert c['strategy']['origin'] in ['candidate-u16-policy','only-legal-action']
                            actions+=1
                        columns+=1
                paid=[100,50];history=[]
                for a in node['path']:
                    p=0 if a['actor']=='BB' else 1
                    event={'actor':p,'kind':a['kind']}
                    if a['kind']=='raise':event['amount']=a['raiseTo'];paid[p]=a['raiseTo']
                    elif a['kind']=='call':event['amount']=max(paid)-paid[p];paid[p]=max(paid)
                    history.append(event)
                for flip in [0,1]:
                    # HU logical SB is the physical button for both seat layouts.
                    physical=lambda p:p^flip
                    public=[dict(a,actor=physical(a['actor'])) for a in history]
                    inverse=[dict(a,actor=physical(a['actor'])) for a in public]
                    assert inverse==history and physical(1)==(1^flip)
                    all_rules.append({'id':str(len(all_rules)),'input':{'players':2,'deck':[r+s for r in '23456789TJQKA' for s in 'cdhs'],'stacks':[10000,10000],'actions':inverse}})
                    rule_expect.append((node['actor'],paid,flip))
                # Compare BOTH complete range factors to unchanged native pagination.
                raw_ranges=[]
                for p in [0,1]:
                    queried,_=indexed.call({'operation':'query','sourceSha256':source['sha256'],'queries':[{'offset':node['sourceOffset'],'rangePlayer':p,'rangeStart':i} for i in range(0,1326,64)]})
                    rows=[row for result in queried['queries'] for row in result['node']['rangePage']['rows']]
                    assert len(rows)==1326 and [r['hand'] for r in rows]==value['comboOrder']
                    assert all(r['point'] is not None for r in rows)
                    raw_ranges.append([r['point'] for r in rows])
                for board in [[],['As','Kd','Qh']]:
                    handed,_=indexed.call({'operation':'handoff','sourceSha256':source['sha256'],'path':node['path'],'board':board})
                    assert handed['opponentBlockerMassIncludedInFactors'] is False
                    assert handed['ledger']['contributions']==paid and handed['ledger']['pot']==sum(paid)
                    for p in [0,1]:
                        expected_weights=[0 if c[:2] in board or c[2:] in board else w for c,w in zip(value['comboOrder'],raw_ranges[p])]
                        assert len(handed['rangeFactors'][p])==1326
                        assert max(abs(a-b) for a,b in zip(expected_weights,handed['rangeFactors'][p]))<1e-14
            times={}
            for name,queries in [('single-hand',[{'offset':value['nodes'][0]['sourceOffset'],'hand':'AsAh'}]),
                                 ('64-range-rows',[{'offset':value['nodes'][0]['sourceOffset'],'rangePlayer':0,'rangeStart':0}]),
                                 ('64-hand-batch',[{'offset':value['nodes'][0]['sourceOffset'],'hand':c} for c in value['comboOrder'][:64]])]:
                samples=[indexed.call({'operation':'query','sourceSha256':source['sha256'],'queries':queries})[1] for _ in range(120)]
                times[name]={'samples':120,'p50Ms':statistics.median(samples),'p95Ms':p95(samples),'maxMs':max(samples)}
                assert p95(samples)<=100,(name,p95(samples))
            old_request=run/(label+'-legacy-query.json');atomic(old_request,{'expectedSha256':source['sha256'],'queries':[{'offset':value['nodes'][0]['sourceOffset'],'hand':'AsAh'}]})
            legacy=[invoke(['query-cfr',source['source'],old_request])[1] for _ in range(3)]
            summary['sources'].append({'id':label,'identity':identity,'sourceSha256':source['sha256'],'path':str((output/'blueprint.json').resolve()),
                'sha256':sha,'treeHash':value['treeHash'],'bytes':(output/'blueprint.json').stat().st_size,'nodes':len(value['nodes']),
                'nativeClassColumnsCompared':columns,'nativeActionProbabilitiesCompared':actions,
                'fullRangeSlotsCompared':len(value['nodes'])*1326*2*2,'coldExportMs':cold_export,
                'coldIndexedCallMs':cold_call,'coldIndex':opened,'warm':times,'legacyColdSingleMs':legacy,
                'sourceKind':'cfr-candidate','status':'complete'})
            # Existing output is immutable, even for a repeated valid export.
            before={p.name:digest(p) for p in output.iterdir()}
            invoke(['export-cfr-blueprint',source['source'],req,output],False)
            assert before=={p.name:digest(p) for p in output.iterdir()}
        rule_run=subprocess.run([str(args.rules_python),str(args.rules_helper)],input=''.join(json.dumps(r)+'\n' for r in all_rules),capture_output=True,text=True,encoding='utf-8',timeout=45,**NATIVE_FLAGS)
        assert rule_run.returncode==0,rule_run.stderr
        states=[json.loads(line) for line in rule_run.stdout.splitlines()];assert len(states)==len(rule_expect)
        for result,(actor,paid,flip) in zip(states,rule_expect):
            assert result['ok'],result
            state=result['result'];assert state['version']=='0.7.8' and state['street']==0 and not state['complete']
            assert state['actor']==(0 if actor=='BB' else 1) and state['bets']==paid and state['pot']==sum(paid)
            assert state['stacks']==[10000-p for p in paid]
        summary['pokerKitPublicPrefixes']=len(states);summary['buttonLayouts']=2
        # Whole-source eligibility catalog includes all17 without squeezing non100/raked sources into v1.
        cat_request=run/'catalog-request.json';atomic(cat_request,{'sources':[{'identity':r['identity'],'path':r['source'],'sha256':r['sha256']} for r in records]})
        catalog,_=invoke(['catalog-cfr',cat_request]);catalog=json.loads(catalog.stdout);assert len(catalog['sources'])==17
        atomic(run/'catalog.json',catalog)
        assert all(not r['blueprintV1'] for r in catalog['sources'] if '/125bb' in r['identity'] or '/150bb' in r['identity'] or 'HU_Rake/' in r['identity'])
        summary['catalogSources']=17;summary['catalogV1Eligible']=sum(r['blueprintV1'] for r in catalog['sources'])
        summary['indexedMemory']=indexed.memory();summary['cacheStats']=indexed.call({'operation':'stats'})[0]
        # New-bundle recovery and explicit-error gates; never edit a published real artifact.
        import shutil
        source=records[0];first=summary['sources'][0];real_dir=Path(first['path']).parent
        errors=[]
        for case in ['truncate','manifest','incomplete','missing-status','invalid-frequency','reversed-combo']:
            damaged=run/('damage-'+case);shutil.copytree(real_dir,damaged)
            if case=='truncate':(damaged/'blueprint.json').write_bytes(b'{')
            elif case=='manifest':(damaged/'manifest.json').write_text('{}',encoding='utf-8')
            elif case=='incomplete':atomic(damaged/'STATUS.json',{'status':'incomplete'})
            elif case=='missing-status':(damaged/'STATUS.json').unlink()
            else:
                b=read(damaged/'blueprint.json')
                if case=='invalid-frequency':b['nodes'][0]['policy']['rows'][0][0]=-0.5
                else:b['comboOrder'][1]=b['comboOrder'][0][2:]+b['comboOrder'][0][:2]
                (damaged/'blueprint.json').write_bytes(compact(b))
                m=read(damaged/'manifest.json');m['blueprintSha256']=digest(damaged/'blueprint.json');m['bytes']=(damaged/'blueprint.json').stat().st_size
                (damaged/'manifest.json').write_bytes(compact(m));s=read(damaged/'STATUS.json');s['manifestSha256']=digest(damaged/'manifest.json');s['blueprintSha256']=m['blueprintSha256'];atomic(damaged/'STATUS.json',s)
            expected=digest(damaged/'blueprint.json') if case in ['invalid-frequency','reversed-combo'] else first['sha256']
            invoke(['verify-cfr-blueprint',damaged,expected],False);errors.append(case)
        req=read(run/'old-limp-request.json')
        for name,patch,target in [('wrong-source-sha',{'expectedSha256':'0'*64},source),('wrong-schema-sha',{'schemaSha256':'0'*64},source),
            ('non100bb',{},next(r for r in records if r['identity']=='HU_NoRake/125bb_HU.cfr')),
            ('whole-source-fees',{},next(r for r in records if r['identity']=='HU_Rake/HU_100bb_4.3Per_2.2Cap.cfr'))]:
            bad=dict(req,expectedSha256=target['sha256']);bad.update(patch);p=run/(name+'-request.json');atomic(p,bad)
            dest=run/('reject-'+name);invoke(['export-cfr-blueprint',target['source'],p,dest],False)
            assert read(dest/'STATUS.json')['status']=='failed';errors.append(name)
        tiny=run/'truncated.cfr';tiny.write_bytes(Path(source['source']).read_bytes()[:100]);dest=run/'reject-truncated-source'
        invoke(['export-cfr-blueprint',tiny,run/'old-limp-request.json',dest],False);assert read(dest/'STATUS.json')['status']=='failed';errors.append('truncated-source')
        indexed.call({'operation':'handoff','sourceSha256':first['sourceSha256'],'path':[{'actor':'SB','kind':'raise','raiseTo':251}],'board':[]},False);errors.append('off-tree-exact-amount')
        summary['negativeGates']=errors
        atomic(run/'acceptance.json',summary)
        atomic(run/'STATUS.json',{'status':'complete','acceptanceSha256':digest(run/'acceptance.json')})
        # Publish only after native/schema/semantic/provenance/rules/range gates pass.
        handoff={'status':'complete','contract':'riverline-hu-blueprint-handoff/1','schemaSha256':SCHEMA_SHA,
                 'blueprints':[{k:r[k] for k in ['id','path','sha256','treeHash','sourceSha256','sourceKind','status']} for r in summary['sources']],
                 'acceptancePath':str((run/'acceptance.json').resolve()),'acceptanceSha256':digest(run/'acceptance.json')}
        atomic(root/'handoff.json',handoff)
        print(json.dumps({'status':'complete','handoff':str(root/'handoff.json'),'sources':[{'id':r['id'],'nodes':r['nodes'],'bytes':r['bytes'],'warm':r['warm']} for r in summary['sources']], 'negativeGates':len(errors)}))
    except BaseException as error:
        atomic(run/'STATUS.json',{'status':'failed','error':str(error)[:1000]})
        raise
    finally:indexed.close()


if __name__=='__main__':main()
