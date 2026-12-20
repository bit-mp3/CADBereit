"""MCP SDK client, separate from the raw JSON-RPC integration test."""
from pathlib import Path
import tempfile,sys,asyncio,json
from mcp import ClientSession,StdioServerParameters
from mcp.client.stdio import stdio_client
async def run():
    with tempfile.TemporaryDirectory() as tmp:
        dwg="--dwg" in sys.argv[2:]
        params=StdioServerParameters(command=str(Path(sys.argv[1]).resolve()),args=["mcp","--root",tmp]+(["--dwg"] if dwg else []))
        async with stdio_client(params) as streams:
            async with ClientSession(*streams) as s:
                meta=await s.initialize()
                assert {t.name for t in (await s.list_tools()).tools}=={"eval","inspect","tx","export","revise"}
                shared=(await s.call_tool("inspect",arguments={"topic":"environment"})).structuredContent["catalog"] in {"CADBereit","CADBereit"}
                code=Path("agents/share/workshop.ap" if shared else "examples/workshop.ap").read_text(encoding="utf-8")
                r=await s.call_tool("eval",arguments={"code":code})
                assert not r.isError and r.structuredContent['rev']==1,r.content[0].text
                r=await s.call_tool("inspect",arguments={"query":"blocks:ОВ_"})
                assert r.structuredContent['count']==(5 if shared else 46)
                r=await s.call_tool("eval",arguments={"code":"set W=10900","expect_rev":1})
                assert r.isError and r.structuredContent["error"]["code"]=="REQUIREMENT_FAILED"
                r=await s.call_tool("inspect",arguments={"query":"checks"})
                assert len(r.structuredContent['checks'])==38
                assert all(c["passed"] for c in r.structuredContent["checks"])
                for system,count in [("П1",0),("К1",1)]:
                    net=await s.call_tool("inspect",arguments={"query":"network:"+system})
                    assert len(net.structuredContent["open_ends"])==count
                r=await s.call_tool("eval",arguments={"code":"set W=10900","strict":False,"expect_rev":1})
                assert r.isError and r.structuredContent["error"]["code"]=="SHEET_OVERFLOW"
                r=await s.call_tool("eval",arguments={"code":"set W=10300","strict":False,"expect_rev":1})
                assert not r.isError and r.structuredContent["summary"]["failed_checks"]>=1,r.content[0].text
                r=await s.call_tool("export",arguments={"bundle":"failed-issue"})
                assert r.isError and not (Path(tmp)/"failed-issue").exists()
                r=await s.call_tool("tx",arguments={"action":"undo"})
                assert r.structuredContent["rev"]==3
                r=await s.call_tool("eval",arguments={"code":"set Xterminal=7650","expect_rev":3,"dry_run":True})
                assert r.structuredContent["status"]=="dry_run" and {"vp","va"}<=set(r.structuredContent["changed_views"])
                assert r.structuredContent["summary"]["unresolved_reviews"]==2
                r=await s.call_tool("eval",arguments={"code":"set Xterminal=7650","expect_rev":3})
                assert r.structuredContent['rev']==4
                r=await s.call_tool("inspect",arguments={"query":"checks"})
                assert not r.structuredContent["ready"]
                assert {x["target"] for x in r.structuredContent["reviews"] if x["status"]=="stale"}=={"s02","s03"}
                r=await s.call_tool("export",arguments={"bundle":"needs-review"})
                assert r.isError and r.structuredContent["error"]["code"]=="REVIEW_REQUIRED" and not (Path(tmp)/"needs-review").exists()
                r=await s.call_tool("tx",arguments={"action":"undo"})
                assert r.structuredContent["rev"]==5
                r=await s.call_tool("export",arguments={"bundle":"release","expect_rev":5,"pixels":1200})
                assert not r.isError and len(r.structuredContent['files'])==10+int(dwg),r.content[0].text
                assert r.content[1].type=="image"
                md=(Path(tmp)/'release/requirements.md').read_text('utf8')
                assert "Выполнено 38 из 38" in md and md.count("Сверено визуально")==4 and "Допущение" in md
                if dwg:
                    assert (Path(tmp)/"release/model.dwg").read_bytes()[:6]==b"AC1032"
                    r=await s.call_tool("export",arguments={"paths":["plan.dwg","plan.dxf"],"view":"vp","expect_rev":5})
                    assert not r.isError and (Path(tmp)/"plan.dwg").read_bytes().startswith(b"AC1032"),r.content[0].text
                print(meta.protocolVersion,"DWG" if dwg else "DXF","SDK initialize, tools, project, rejected change, package and preview OK")
if __name__=="__main__":asyncio.run(run())
