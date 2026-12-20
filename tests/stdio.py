"""Black-box test of the actual CLI and MCP process. Only stdlib is needed."""
import base64, hashlib, json, shutil, subprocess, sys, tempfile, os
from pathlib import Path
from contextlib import contextmanager
binary=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else Path('target/release/cadbereit')
root=Path(__file__).resolve().parents[1]
def sha(path):
    return hashlib.sha256(path.read_bytes()).digest()
@contextmanager
def process(folder,*options):
    with subprocess.Popen([binary,"mcp","--root",folder,*options],stdout=subprocess.PIPE,stdin=subprocess.PIPE,stderr=subprocess.PIPE) as p:
        i=0
        def call(method,params=None,notify=False):
            nonlocal i
            i+=1
            q=dict(jsonrpc="2.0",method=method,params=params or {})
            if not notify:q['id']=i
            p.stdin.write(json.dumps(q,ensure_ascii=False).encode()+b"\n")
            p.stdin.flush()
            if notify:return
            line=p.stdout.readline()
            assert line,p.stderr.read()
            r=json.loads(line)
            assert r["id"]==i and "error" not in r,r
            return r["result"]
        def tool(name,arguments,expect=None):
            r=call("tools/call",dict(name=name,arguments=arguments))
            v=json.loads(r["content"][0]["text"])
            assert r["isError"]==bool(expect) and v.get("error",{}).get("code")==expect,v
            assert v==r["structuredContent"]
            if not expect and not arguments.get("dry_run") and any(x.endswith(".png") for x in arguments.get("out",arguments.get("paths",[]))):
                assert base64.b64decode(r["content"][1]["data"]).startswith(b"\x89PNG")
            return v
        r=call("initialize",dict(protocolVersion="2025-11-25",capabilities={},clientInfo={"name":"test","version":"1"}))
        assert r["protocolVersion"]=="2025-11-25"
        call("notifications/initialized",notify=True)
        tools=call("tools/list")["tools"]
        assert [x['name'] for x in tools]==['eval','inspect','tx','export','revise']
        assert all(x["inputSchema"]["type"]=="object" for x in tools)
        try:
            yield tool,p
        finally:
            p.stdin.close()
            assert p.wait(timeout=10)==0,p.stderr.read()
            assert p.stdout.read()==b""
