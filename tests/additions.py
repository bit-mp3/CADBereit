"""Independent ezdxf creation, byte preservation, renderer and entity read-back."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import ezdxf


def test(exe,root):
    def run(*args,code=None):
        proc=subprocess.run([exe,*args],cwd=root,capture_output=True,timeout=45)
        data=json.loads(proc.stdout or proc.stderr)
        assert bool(proc.returncode)==bool(code),(str(args)[:150],str(data)[:320])
        if code:assert data["error"]["code"]==code,(code,data)
        return data

    doc=ezdxf.new("R2018",units=4)
    doc.layers.add("Pipe",color=4)
    doc.layers.add("Notes",color=2)
    doc.layers.add("Excluded",color=1).lock()
    block=doc.blocks.new("Valve",base_point=(10,0))
    block.add_lwpolyline([(0,-5),(20,5),(20,-5),(0,5)],close=True)
    tag=doc.blocks.new("Stamp")
    tag.add_attdef("CODE",(0,0))
    doc.appids.add("EXTERNAL")
    old=doc.modelspace().add_line((0,10,35),(280,10,65),dxfattribs={"layer":"Pipe"})
    old.set_xdata("EXTERNAL",[(1000,"keep original")])
    src=root/"base.dxf"
    doc.saveas(src)
    raw=src.read_bytes().replace(b"\r\n",b"\n").replace(b"\n",b"\r\n")
    src.write_bytes(raw)
    scene=run("scene",src.name)
    assert scene["source_sha256"]==hashlib.sha256(raw).hexdigest()
    assert {b["name"] for b in scene["blocks"] if b["insertable"]}=={"Valve"}
    blocks=run("inspect",src.name,"--query",'editable(type="block")')
    assert blocks["items"]==[dict(type="block",name="Valve",base=[10,0],members=1)]
    assert blocks["additions"]["model"] and blocks["additions"]["text"]
    assert blocks["additions"]["dimension"] and blocks["additions"]["dimension_height"]>0,blocks["additions"]
    layers=run("inspect",src.name,"--query",'editable(type="layer")')
    assert {v["name"] for v in layers["items"]}.issuperset({"Pipe","Notes"})
    assert "Excluded" not in {v["name"] for v in layers["items"]}
    assert run("inspect",src.name,"--query",'editable(limit=1)')["next"]==1
    additions=[dict(op="line",layer="Pipe",start=[0,5],end=[130,5]),
               dict(op="circle",layer="Pipe",center=[22,16],radius=8),
               dict(op="arc",layer="Pipe",center=[280,95],radius=50,start_degrees=315,end_degrees=15),
               dict(op="polyline",layer="Notes",points=[[0,0],[305,0],[305,115],[0,115]],closed=True),
               dict(op="text",layer="Notes",at=[140,85],value="Клапан 07",height=5,degrees=45),
               dict(op="insert",layer="Pipe",at=[50,34],block="Valve",factor=2,degrees=90)]
    patch=root/"changes.json"
    move=dict(op="set_line",handle=old.dxf.handle,old=[[0,10],[280,10]],value=[[0,10],[295,10]])
    def apply(ops,name="new.dxf",code=None,source=src.name):
        patch.write_text(json.dumps(ops,ensure_ascii=False),encoding="utf-8")
        data=run("revise",source,"--patch",patch.name,"--out",name,code=code)
        assert (root/name).exists()==(code is None)
        assert src.read_bytes()==raw
        return data
    result=apply([move,*additions])
    dest=root/"new.dxf"
    data=dest.read_bytes()
    ids=result["verified"]["created"]
    assert len(set(ids))==6 and old.dxf.handle not in ids
    assert b"keep original" in data and b"\n" not in data.replace(b"\r\n",b"")
    assert result["result_sha256"]==hashlib.sha256(data).hexdigest()
    loaded=ezdxf.readfile(dest)
    audit=loaded.audit()
    assert not audit.errors and not audit.fixes,(audit.errors,audit.fixes)
    assert len(loaded.modelspace())==7
    prior=loaded.entitydb[old.dxf.handle]
    assert prior.dxf.end==(295,10,65) and prior.dxf.start==(0,10,35)
    assert prior.get_xdata("EXTERNAL")[0].value=="keep original"
    line,circle,arc,poly,text,ref=[loaded.entitydb[h] for h in ids]
    assert all(e.dxf.owner==loaded.modelspace().block_record_handle for e in [line,circle,arc,poly,text,ref])
    assert line.dxf.end==(130,5,0) and line.dxf.layer=="Pipe"
    assert circle.dxf.center==(22,16,0) and circle.dxf.radius==8
    assert arc.dxf.start_angle==315 and arc.dxf.end_angle==15
    assert poly.closed and list(poly.get_points("xy"))==[(0,0),(305,0),(305,115),(0,115)]
    assert text.dxf.text=="Клапан 07" and text.dxf.height==5 and text.dxf.rotation==45
    assert ref.dxf.name=="Valve" and ref.dxf.insert==(50,34,0) and ref.dxf.xscale==2
    assert ref.dxf.rotation==90 and ref.dxf.layer=="Pipe"
    diff=run("scene","new.dxf","--against","base.dxf")["comparison"]
    assert diff["entities"]["modified"]==1 and diff["entities"]["added"]==6 and not diff["partial"]
    more=apply([additions[1]],"more.dxf",source="new.dxf")
    assert set(more["verified"]["created"]).isdisjoint(ids)
    assert not ezdxf.readfile(root/"more.dxf").audit().errors
    a,b,c,d,e,f=additions
    dx=dict(op="dimension",axis="x",start=[0,5],end=[300,5],at=[130,-35],layer="Notes")
    dy=dict(op="dimension",axis="y",start=[305,0],end=[305,115],at=[350,30],layer="Notes")
    dims=apply([dx,dy],"dims.dxf",source="new.dxf")["verified"]
    loaded=ezdxf.readfile(root/"dims.dxf")
    audit=loaded.audit()
    assert not audit.errors and not audit.fixes,(audit.errors,audit.fixes)
    assert len(loaded.modelspace())==9 and set(dims["created_definitions"])=={"*D1","*D2"}
    for handle,name,length,angle in zip(dims["created"],dims["created_definitions"],[300,115],[0,90],strict=True):
        dim=loaded.entitydb[handle]
        assert dim.dxftype()=="DIMENSION" and dim.dxf.layer=="Notes"
        assert dim.dxf.angle==angle and dim.dxf.text=="<>" and abs(dim.get_measurement()-length)<1e-8
        graphic=dim.get_geometry_block()
        assert graphic.name==name and len(graphic.query("LINE"))==5
        assert float(graphic.query("TEXT").first.dxf.text.replace(",","."))==length
    assert apply([dict(dx,at=[5,132])],"third.dxf",source="dims.dxf")["verified"]["created_definitions"]==["*D3"]
    assert not ezdxf.readfile(root/"third.dxf").audit().errors
    for bad in [dict(a,layer="Missing"),dict(a,layer="Excluded"),dict(a,end=a["start"]),
                dict(dx,axis="z"),dict(dx,end=[0,150]),dict(dy,at=[305,10]),dict(dx,style="unknown"),
                dict(a,handle="FF"),dict(a,color=4),dict(b,radius=0),dict(c,start_degrees=15),
                dict(d,closed="true"),dict(d,points=[[0,0],[1,1],[0,0]]),
                dict(e,value="line\n0\nENDSEC"),dict(e,value="%<field>%"),
                dict(f,block="Stamp"),dict(f,block="..\\x.dwg"),dict(f,block="VALVE"),dict(f,factor=0)]:
        apply([move,bad],"refused.dxf","DXF_PATCH")
    for key in ["$HANDSEED","*Model_Space"]:
        (root/"partial.dxf").write_bytes(raw.replace(key.encode(),b"MISSING"))
        apply([a],"refused.dxf","DXF_APPEND","partial.dxf")
    # Also cover the distribution example that Studio opens by default.
    demo=Path(__file__).resolve().parents[1]/"studio/Flange-A.dxf"
    (root/"sample.dxf").write_bytes(demo.read_bytes())
    apply([dict(a,layer="Contour"),dict(b,layer="Bores")],"sample-rev.dxf",source="sample.dxf")
    external=ezdxf.readfile(root/"sample-rev.dxf").audit()
    assert not external.errors and not external.fixes
    metric=run("scene","sample.dxf")["additions"]
    assert metric["dimension_format"]==dict(precision=2,decimal=",",trim=True,suppress_leading=False)
    assert metric["custom_dimension_height"]
    sample_dim=dict(dx,layer="Contour",end=[12.3456,5],height=6.5)
    added=apply([sample_dim],"decimal.dxf",source="sample.dxf")["verified"]["created"][0]
    dim=ezdxf.readfile(root/"decimal.dxf").entitydb[added]
    assert dim.get_geometry_block().query("TEXT").first.dxf.text=="12,35"
    assert dim.get_geometry_block().query("TEXT").first.dxf.height==6.5
    assert dim.override().get("dimtxt")==6.5
    for bad in (None,0,-1,"5"):
        apply([dict(sample_dim,height=bad)],"refused.dxf","DXF_PATCH","sample.dxf")
    style=doc.dimstyles.get("Standard")
    style.dxf.dimscale=2
    doc.saveas(root/"twice.dxf")
    handle=apply([dict(dx,height=6.5)],"scale-ok.dxf",source="twice.dxf")["verified"]["created"][0]
    dim=ezdxf.readfile(root/"scale-ok.dxf").entitydb[handle]
    assert dim.override().get("dimtxt")==3.25 and dim.get_geometry_block().query("TEXT").first.dxf.height==6.5
    style.dxf.dimscale=1
    style.dxf.dimlfac=2
    doc.saveas(root/"scaled.dxf")
    assert not run("scene","scaled.dxf")["additions"]["dimension"]
    apply([dx],"refused.dxf","DXF_PATCH","scaled.dxf")
    style.dxf.dimlfac=1
    # An outer block is eligible only when every referenced local
    # definition is safe. The DXF writer and discovery must agree.
    inner=doc.blocks.new("Custom")
    inner.add_circle((0,0),12)
    inner.block_record.new_extension_dict()
    for parent,child in [("Safe","Valve"),("DynamicParent","Custom"),("MissingParent","Missing"),
                         ("Cycle1","Cycle2"),("Cycle2","Cycle1"),("AttrParent","Stamp")]:
        doc.blocks.new(parent).add_blockref(child,(3,6))
    doc.saveas(root/"tree.dxf")
    refs=run("inspect","tree.dxf","--query",'editable(type="block")')
    assert {v["name"] for v in refs["items"]}=={"Valve","Safe"},refs
    apply([dict(f,block="Safe")],"tree-ok.dxf",source="tree.dxf")
    for name in ["Custom","DynamicParent","MissingParent","Cycle1","Cycle2","AttrParent"]:
        apply([dict(f,block=name)],"refused.dxf","DXF_PATCH","tree.dxf")
    print("New model geometry, Cyrillic text, local INSERT, native dimensions, metadata, handles, refusal cases and independent DXF audit OK")


if __name__=="__main__":
    with tempfile.TemporaryDirectory(prefix="cb-additions-") as work:
        test(Path(sys.argv[1]).resolve(),Path(work))
