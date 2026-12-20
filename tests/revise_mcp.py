"""Copy-only revisions over stdio MCP. No personal files or external CAD needed."""
from pathlib import Path
import tempfile
import hashlib
import json
import sys
import subprocess
from agents import session
from reference import dxf


def test(exe,root):
    raw=dxf().replace("\n","\r\n").encode("utf8")
    sha=lambda data:hashlib.sha256(data).hexdigest()
    src=root/"base.dxf"
    src.write_bytes(raw)
    operations=[dict(op="set_line",handle="12",old=[[0,0],[20,0]],value=[[0,0],[30.5,4]])]
    args=dict(drawing=src.name,source_sha256=sha(raw),operations=operations)
    with session(dict(command=exe,args=["mcp","--root",root]),root) as tool:
        info=tool("inspect",drawing=src.name,query='geometry(type="LINE")')
        assert info["source_sha256"]==sha(raw) and "dwg_sha256" not in info
        assert info["entities"][0]["shape"]==["L",[0,0],[20,0]]
        for changes,error in [
            (dict(out="base.dxf"),"SOURCE_PROTECTED"),(dict(out="../escape.dxf"),"PATH_DENIED"),
            (dict(dry_run=True,out="other.dxf"),"ARGUMENT"),({},"ARGUMENT"),
            (dict(dry_run=True,source_sha256="X"*64),"ARGUMENT"),
            (dict(dry_run=True,operations=[dict(operations[0],value=[[1,1],[1,1]])]),"DXF_PATCH"),
            (dict(out="other.dxf",source_sha256="f"*64),"SOURCE_CHANGED"),
            (dict(out="other.dwg"),"ARGUMENT"),(dict(out="other.dxf",trusted=True),"ARGUMENT"),
            (dict(drawing="x.dwg",out="other.dwg",trusted=True),"CORE_DISABLED")
        ]:
            result=tool("revise",error=error,**{**args,**changes})
            assert result["committed"] is False
        tool("revise",drawing=src.name,operations=operations,dry_run=True,error="ARGUMENT")
        preview=tool("revise",**args,dry_run=True)
        assert not preview["committed"] and preview["path"] is None
        assert preview["verified"]=={"fields":2,"handles":["12"]}
        assert list(root.iterdir())==[src]
        # An unrelated byte changing is enough to invalidate an inspected plan.
        src.write_bytes(raw.replace(b"003",b"004"))
        tool("revise",**args,out="stale.dxf",error="SOURCE_CHANGED")
        assert not (root/"stale.dxf").exists()
        src.write_bytes(raw)
        saved=tool("revise",**args,out="result.dxf")
        result=(root/"result.dxf").read_bytes()
        assert saved["committed"] and saved["result_sha256"]==preview["result_sha256"]==sha(result)
        tool("revise",**args,out="result.dxf",error="SOURCE_PROTECTED")
        info=tool("inspect",drawing="result.dxf",query='geometry(type="LINE")')
        assert info["entities"][0]["shape"]==["L",[0,0],[30.5,4]]
        assert info["source_sha256"]==sha(result) and src.read_bytes()==raw
        assert tool("inspect")["rev"]==0
    patch=root/"changes.json"
    patch.write_text(json.dumps(operations))
    cmd=[exe,"revise",src.name,"--patch",patch.name,"--dry-run","--source-sha256"]
    assert json.loads(subprocess.check_output([*cmd,sha(raw)],cwd=root))==preview
    p=subprocess.run([*cmd,"0"*64],cwd=root,capture_output=True,timeout=10)
    assert p.returncode and json.loads(p.stderr)["error"]["code"]=="SOURCE_CHANGED"
    patch.write_text(json.dumps({"drawing":src.name,"source_sha256":"a"*64,"committed":False,
                                 "proposal":{"operations":operations}}))
    p=subprocess.run(cmd[:-1],cwd=root,capture_output=True,timeout=10)
    assert p.returncode and json.loads(p.stderr)["error"]["code"]=="SOURCE_CHANGED"
    for bad in [None,False,0,"text",[],{},{"operations":None}]:
        patch.write_text(json.dumps({"drawing":src.name,"committed":False,"proposal":bad}))
        p=subprocess.run(cmd[:-1],cwd=root,capture_output=True,timeout=10)
        assert p.returncode and json.loads(p.stderr)["error"]["code"]=="DXF_PATCH"
    print("MCP and CLI revision, SHA-256, stale source, dry run, no clobber and clean model OK")


def example(exe,root):
    project=Path(__file__).resolve().parents[1]
    source=root/"Flange-A.dxf"
    original=(project/"studio"/source.name).read_bytes()
    source.write_bytes(original)
    operations=json.loads((project/"examples/revision.json").read_bytes())
    def scene(name):
        return json.loads(subprocess.check_output([exe,"scene",name],cwd=root,timeout=10))
    before=scene(source.name)
    with session(dict(command=exe,args=["mcp","--root",root]),root) as tool:
        info=tool("inspect",drawing=source.name,query="editable()")
        args=dict(drawing=source.name,source_sha256=info["source_sha256"],operations=operations)
        preview=tool("revise",**args,dry_run=True)
        result=tool("revise",**args,out="plate.dxf")
    assert result["committed"] and preview["result_sha256"]==result["result_sha256"]
    assert source.read_bytes()==original and len(result["verified"]["created_definitions"])==4
    after=scene("plate.dxf")
    entities={e["handle"]:e for e in after["entities"]}
    assert len(entities)==len(after["entities"])==len(before["entities"])+12
    assert all(entities[e["handle"]]==e for e in before["entities"])
    added=[entities[h] for h in result["verified"]["created"]]
    assert [e["measurement"] for e in added if e["type"]=="DIMENSION"]==[160,120,120,80]
    assert [e["block"] for e in added if e["type"]=="INSERT"]==["COUNTERBORE"]*4
    print("Bundled revision example keeps all original objects, four block references and four dimensions OK")


if __name__=="__main__":
    with tempfile.TemporaryDirectory(prefix="cb-revise-") as work:
        test(Path(sys.argv[1]).resolve(),Path(work))
        example(Path(sys.argv[1]).resolve(),Path(work))
