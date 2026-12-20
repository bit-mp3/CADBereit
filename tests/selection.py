"""Black-box entity selection, model patches, immutable input and rollback."""
import argparse
import hashlib
import json
from pathlib import Path
import tempfile
import subprocess
from agents import run, session


def test(exe, base, dwg):
    opts = ["--dwg"] if dwg else []
    run(exe,"setup","--workspace","project",*opts,cwd=base)
    work = base / "project"
    def cli(*args,ok=True):
        response = subprocess.run([exe,*args,*opts],cwd=work,capture_output=True,timeout=60)
        content = response.stdout or response.stderr
        assert (response.returncode==0)==ok, (args,content[:340])
        data = json.loads(content)
        if not ok:
            assert data["error"]["code"], data
        return data
    def inspect(path, query):
        return cli("inspect",path,"--query",query)
    model = "examples/album.ap"
    dimensions = 'entities(layer="a-dims",type="dimension")'
    # Resolve assets introduced by a patch identically for eval and issue.
    cli("eval","examples/room.ap","--patch","examples/grille.ap","--dry-run")
    dry = cli("issue","examples/room.ap","--patch","examples/grille.ap","--dir","proof","--dry-run")
    assert dry["files"] == [] and not (work/"proof").exists()
    first = inspect(model, dimensions)
    assert first["total"] == 10 and first["insunits"] == 4
    assert {e["measurement"] for e in first["entities"]} >= {6000,4000,1500,900}
    layers = inspect(model,'layers(type="DIMENSION")')
    assert layers["layers"] == [{"name":"A-DIMS","count":10,"types":{"DIMENSION":10}}]
    mark = inspect(model,'entities(text="оК-01")')["entities"][0]
    assert mark["type"]=="INSERT" and "win1" in mark["sources"]
    result = inspect(model,'entities(handle="'+mark["handle"]+'")')
    assert result["total"]==1 and result["entities"][0]==mark
    assert inspect(model,'entities(block="'+mark["block"]+'",source="win1")')["total"]==1
    assert inspect(model,'entities(layout="b_section",tag="NUMBER",text="009")')["total"]==1
    assert inspect(model,'entities(tag="CODE",text="009")')["total"]==0
    assert inspect(model,'entities(view="p1",source="room1",text="каБинет")')["total"]==1
    for bad in ['entities(limit=0)','entities(offset=-1)','layers(typo="x")','entities(limit=1.5)']:
        cli("inspect",model,"--query",bad,ok=False)
    change = 'replace_text("Кабинет","Студия",field="name",type="room",expect=1)\nedit("win1",width=1800,mark="ОК-12")'
    (work/"change.ap").write_text(change,encoding="utf-8")
    (work/"wrong.ap").write_text(change.replace("expect=1","expect=2"),encoding="utf-8")
    cli("issue",model,"--dir","reject","--patch","wrong.ap",ok=False)
    assert not (work/"reject").exists()
    cli("issue",model,"--dir","rev2","--patch","change.ap")
    revised = "rev2/model.aproj"
    assert inspect(revised,'entities(text="Студия")')["total"]==1
    assert inspect(revised,'entities(text="ОК-12")')["entities"][0]["sources"]==["win1"]
    assert inspect(model,'entities(text="ОК-12")')["total"]==0
    def digest(p):
        return hashlib.sha256((work/p).read_bytes()).digest()
    profile = {"version":1,"rules":[
        {"category":"annotations","layer":"a-dims"},
        {"category":"dimensions","layer":"A-DIMS","type":"dimension"},
        {"category":"openings","block":mark["block"]},
    ]}
    (work/"role-rules.json").write_text(json.dumps(profile), encoding="utf-8")
    classified='classify(profile="role-rules.json",category="dimensions",limit=1)'
    for ext in (["dxf","dwg"] if dwg else ["dxf"]):
        path = "rev2/model."+ext
        before = digest(path)
        matches = inspect(path,dimensions)
        found=inspect(path,classified)
        assert found["total"]>1 and found["next"]==1
        assert found["category_counts"]["dimensions"]==found["total"]
        assert found["category_counts"]["unclassified"]>0
        assert found["entities"][0]["category"]=="dimensions"
        assert found["entities"][0]["layout"]=="Model"
        further=inspect(path,classified[:-1]+',offset=1)')
        assert found["entities"][0]["handle"]!=further["entities"][0]["handle"]
        invalid=cli("inspect",path,"--query",'classify(profile="../role-rules.json")',ok=False)
        assert invalid["error"]["code"]=="PATH_DENIED"
        assert matches["total"]==10
        assert {e["measurement"] for e in matches["entities"]} >= {6000,4000,1800,900}
        assert inspect(path,'entities(text="Студия")')["entities"][0]["sources"]==["room1"]
        assert inspect(path,'entities(tag="NUMBER",layout="a_section")')["entities"][0]["view"]=="a_section"
        assert inspect(path,'entities(tag="NUMBER",layout="b_section")')["total"]==1
        assert digest(path)==before
    (work/"bad.dxf").write_text("0\nSECTION\n2\nENTITIES\n0\n",encoding="utf-8")
    cli("inspect","bad.dxf","--query","layers",ok=False)
    with session(dict(command=exe,args=["mcp","--root",".",*opts]),work) as call:
        assert "entities(" in call("inspect",topic="selection")["help"]
        assert call("inspect",drawing="rev2/model.dxf",query=dimensions)["total"]==10
        state = call("eval",source=model)
        rev = state["rev"]
        a = call("inspect",query='entities(type="DIMENSION",limit=4)')
        b = call("inspect",query=f'entities(type="DIMENSION",limit=6,offset={a["next"]})')
        assert b["next"] is None and a["entities"]+b["entities"]==first["entities"]
        listed=call("inspect",drawing="rev2/model.dxf",query=classified)
        assert listed["category_counts"]["dimensions"]==listed["total"]
        profile["rules"].append({"category":"other","layer":"A-DIMS","type":"DIMENSION"})
        (work/"role-rules.json").write_text(json.dumps(profile),encoding="utf-8")
        ambiguous=call("inspect",drawing="rev2/model.dxf",query=classified.replace("dimensions","ambiguous"))
        assert ambiguous["total"]==listed["total"]
        assert ambiguous["entities"][0]["category"]=="ambiguous"
        trial = call("eval",code=change,dry_run=True,expect_rev=rev)
        assert not trial["committed"]
        call("eval",code=change.replace("expect=1","expect=3"),error="REPLACE_COUNT")
        assert call("inspect",query='entities(text="Студия")')["total"]==0
        assert call("eval",code=change,expect_rev=rev)["committed"]
        assert call("inspect",query='entities(text="Студия")')["total"]==1
        call("eval",code=change,expect_rev=rev,error="REVISION_CONFLICT")
        call("tx",action="undo")
        assert call("inspect",query='entities(text="Студия")')["total"]==0
    print("CLI + MCP selection, model patch, paging, attributes, all layouts, dry run and rollback OK",opts)


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("exe",type=Path)
    parser.add_argument("--dwg",action="store_true")
    args=parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        test(args.exe.resolve(),Path(tmp),args.dwg)
