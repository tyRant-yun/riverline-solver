"""Read-only final-binary verification and independent PokerKit menu legality."""
import argparse
import copy
import hashlib
import json
from pathlib import Path
import subprocess
import jsonschema
from cfr_blueprint_acceptance import Indexed, read, digest, atomic, NATIVE_FLAGS


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ['binary','handoff','schema','rules-python','rules-helper','output']:
        parser.add_argument('--'+name,type=Path,required=True)
    args=parser.parse_args();handoff=read(args.handoff)
    assert handoff['status']=='complete' and digest(args.schema)==handoff['schemaSha256']
    validator=jsonschema.Draft202012Validator(read(args.schema))
    indexed=Indexed(args.binary.resolve());requests=[];expected=[];canaries=0
    catalogue=read(Path(handoff['acceptancePath']).parent/'catalog.json')
    try:
        for item in handoff['blueprints']:
            assert digest(item['path'])==item['sha256'];blueprint=read(item['path']);validator.validate(blueprint)
            assert blueprint['source']['sha256']==item['sourceSha256'] and blueprint['treeHash']==item['treeHash']
            result=subprocess.run([str(args.binary.resolve()),'verify-cfr-blueprint',str(Path(item['path']).parent),item['sha256']],capture_output=True,text=True,timeout=10,**NATIVE_FLAGS)
            assert result.returncode==0,result.stderr
            raw=next(row for row in catalogue['sources'] if row['sha256']==item['sourceSha256'])
            indexed.call({'operation':'open','sourcePath':raw['path'],'expectedSha256':item['sourceSha256']})
            for node in blueprint['nodes']:
                query,_=indexed.call({'operation':'query','sourceSha256':item['sourceSha256'],'queries':[{'offset':node['sourceOffset'],'hand':'AsAh'}]})
                native=query['queries'][0];assert native['ok']
                ci=blueprint['classOrder'].index('AA')
                assert [c['strategy']['candidateProbability'] for c in native['node']['children']]==node['policy']['rows'][ci]
                canaries+=1
                history=[];paid=[100,50]
                for action in node['path']:
                    p=0 if action['actor']=='BB' else 1;event={'actor':p,'kind':action['kind']}
                    if action['kind']=='raise':event['amount']=action['raiseTo'];paid[p]=action['raiseTo']
                    elif action['kind']=='call':event['amount']=max(paid)-paid[p];paid[p]=max(paid)
                    history.append(event)
                for flip in [0,1]:
                    physical=[dict(a,actor=a['actor']^flip) for a in history]
                    back=[dict(a,actor=a['actor']^flip) for a in physical];assert back==history
                    requests.append({'id':str(len(requests)),'input':{'players':2,'deck':[r+s for r in '23456789TJQKA' for s in 'cdhs'],'stacks':[10000,10000],'actions':back}})
                    expected.append((node,paid))
        run=subprocess.run([str(args.rules_python),str(args.rules_helper)],input=''.join(json.dumps(r)+'\n' for r in requests),capture_output=True,text=True,encoding='utf-8',timeout=30,**NATIVE_FLAGS)
        assert run.returncode==0,run.stderr
        responses=[json.loads(line) for line in run.stdout.splitlines()];assert len(responses)==len(expected)
        menus=0
        for response,(node,paid) in zip(responses,expected):
            assert response['ok'],response
            state=response['result'];assert state['version']=='0.7.8' and state['bets']==paid and state['pot']==sum(paid)
            assert state['actor']==(0 if node['actor']=='BB' else 1)
            legal={a['kind']:a for a in state['legal']}
            for action in node['actions']:
                assert action['kind'] in legal,(node,legal)
                if action['kind']=='raise':assert legal['raise']['min']<=action['raiseTo']<=legal['raise']['max']
                menus+=1
        report={'status':'passed','binarySha256':digest(args.binary),'scriptSha256':digest(__file__),'schemaSha256':digest(args.schema),
            'handoffSha256':digest(args.handoff),'finalBinaryBundleVerify':2,'nativeAAColumnCanaries':canaries,
            'pokerKitPublicPrefixes':len(expected),'pokerKitActionMenuChecks':menus,'blueprintFilesUnmodified':True}
        atomic(args.output,report);print(json.dumps(report))
    finally:indexed.close()


if __name__=='__main__':main()
