"""Small end-to-end locked artifact/reader/oracle gate; never solves a large tree."""
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time
from unittest.mock import patch

ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('client',Path(__file__).with_name('solver-query-client.py'))
client=importlib.util.module_from_spec(spec);spec.loader.exec_module(client)
BIN=ROOT/'engines/postflop/target/release'
ART=ROOT/'.artifacts/query-session';ART.mkdir(exist_ok=True)
RUN=Path(tempfile.mkdtemp(prefix='closeout-',dir=ART))
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
old=ART/'report-fixture.json.native.bin';old_input=ART/'report-fixture.input.json'
if not old.exists():raise RuntimeError('run solver-query-report-check.py once to create the existing small legacy fixture')
old_hash=sha(old)
results=[]
for turn in [False,True]:
    empty=[{'bet':'','raise':''}]*2;bet=[{'bet':'50%','raise':''},{'bet':'','raise':''}]
    board=['2c','7d','Jh','9s']+([] if turn else ['3h'])
    value=dict(protocolVersion='riverline-locked-general-experimental/1',base=dict(schemaVersion=8,caseId='locked-closeout-'+str(turn),board=board,pot=200,stack=2000,ranges=[{'KcKd':1.0},{'AcAd':1.0}],streetMenus=dict(flop=empty,turn=bet if turn else empty,river=empty if turn else bet),limits=dict(maxIterations=1000,maxSeconds=5,maxMemoryBytes=268435456,targetExploitability=.0001),locks=[]),constraints=[dict(path=[],player=0,allocations={'KcKd':[.25,.75]}),dict(path=[dict(kind='action',index=1)],player=1,allocations={'AcAd':[0.0,1.0]})])
    value['constraints']=value['constraints'][:1]  # Villain remains free: verify actual constrained best-response solving.
    inp=RUN/(str(turn)+'.input.json');inp.write_text(json.dumps(value,sort_keys=True,separators=(',',':')))
    prefix=RUN/str(turn)
    subprocess.run([str(BIN/'locked-general.exe'),str(inp),str(prefix)],check=True,capture_output=True)
    native=prefix.with_suffix('.bin');saved=json.loads(prefix.with_suffix('.json').read_bytes())
    assert saved['report']['iterations']>0
    q=dict(nativeSha256=sha(native),inputSha256=sha(inp),maxMemoryBytes=268435456)
    expected=.25*(2/44*200)+.75*(2/44*300-42/44*100) if turn else -75
    snapshots=[]
    for reopen in range(2):
        with client.QuerySession(BIN/'query-session.exe',budget=300*1024**2,timeout=5) as session:
            capabilities=session.call('capabilities')
            assert capabilities['experimental']['format']=='riverline-locked-general-experimental/2'
            if reopen==0:
                try:session.call('openLocked',file=str(native),query=dict(q,nativeSha256='a'*64))
                except RuntimeError as error:assert 'checksum mismatch' in str(error)
                else:raise AssertionError('bad native checksum accepted')
            opened=session.call('openLocked',file=str(native),query=q)
            node=session.call('node',path=[])
            assert node['node']==saved['root']
            assert node['node']['strategy']==[.25,.75]
            assert abs(node['node']['ev'][0][0]-expected)<.001
            assert all(isinstance(v,(int,float)) for v in node['node']['equity'][0])
            source=node['source']
            assert source==opened['source'] and source['constraints']==value['constraints']
            assert source['quality']['scope']=='constrained-game-upstream-half-nashconv'
            assert source['quality']['stopReason']==saved['report']['stopReason']
            assert source['quality']['exploitability']==saved['report']['exploitability']
            attribution=session.call('attribution',path=[],limit=4096)
            row=attribution['attribution']['sides'][0]['rows'][0]
            assert abs(sum(row['probabilities'])-1)<1e-6
            assert abs(sum(row['contributions'])-expected)<.001
            assert attribution['source']==source
            snapshots.append((node,attribution))
            # The old session entry remains an explicit legacy-model boundary.
            for legacy_version in [8,9]:
                try:session.call('open',file=str(native),query=dict(q,schemaVersion=legacy_version,path=[]))
                except RuntimeError as error:assert 'model/input mismatch' in str(error)
                else:raise AssertionError('legacy session accepted experimental identity')
            # Existing legacy small artifact remains independently readable.
            legacyq=dict(schemaVersion=8,path=[],maxMemoryBytes=268435456,nativeSha256=old_hash,inputSha256=sha(old_input))
            session.call('open',file=str(old),query=legacyq)
            assert session.call('node',path=[])['source'] is None
    assert snapshots[0]==snapshots[1]
    for legacy_version,command in [(8,'query-general-postflop-page'),(9,'query-compressed-postflop-page')]:
        pageq=RUN/(str(turn)+str(legacy_version)+'.legacy-query.json');pageq.write_text(json.dumps(dict(q,schemaVersion=legacy_version,path=[],player=0,indices=[0])))
        rejected=subprocess.run([str(BIN/'riverline-solver.exe'),command,str(native),str(pageq),str(RUN/'rejected.json')],capture_output=True)
        assert rejected.returncode!=0 and b'model/input mismatch' in rejected.stderr
    results.append(dict(turn=turn,nativeSha256=q['nativeSha256'],inputSha256=q['inputSha256'],expectedEv=expected,reopenedExact=True,legacyLoaderRejected=True,source=source))
assert sha(old)==old_hash

# Deterministic deadline and cancellation gates use a sleeping transport peer,
# never a fake numerical fixture or a replacement solver result.
real_popen=subprocess.Popen
def slow_peer(*args,**kwargs):
    return real_popen([sys.executable,'-c','import sys,time;sys.stdin.readline();time.sleep(2)'],**kwargs)
with patch.object(client.subprocess,'Popen',slow_peer):
    with client.QuerySession('unused',timeout=.05) as session:
        start=time.perf_counter()
        try:session.call('capabilities')
        except TimeoutError:pass
        else:raise AssertionError('deadline failed')
        assert time.perf_counter()-start<1 and session.process.poll() is not None
        try:session.call('capabilities')
        except RuntimeError:pass
        else:raise AssertionError('invalidated session returned a response')
    with client.QuerySession('unused',timeout=5) as session:
        errors=[]
        def waiting():
            try:session.call('capabilities')
            except RuntimeError as error:errors.append(str(error))
        worker=threading.Thread(target=waiting);worker.start();time.sleep(.02);session.cancel();worker.join(timeout=1)
        assert not worker.is_alive() and errors and session.process.poll() is not None
receipt=dict(runs=results,oldArtifactSha256=old_hash,oldBytesUnchanged=True,deadlineAndCancellationPassed=True,artifacts=str(RUN))
(ART/'closeout-check.json').write_text(json.dumps(receipt,indent=2));print(json.dumps(receipt,indent=2))
