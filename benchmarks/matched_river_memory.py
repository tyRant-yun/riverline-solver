"""Capture Windows peak for the matched solver subprocess, not its reader."""
import ctypes as c
from ctypes import wintypes as w
import importlib
import json
from statistics import median
import subprocess
import sys

if sys.platform != "win32":
    raise SystemExit("This benchmark reads native Windows process counters.")
bench = importlib.import_module("matched_river_pilot")
real_run = subprocess.run
samples = {"old": [], "new": []}
class Counters(c.Structure):
    _fields_ = [("cb",w.DWORD),("PageFaultCount",w.DWORD)] + [
        (name,c.c_size_t) for name in (
            "PeakWorkingSetSize","WorkingSetSize","QuotaPeakPagedPoolUsage",
            "QuotaPagedPoolUsage","QuotaPeakNonPagedPoolUsage","QuotaNonPagedPoolUsage",
            "PagefileUsage","PeakPagefileUsage")]
read_mem = c.WinDLL("psapi",use_last_error=True).GetProcessMemoryInfo
read_mem.argtypes = [w.HANDLE,c.POINTER(Counters),w.DWORD]
read_mem.restype = w.BOOL

def run(args, *, check=False, timeout=None, capture_output=False, **kw):
    step=str(args[1])
    label="old" if step=="measure-general-postflop" else "new" if "half-pot" in args[1:4] else None
    if label is None:
        return real_run(args,check=check,timeout=timeout,capture_output=capture_output,**kw)
    if capture_output:
        kw["stdout"]=kw["stderr"]=subprocess.PIPE
    with subprocess.Popen(args,**kw) as child:
        try:
            out,err=child.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            child.kill()
            child.communicate()
            raise
        status=child.returncode
        result=subprocess.CompletedProcess(args,status,out,err)
        if check:
            result.check_returncode()
        mem=Counters()
        mem.cb=c.sizeof(mem)
        if not read_mem(w.HANDLE(int(child._handle)), c.byref(mem), mem.cb):
            raise OSError(c.get_last_error(), "GetProcessMemoryInfo")
        samples[label].append({"peak_working_set_bytes":mem.PeakWorkingSetSize,
                               "peak_committed_bytes":mem.PeakPagefileUsage})
        return result
subprocess.run=run
try:
    bench.main()
finally:
    subprocess.run=real_run

assert all(len(x)==len(bench.ORDERS) for x in samples.values())
median_values={k:{field:median(row[field] for row in raw) for field in raw[0]}
               for k,raw in samples.items()}
print(json.dumps({"peaks":median_values,"samples":samples}))