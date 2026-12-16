"""Independent reopened files, with no DXF repair. Requires ezdxf and shapely."""
from pathlib import Path
import tempfile,subprocess,sys,json,shutil,hashlib,collections
from shapely.ops import unary_union
from shapely.geometry import Point
from shapely.affinity import translate
from dxf_check import close,basic,check,tags,poly,intervals
base=Path(__file__).resolve().parents[1]
def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()
def run(bin,folder):
    def cli(*args):
        p=subprocess.run([bin,*args],capture_output=True,cwd=folder,timeout=60)
        assert not p.returncode,(p.stdout[:400],p.stderr[:400])
        return json.loads(p.stdout)
    shutil.copytree(base/"examples",folder/"examples")
    before={p:sha(p) for p in (folder/"examples").glob("*") if p.is_file()}
    src=(folder/"examples/room.ap").read_text(encoding="utf-8")
    measured=[]
    for w,expected,volume in [(6000,[3.98,3.68,3.86,4.16],11.652),(7200,[4.46,4.16,4.34,4.64],13.092)]:
        path=folder/f"slice{w}.ap"
        path.write_text(src.replace("W = 6000",f"W = {w}")+'\nextra=section(x=1450,look="west")\n'
             +'\n'.join(f'cut{z}=plan(level=L0,cut={z})' for z in [450,2250,2700]),encoding="utf8")
        out=path.with_suffix(".dxf")
        cli("eval",path.name,"--out",out.name,"--out",out.stem+".json")
        d=basic(out)
        report=json.loads(out.with_suffix(".json").read_bytes())
        m=d.modelspace()
        assert report["views"]["p1"]["model_offset"]==[0,0]
        def cut(v):
            dx,dy=report["views"][v]["inverse_translation"]
            h=[poly(e) for e in m.query("HATCH") if tags(e)[0]==v and any(s.startswith("walls.") for s in tags(e)[2:])]
            return translate(unary_union(h),xoff=dx,yoff=dy)
        a=[]
        for z,area in zip([450,1200,2250,2700],expected):
            walls=cut("p1" if z==1200 else f"cut{z}")
            assert walls.is_valid and walls.bounds==(-200,-200,w+200,4200)
            a.append(walls.area/1e6)
            close(a[-1],area,.0001)
            assert walls.contains(Point(1450,-100))==(z>=2100)
            assert walls.contains(Point(w/2,4100))==(z<900 or z>=2400)
        close(sum(x*h for x,h in zip(a,[.9,1.2,.3,.6])),volume,.0001)
        close(report["wall_volume_m3"],volume,.0001)
        assert intervals(cut("extra"),-100,True)==[(2100,3000)]
        cli("export",path.name,"--view","extra","--out",f"single{w}.dxf")
        single=basic(folder/f"single{w}.dxf")
        assert all(tags(e)[0]=="extra" for e in single.modelspace())
        print(w,"4 independent cuts",a,"integrated volume",volume,"door head 2100")
        measured.append(a)
    for name in ["room","room-wide","two_storey","two_storey-high","workshop","services","ventilation","underlay","studio","grille"]:
        args={"room-wide":("room/model.aproj","--set","W=7200"),"two_storey-high":("two_storey/model.aproj","--set","H=3600")}.get(name,(f"examples/{name}.ap",))
        result=cli("issue",*args,"--dir",name,"--pixels","870")
        assert all(f["status"]=="ok" for f in result["files"])
        root=folder/name
        report=json.loads((root/"report.json").read_bytes())
        assert not report["warnings"] or name=="underlay",report["warnings"]
        doc=basic(root/"model.dxf")
        entities=doc.modelspace()
        assert len(doc.layouts)==max(1,len(report["sheets"]))+1
        for key,s in report["sheets"].items():
            layout=doc.layouts.get(key)
            assert (layout.dxf.paper_width,layout.dxf.paper_height)==(420,297)
            ports=[v for v in layout.query("VIEWPORT") if v.dxf.id>1]
            assert len(ports)==len(s["views"])
            for v,view in zip(ports,s["views"]):
                requested=20 if name=="studio" and view=="work" else s["scale"]
                close(report["views"][view]["scale"],requested)
                close(v.dxf.view_height/v.dxf.height,requested)
                x,y=v.dxf.center.x,v.dxf.center.y
                assert v.dxf.width/2<=min(x,420-x) and v.dxf.height/2<=min(y,297-y)
            assert (root/(key+".png")).read_bytes().startswith(b"\x89PNG")
        if name.startswith("room"):
            check(root/"model.dxf",6000 if name=="room" else 7200)
        if name.startswith('two_storey'):
            h=3200 if name=="two_storey" else 3600
            assert report["levels"]=={"L0":0,"L1":h,"L2":h+3200}
            assert report["stairs"]["flight"]["risers"]==(18 if h==3200 else 20)
            slabs=[poly(e)for e in entities.query('HATCH') if tags(e)[0]=="stairs" and "deck" in tags(e)[2:]]
            dx,dy=report["views"]["stairs"]["inverse_translation"]
            region=translate(unary_union(slabs),xoff=dx,yoff=dy)
            assert intervals(region,h-100)==[(-250,1600),(6650,7850)]
        if name=="grille":
            assert not report['import_losses']
            refs=entities.query("INSERT")
            assert len(refs)==2 and len({r.dxf.name for r in refs})==1
            assert sorted(r.dxf.rotation for r in refs)==[0,90]
            parts=doc.blocks.get(refs[0].dxf.name)
            assert len(parts.query("ARC"))==48 and len(parts.query("CIRCLE"))==4
            assert len(parts.query("LINE"))==66
            assert sorted(round(e.get_measurement()) for e in entities.query('DIMENSION'))==[252,280,280,532,560,560]
        if name=="studio":
            assert len(report["checks"])==10 and all(c["passed"] for c in report["checks"])
            assert sum(int(row[2]) for row in report["schedules"]["list"]["rows"])==24
            assert len([e for e in entities.query('INSERT') if tags(e)[1]=='reference'])==2
            assert len([e for e in entities.query('INSERT') if tags(e)[1]=='device'])==24
            assert sorted(round(e.get_measurement()) for e in entities.query('DIMENSION') if tags(e)[0]=='work')==[700,1400]
        if name=="workshop":
            assert len(report["checks"])>=27 and all(c["passed"] for c in report["checks"])
            assert {"ОВ_AP_Шахта","ОТ_AP_Коллектор_6"}<={e.dxf.name for e in entities.query("INSERT")}
            for e in entities:
                if e.dxf.layer in ("M-DUCT","P-SANR"):assert e.dxftype()=="INSERT"
            networks={n["system"]:n for n in report["networks"]}
            assert not networks["П1"]["open_ends"] and len(networks["К1"]["open_ends"])==1
            close(networks["К1"]["open_ends"][0]["xyz_mm"][2],-1350)
            assert len(report["schedules"]["equipment"]["rows"])==7
            dp=[e.get_measurement() for e in entities.query("DIMENSION") if tags(e)[0]=="vp"]
            assert {4500,4830,1070,1020,5220,1060,7300,3100}<=set(round(v) for v in dp)
        # Reopening in a new native process must reproduce the byte stream.
        cli("export",name+"/model.aproj","--out",name+"/restored.dxf")
        assert sha(root/"restored.dxf")==sha(root/"model.dxf"),name
        print(name,len(entities),"entities,",len(entities.query("DIMENSION")),"dimensions,",len(entities.query("INSERT")),"inserts. Audit clean, deterministic snapshot.")
    assert all(sha(p)==v for p,v in before.items())
if __name__=="__main__":
    with tempfile.TemporaryDirectory() as d: run(Path(sys.argv[1]).resolve(),Path(d))
