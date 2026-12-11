"""GPU-resident two-action CFR arithmetic audit, not an end-to-end solve."""
import ctypes as C
import math
from pathlib import Path

from driver_audit import call, F, I, P, Q, U, Z


def cpu_row(q0, q1, reach, r0, r1, s0, s1, epochs):
    # Separate binary64 truth, no CUDA state or intermediate values read.
    for _ in range(epochs):
        p0, p1 = max(0., r0), max(0., r1)
        den = p0+p1
        p0, p1 = (p0/den, p1/den) if den else (.5, .5)
        ev = q0*p0 + q1*p1
        r0 += q0-ev
        r1 += q1-ev
        s0 += reach*p0
        s1 += reach*p1
    return r0, r1, s0, s1


def fixture(fn, count, epochs):
    cols = [[(i % 31 - 15) / 16 for i in range(count)],
            [(i % 37 - 18) / 16 for i in range(count)],
            [(i % 9) / 8 for i in range(count)],
            [(i % 13 - 7) / 16 for i in range(count)],
            [(i % 17 - 8) / 16 for i in range(count)],
            [0.] * count, [0.] * count]
    arr, size = (F*(count*7))(*(v for col in cols for v in col)), count*28
    ptr, n = Q(), U(count)
    call("cuMemAlloc_v2", [C.POINTER(Q), Z], C.byref(ptr), size)
    try:
        call("cuMemcpyHtoD_v2", [Q,P,Z], ptr, arr, size)
        args = (P*2)(C.addressof(ptr), C.addressof(n))
        for _ in range(epochs):
            call("cuLaunchKernel", [P,U,U,U,U,U,U,U,P,P,P],
                 fn, (count+127)//128, 1,1,128,1,1,0,None,args,None)
        call("cuCtxSynchronize", [])
        final = (F*(count*4))()
        call("cuMemcpyDtoH_v2", [P,Q,Z], final, ptr.value + 12*count, 16*count)
        err = 0.
        for i, row in enumerate(zip(*cols)):
            expected = cpu_row(*row, epochs)
            got = [final[j*count+i] for j in range(4)]
            for a,b in zip(got,expected):
                if not math.isclose(a,b,rel_tol=3e-5, abs_tol=2e-4):
                    raise ValueError(f"row {i}: {got} != {expected}")
                err = max(err, abs(a-b))
            if not math.isclose(got[2]+got[3],epochs*row[2],rel_tol=3e-5,abs_tol=2e-4):
                raise ValueError(f"average strategy mass not conserved in row {i}")
        print(f"{count} rows, {epochs} GPU launches, max_abs_error={err:.7g}, H2D={size}, D2H={16*count}")
    finally:
        call("cuMemFree_v2",[Q],ptr)


def main():
    call("cuInit",[U],0)
    device, ctx, mod, fn = I(),P(),P(),P()
    call("cuDeviceGet",[C.POINTER(I),I],C.byref(device),0)
    label=C.create_string_buffer(128)
    call("cuDeviceGetName",[P,I,I],label,len(label),device)
    print("CUDA device:",label.value.decode())
    call("cuDevicePrimaryCtxRetain",[C.POINTER(P),I],C.byref(ctx),device)
    try:
        call("cuCtxSetCurrent",[P],ctx)
        image=C.create_string_buffer(Path(__file__).with_name("resident-update.ptx").read_bytes())
        call("cuModuleLoadData",[C.POINTER(P),P],C.byref(mod),image)
        call("cuModuleGetFunction",[C.POINTER(P),P,C.c_char_p],C.byref(fn),mod,b"resident_update")
        for count, epochs in ((3,1),(139,31),(1081,128)):
            fixture(fn,count,epochs)
    finally:
        if mod:
            call("cuModuleUnload",[P],mod)
        call("cuCtxSetCurrent",[P],None)
        call("cuDevicePrimaryCtxRelease_v2",[I],device)


if __name__ == "__main__":
    main()
