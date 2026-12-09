"""Current host-process receipt (avoids measuring Windows venv launch shim)."""
import ctypes as C
import os
def peak_working_set():
    if os.name!='nt':return None
    class Counters(C.Structure):_fields_=[('cb',C.c_uint),('faults',C.c_uint),('sizes',C.c_size_t*9)]
    data=Counters();data.cb=C.sizeof(data);dll=C.WinDLL('psapi');fn=dll.GetProcessMemoryInfo;fn.argtypes=[C.c_void_p,C.c_void_p,C.c_uint];fn.restype=C.c_int
    return int(data.sizes[0]) if fn(C.c_void_p(-1),C.byref(data),C.sizeof(data)) else None
