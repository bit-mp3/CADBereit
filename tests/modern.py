"""Modern per-request metadata and old handshake over stdio in the same process."""
import json,sys,tempfile,subprocess
from pathlib import Path
src=Path(__file__).resolve().parents[1]
def test(exe,folder):
    with subprocess.Popen([exe,"mcp","--root",folder],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)as p:
        i=0
        def call(method,args=None,version="2026-07-28",err=None,notify=False):
            nonlocal i
            i+=1
            q=dict(jsonrpc="2.0",method=method,params=args or {})
            if not notify:q["id"]=str(i)
            if version:q["params"]["_meta"]={"io.modelcontextprotocol/protocolVersion":version,"io.modelcontextprotocol/clientCapabilities":{}}
            p.stdin.write(json.dumps(q,ensure_ascii=False).encode("utf-8")+b"\n")
            p.stdin.flush()
            if notify:return
            r=json.loads(p.stdout.readline())
            assert r["id"]==str(i)
            if err:
                assert r["error"]["code"]==err,r
                return r["error"]
            assert "error" not in r,r.get('error')
            if version:
                assert r["result"]["resultType"]=="complete"
                assert r["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"]=="cadbereit"
            return r["result"]
        def tool(name,key=None,bad=None,**arguments):
            if key is not None: arguments["project"]=key
            r=call("tools/call",dict(name=name,arguments=arguments))
            v=r["structuredContent"]
            assert json.loads(r["content"][0]["text"])==v
            assert v.get('error',{}).get('code')==bad and r['isError']==bool(bad),v.get('error',{})
            return v
        try:
            d=call("server/discover")
            assert '2026-07-28' in d['supportedVersions'] and d['cacheScope']=='private' and d['ttlMs']>=0
            call("server/discover",version=None,err=-32602)
            call("tools/list",{'_meta':{'io.modelcontextprotocol/protocolVersion':'2026-07-28'}},version=None,err=-32602)
            assert "2026-07-28" in call("tools/list",version="2099-01-01",err=-32022)["data"]["supported"]
            tools=call("tools/list")
            assert len(tools['tools'])==5 and tools['cacheScope']=="private"
            for t in tools['tools']:
                if t['name']=="revise":
                    assert 'project' not in t['inputSchema']['properties']
                    assert 'source_sha256' in t['inputSchema']['required']
                    continue
                assert 'project'in t['inputSchema']['properties']
                assert ("project" in t["inputSchema"].get("required",[]))==(t["name"]!="inspect")
                assert not set(t['inputSchema'])&{'oneOf','allOf','anyOf'}
            assert 'dwg' in tool("inspect",topic="environment")
            drawing="example.dxf"
            (folder/drawing).write_bytes((src/"studio/Flange-A.dxf").read_bytes())
            info=tool("inspect",drawing=drawing,query="editable()")
            assert info["additions"]["dimension"] and info["additions"]["dimension_style"]=="Standard"
            args=dict(drawing=drawing,source_sha256=info["source_sha256"],
                      operations=[dict(op="dimension",axis="x",start=[0,5],end=[300,5],at=[135,-35],layer="Contour")])
            preview=tool("revise",**args,dry_run=True)
            saved=tool("revise",**args,out="sized.dxf")
            assert len(saved["verified"]["created"])==1 and preview["result_sha256"]==saved["result_sha256"]
            checked=tool("inspect",drawing="sized.dxf",query='geometry(type="DIMENSION")')
            assert checked["entities"][-1]["measurement"]==300
            assert len(tool("inspect","notyet",query="templates")["forms"])>=2
            assert "code" in tool("inspect",topic="album")
            later=tool("inspect",topic="continuation")["code"]
            assert 'start="010"' in later and 'volume="015"' in later
            for name,args in [("eval",{"source":"room.ap"}),("tx",{"action":"checkpoint"}),("export",{"bundle":"bad"}),("inspect",{"query":"rooms"})]:
                error=call("tools/call",dict(name=name,arguments=args),err=-32602)
                assert "project" in error["message"]
            for a in ({"query":"checks"},{"lint":True},{"view":"sheet1"},{"id":"room1"}):
                e=call("tools/call",dict(name="inspect",arguments=dict(a,project="missing")),err=-32602)
                assert "not open" in e["message"]
            for i in range(6):
                assert tool("eval","dry"+str(i),source="room.ap",dry_run=True)['rev']==0
                tool("eval","bad"+str(i),code="a=1/0",bad="DIV_ZERO")
            assert tool("eval","A",source="room.ap")['rev']==1
            assert tool("eval","B",source="room.ap")['rev']==1
            tool("tx","A",action="checkpoint")
            assert tool("eval","A",code="set W=7200",expect_rev=1)['committed']
            for key,area in (("A",28.8),("B",24)):
                assert tool("inspect",key,id="room1",query="area")["area"]==area
            assert tool("inspect")["rev"]==0
            assert tool("inspect","unknown")['rev']==0
            assert tool("export","A",paths=["user/plan.dxf"])['files'][0]['status']=='ok'
            tool('tx','A',action='rollback',tag='default')
            assert tool("inspect","A",id="room1",query="area")["area"]==24
            call("tools/call",dict(name='eval',arguments=dict(project='../bad',code='set W=1')),err=-32602)
            call("initialize",dict(protocolVersion="2025-11-25",capabilities={},clientInfo={"name":"legacy","version":"1"}),version=None)
            call("notifications/initialized",version=None,notify=True)
            assert len(call("tools/list",version=None)['tools'])==5
            r=call("tools/call",dict(name="inspect",arguments={}),version=None)
            assert r["structuredContent"]["rev"]==0
            assert tool("inspect","B",id="room1",query="area")["area"]==24
            assert tool("tx","A",action="close")["status"]=="closed"
            assert tool("inspect","A")["rev"]==0
            assert tool("inspect","B",id="room1",query="area")["area"]==24
            assert tool("eval","A",source="room.ap")['rev']==1
        finally:
            p.stdin.close()
            assert p.wait(timeout=12)==0
if __name__=="__main__":
    with tempfile.TemporaryDirectory()as d:
        folder=Path(d)
        (folder/"room.ap").write_bytes((src/"examples/room.ap").read_bytes())
        test(Path(sys.argv[1]).resolve(),folder)
        print("MCP 2026-07-28 discovery, per-request metadata, two named projects, legacy isolation OK")
