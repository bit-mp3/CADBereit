"""Black-box reference workflows, no external CAD data or runtime libraries."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from agents import session


def dxf(*, shift=0, angle=90, tag="003", inner=20, vertex=7, units=4, duplicate=False):
    lines=[]
    def record(kind,*args):
        lines.extend(["0",kind])
        for k,v in zip(args[::2],args[1::2]):
            lines.extend([str(k),str(v)])
    record("SECTION",2,"HEADER",9,"$INSUNITS",70,units)
    record("ENDSEC")
    record("SECTION",2,"BLOCKS")
    record("BLOCK",2,"Outlet",5,"F0",10,0,20,0)
    record("CIRCLE",5,"F1",8,"0",10,0,20,0,40,inner)
    record("ENDBLK")
    record("ENDSEC")
    record("SECTION",2,"ENTITIES")
    record("INSERT",5,"10",8,"OV",2,"Riser",10,shift,20,0)
    record("INSERT",5,"11",8,"OV",2,"Outlet",10,shift+20,20,0,41,-1,50,angle)
    record("LINE",5,"12",8,"OV",10,shift,20,0,11,shift+20,21,0)
    record("INSERT",5,"20",8,"OV",2,"Riser",10,shift+200,20,0)
    record("INSERT",5,"21",8,"OV",2,"Outlet",10,shift+180,20,0)
    record("LINE",5,"22",8,"OV",10,shift+200,20,0,11,shift+180,21,0)
    record("INSERT",5,"30",8,"Sheet",2,"Stamp",10,0,20,0,66,1,410,"Sheet 1")
    record("ATTRIB",5,"31",2,"NUMBER",1,tag)
    record("SEQEND",5,"32",330,"30")
    record("POLYLINE",5,"40",8,"VK",66,1)
    record("VERTEX",5,"41",10,0,20,1)
    record("VERTEX",5,"42",10,vertex,20,1)
    record("SEQEND",5,"43")
    if duplicate:
        record("LINE",5,"22",8,"OV",10,0,20,0,11,1,21,0)
        record("CIRCLE",8,"X",10,0,20,0,40,5)
    record("ENDSEC")
    record("EOF")
    return "\n".join(lines)+"\n"


def test(exe,root,dwg):
    flags=["--dwg"] if dwg else []
    def write(name,data):
        (root/name).write_text(data if isinstance(data,str) else json.dumps(data),encoding="utf-8",newline="\n")
    def cli(path,query,error=None):
        proc=subprocess.run([exe,"inspect",path,"--query",query,*flags],cwd=root,capture_output=True,timeout=60)
        result=json.loads(proc.stdout or proc.stderr)
        assert bool(proc.returncode)==bool(error) and result.get("error",{}).get("code")==error,(query,str(result)[:320])
        assert result["committed"] is False
        return result
    write("before.dxf",dxf())
    write("after.dxf",dxf(angle=180,tag="004",inner=21,vertex=10))
    write("copy.dxf",dxf(shift=400))
    write("bad.dxf",dxf(duplicate=True))
    write("unknown.dxf",dxf(units=0))
    layout=("0\nSECTION\n2\nOBJECTS\n0\nLAYOUT\n5\nFF\n100\nAcDbPlotSettings\n72\n0\n"
            "100\nAcDbLayout\n1\nSheet 1\n0\nENDSEC\n")
    write("inches.dxf",dxf().replace("0\nEOF",layout+"0\nEOF"))
    native=("0\nSECTION\n2\nOBJECTS\n0\nDICTIONARY\n5\nC\n3\nR01\n350\n80\n"
            "0\nGROUP\n5\n80\n340\n10\n340\n11\n340\n12\n0\nENDSEC\n")
    write("native.dxf",dxf().replace("0\nEOF\n",native+"0\nEOF\n"))
    loose="0\nINSERT\n5\n99\n8\nOV\n2\nOutlet\n10\n26\n20\n0\n"
    write("mixed.dxf",dxf().replace("0\nPOLYLINE\n",loose+"0\nPOLYLINE\n").replace("0\nEOF\n",native+"0\nEOF\n"))
    write("lower.dxf",dxf().replace("OV","ov").replace("Riser","riser").replace("Outlet","outlet"))
    write("case.json",{"version":1,"drawings":["before.dxf","lower.dxf"]})
    write("spaces.dxf",dxf(tag=" 003 "))
    write("stamp.csv",'\ufeffDRAWING;LAYOUT;BLOCK;NUMBER\r\nother.dwg;Sheet;Stamp;010\r\n'
          'spaces.dxf;Sheet 1;Stamp;"004; ""Этаж"""\r\n')
    write("same.csv","DRAWING,LAYOUT,BLOCK,HANDLE,NUMBER\nbefore.dxf,Sheet 1,Stamp,30,003\n")
    write("twice.csv","DRAWING,LAYOUT,BLOCK,NUMBER\nbefore.dxf,Sheet 1,Stamp,004\n"*2+
          "before.dxf,Sheet 1,Stamp,005\n")
    write("unsafe.csv","DRAWING,LAYOUT,BLOCK,NUMBER\nbefore.dxf,Sheet 1,Stamp,%<field>%\n")
    write("broken.csv",'DRAWING,LAYOUT,BLOCK,NUMBER\nbefore.dxf,Sheet 1,Stamp,"oops\n')
    write("unknown.csv",'DRAWING,LAYOUT,BLOCK,BAD\nbefore.dxf,Sheet 1,Stamp,2\n')
    write("empty.csv","DRAWING,LAYOUT,BLOCK,NUMBER\nbefore.dxf,Sheet 1,Stamp,\n")
    write("tie.dxf",dxf().replace("10\n20\n20\n0\n41","10\n100\n20\n0\n41"))
    profile={"version":1,"rules":[{"layer":"ov","category":"other"},
        {"type":"insert","block":"riser","category":"shaft"},
        {"type":"INSERT","block":"outlet","category":"outlet"},
        {"type":"line","layer":"OV","category":"duct"}]}
    write("rules.json",profile)
    write("plans.json",{"version":1,"drawings":["before.dxf","copy.dxf"]})
    write("dup.json",{"version":1,"drawings":["before.dxf","./BEFORE.dxf"]})
    write("escape.json",{"version":1,"drawings":["before.dxf","../other.dxf"]})
    def hashes():
        return {p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in root.iterdir() if p.is_file()}
    before=hashes()
    scan='inventory(profile="rules.json",type="INSERT",min_files=2,limit=1)'
    summary=cli("plans.json",scan)
    assert summary["matched_entities"]==8 and summary["category_counts"]=={"shaft":4,"outlet":4}
    assert summary["total"]==2 and summary["next"]==1
    assert summary["groups"][0]["by_file"]=={"0":2,"1":2}
    assert cli("case.json",scan)["total"]==2
    assert cli("plans.json",scan[:-1]+',offset=1)')["next"] is None
    stamps=cli("before.dxf",'inventory(layout="sheet 1")')
    assert stamps["matched_entities"]==1 and stamps["groups"][0]["attribute_tags"]==["NUMBER"]
    assert stamps["drawings"][0]["layout_units"]==0
    assert cli("inches.dxf",'inventory(layout="Sheet 1")')["drawings"][0]["layout_units"]==1
    cli("dup.json","inventory","REFERENCE_SET")
    cli("escape.json","inventory","PATH_DENIED")
    cli("plans.json",'inventory(category="duct")',"ARGUMENT")
    cli("plans.json",'inventory(profile="before.dxf")',"ARGUMENT")
    cli("before.dxf",'classify(profile="rules.json",category="")',"ARGUMENT")
    q='assemblies(profile="rules.json",anchor="shaft",members=["outlet","duct"],radius=120'
    original=cli("native.dxf",'groups(profile="rules.json",handle="11")')
    assert original["total"]==1 and original["groups"][0]["name"]=="R01"
    assert original["groups"][0]["length_xy"]=={"duct":20}
    native_group=cli("native.dxf",q.replace("radius=120","radius=1")+")")
    assert native_group["native_anchors"]==1 and native_group["method"]=="mixed"
    assert native_group["assemblies"][0]["entities"]==3 and native_group["assemblies"][0]["group_handle"]=="80"
    mixed=cli("mixed.dxf",q.replace("radius=120","radius=250")+")")
    assert mixed["assigned_entities"]==6 and mixed["excluded_counts"]=={"not_in_anchor_group":1}
    cli("native.dxf",q.replace(',"duct"','')+',handle="10",at=[1000,25])',"REFERENCE_INCOMPLETE")
    patch=cli("spaces.dxf",'attributes(csv="stamp.csv")')
    assert patch["matched_blocks"]==1 and patch["other_rows"]==1 and patch["change_count"]==1
    alias=cli("before.dxf",'attributes(csv="stamp.csv",alias="spaces.dxf")')
    assert alias["register_alias"]=="spaces.dxf" and alias["drawing"]=="before.dxf" and alias["change_count"]==1
    cli("before.dxf",'attributes(csv="stamp.csv",alias="../spaces.dxf")',"ARGUMENT")
    cli("before.dxf",'attributes(csv="stamp.csv",alias="spaces.dwg")',"ARGUMENT")
    assert patch["proposal"]["operations"]==[dict(op="set_attribute",handle="30",tag="NUMBER",old=" 003 ",value='004; "Этаж"')]
    assert cli("before.dxf",'attributes(csv="same.csv")')["unchanged"]==1
    assert "proposal" not in cli("before.dxf",'attributes(csv="empty.csv")')
    for path in ["twice","unsafe","broken","unknown","stamp"]:
        cli("before.dxf",f'attributes(csv="{path}.csv")',"ATTRIBUTE_REGISTER")
    cli("before.dxf",'attributes(csv="../forbidden.csv")',"PATH_DENIED")
    for name in ("before.dxf","copy.dxf"):
        a=cli(name,q+')')
        assert a["assigned_entities"]==6 and a["anchors"]==2 and a["variants"]==[
            {"counts":{"shaft":1,"outlet":1,"duct":1},"occurrences":2}]
        assert not a["excluded_counts"] and "proposal" not in a
        target=cli(name,q+',handle="10",at=[1000,25])')
        p=target["assemblies"][0]["parts"]
        assert p[1]["offset"]==[20,0] and p[1]["rotation_deg"]==90 and p[1]["scale"]==[-1,1,1]
        assert p[2]["end_offset"]==[20,0]
        assert target["proposal"]["operations"]==[
            {"op":"copy","handle":h,"delta":[1000 if name=="before.dxf" else 600,25]} for h in ("10","11","12")]
    assert cli("tie.dxf",q+')')["excluded_counts"]=={"equidistant":1}
    cli("tie.dxf",q+',handle="10",at=[1000,25])',"REFERENCE_INCOMPLETE")
    cli("unknown.dxf",q+')',"UNITS")
    cli("before.dxf",q+',handle="10",at=[200,0])',"REFERENCE_OVERLAP")
    cli("before.dxf",q+',handle="F5")',"REFERENCE_ANCHOR")
    cli("before.dxf",q+',at=[90,0])',"ARGUMENT")
    cli("bad.dxf",q+')',"REFERENCE_HANDLE")
    compare='compare(other="after.dxf")'
    diff=cli("before.dxf",compare)
    assert not diff["partial"] and diff["entities"]==dict(added=0,removed=0,modified=3,unchanged=5)
    assert diff["definitions"]["modified"]==1 and diff["total"]==4
    assert [r["changed_codes"] for r in diff["changes"]]==[[50],[1],[10],[40]]
    assert cli("before.dxf",compare[:-1]+',limit=2,offset=2)')["changes"]==diff["changes"][2:]
    assert cli("before.dxf",'compare(other="before.dxf")')["no_detected_changes"]
    assert cli("before.dxf",'compare(other="unknown.dxf")')["units_changed"]
    partial=cli("before.dxf",'compare(other="bad.dxf")')
    assert partial["partial"] and partial["unkeyed"]==[0,1] and partial["ambiguous_count"]==1
    assert not partial["no_detected_changes"]
    cli("before.dxf",'compare(other="../escape.dxf")',"PATH_DENIED")
    if dwg:
        cli("before.dxf",'compare(other="../escape.dwg")',"PATH_DENIED")
    with session(dict(command=exe,args=["mcp","--root",".",*flags]),root) as call:
        assert call("inspect",drawing="plans.json",query=scan)==summary
        assert "inventory" in call("inspect",topic="reference")["help"]
        assert call("inspect",drawing="before.dxf",query="audit")["counts"]["missing_block"]==3
        assert call("inspect",drawing="before.dxf",query=compare)==diff
        call("inspect",drawing="plans.json",query=scan,id="unknown",error="ARGUMENT")
        assert call("inspect",drawing="copy.dxf",query=q+')')["anchors"]==2
        assert call("inspect",drawing="spaces.dxf",query='attributes(csv="stamp.csv")')==patch
        if dwg:
            sample="real.dwg"
            r=call("inspect",drawing=sample,query="inventory")
            assert r["source_sha256"]==before[sample] and r["matched_entities"]>0
            assert call("inspect",drawing=sample,query='compare(other="real.dwg")')["no_detected_changes"]
    assert hashes()==before
    print("Inventory, profiles, assemblies, translation, guarded proposals, comparison and MCP OK",flags)


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("exe",type=Path)
    parser.add_argument("--dwg",action="store_true")
    args=parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        folder=Path(tmp)
        if args.dwg:
            (folder/"real.dwg").write_bytes((Path(__file__).resolve().parents[1]/"docs/samples/room-en.dwg").read_bytes())
        test(args.exe.resolve(),folder,args.dwg)
