"""Black-box test for portable setup. Requires Python 3.11 or later."""
import argparse, json, os, shutil, subprocess, tempfile, tomllib
from pathlib import Path
from contextlib import contextmanager

def run(exe,*args,ok=True,cwd=None):
    p=subprocess.run([exe,*args],capture_output=True,timeout=60,cwd=cwd)
    assert (p.returncode==0)==ok,(p.returncode,p.stderr[:300],p.stdout[:350])
    return json.loads(p.stdout if ok else p.stderr)

def server_name(command):
    return "cadbereit"

def profiles(root):
    read=lambda p: json.loads((root/p).read_bytes())
    stdio=read("Profiles/launch.json")
    key=server_name(stdio["command"])
    yield "generic",stdio
    for p in (".codex/config.toml","Profiles/codex.toml"):
        yield p,tomllib.loads((root/p).read_text("utf8"))["mcp_servers"][key]
    for p in (".mcp.json",".gemini/settings.json",".cursor/mcp.json","Profiles/claude_desktop_config.json","Profiles/mcp-config.json"):
        yield p,read(p)["mcpServers"][key]
    yield "vscode",read("Profiles/vscode/mcp.json")["servers"][key]
    openconf=read("opencode.json")["mcp"][key]
    assert openconf["type"]=="local" and openconf["enabled"]
    cmd=openconf["command"]
    yield "opencode",dict(command=cmd[0],args=cmd[1:],env=openconf.get("environment",{}))

@contextmanager
def session(config,cwd):
    seq=0
    with subprocess.Popen([config["command"],*config["args"]],cwd=cwd,env={**os.environ,**config.get("env",{})},stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)as p:
        def rpc(name,params=None,notify=False):
            nonlocal seq
            seq+=1
            q=dict(jsonrpc="2.0",method=name,params=params or {})
            if not notify:q["id"]=seq
            p.stdin.write(json.dumps(q,ensure_ascii=False).encode("utf-8")+b"\n")
            p.stdin.flush()
            if notify:return
            line=p.stdout.readline()
            assert line,p.stderr.read(600)
            reply=json.loads(line)
            assert reply["id"]==seq and "error" not in reply,reply.get("error")
            return reply["result"]
        def tool(name,*,error=None,**arguments):
            r=rpc("tools/call",dict(name=name,arguments=arguments))
            value=r["structuredContent"]
            assert value.get("error",{}).get("code")==error and r['isError']==bool(error),str(value)[:300]
            return value
        try:
            server=rpc("initialize",dict(protocolVersion="2025-11-25",clientInfo={"name":"agent-test","version":"1"},capabilities={}))
            assert server["serverInfo"]["name"]==server_name(config["command"])
            assert server["serverInfo"]["title"]=="CADBereit"
            rpc("notifications/initialized",notify=True)
            entries=rpc("tools/list")["tools"]
            assert {t["name"] for t in entries}=={"tx","eval","export","inspect","revise"}
            if config.get("env",{}).get("CADBEREIT_LANG")=="en":
                assert any("Create or edit a drawing" in t["description"] for t in entries)
            yield tool
        finally:
            p.stdin.close()
            assert p.wait(timeout=12)==0

