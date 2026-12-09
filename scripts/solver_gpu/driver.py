"""Small CUDA Driver API adapter. GPU computation is implemented by local PTX."""
import ctypes as C
import numpy as np

class Device:
    def __init__(self,ptx):
        self.dll=C.WinDLL('nvcuda.dll');self.buffers=[];self.bytes=0;self.functions={}
        self.call('cuInit',[C.c_uint],0)
        device=C.c_int();self.call('cuDeviceGet',[C.POINTER(C.c_int),C.c_int],C.byref(device),0)
        self.ctx=C.c_void_p();self.call('cuCtxCreate_v2',[C.POINTER(C.c_void_p),C.c_uint,C.c_int],C.byref(self.ctx),0,device)
        self.free_before,self.total=self.memory()
        self.module=C.c_void_p();self.call('cuModuleLoadData',[C.POINTER(C.c_void_p),C.c_void_p],C.byref(self.module),C.cast(C.c_char_p(ptx.encode()),C.c_void_p))
    def call(self,name,types,*args):
        fn=getattr(self.dll,name);fn.argtypes=types;fn.restype=C.c_int;code=fn(*args)
        if code:
            error=C.c_char_p();get=self.dll.cuGetErrorString;get.argtypes=[C.c_int,C.POINTER(C.c_char_p)];get.restype=C.c_int;get(code,C.byref(error))
            raise RuntimeError(f'{name}: CUDA{code} {error.value.decode() if error.value else ""}')
    def memory(self):
        free=C.c_size_t();total=C.c_size_t();self.call('cuMemGetInfo_v2',[C.POINTER(C.c_size_t),C.POINTER(C.c_size_t)],C.byref(free),C.byref(total));return free.value,total.value
    def upload(self,array):
        array=np.ascontiguousarray(array);ptr=C.c_uint64();self.call('cuMemAlloc_v2',[C.POINTER(C.c_uint64),C.c_size_t],C.byref(ptr),array.nbytes)
        self.buffers.append(ptr);self.bytes+=array.nbytes
        self.call('cuMemcpyHtoD_v2',[C.c_uint64,C.c_void_p,C.c_size_t],ptr,array.ctypes.data,array.nbytes);return ptr
    def read(self,ptr,shape,dtype=np.float32):
        out=np.empty(shape,dtype=dtype);self.call('cuMemcpyDtoH_v2',[C.c_void_p,C.c_uint64,C.c_size_t],out.ctypes.data,ptr,out.nbytes);return out
    def launch(self,name,count,args):
        if name not in self.functions:
            f=C.c_void_p();self.call('cuModuleGetFunction',[C.POINTER(C.c_void_p),C.c_void_p,C.c_char_p],C.byref(f),self.module,name.encode());self.functions[name]=f
        pointers=(C.c_void_p*len(args))(*[C.cast(C.byref(a),C.c_void_p) for a in args])
        self.call('cuLaunchKernel',[C.c_void_p,C.c_uint,C.c_uint,C.c_uint,C.c_uint,C.c_uint,C.c_uint,C.c_uint,C.c_void_p,C.POINTER(C.c_void_p),C.c_void_p],self.functions[name],(count+127)//128,1,1,128,1,1,0,None,pointers,None)
    def sync(self):self.call('cuCtxSynchronize',[])
    def timed_launch(self,name,count,args):
        start=C.c_void_p();end=C.c_void_p()
        for event in [start,end]:self.call('cuEventCreate',[C.POINTER(C.c_void_p),C.c_uint],C.byref(event),0)
        self.call('cuEventRecord',[C.c_void_p,C.c_void_p],start,None);self.launch(name,count,args);self.call('cuEventRecord',[C.c_void_p,C.c_void_p],end,None)
        self.call('cuEventSynchronize',[C.c_void_p],end);elapsed=C.c_float();self.call('cuEventElapsedTime',[C.POINTER(C.c_float),C.c_void_p,C.c_void_p],C.byref(elapsed),start,end)
        for event in [start,end]:self.call('cuEventDestroy_v2',[C.c_void_p],event)
        return elapsed.value
    def close(self):
        for ptr in reversed(self.buffers):self.call('cuMemFree_v2',[C.c_uint64],ptr)
        self.call('cuModuleUnload',[C.c_void_p],self.module);self.call('cuCtxDestroy_v2',[C.c_void_p],self.ctx)
