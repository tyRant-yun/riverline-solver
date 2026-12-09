import importlib.util,json
from pathlib import Path
spec=importlib.util.spec_from_file_location('client',Path(__file__).with_name('solver-query-client.py'));client=importlib.util.module_from_spec(spec);spec.loader.exec_module(client)
root=Path(__file__).resolve().parents[1];binary=root/'engines/postflop/target/release/query-session.exe'
with client.QuerySession(binary,32*1024**2) as s:
    assert s.call('capabilities')['maxResidentSolutions']==1
    for op,args,expected in [('node',{'path':[]},'not-open'),('node',{'path':[{'kind':'action','index':0}]*25},'24 steps'),('open',{'file':'missing','query':{'schemaVersion':6,'nativeSha256':'a'*64,'inputSha256':'b'*64,'path':[],'maxMemoryBytes':1}},'resource-limit')]:
        try:s.call(op,**args)
        except RuntimeError as e:assert expected in str(e),str(e)
        else:raise AssertionError('accepted invalid request')
    assert s.call('close')['closed']
with client.QuerySession(binary) as s:
    s.cancel();assert s.process.poll() is not None
print('capability, unopened/path/resource errors, close, cancellation: passed')
