"""Real loopback REST and Streamable HTTP tests. Python MCP SDK, httpx and jsonschema."""
import asyncio, hashlib, json, os, re, secrets, shutil, subprocess, sys, tempfile
from pathlib import Path
from http.client import HTTPConnection
from contextlib import contextmanager
import httpx
import jsonschema
from mcp import ClientSession
from mcp.client.streamable_http import streamable_http_client

src=Path(__file__).resolve().parents[1]

def platform_dir(env):
    if os.name=="nt":return 'windows-x64'
    return subprocess.check_output(
        ['node','-p','process.platform+"-"+process.arch'],env=env,text=True,timeout=10).strip()

def binary_selection(adapter,folder,env):
    """Resolve inert fixtures without ever executing a placeholder."""
    folder.mkdir()
    (folder/'api').mkdir()
    shutil.copy2(adapter/'native.mjs',folder/'api/native.mjs')
    bundled=folder/'bin'/platform_dir(env)
    compiled=folder/'target/release'
    for location in (bundled,compiled):
        location.mkdir(parents=True)
    script="""import {settings} from "./api/native.mjs";
console.log(settings({root:".",exe:process.argv[1]}).binary)"""
    def selected(*args):
        return Path(subprocess.check_output(
            ['node','--input-type=module','-e',script,*args],cwd=folder,
            env=env,encoding='utf-8',timeout=10).strip())
    suffix='.exe' if os.name=='nt' else ''
    for location in (compiled,bundled):
        path=location/('cadbereit'+suffix)
        path.touch()
        assert selected()==path.resolve()
    old=bundled/('cadbereit'+suffix)
    assert selected(old)==old.resolve()

@contextmanager
def local_server(cmd,env):
    secrets_in_env=[env[k].encode() for k in ('CADBEREIT_TOKEN','ARCHIPIPE_TOKEN') if k in env]
    with subprocess.Popen(cmd,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env)as p:
        try:
            line=p.stdout.readline()
            assert all(key not in line for key in secrets_in_env)
            if not line:raise RuntimeError('CADBereit HTTP failed to start')
            greeting=line.decode().strip()
            assert re.fullmatch(r"CADBereit http://127\.0\.0\.1:\d+",greeting)
            yield greeting.split(" ")[-1]
        finally:
            p.terminate()
            p.wait(timeout=10)
            stderr=p.stderr.read()
            assert all(key not in stderr for key in secrets_in_env)

