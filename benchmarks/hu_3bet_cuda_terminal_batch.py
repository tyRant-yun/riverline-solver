"""Resident GPU control for a batch of distinct reach rows at one real HU river.

Uses the same masks/ranks and CUDA code for batched versus per-row launch.
The test rows are controlled reach perturbations, not a trained strategy.
"""
import argparse
import ctypes as C
import importlib.util
import json
from pathlib import Path
from statistics import median
from time import perf_counter_ns

from hu_3bet_cuda_terminal_smoke import reference_ranges, BOARD

REPLAY=32

def factors(j,n):
    return (1., float(j%7==2), 0., 2.**-24, (j%5+1)/8, (n-j)/n,
            float(j==n//2)*0.5, 1.)

def run(driver, fixture):
    loader=importlib.util.spec_from_file_location("independent_cuda_api",driver)
    api=importlib.util.module_from_spec(loader)
    loader.loader.exec_module(api)
    _, _, ranges = reference_ranges(fixture)
    call,I,U,Q,F,P,Z=api.call,api.I,api.U,api.Q,api.F,api.P,api.Z
    device,ctx,mod,fn=I(),P(),P(),P()
    call("cuInit",[U],0)
    call("cuDeviceGet",[C.POINTER(I),I],C.byref(device),0)
    call("cuDevicePrimaryCtxRetain",[C.POINTER(P),I],C.byref(ctx),device)
    call("cuCtxSetCurrent",[P],ctx)
    start,end=P(),P()
    call("cuEventCreate",[C.POINTER(P),U],C.byref(start),0)
    call("cuEventCreate",[C.POINTER(P),U],C.byref(end),0)
    image=C.create_string_buffer(Path(__file__).with_name("hu_3bet_terminal_batch.ptx").read_bytes())
    call("cuModuleLoadData",[C.POINTER(P),P],C.byref(mod),image)
    call("cuModuleGetFunction",[C.POINTER(P),P,C.c_char_p],C.byref(fn),mod,b"audit_terminal_batch")
    report=[]
    try:
        for seat in (0,1):
            her,vill=ranges[seat],ranges[1-seat]
            nh,nv=len(her),len(vill)
            reach=[[w/10000 * factors(j,nv)[r] for j,(_,_,w) in enumerate(vill)] for r in range(8)]
            weights=[w for row in reach for w in row]
            buffers=[]
            def alloc(size):
                addr=Q()
                call("cuMemAlloc_v2",[C.POINTER(Q),Z],C.byref(addr),size)
                buffers.append(addr)
                return addr
            def upload(typ, values):
                data=(typ*len(values))(*values)
                addr=alloc(C.sizeof(data))
                call("cuMemcpyHtoD_v2",[Q,P,Z],addr,data,C.sizeof(data))
                return addr
            try:
                hm=upload(Q,[m for m,_,_ in her]); hr=upload(U,[r for _,r,_ in her])
                vm=upload(Q,[m for m,_,_ in vill]); vr=upload(U,[r for _,r,_ in vill])
                wr=upload(F,weights)
                data=(F*(len(reach)*nh*3))()
                out=alloc(C.sizeof(data))
                sign=1 if seat==0 else -1
                def arguments(row):
                    args=(hm,hr,U(nh),vm,vr,Q(wr.value+row*nv*4),U(nv),I(sign),Q(out.value+row*nh*12))
                    return args,(P*len(args))(*(C.addressof(x) for x in args))
                params=[arguments(r) for r in range(len(reach))]
                launch_sig=[P,U,U,U,U,U,U,U,P,P,P]
                grid=(nh+63)//64
                def launch(batch):
                    if batch:
                        call("cuLaunchKernel",launch_sig,fn,grid,len(reach),1,64,1,1,0,None,params[0][1],None)
                    else:
                        for _,args in params:
                            call("cuLaunchKernel",launch_sig,fn,grid,1,1,64,1,1,0,None,args,None)
                def result(batch):
                    launch(batch)
                    call("cuCtxSynchronize",[])
                    call("cuMemcpyDtoH_v2",[P,Q,Z],data,out,C.sizeof(data))
                    return bytes(data)
                want=result(False)
                if result(True)!=want:
                    raise ValueError("resident GPU batch differs bit-for-bit from serial CUDA")
                errors=[]
                for row,ws in enumerate(reach):
                    error=0.
                    for i,(mask,r,_) in enumerate(her):
                        valid=[(v,ws[j]) for j,(m,v,_) in enumerate(vill) if not mask&m]
                        mass=sum(w for _,w in valid)
                        value=sum(w*((r>v)-(r<v)) for v,w in valid)
                        terms=(mass,value,sign*mass)
                        offset=(row*nh+i)*3
                        error=max(error,*(abs(x-y) for x,y in zip(terms,data[offset:offset+3])))
                        if data[offset] < 0 or (mass>0 and data[offset]==0):
                            raise ValueError("small positive or legal compatible mass disappeared")
                    errors.append(error)
                    scale=max(ws)
                    if error>0.003*scale:
                        raise ValueError(f"reference mismatch: seat {seat}, row {row}: {error}")
                if errors[2]!=0 or data[0:nh*3]!=data[-nh*3:]:
                    raise ValueError("zero or repeated reach rows failed")
                def timed(batch):
                    elapsed=F()
                    begin=perf_counter_ns()
                    call("cuEventRecord",[P,P],start,None)
                    for _ in range(REPLAY):
                        launch(batch)
                    call("cuEventRecord",[P,P],end,None)
                    call("cuEventSynchronize",[P],end)
                    wall=(perf_counter_ns()-begin)/1e6/REPLAY
                    call("cuEventElapsedTime",[C.POINTER(F),P,P],C.byref(elapsed),start,end)
                    return {"device_span_ms":elapsed.value/REPLAY,"host_wall_ms":wall}
                samples={"serial":[],"batch":[]}
                for i in range(7):
                    for b in ([False,True] if i%2==0 else [True,False]):
                        samples["batch" if b else "serial"].append(timed(b))
                medians={m:{k:median(x[k] for x in xs) for k in xs[0]} for m,xs in samples.items()}
                report.append(dict(seat=seat,hero=nh,opponent=nv,rows=len(reach),
                                   peak_owned_device_arrays_bytes=(nh*12+nv*12+len(weights)*4+C.sizeof(data)),
                                   worst_abs_error=max(errors),tiny_abs_error=errors[3],
                                   median=medians,samples=samples))
            finally:
                for b in reversed(buffers):
                    call("cuMemFree_v2",[Q],b)
    finally:
        call("cuModuleUnload",[P],mod)
        call("cuEventDestroy_v2",[P],end)
        call("cuEventDestroy_v2",[P],start)
        call("cuCtxSetCurrent",[P],None)
        call("cuDevicePrimaryCtxRelease_v2",[I],device)
    print(json.dumps(dict(board=BOARD,fixture="real-ranges-controlled-reaches",replay=REPLAY,seats=report)))

if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("driver",type=Path)
    p.add_argument("fixture",type=Path)
    args=p.parse_args()
    run(args.driver.resolve(strict=True),args.fixture.resolve(strict=True))