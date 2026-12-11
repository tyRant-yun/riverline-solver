"""Run the earlier independent CUDA terminal primitive on a complete 3-bet reference river.

This is a correctness check on a single river board, not a solve or a CPU/GPU speed ratio.
The packed arrays remain on device for the resident replay.
"""
import argparse
import ctypes as C
import hashlib
import importlib.util
import json
from pathlib import Path
import sys
from time import perf_counter_ns

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"tests"/"oracle"))
from exact import DECK, cards, strength

BOARD=("8h","7d","2c","9s","Qs")
N_REPEAT=128

def reference_ranges(fixture):
    source=fixture.read_bytes()
    data=json.loads(source)
    if data["status"]!="reference-only-not-certified":
        raise ValueError("unexpected source reference kind")
    raw=[next(a["weights"] for a in data["nodes"][node]["actions"] if a["id"]==act)
         for node,act in (("open","raise-to-10"),("open-10","call"))]
    ranges=[]
    for source_range in raw:
        valid=[]
        seen=set()
        for h,w in source_range.items():
            hand=cards(h,2)
            m=sum(1<<DECK.index(c) for c in hand)
            if m in seen or not isinstance(w,int) or not 1<=w<=10000:
                raise ValueError("invalid reference range")
            seen.add(m)
            if not set(hand)&set(BOARD):
                valid.append((m,strength(BOARD+hand),w))
        ranges.append(valid)
    ordinal={r:i for i,r in enumerate(sorted({r for a in ranges for _,r,_ in a}))}
    ranges=[[(m,ordinal[r],w) for m,r,w in a] for a in ranges]
    return source, raw, ranges


def run(module, fixture):
    spec=importlib.util.spec_from_file_location("independent_driver_primitives",module)
    api=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(api)
    call,I,U,Q,F,P,Z=api.call,api.I,api.U,api.Q,api.F,api.P,api.Z
    source, raw, ranges = reference_ranges(fixture)

    call("cuInit",[U],0)
    device,ctx,mod,fn=I(),P(),P(),P()
    call("cuDeviceGet",[C.POINTER(I),I],C.byref(device),0)
    label=C.create_string_buffer(128)
    call("cuDeviceGetName",[P,I,I],label,len(label),device)
    call("cuDevicePrimaryCtxRetain",[C.POINTER(P),I],C.byref(ctx),device)
    buffers=[]
    def alloc(size):
        mem=Q()
        call("cuMemAlloc_v2",[C.POINTER(Q),Z],C.byref(mem),size)
        buffers.append(mem)
        return mem
    def upload(kind, xs):
        arr=(kind*len(xs))(*xs)
        addr=alloc(C.sizeof(arr))
        call("cuMemcpyHtoD_v2",[Q,P,Z],addr,arr,C.sizeof(arr))
        return addr
    result=[]
    try:
        call("cuCtxSetCurrent",[P],ctx)
        image=C.create_string_buffer(module.with_name("driver-audit.ptx").read_bytes())
        call("cuModuleLoadData",[C.POINTER(P),P],C.byref(mod),image)
        call("cuModuleGetFunction",[C.POINTER(P),P,C.c_char_p],C.byref(fn),mod,b"audit_terminal")
        for p in (0,1):
            h,v=ranges[p],ranges[1-p]
            n=len(h)
            upload_start=perf_counter_ns()
            ret=(F*(n*3))()
            params=[upload(Q,[m for m,_,_ in h]),upload(U,[r for _,r,_ in h]),U(n),
                    upload(Q,[m for m,_,_ in v]),upload(U,[r for _,r,_ in v]),
                    upload(F,[w/10000 for _,_,w in v]),U(len(v)),I(1 if p==0 else -1),alloc(C.sizeof(ret))]
            args=(P*len(params))(*(C.addressof(x) for x in params))
            def launch():
                call("cuLaunchKernel",[P,U,U,U,U,U,U,U,P,P,P],fn,(n+63)//64,1,1,64,1,1,0,None,args,None)
            upload_ms=(perf_counter_ns()-upload_start)/1e6
            launch()
            call("cuCtxSynchronize",[])
            t=perf_counter_ns()
            for _ in range(N_REPEAT):
                launch()
            call("cuCtxSynchronize",[])
            replay_ms=(perf_counter_ns()-t)/1e6/N_REPEAT
            call("cuMemcpyDtoH_v2",[P,Q,Z],ret,params[-1],C.sizeof(ret))
            error=0.
            pairs=0
            for i,(mask,rank,_) in enumerate(h):
                compatible=[(r,w) for m,r,w in v if not mask&m]
                pairs+=len(compatible)
                total=sum(w for _,w in compatible)/10000
                value=sum(w*((rank>r)-(rank<r)) for r,w in compatible)/10000
                exact=(total,value,total*(1 if p==0 else -1))
                observed=ret[3*i:3*i+3]
                delta=max(abs(a-b) for a,b in zip(exact,observed))
                error=max(error,delta)
            if error>0.003:
                raise ValueError(f"numerical mismatch in seat {p}: {error}")
            result.append(dict(seat=p,hands=n,pairs=pairs,fields=3*n,max_abs_error=error,
                               resident_replay_ms_per_call=replay_ms,host_upload_ms=upload_ms))
    finally:
        for ptr in reversed(buffers):
            call("cuMemFree_v2",[Q],ptr)
        if mod:
            call("cuModuleUnload",[P],mod)
        call("cuCtxSetCurrent",[P],None)
        call("cuDevicePrimaryCtxRelease_v2",[I],device)
    if result[0]["pairs"]!=result[1]["pairs"]:
        raise ValueError("asymmetric compatibility")
    print(json.dumps(dict(board=BOARD,source_sha=hashlib.sha256(source).hexdigest(),raw=list(map(len,raw)),
                          gpu=label.value.decode(),repeat=N_REPEAT,threshold=0.003,result=result),indent=2))

if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("driver_smoke",type=Path)
    p.add_argument("reference",type=Path)
    a=p.parse_args()
    run(a.driver_smoke.resolve(strict=True),a.reference.resolve(strict=True))