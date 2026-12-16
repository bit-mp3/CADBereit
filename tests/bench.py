"""Fresh process and long-lived single-client timings. Run after functional tests."""
import json,os,platform,statistics,subprocess,sys,tempfile,time,shutil
from pathlib import Path
from stdio import process,root,binary

def peak(p):
    if os.name!="nt":
        try:
            status=Path(f"/proc/{p.pid}/status").read_text()
            high=next(line for line in status.splitlines() if line.startswith("VmHWM:"))
            return int(high.split()[1])*1024
        except (OSError,StopIteration):
            return None
    import ctypes as c
    from ctypes import wintypes as w
    class Counters(c.Structure):
        _fields_=[("cb",w.DWORD),("faults",w.DWORD)]+[(s,c.c_size_t)for s in
           ("peak","ws","pp","p","np","n","page","maxpage")]
    obj=Counters()
    obj.cb=c.sizeof(obj)
    read=c.WinDLL("psapi",use_last_error=True).GetProcessMemoryInfo
    read.argtypes=(w.HANDLE,c.POINTER(Counters),w.DWORD)
    read.restype=w.BOOL
    assert read(p._handle,c.byref(obj),obj.cb)
    return obj.peak

def bench(folder,source,key,old,new):
    f=folder/(source+'.ap')
    shutil.copyfile(root/'examples'/f.name,f)
    def cli(*args):
        p=subprocess.run([binary,*args],cwd=folder,capture_output=True,timeout=60)
        assert not p.returncode,p.stderr
        return p.stdout
    def series(n,func):
        ms=[]
        for i in range(n):
            start=time.perf_counter_ns()
            func(i)
            ms.append(round((time.perf_counter_ns()-start)/1e6,3))
        return {"median_ms":statistics.median(ms),"samples_ms":ms}
    startup=series(7,lambda _:cli("--version"))
    cold=series(7,lambda _:cli("eval",f.name))
    with process(folder) as (tool,p):
        summary=tool("eval",{"source":f.name})["summary"]
        def edit(i):
            v=tool("eval",dict(code=f"set {key}={new if i%2==0 else old}"))
            assert v["committed"]
        rebuild=series(9,edit)
        edit(9)
        def output(i,formats):
            tool("export",{"paths":[f"{source}/{len(formats)}-{i}.{s}" for s in formats]})
        writing=series(5,lambda i:output(i,["dxf"]))
        bundle=series(5,lambda i:output(i,["dxf","pdf","png"]))
        peak_bytes=peak(p)
    return dict(model=source,source_bytes=f.stat().st_size,summary=summary,
                change=[key,old,new],startup=startup,cli_eval=cold,
                mcp_edit=rebuild,mcp_dxf=writing,mcp_dxf_pdf_png=bundle,
                mcp_peak_rss_bytes=peak_bytes,
                bytes={s:(folder/source/f'3-0.{s}').stat().st_size for s in ['dxf','pdf','png']})
if __name__=="__main__":
    with tempfile.TemporaryDirectory() as td:
        folder=Path(td)
        report={"platform":platform.platform(),"cpu":platform.processor(),"logical_cores":os.cpu_count(),
            "binary_bytes":binary.stat().st_size,"runs":[bench(folder,*args)for args in
            [("room","W",6000,7200),("two_storey","H",3200,3600)]]}
        print(json.dumps(report,indent=2,ensure_ascii=False))