def check(folder):
    (folder/"examples").mkdir(exist_ok=True,parents=True)
    src=folder/"examples/room.ap"
    shutil.copyfile(root/"examples/room.ap",src)
    initial=sha(src)
    steps=json.loads((root/"tests/session.json").read_text())
    with process(folder) as (tool,p),process(folder) as (other,_):
        for i,step in enumerate(steps):
            v=tool(**step,expect="OPENING_HEIGHT" if i==6 else None)
            assert v["rev"]==[1,1,1,2,2,2,2,2,2,3,3][i],v
            assert v["committed"]==(i in [0,3,9]),v
            if i==0:
                assert other("inspect",{})["objects"]==0
                assert v['summary']['wall_volume_m3']==11.652
            if i==2:assert v["summary"]["room_area_m2"]==28.8
            if i==3:
                assert len(v['stale'])==3 and set(v['changed_views'])=={'p1','a1','b1'}
                assert 'door1' in v['unchanged_openings']
                assert any(m['field']=='center_x' and m['delta']==600 for m in v['measures'])
                assert any(m['field']=='area' and m['from']==24 and m['to']==28.8 for m in v['measures'])
            if i==4:assert v['area']==28.8
            if i==5:assert [x["z"] for x in v['cut_intervals'] if x['id']=='walls.north']==[[0,3000]]
            if i==6:
                assert v['error']['range']['max']==1500 and v['error']['object']=='win1'
                assert all(tool('inspect',{'id':k})['value']==value for k,value in [('B',900),('S',900),('W',7200)])
            if i==7:assert v['valid'] and not v['warnings']
            if i==10:assert v['area']==24
        assert tool('eval',dict(code="set W=6700",expect_rev=2),"REVISION_CONFLICT")['rev']==3
        assert tool('eval',dict(code='set W = 6000.0'))['status']=='noop'
        assert tool('eval',dict(code='set W=6800',dry_run=True,out=['out/trial.dxf']))['rev']==3
        assert not (folder/'out/trial.dxf').exists()
        assert tool('tx',dict(action='undo'))['summary']['room_area_m2']==28.8
        wide=folder/'out/v2.dxf'
        old=sha(wide)
        tool('eval',dict(code='set B=1100\nset S=1700',out=['out/v2.dxf']),"OPENING_HEIGHT")
        assert sha(wide)==old
        for bad,code in [("../escape.dxf","PATH_DENIED"),("out/file.dwg","DWG_BACKEND_UNAVAILABLE"),("file.exe","FORMAT_UNAVAILABLE"),("examples/room.ap","SOURCE_PROTECTED"),("C:\\abs.dxf","PATH_DENIED"),("a:d.dxf","PATH_DENIED")]:
            assert tool('eval',dict(code='set W=6650',out=['out/bad.dxf',bad]),code)['rev']==4
            assert not (folder/"out/bad.dxf").exists()
        assert sha(src)==initial
        assert tool('inspect',dict(id="W"))['value']==7200
        tool('export',dict(paths=["out/v2.dxf"]))
        assert sha(wide)==old
        if os.name=='nt':
            # The reader holds the old file open without share-delete.
            # Preflight read succeeds. The native atomic replace must fail.
            import ctypes as c
            from ctypes import wintypes as wt
            lib=c.WinDLL('kernel32',use_last_error=True)
            create=lib.CreateFileW
            create.argtypes=(wt.LPCWSTR,wt.DWORD,wt.DWORD,c.c_void_p,wt.DWORD,wt.DWORD,wt.HANDLE)
            create.restype=wt.HANDLE
            close=lib.CloseHandle
            close.argtypes=(wt.HANDLE,)
            f=create(str(wide),0x80000000,1,None,3,128,None)
            assert f not in (0,-1,c.c_void_p(-1).value),c.get_last_error()
            try:
                reply=tool("eval",dict(code="set W=6700",out=["out/v2.dxf","out/committed.json"]),"EXPORT_FAILED")
                assert reply["committed"] and reply["rev"]==5
                assert [v["status"] for v in reply["files"]]==["failed","ok"]
                assert sha(wide)==old
                assert json.loads((folder/"out/committed.json").read_bytes())["parameters"]["W"]==6700
            finally:
                assert close(f)
            reply=tool("export",dict(paths=["out/v2.dxf"],expect_rev=5))
            assert sha(wide)!=old and not reply["committed"] and reply["rev"]==5
            assert not list((folder/"out").glob(".cadbereit-*.tmp"))
        p.stdin.write(b"!"*1100000+b"\n")
        p.stdin.flush()
        assert json.loads(p.stdout.readline())['error']['code']==-32600
        assert tool("inspect",{})["rev"]==(5 if os.name=='nt' else 4)
        try:
            (folder/'link').symlink_to(folder.parent,target_is_directory=True)
        except OSError:
            if os.name=='nt':
                # Directory junction in an isolated test folder, points at a sibling.
                sibling=folder.parent/'escape-test'
                sibling.mkdir(exist_ok=True)
                subprocess.run(['powershell.exe','-NoProfile','-NonInteractive','-Command',
                    "New-Item -ItemType Junction -Path $env:LINK_PATH -Target $env:LINK_TARGET | Out-Null"],check=True,
                    env={**os.environ,'LINK_PATH':str(folder/'link'),'LINK_TARGET':str(sibling)})
            else:raise
        tool('export',dict(paths=['link/sub/file.dxf']),"PATH_DENIED")
        assert tool('tx',dict(action='reset'))["summary"]["objects"]==0
    def cli(*args):
        r=subprocess.run([binary,*args],cwd=folder,capture_output=True,timeout=60)
        assert not r.returncode,(r.stdout,r.stderr)
        return json.loads(r.stdout)
    assert cli('inspect','out/v2.aproj','--id','room1','--json')['value']['area_m2']==28.8
    assert cli('eval','out/v2.aproj','--set','W=6500','--out','out/v3.aproj')['rev']==3
    assert cli('inspect','out/v3.aproj','--id','room1','--query','area')['area']==26
    cli('export','out/v3.aproj','--view','a1','--out','out/a.svg')
    assert cli('lint','out/v3.aproj','--json')['valid']
    style=json.loads((root/"styles/ru-arch.json").read_bytes())
    style["stamp"]="Office"
    (folder/"custom.json").write_text(json.dumps(style),encoding="utf-8")
    cli("eval","out/v2.aproj","--style","custom.json","--out","out/custom.aproj")
    assert json.loads((folder/"out/custom.aproj").read_bytes())["style"]["stamp"]=="Office"
    print("MCP stdio, 11 calls, two clients, atomic rollback, path guards, oversized line and new CLI processes OK")
if __name__=="__main__":
    if len(sys.argv)>2:
        check(Path(sys.argv[2]).resolve())
    else:
        with tempfile.TemporaryDirectory() as td:check(Path(td)/'root')
