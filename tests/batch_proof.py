"""Opt-in live AutoCAD verification on a new local folder and five test sources."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import time

app=Path(sys.argv[1]).resolve()
source=Path(sys.argv[2]).resolve()
root=Path(sys.argv[3]).resolve()
root.mkdir(parents=True,exist_ok=False)
frames=[(4200,2350,34),(2400,1500,20.5),(3800,1850,26),(3800,1850,26),(110,70,.68)]
jobs=[]
for n,frame in enumerate(frames,1):
    name=f"CB0{n}"
    src=name+".ap"
    (root/src).write_bytes((source/src).read_bytes())
    jobs.append(dict(id=name,source=src,plot_frame=frame))
def run(name, rows):
    p=subprocess.Popen([app,"mcp","--quality","--autocad","--dwg","--cad","--root",root],
                       stdin=subprocess.PIPE,stdout=subprocess.PIPE,cwd=root)
    try:
        def call(method,**params):
            packet={"jsonrpc":"2.0","method":method,"params":params,"id":1}
            p.stdin.write(json.dumps(packet).encode()+b"\n")
            p.stdin.flush()
            r=json.loads(p.stdout.readline())
            assert "error" not in r,r.get("error")
            return r["result"]
        call("initialize",protocolVersion="2025-06-18")
        p.stdin.write(b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
        packet=call("tools/call",name="batch",arguments={"proof":True,"out":"plots","jobs":rows})
        result=packet["structuredContent"]
        (root/(name+".json")).write_text(json.dumps(result,ensure_ascii=False,indent=2),"utf8")
        assert not packet["isError"],str(result)[:320]
        print(name, result["status"], result["elapsed_ms"],[(v["id"],v["status"],v.get("code")) for v in result["results"]],flush=True)
        return result
    finally:
        p.stdin.close()
        p.wait(timeout=20)

bad=[dict(j) for j in jobs]
bad[1]["plot_frame"]=[0,0,.1]
r1=run("interrupted",bad)
assert r1["failed"]==1 and not r1["complete"] and r1["results"][1]["code"]=="PLOT_REVIEW",str(r1)[:800]
before={p:p.stat().st_mtime_ns for p in (root/"plots").iterdir()}
r2=run("resumed",jobs)
assert r2["complete"] and r2["reused"]==r1["plotted"] and r2["plotted"]+r2["reused"]==5
assert all(p.stat().st_mtime_ns==stamp for p,stamp in before.items())
for row in r2["results"]:
    dwg,pdf,receipt=[root/f for f in row["files"]]
    record=json.loads(receipt.read_text("utf8"))
    assert record["audit"]==record["colored_pixels"]==record["substitutions"]==0
    assert record["sha256"]["dxf"]==hashlib.sha256((source/(row["id"]+".dxf")).read_bytes()).hexdigest()
    for f in [dwg,pdf]:
        assert hashlib.sha256(f.read_bytes()).hexdigest()==record["sha256"][f.suffix[1:]]
# Protect the real results. Only the duplicate in the fixture is modified.
for name in r2["results"][0]["files"]:
    clone=root/"plots"/Path(name).name.replace("CB01-","copy-")
    clone.write_bytes((root/name).read_bytes()+(b" manual change" if name.endswith(".pdf") else b""))
modified=(root/"plots"/Path(r2["results"][0]["files"][1]).name.replace("CB01-","copy-"))
prior=modified.read_bytes()
r3=run("protection",[dict(jobs[0],id="copy"),*jobs])
assert r3["failed"]==1 and r3["results"][0]["code"]=="OUTPUT_CHANGED" and r3["reused"]==5
assert modified.read_bytes()==prior
print("PASS: printed, resumed across sessions, protected edited output")
