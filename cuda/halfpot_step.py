"""Specialized fixed half-pot iteration on real driver; no speed claims."""
import ctypes as C
import math
from pathlib import Path

from driver_audit import F, I, P, Q, U, Z, call
from resident_audit import cpu_row


def audit():
    dev, ctx = I(), P()
    call("cuInit",[U],0)
    call("cuDeviceGet",[C.POINTER(I),I],C.byref(dev),0)
    call("cuDevicePrimaryCtxRetain",[C.POINTER(P),I],C.byref(ctx),dev)
    mods = []
    ptr = Q()
    try:
        call("cuCtxSetCurrent",[P],ctx)
        functions = []
        for name, key in (("halfpot-step.ptx",b"prepare_halfpot"),("resident-update.ptx",b"resident_update")):
            mod, fn = P(), P()
            image = C.create_string_buffer(Path(__file__).with_name(name).read_bytes())
            call("cuModuleLoadData",[C.POINTER(P),P],C.byref(mod),image)
            mods.append(mod)
            call("cuModuleGetFunction",[C.POINTER(P),P,C.c_char_p],C.byref(fn),mod,key)
            functions.append(fn)
        state = F * 21
        call("cuMemAlloc_v2",[C.POINTER(Q),Z],C.byref(ptr),C.sizeof(state))
        for scenario, weights, allowed in [
            ("AA,QQ against KK",(1.,1.,1.),3),
            ("AA,QQ against AcKs (AA blocked)",(1.,2.,.5),2),
            ("unequal weights, both legal",(2.,.5,.75),3),
        ]:
            # 3 rows, policy from regrets = Bet(.75/.25), Call(.5).
            regret0, regret1 = [1,3,1], [3,1,1]
            arr = state(*([0.]*6+list(weights)+regret0+regret1+[0.]*6))
            call("cuMemcpyHtoD_v2",[Q,P,Z],ptr,arr,C.sizeof(state))
            for fn, param in zip(functions,(U(allowed),U(3))):
                args = (P*2)(C.addressof(ptr),C.addressof(param))
                call("cuLaunchKernel",[P,U,U,U,U,U,U,U,P,P,P],
                     fn,1,1,1,32,1,1,0,None,args,None)
            call("cuCtxSynchronize",[])
            call("cuMemcpyDtoH_v2",[P,Q,Z],arr,ptr,C.sizeof(state))
            q = [[0.,0.] for _ in range(3)]
            for i, (showdown, bet_probability) in enumerate(((1,.75),(-1,.25))):
                if not allowed & (1<<i):
                    continue
                # Independently enumerate complete paths for one private deal.
                for oop_action, ip_action, outcome in (
                    ("check","check",100*showdown),
                    ("bet","fold",100),
                    ("bet","call",200*showdown),
                ):
                    if oop_action=="check":
                        q[i][0] += weights[2]*outcome
                    else:
                        q[i][1] += weights[2]*.5*outcome
                        q[2][int(ip_action=="call")] -= weights[i]*bet_probability*outcome
            for i in range(3):
                expected = [*q[i],weights[i],*cpu_row(*q[i],weights[i],regret0[i],regret1[i],0.,0.,1)]
                for actual, want in zip(arr[i::3],expected):
                    if not math.isclose(actual,want,rel_tol=1e-6,abs_tol=1e-5):
                        raise ValueError(f"{scenario}, row {i}: {actual} != {want}")
            print(f"{scenario}: 21 fields match; no intermediate copies")
    finally:
        if ptr.value:
            call("cuMemFree_v2",[Q],ptr)
        for mod in reversed(mods):
            call("cuModuleUnload",[P],mod)
        call("cuCtxSetCurrent",[P],None)
        call("cuDevicePrimaryCtxRelease_v2",[I],dev)


if __name__ == "__main__":
    audit()
