"""S1.1 small release regression: two real snapshots, failed opens and LRU.

Never overwrites S1 artifacts; no full strategy, decoding or timing rerun.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
from cfr_blueprint_acceptance import Indexed, read, digest, atomic


def synthetic_source():
    def header(kind,paid,children,hands):
        data=bytearray(72);data[0]=kind
        struct.pack_into('<HH',data,28,*paid);struct.pack_into('<H',data,34,children);struct.pack_into('<I',data,36,hands)
        return bytes(data)
    root=bytearray(4096);root[:8]=b'fe7954d5'
    root.extend(header(4,[10,5],1,1326));root.extend(struct.pack('<f',1.0)*2652)
    root.extend(struct.pack('<fI',1.0,1000));root.extend(header(1,[10,5],2,169));root.extend(struct.pack('<H',100)*169)
    root.extend(header(0,[10,20],1,169));root.extend(header(3,[10,20],0,1326));root.extend(header(3,[10,5],0,1326))
    return bytes(root)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary',type=Path,required=True)
    parser.add_argument('--release-root',type=Path,required=True)
    parser.add_argument('--output',type=Path,required=True)
    args=parser.parse_args();binary=args.binary.resolve();root=args.release_root.resolve();out=args.output.resolve()
    out.mkdir()
    handoff=read(root/'handoff.json');assert handoff['status']=='complete'
    release=read(root/'manifest.json')
    protected={root/name for name in ['handoff.json','manifest.json','STATUS.json','compute-window.json']}
    protected.update(Path(ref['path']) for ref in release['files'].values())
    for item in handoff['blueprints']:
        protected.update(Path(item['path']).parent/name for name in ['blueprint.json','manifest.json','STATUS.json'])
    original={str(path):digest(path) for path in protected}
    catalogue=read(Path(handoff['acceptancePath']).parent/'catalog.json')
    snapshots=[]
    for item in handoff['blueprints']:
        raw=next(row for row in catalogue['sources'] if row['sha256']==item['sourceSha256'])
        assert digest(item['path'])==item['sha256']
        snapshots.append((item,raw))
    assert len(snapshots)==2
    corrupt=out/'corrupt-test.cfr';corrupt.write_bytes(b'corrupt-test-input')
    oversized=out/'oversized-test.cfr'
    with oversized.open('xb') as stream:stream.truncate(512*1024*1024+1)
    fake=out/'synthetic-lru-only.cfr';fake.write_bytes(synthetic_source())
    worker=Indexed(binary);checks=[];successful_queries=0
    def open_real(which):
        item,raw=snapshots[which]
        result,_=worker.call({'operation':'open','sourcePath':raw['path'],'expectedSha256':item['sourceSha256']})
        assert result['validatedPathOnOpen'] is True
        return result
    def query_real(which):
        nonlocal successful_queries
        item,_=snapshots[which];b=read(item['path']);node=b['nodes'][0]
        result,_=worker.call({'operation':'query','sourceSha256':item['sourceSha256'],'queries':[{'offset':node['sourceOffset'],'hand':'AsAh'}]})
        native=result['queries'][0];assert native['ok']
        assert [c['strategy']['candidateProbability'] for c in native['node']['children']]==node['policy']['rows'][b['classOrder'].index('AA')]
        successful_queries+=1
    try:
        open_real(0);open_real(1)
        initial,_=worker.call({'operation':'stats'});assert initial['entries']==2
        a,b=snapshots
        bad=[('wrong-sha',a[1]['path'],'0'*64),('wrong-path-for-cached-sha',b[1]['path'],a[0]['sourceSha256']),
             ('corrupt-source',str(corrupt),digest(corrupt)),('missing-source',str(out/'missing.cfr'),a[0]['sourceSha256']),
             ('oversized-source',str(oversized),a[0]['sourceSha256'])]
        for label,path,sha in bad:
            before,_=worker.call({'operation':'stats'})
            failure,_=worker.call({'operation':'open','sourcePath':path,'expectedSha256':sha},False)
            after,_=worker.call({'operation':'stats'});assert after==before,(label,before,after)
            # Reading A then B verifies both retained snapshots and restores A,B recency.
            query_real(0);query_real(1)
            checks.append({'case':label,'error':failure['error'],'cacheUnchanged':True,'bothRealSourcesQueryable':True})
        before,_=worker.call({'operation':'stats'})
        reused=open_real(0);after,_=worker.call({'operation':'stats'})
        assert reused['reusedSnapshot'] is True and after['entries']==2 and after['accountedBytes']==before['accountedBytes']
        assert after['opens']==before['opens']+1
        checks.append({'case':'duplicate-A','reusedSnapshot':True,'validatedPathOnOpen':True,'otherEntryRetained':True})
        # A successful reopen makes A MRU. Only successful C may now evict B.
        fake_sha=digest(fake)
        worker.call({'operation':'open','sourcePath':str(fake),'expectedSha256':fake_sha})
        evicted,_=worker.call({'operation':'query','sourceSha256':b[0]['sourceSha256'],'queries':[{'path':[0]}]},False)
        assert 'evicted' in evicted['error'];query_real(0)
        c,_=worker.call({'operation':'query','sourceSha256':fake_sha,'queries':[{'path':[0],'hand':'AsAh'}]});assert c['queries'][0]['ok']
        stats,_=worker.call({'operation':'stats'});assert stats['entries']==2 and stats['accountedBytes']<=stats['capacityBytes']
        checks.append({'case':'successful-synthetic-C','sourceKind':'synthetic-test','B_lru_evicted':True,'A_and_C_retained':True})
        for path,sha in original.items():assert digest(path)==sha,('old published artifact changed',path)
        receipt={'status':'passed','stage':'S1.1','date':'2026-12-03','binarySha256':digest(binary),'scriptSha256':digest(__file__),
            'checks':checks,'successfulRealAAQueries':successful_queries,'finalCache':stats,'memory':worker.memory(),
            'unchangedS1Files':original,'publishedBlueprintsUnchanged':True,'sourceCertificationRepeated':False,
            'memoryBoundary':'640MiB committed accounting only; one pending load/index/compile may coexist; not a hard RSS cap'}
        atomic(out/'acceptance.json',receipt);print(json.dumps({'status':'passed','checks':len(checks),'realQueries':successful_queries,'memory':receipt['memory'],'unchangedS1Files':len(original)}))
    finally:
        worker.close()
        oversized.unlink(missing_ok=True)


if __name__=='__main__':main()
