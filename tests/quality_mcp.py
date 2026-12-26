"""Regression test for the --quality stdio extension. No live drawing is needed."""
import base64
import json
from pathlib import Path
import subprocess
import sys
import tempfile

def run(command, modern):
    proc = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    def rpc(method, **params):
        if modern:
            params["_meta"]={"io.modelcontextprotocol/protocolVersion":"2026-07-28",
                             "io.modelcontextprotocol/clientCapabilities":{}}
        packet=dict(jsonrpc="2.0",method=method,params=params,id=1)
        proc.stdin.write(json.dumps(packet).encode()+b"\n")
        proc.stdin.flush()
        result=json.loads(proc.stdout.readline())
        assert "error" not in result, result.get("error")
        return result["result"]
    def tool(name, error=None, **args):
        if modern and name != "batch":
            args["project"]="cb_preflight_test"
        result=rpc("tools/call",name=name,arguments=args)
        v=result["structuredContent"]
        assert v.get("error",{}).get("code")==error, str(v)[:450]
        if name=="preview" and not error:
            assert base64.b64decode(result["content"][1]["data"]).startswith(b"\x89PNG")
        return v
    try:
        if not modern:
            assert rpc("initialize",protocolVersion="2025-06-18")["serverInfo"]["name"].lower()=="cadbereit"
            proc.stdin.write(b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
        items=rpc("tools/list")["tools"]
        assert {"check","autofix","draw","preview","inspect","revise","export"} <= {x["name"] for x in items}
        assert all(isinstance(s,dict) for t in items for s in t["inputSchema"]["properties"].values())
        env=tool("inspect",topic="environment")
        assert env["quality"] and env["server"]=="CADBereit"
        model='v=detail(title="Test",scale=1) | polyline([(0,0),(160,0),(160,90),(0,90)],closed="yes")'
        sheet='\np=sheet("A3",scale=1,views=[v],title="Test")\n'
        r=tool("draw",code=model+' | note("A",at=(90,30)) | note("B",at=(90,30))'+sheet)
        assert r["layout"]["issue_count"]==1
        assert tool("check")["issues"][0]["code"]=="LABEL_OVERLAP"
        focus=tool("preview",issue=0,pixels=400,expect_rev=r["rev"])
        assert focus["focus"]["sheet"]=="p" and not focus["ok"]
        tool("preview",issue=1,error="UNKNOWN_ISSUE")
        tool("preview",issue=0,view="p",error="ARGUMENT")
        if "--fixtures" in sys.argv:
            job={"id":"part","source":"part.ap"}
            group=tool("batch",jobs=[job,{"id":"bad","source":"invalid.ap"}])
            assert group["status"]=="needs_attention" and group["failed"]==1, group
            assert group["results"][0]["status"]=="layout_only"
            assert group["results"][1]["code"]=="LAYOUT_REVIEW"
            assert tool("batch",jobs=[job])["complete"]
            tool("batch",jobs=[job,dict(job,id="PART")],error="ARGUMENT")
            tool("batch",jobs=[dict(job,source="../part.ap")],error="PATH_DENIED")
            assert tool("check")["issues"][0]["code"]=="LABEL_OVERLAP"
        checks=tool("inspect",query="checks")
        assert checks["requirements_ready"] and not checks["ready"]
        assert tool("autofix",expect_rev=r["rev"])["fixed"]==1
        assert tool("preview",view="p",pixels=480)["ok"]
        assert tool("check")["issue_count"]==1
        tool("autofix",error="REVISION_CONFLICT",expect_rev=r["rev"]+10)
        tool("tx",action="reset")
        tool("draw",code=model+' | measure("x",(20,20),(140,20),at=40) | line((80,35),(80,48))'+sheet)
        bad=tool("export",error="LAYOUT_REVIEW",paths=["blocked.pdf"],strict_layout=True)
        assert bad["files"]==[] and bad["status"]=="draft"
        if modern:
            tool("tx",action="close")
        print("PASS", "per-request" if modern else "stdio", env["server"], env["version"],len(items),"tools")
    finally:
        proc.stdin.close()
        assert proc.wait(timeout=20)==0

if __name__=="__main__":
    with tempfile.TemporaryDirectory() as root:
        if "--fixtures" in sys.argv:
            model='v=detail(title="Test",scale=1) | polyline([(0,0),(160,0),(160,90),(0,90)],closed="yes")'
            Path(root,"part.ap").write_text(model,encoding="utf8")
            Path(root,"invalid.ap").write_text(model+' | measure("x",(20,20),(140,20),at=40) | line((80,35),(80,48))',encoding="utf8")
        cmd=[str(Path(sys.argv[1]).resolve()),"mcp","--quality","--root",root]
        for protocol in (False,True):
            run(cmd,protocol)
