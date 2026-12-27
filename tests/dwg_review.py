"""Check review_dwg gating and copy-only validation without launching CAD."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

exe = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as root:
    src = Path(root) / "base.dwg"
    src.write_bytes(b"AC1032fixture")
    for flags in [[], ["--quality"], ["--autocad"], ["--quality", "--autocad"]]:
        with subprocess.Popen([exe,"mcp","--root",root,*flags],stdin=subprocess.PIPE,stdout=subprocess.PIPE) as p:
            def rpc(method, **params):
                p.stdin.write(json.dumps(dict(jsonrpc="2.0",method=method,params=params,id=1)).encode()+b"\n")
                p.stdin.flush()
                return json.loads(p.stdout.readline())["result"]
            rpc("initialize",protocolVersion="2025-06-18")
            p.stdin.write(b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
            names={t["name"] for t in rpc("tools/list")["tools"]}
            listed="review_dwg" in names
            assert not {"proof_dwg","understand_dwg"} & names
            assert listed==(len(flags)==2)
            if listed:
                for args,code in [
                    ({"trusted":False},"ARGUMENT"),
                    ({"out":"copy.dwg"},"ARGUMENT"),
                    ({"mode":"repair_database","out":"base.dwg","source_sha256":"a"*64},"SOURCE_PROTECTED"),
                    ({"mode":"fix_labels","out":"copy.dwg","source_sha256":"a"*64},"ARGUMENT"),
                    ({"mode":"repair_database","out":"copy.dwg"},"ARGUMENT"),
                    ({"mode":"repair","out":"copy.dwg"},"ARGUMENT"),
                    ({"mode":"repair","out":"base.dwg","source_sha256":"a"*64},"SOURCE_PROTECTED"),
                    ({"mode":"repair_database","out":"copy.dwg","source_sha256":"a"*64},"SOURCE_CHANGED"),
                    ({"drawing":"../escape.dwg"},"PATH_DENIED"),
                ]:
                    req={"drawing":src.name,"trusted":True,**args}
                    result=rpc("tools/call",name="review_dwg",arguments=req)["structuredContent"]
                    assert result["error"]["code"]==code and result["committed"] is False,result
            p.stdin.close()
            assert p.wait(timeout=10)==0
    assert src.read_bytes()==b"AC1032fixture" and list(Path(root).iterdir())==[src]
    if "--package" in sys.argv:
        import hashlib
        sha=hashlib.sha256(src.read_bytes()).hexdigest()
        for flags in [[], ["--quality"], ["--quality","--autocad"]]:
            with subprocess.Popen([exe,"mcp","--auto-dwg","--root",root,*flags],stdin=subprocess.PIPE,stdout=subprocess.PIPE) as p:
                rpc("initialize",protocolVersion="2025-06-18")
                p.stdin.write(b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
                names={t["name"] for t in rpc("tools/list")["tools"]}
                assert ("understand_dwg" in names)==("--quality" in flags)
                assert ("proof_dwg" in names)==("--autocad" in flags)
                queries=[
                    ("understand_dwg",{"query":"a","section":"all"},"ARGUMENT"),
                    ("understand_dwg",{"offset":80001},"ARGUMENT"),
                    ("understand_dwg",{"source_sha256":"a"*64},"SOURCE_CHANGED"),
                    ("proof_dwg",{"trusted":False,"out":"plots"},"ARGUMENT"),
                    ("proof_dwg",{"out":"plots","layouts":[]},"ARGUMENT"),
                    ("proof_dwg",{"out":"plots","preview":7},"ARGUMENT"),
                    ("proof_dwg",{"out":"base.dwg"},"SOURCE_PROTECTED"),
                    ("proof_dwg",{"out":"../escape"},"PATH_DENIED"),
                    ("proof_dwg",{"out":"plots","source_sha256":"a"*64},"SOURCE_CHANGED"),
                ]
                for tool,args,code in queries:
                    if tool not in names:continue
                    req={"drawing":src.name,"source_sha256":sha}
                    if tool=="proof_dwg":req["trusted"]=True
                    result=rpc("tools/call",name=tool,arguments={**req,**args})["structuredContent"]
                    assert result["error"]["code"]==code and result["committed"] is False,result
                p.stdin.close()
                assert p.wait(timeout=10)==0
        assert src.read_bytes()==b"AC1032fixture" and list(Path(root).iterdir())==[src]
print("PASS profile gating, trust, traversal, source protection, stale hashes")
