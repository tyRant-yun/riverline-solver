"""Independent Driver-API correctness smoke test (not the CUDA C++ target)."""
import ctypes as C
from itertools import combinations
from pathlib import Path
import sys

I, U, Q, F, P, Z = C.c_int, C.c_uint, C.c_uint64, C.c_float, C.c_void_p, C.c_size_t
d = (C.WinDLL(str(Path("C:/Windows/System32/nvcuda.dll"))) if sys.platform == "win32"
     else C.CDLL("libcuda.so.1"))


def call(name, sig, *args):
    fn = getattr(d, name)
    fn.argtypes, fn.restype = sig, I
    code = fn(*args)
    if code:
        raise RuntimeError(f"{name} returned {code}")


def fixture(n, m, sign, fn):
    combos = [(1 << a) | (1 << b) for a, b in combinations(range(5, 52), 2)]
    h = [(mask, (i * 17 + 3) % 31) for i, mask in enumerate(combos[:n])]
    v = [(mask, i % 31, (i % 9) / 16) for i, mask in enumerate(reversed(combos[-m:]))] if m else []
    buffers = []
    try:
        def dev(size):
            ptr = Q()
            if size:
                call("cuMemAlloc_v2", [C.POINTER(Q), Z], C.byref(ptr), size)
                buffers.append(ptr)
            return ptr

        def upload(kind, values):
            values = tuple(values)
            arr = (kind * len(values))(*values)
            ptr = dev(C.sizeof(arr))
            if values:
                call("cuMemcpyHtoD_v2", [Q, P, Z], ptr, arr, C.sizeof(arr))
            return ptr

        out = (F * (3 * n))()
        params = [upload(Q, (a for a, _ in h)), upload(U, (b for _, b in h)), U(n),
                  upload(Q, (a for a, _, _ in v)), upload(U, (b for _, b, _ in v)),
                  upload(F, (w for _, _, w in v)), U(m), I(sign), dev(C.sizeof(out))]
        args = (P * len(params))(*(C.addressof(x) for x in params))
        call("cuLaunchKernel", [P, U, U, U, U, U, U, U, P, P, P],
             fn, (n + 63) // 64, 1, 1, 64, 1, 1, 0, None, args, None)
        call("cuCtxSynchronize", [])
        call("cuMemcpyDtoH_v2", [P, Q, Z], out, params[-1], C.sizeof(out))
        for i, (hole, rank) in enumerate(h):
            valid = [(r, w) for mask, r, w in v if not mask & hole]
            mass = sum(w for _, w in valid)
            value = sum(w * ((rank > r) - (rank < r)) for r, w in valid)
            observed = tuple(out[3*i:3*i+3])
            if observed != (mass, value, mass * sign):
                raise ValueError(f"fixture {n}x{m}, row {i}: got {observed}, expected {(mass, value, mass * sign)}")
        print(f"{n} x {m}: all {3*n} fields match exactly")
    finally:
        for ptr in reversed(buffers):
            call("cuMemFree_v2", [Q], ptr)


def main():
    call("cuInit", [U], 0)
    device, ctx, mod, fn = I(), P(), P(), P()
    call("cuDeviceGet", [C.POINTER(I), I], C.byref(device), 0)
    label = C.create_string_buffer(128)
    call("cuDeviceGetName", [P, I, I], label, len(label), device)
    print("CUDA device:", label.value.decode())
    call("cuDevicePrimaryCtxRetain", [C.POINTER(P), I], C.byref(ctx), device)
    try:
        call("cuCtxSetCurrent", [P], ctx)
        image = C.create_string_buffer(Path(__file__).with_name("driver-audit.ptx").read_bytes())
        call("cuModuleLoadData", [C.POINTER(P), P], C.byref(mod), image)
        call("cuModuleGetFunction", [C.POINTER(P), P, C.c_char_p], C.byref(fn), mod, b"audit_terminal")
        for n, m, sign in ((1081, 1081, 1), (67, 131, -1), (3, 0, -1)):
            fixture(n, m, sign, fn)
    finally:
        if mod:
            call("cuModuleUnload", [P], mod)
        call("cuCtxSetCurrent", [P], None)
        call("cuDevicePrimaryCtxRelease_v2", [I], device)


if __name__ == "__main__":
    main()
