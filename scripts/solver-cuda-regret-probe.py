"""CUDA-driver-only batching feasibility experiment; NOT an integrated solver.

Inputs are deterministic synthetic positive/negative regret buffers in the same
action-major layout as upstream. This measures one DCFR primitive, not poker
quality or end-to-end solve speed. No toolkit, driver installation or torch.
"""
import ctypes as C
import json
import time
import numpy as np

PTX = r'''
.version 6.0
.target sm_52
.address_size 64
.visible .entry regret_match(.param .u64 src, .param .u64 dst,
 .param .u32 hands, .param .u32 rows, .param .u32 actions) {
 .reg .pred %p<5>;
 .reg .b32 %r<18>;
 .reg .b64 %rd<10>;
 .reg .f32 %f<10>;
 ld.param.u64 %rd1, [src]; ld.param.u64 %rd2, [dst];
 ld.param.u32 %r1, [hands]; ld.param.u32 %r2, [rows]; ld.param.u32 %r3, [actions];
 mov.u32 %r4, %ctaid.x; mov.u32 %r5, %ntid.x; mov.u32 %r6, %tid.x;
 mad.lo.u32 %r7, %r4, %r5, %r6;
 mul.lo.u32 %r8, %r1, %r2; setp.ge.u32 %p1, %r7, %r8; @%p1 bra DONE;
 div.u32 %r9, %r7, %r1; rem.u32 %r10, %r7, %r1;
 mul.lo.u32 %r11, %r9, %r3; mad.lo.u32 %r12, %r11, %r1, %r10;
 mov.u32 %r13, 0; mov.f32 %f1, 0f00000000;
SUM:
 mad.lo.u32 %r14, %r13, %r1, %r12; mul.wide.u32 %rd3, %r14, 4;
 add.u64 %rd4, %rd1, %rd3; ld.global.f32 %f2, [%rd4];
 max.f32 %f3, %f2, 0f00000000; add.f32 %f1, %f1, %f3;
 add.u32 %r13, %r13, 1; setp.lt.u32 %p2, %r13, %r3; @%p2 bra SUM;
 cvt.rn.f32.u32 %f4, %r3; div.rn.f32 %f5, 0f3f800000, %f4;
 setp.gt.f32 %p3, %f1, 0f00000000; mov.u32 %r13, 0;
WRITE:
 mad.lo.u32 %r14, %r13, %r1, %r12; mul.wide.u32 %rd3, %r14, 4;
 add.u64 %rd4, %rd1, %rd3; ld.global.f32 %f2, [%rd4]; max.f32 %f3, %f2, 0f00000000;
 div.rn.f32 %f6, %f3, %f1; selp.f32 %f7, %f6, %f5, %p3;
 add.u64 %rd5, %rd2, %rd3; st.global.f32 [%rd5], %f7;
 add.u32 %r13, %r13, 1; setp.lt.u32 %p4, %r13, %r3; @%p4 bra WRITE;
DONE: ret;
}
'''

def main():
    started = time.perf_counter()
    driver = C.WinDLL('nvcuda.dll')
    def api(name, types):
        fn = getattr(driver, name); fn.argtypes = types; fn.restype = C.c_int
        def call(*args):
            code = fn(*args)
            if code:
                raise RuntimeError(f'{name}: CUDA error {code}')
        return call
    ptr = C.c_void_p; u64 = C.c_uint64; uint = C.c_uint
    init = api('cuInit', [uint]); init(0)
    device = C.c_int(); api('cuDeviceGet', [C.POINTER(C.c_int), C.c_int])(C.byref(device), 0)
    ctx = ptr(); api('cuCtxCreate_v2', [C.POINTER(ptr), uint, C.c_int])(C.byref(ctx), 0, device)
    module = ptr(); api('cuModuleLoadData', [C.POINTER(ptr), ptr])(C.byref(module), C.cast(C.c_char_p(PTX.encode()), ptr))
    kernel = ptr(); api('cuModuleGetFunction', [C.POINTER(ptr), ptr, C.c_char_p])(C.byref(kernel), module, b'regret_match')
    cold_init_ms = (time.perf_counter()-started)*1000
    hands, rows, actions = 1176, 1024, 4
    rng = np.random.default_rng(20261209)
    source = rng.standard_normal((rows, actions, hands), dtype=np.float32)
    # Include all-negative and all-zero columns: uniform fallback must agree.
    source[:2] = -np.abs(source[:2]); source[2] = 0
    output = np.empty_like(source)
    a, b = u64(), u64()
    alloc = api('cuMemAlloc_v2', [C.POINTER(u64), C.c_size_t])
    alloc(C.byref(a), source.nbytes); alloc(C.byref(b), source.nbytes)
    upload = api('cuMemcpyHtoD_v2', [u64, ptr, C.c_size_t])
    download = api('cuMemcpyDtoH_v2', [ptr, u64, C.c_size_t])
    sync = api('cuCtxSynchronize', [])
    launch = api('cuLaunchKernel', [ptr, uint, uint, uint, uint, uint, uint, uint, ptr, C.POINTER(ptr), ptr])
    params = [a, b, uint(hands), uint(rows), uint(actions)]
    param_ptrs = (ptr*len(params))(*[C.cast(C.byref(v), ptr) for v in params])
    def dispatch():
        launch(kernel, (rows*hands+255)//256, 1, 1, 256, 1, 1, 0, None, param_ptrs, None)
    start = time.perf_counter(); upload(a, source.ctypes.data, source.nbytes); upload_ms = (time.perf_counter()-start)*1000
    dispatch(); sync()  # warm kernel before measuring
    start = time.perf_counter()
    for _ in range(20): dispatch()
    sync(); kernel_ms = (time.perf_counter()-start)*1000/20
    start = time.perf_counter(); download(output.ctypes.data, b, output.nbytes); download_ms = (time.perf_counter()-start)*1000
    start = time.perf_counter()
    positive = np.maximum(source, 0); total = positive.sum(axis=1, keepdims=True)
    expected = np.divide(positive, total, out=np.full_like(positive, 1/actions), where=total>0)
    cpu_ms = (time.perf_counter()-start)*1000
    error = float(np.max(np.abs(output-expected)))
    assert error <= 2e-7, error
    print(json.dumps({'experiment':'cuda-driver-regret-matching/1','integratedSolver':False,
      'data':'deterministic synthetic regret buffers; no poker quality claim',
      'shape':[rows,actions,hands],'bufferBytes':source.nbytes,'gpuAllocatedBytes':source.nbytes*2,
      'coldInitPtxJitMs':cold_init_ms,'hostToDeviceMs':upload_ms,'kernelMs':kernel_ms,
      'deviceToHostMs':download_ms,'numpyCpuMs':cpu_ms,'maxAbsError':error,
      'warmTransferAndKernelMs':upload_ms+kernel_ms+download_ms}))
    api('cuMemFree_v2', [u64])(a); api('cuMemFree_v2', [u64])(b)
    api('cuModuleUnload', [ptr])(module); api('cuCtxDestroy_v2', [ptr])(ctx)

if __name__ == '__main__': main()