def test(exe,workspace,package,dwg):
    env={k:v for k,v in os.environ.items()if k.lower() not in ('cadbereit_token','archipipe_token','node_options')}
    if package is None:
        package=workspace.parent/'Adapter'
        target=package/'bin'/platform_dir(env)
        target.mkdir(parents=True)
        for folder in ('api','schemas'):
            shutil.copytree(src/folder,package/folder)
        shutil.copy2(exe,target/exe.name)
        if dwg:shutil.copytree(exe.parent/'dwg',target/'dwg')
    subprocess.run([exe,'setup','--workspace',workspace],capture_output=True,check=True,timeout=30)
    expected_server='cadbereit'
    cmd=['node',package/'api/server.mjs','--port','0','--root',workspace]+(['--dwg']if dwg else [])
    binary_selection(package/'api',workspace.parent/'Resolver',env)
    bad=subprocess.run(cmd,capture_output=True,env=env,timeout=10)
    assert bad.returncode==2
    old=secrets.token_hex(32)
    env["ARCHIPIPE_TOKEN"]=old
    bad=subprocess.run(cmd,capture_output=True,env={**env,'CADBEREIT_TOKEN':'invalid'},timeout=10)
    assert bad.returncode==2 and old.encode() not in bad.stderr
    with local_server([*cmd,'--lang','en'],env) as english:
        response=httpx.get(english+'/v1/tools',headers={"Authorization":"Bearer "+old},trust_env=False)
        assert response.status_code==200
        assert response.json()['tools']==json.loads((package/'schemas/tools.en.json').read_bytes())
    with local_server(cmd,env) as base:
        response=httpx.get(base+'/v1/tools',headers={"Authorization":"Bearer "+old},trust_env=False)
        assert response.status_code==200 and len(response.json()['tools'])==5
    key=secrets.token_hex(32)
    auth={"Authorization":"Bearer "+key}
    env["CADBEREIT_TOKEN"]=key
    with local_server(cmd,env) as base:
        port=int(base.rsplit(":",1)[1])
        def request(path,data=None,method=None,headers=None,status=200,raw=False):
            h={**auth,'Content-Type':'application/json','Accept':'application/json, text/event-stream',**(headers or {})}
            client=HTTPConnection('127.0.0.1',port,timeout=58)
            if data is not None and not raw:data=json.dumps(data,ensure_ascii=False).encode()
            try:
                client.request(method or ('POST' if data is not None else 'GET'),path,data,h)
                reply=client.getresponse()
                payload=reply.read()
                assert key.encode()not in payload and old.encode()not in payload
                if status==401:assert reply.getheader("WWW-Authenticate")=='Bearer realm="CADBereit"'
                assert reply.status==status,(path,reply.status,status,payload[:280])
                return json.loads(payload) if payload else None
            finally:client.close()
        request("/v1/tools",headers={'Authorization':''},status=401)
        request("/v1/tools",headers={'Authorization':'Bearer '+old},status=401)
        request("/v1/tools",headers={'Origin':'https://example.org'},status=403)
        request("/v1/tools",headers={'Host':'external.test:'+str(port)},status=403)
        request("/mcp",headers={'Origin':'null'},status=403)
        request("/mcp",status=405)
        request("/mcp",{},headers={'Accept':'application/json'},status=406)
        request("/mcp",{},headers={'MCP-Protocol-Version':'2099-12-01'},status=400)
        request("/mcp",{"jsonrpc":"2.0","id":1,"method":"tools/list"},headers={'Mcp-Session-Id':'expired'},status=404)
        request("/v1/issue",{"source":"x","code":"y","bundle":"xx"},status=400)
        request("/v1/run",{},headers={'Content-Type':'text/plain'},status=415)
        request("/v1/run",[],status=400)
        request("/v1/run",b"\xff\x01",raw=True,status=400)
        request("/v1/run",{"calls":[{"name":"bad","arguments":{}}]},status=400)
        request("/v1/run",{"calls":[{"name":"eval","arguments":{"source":"../test.ap"}}]},status=422)
        assert not (workspace.parent/'test.ap').exists()
        assert len(request('/v1/tools')['tools'])==5
        # A caller inspects a file in one request, verifies a typed patch
        # in another and publishes a new copy only while the hash matches.
        original=(src/"studio/Flange-A.dxf").read_bytes()
        drawing="base.dxf"
        (workspace/drawing).write_bytes(original)
        def revision(name,status=200,**args):
            return request("/v1/run",dict(calls=[dict(name=name,arguments=args)]),status=status)["results"][0]
        info=revision("inspect",drawing=drawing,query="editable()")
        assert info["source_sha256"]==hashlib.sha256(original).hexdigest()
        args=dict(drawing=drawing,source_sha256=info["source_sha256"],
                  operations=[dict(op="dimension",layer="Contour",axis="y",start=[0,0],end=[0,180],at=[-20,25])])
        schema=next(t["inputSchema"] for t in request("/v1/tools")["tools"] if t["name"]=="revise")
        jsonschema.validate(dict(args,dry_run=True),schema)
        dry=revision("revise",**args,dry_run=True)
        assert not dry["committed"] and dry["path"] is None
        saved=revision("revise",**args,out="check.dxf")
        assert saved["result_sha256"]==dry["result_sha256"]==hashlib.sha256((workspace/"check.dxf").read_bytes()).hexdigest()
        assert revision("revise",422,**args,out="check.dxf")["error"]["code"]=="SOURCE_PROTECTED"
        assert revision("revise",422,**dict(args,source_sha256="0"*64),out="reject.dxf")["error"]["code"]=="SOURCE_CHANGED"
        assert not (workspace/"reject.dxf").exists() and (workspace/drawing).read_bytes()==original
        assert revision("inspect",drawing="check.dxf",query='geometry(type="DIMENSION")')["entities"][-1]["measurement"]==180
        spec=request('/openapi.json')
        assert spec["servers"]==[{"url":base}]
        assert spec["info"]["title"]=="CADBereit local CAD API" and spec["info"]["version"]=="0.3.0"
        for url in ('/v1/run','/v1/issue'):
            cfg=spec['paths'][url]['post']['requestBody']['content']['application/json']
            jsonschema.validate(cfg['example'],cfg['schema'])
            out=request(url,cfg['example'])
            assert out["ok"]
            if url.endswith("/run"):assert out["results"][-1]["area"]==28.8
            else:
                assert out["dwg"]==dwg and len(out["files"])==6+int(dwg)
                for item in out["files"]:assert (workspace/item["path"]).stat().st_size==item["bytes"]
                assert request(url,cfg['example'],status=422)["error"]["code"]=="SOURCE_PROTECTED"
        assert request("/v1/run",{"calls":[{"name":"inspect","arguments":{"topic":"environment"}}]})["results"][0]["rev"]==0
        failed=request("/v1/issue",{"source":"examples/workshop.ap","edit":"set Xterminal=7650","bundle":"issue/stale"},status=422)
        assert failed['phase']=='checks' and not (workspace/'issue/stale').exists()
        print("HTTP REST OpenAPI, authorization, origin, MIME, CAD checks, export, isolated sessions OK",flush=True)
        async def legacy():
            async with httpx.AsyncClient(headers=auth,timeout=55,trust_env=False)as http:
                async with streamable_http_client(base+'/mcp',http_client=http)as (read,write,sid):
                    async with ClientSession(read,write)as session:
                        meta=await session.initialize()
                        assert meta.serverInfo.name==expected_server
                        if expected_server=='cadbereit':assert meta.serverInfo.version==spec["info"]["version"]
                        identifier=sid()
                        assert identifier and len(identifier)==64
                        assert len((await session.list_tools()).tools)==5
                        async def call(name,**args):
                            response=await session.call_tool(name,args)
                            assert not response.isError,response.content[0].text[:230]
                            return response.structuredContent
                        assert (await call('eval',source='examples/room.ap'))['rev']==1
                        await call('tx',action='checkpoint')
                        await call('eval',code="set W=7200",expect_rev=1)
                        assert (await call('inspect',id='room1',query='area'))['area']==28.8
                        assert (await call('export',paths=["issue/http/plan.dxf","issue/http/plan.png"]))["files"][0]["status"]=="ok"
                        await call('tx',action='rollback')
                        assert (await call('inspect',id='room1',query='area'))['area']==24
                request('/mcp',method='DELETE',headers={'Mcp-Session-Id':identifier},status=404)
                print("MCP Python SDK Streamable HTTP",meta.protocolVersion,"tools, edit, image, tx, delete OK",flush=True)
        asyncio.run(legacy())
        def modern(method,params=None,status=200,**extra):
            version="2026-07-28"
            h={'Mcp-Method':method,"Mcp-Protocol-Version":version}
            if method=="tools/call":h['Mcp-Name']=params['name']
            meta={"io.modelcontextprotocol/protocolVersion":version,"io.modelcontextprotocol/clientCapabilities":{}}
            msg={"jsonrpc":"2.0","id":113,"method":method,"params":{**(params or {}),"_meta":meta}}
            ans=request('/mcp',msg,headers={**h,**extra},status=status)
            return ans.get("result",ans.get("error"))
        discovery=modern("server/discover")
        assert discovery["resultType"]=="complete"
        assert discovery["_meta"]["io.modelcontextprotocol/serverInfo"]["name"]==expected_server
        assert modern("tools/list",status=400,**{'Mcp-Method':'ping'})['code']==-32020
        assert modern("unknown",status=404)["code"]==-32601
        assert modern("tools/call",{"name":"inspect","arguments":{}},status=400,**{'Mcp-Name':'tx'})['code']==-32020
        def tool(name,project,**args):
            r=modern("tools/call",{"name":name,"arguments":{"project":project,**args}})
            assert not r["isError"]
            return r["structuredContent"]
        for key1 in ("demo1","demo2"):assert tool("eval",key1,source="examples/room.ap")['rev']==1
        tool("eval","demo1",code="set W=7200",expect_rev=1)
        assert tool("inspect","demo1",query="area",id="room1")["area"]==28.8
        assert tool("inspect","demo2",query="area",id="room1")["area"]==24
        nested={}
        for _ in range(150):nested={"nested":nested}
        assert modern("tools/list",nested,status=400)=="JSON_TOO_DEEP"
        request("/v1/run",b'{"calls":[{"name":"eval","arguments":{"code":"\\ud800"}}]}',raw=True,status=400)
        assert tool("inspect","demo2",query="area",id="room1")["area"]==24
        assert tool("tx","demo1",action="close")['status']=='closed'
        print("MCP 2026 HTTP metadata, header matching, two named projects, close OK",flush=True)
if __name__=="__main__":
    with tempfile.TemporaryDirectory()as name:
        test(Path(sys.argv[1]).resolve(), Path(name)/'Эскиз 1',Path(sys.argv[sys.argv.index('--bundle')+1]).resolve()if '--bundle'in sys.argv else None,'--dwg'in sys.argv)