def check(exe,root,dwg,personal):
    blocks=126 if personal else 13
    kw=['--auto-dwg']
    info=run(exe,'doctor',*kw)
    assert info['blocks']==blocks and info['dwg']==dwg,info
    assert info['self_test']['status']=='ok'
    assert run(exe,'spec','--topic','environment')['dwg']==False
    assert run(exe,'setup','--workspace',root,*kw)['status']=='created'
    assert run(exe,'setup','--workspace',root,*kw)['custom_or_missing_configs']==[]
    assert all((root/f).is_dir()for f in ['input','issue','proofs','examples','Profiles','styles'])
    for n in ('AGENTS.md','GEMINI.md','CLAUDE.md','.github/copilot-instructions.md'):assert (root/n).is_file()
    key=server_name(exe)
    skill=(root/f'.agents/skills/{key}/SKILL.md').read_text('utf8')
    assert f"name: {key}\n" in skill and f"\x60{key}\x60" in skill
    assert skill==(root/f'.claude/skills/{key}/SKILL.md').read_text('utf8')
    assert json.loads((root/'styles/ru-arch.json').read_bytes())['stamp']=="CADBereit"
    configs=list(profiles(root))
    for name,c in configs:
        assert Path(c['command'])==exe and c['args']==['mcp','--root',root.as_posix(),'--auto-dwg'],name
        with session(c,root.parent)as t:
            env=t('inspect',topic="environment")
            assert env["blocks"]==blocks and env["dwg"]==dwg
            assert t('inspect',topic='guide')['help']==skill
            assert t('eval',source='examples/room.ap')['rev']==1
            assert t('inspect',id='room1',query='area')['area']==24
        print(name,"OK",flush=True)
    launch=configs[0][1]
    with session(launch,root.parent)as t:
        sample=t('inspect',topic='sample')['code']
        assert t('eval',code=sample)['committed']
        assert t('tx',action='checkpoint',tag='v1')['rev']==1
        assert t('eval',code='set W=7200',expect_rev=1,dry_run=True)['status']=='dry_run'
        assert t('eval',code='set W=7200',expect_rev=1)['rev']==2
        assert t('inspect',query='area',id='room1')['area']==28.8
        assert t('inspect',lint=True)['valid']
        assert t('inspect',query='checks')['ready']
        assert t('export',view='sheet1',paths=['proofs/page.png'],pixels=1000)['files'][0]['status']=='ok'
        issue=t('export',bundle='issue/demo',expect_rev=2,pixels=880)
        assert len(issue['files'])==6+int(dwg)
        assert t('tx',action='rollback',tag='v1')['rev']==3
        assert t('inspect',query='area',id='room1')['area']==24
        t('export',paths=['../escape.dxf'],error='PATH_DENIED')
    with session(launch,root.parent)as t:
        assert t('eval',source='issue/demo/model.aproj')['rev']==2
        assert t('inspect',query='area',id='room1')['area']==28.8
        t('export',bundle='issue/demo',error='SOURCE_PROTECTED')
        assert t('eval',source='examples/workshop.ap')['committed']
        assert t('inspect',query='checks')['ready']
    assert not (root.parent/'escape.dxf').exists()
    (root/'input/user.dxf').write_bytes(b"untouched")
    usercfg=root/'.codex/config.toml'
    usercfg.write_bytes(b"# customized profile\n")
    assert run(exe,'setup','--workspace',root,*kw)['custom_or_missing_configs']==['.codex/config.toml']
    assert usercfg.read_bytes()==b"# customized profile\n" and (root/'input/user.dxf').read_bytes()==b"untouched"
    occupied=root.parent/'occupied'
    occupied.mkdir()
    (occupied/'.mcp.json').write_bytes(b"existing")
    assert run(exe,'setup','--workspace',occupied,ok=False)['error']['code']=='WORKSPACE_EXISTS'
    assert list(occupied.iterdir())==[occupied/'.mcp.json']
    assert (occupied/'.mcp.json').read_bytes()==b"existing"
    copy=root.parent/'fresh runtime'
    copy.mkdir()
    naked=copy/exe.name
    shutil.copy2(exe,naked)
    assert run(naked,'doctor','--auto-dwg')['dwg']==False
    assert run(naked,'doctor','--dwg',ok=False)['error']['code']=='DWG_BACKEND_UNAVAILABLE'
    assert run(naked,'setup','--workspace',root,*kw,ok=False)['error']['code']=='WORKSPACE_EXISTS'
    print('10 launch profiles, MCP, resume, real issue, fallback, protected files OK')

if __name__=="__main__":
    cli=argparse.ArgumentParser()
    cli.add_argument('exe',type=Path)
    cli.add_argument('--dwg',action='store_true')
    cli.add_argument('--personal',action='store_true')
    a=cli.parse_args()
    with tempfile.TemporaryDirectory()as name:
        check(a.exe.resolve(),Path(name).resolve()/"План помещения 01",a.dwg,a.personal)
