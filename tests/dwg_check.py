"""Independent check via GNU LibreDWG 0.15 and ezdxf. Only generated files."""
from pathlib import Path
import tempfile,subprocess,sys,collections,math
from dxf_check import basic,close,tags
import ezdxf

def v(a,b):
    close(a.x,b.x,.001);close(a.y,b.y,.001)
    if hasattr(a,"z") and hasattr(b,"z"):close(a.z,b.z,.001)
def angle(a,b):
    close((a-b+180)%360-180,0,.001)
def entity(a,b):
    assert a.dxftype()==b.dxftype() and a.dxf.layer==b.dxf.layer
    x,y=a.dxf,b.dxf
    # Group 420 is the displayed RGB. Its fallback ACI may be ByBlock or ByLayer.
    assert x.true_color==y.true_color
    if x.true_color is None:assert x.color==y.color
    if a.has_xdata("CADBEREIT"):assert tags(a)==tags(b)
    ty=a.dxftype()
    if ty=="INSERT":
        assert x.name==y.name
        v(x.insert,y.insert);angle(x.rotation,y.rotation)
        assert len(a.attribs)==len(b.attribs)
        for left,right in zip(a.attribs,b.attribs):
            entity(left,right)
    elif ty in ("TEXT","ATTRIB","ATTDEF"):
        assert x.text==y.text and x.style==y.style,(x.text,y.text,x.style,y.style)
        if ty!="TEXT":assert x.tag==y.tag
        close(x.height,y.height)
        if x.halign or x.valign:
            assert (x.halign,x.valign)==(y.halign,y.valign)
            v(x.align_point,y.align_point)
        v(x.insert,y.insert);angle(x.rotation,y.rotation)
    elif ty=="DIMENSION":
        for name in ("defpoint","defpoint2","defpoint3","text_midpoint"):v(getattr(x,name),getattr(y,name))
        assert x.geometry==y.geometry and x.dimstyle==y.dimstyle
        assert y.text in ("","<>")
        close(a.get_measurement(),b.get_measurement())
    elif ty=="LINE":
        v(x.start,y.start);v(x.end,y.end)
    elif ty=="LWPOLYLINE":
        assert len(a)==len(b) and a.closed==b.closed
        for p,q in zip(a,b):
            for m,n in zip(p,q):close(m,n,.001)
    elif ty in ("ARC","CIRCLE"):
        v(x.center,y.center);close(x.radius,y.radius)
        if ty=="ARC":
            angle(x.start_angle,y.start_angle);angle(x.end_angle,y.end_angle)
    elif ty=="HATCH":
        assert len(a.paths)==len(b.paths) and x.solid_fill==y.solid_fill
        assert x.pattern_name==y.pattern_name
        for p,q in zip(a.paths,b.paths):
            assert q.is_closed and len(p.vertices)==len(q.vertices)
            for i,j in zip(p.vertices,q.vertices):
                for m,n in zip(i,j):close(m,n,.001)
    elif ty=="VIEWPORT":
        v(x.center,y.center);v(x.view_center_point,y.view_center_point)
        close(x.height,y.height);close(x.width,y.width);close(x.view_height,y.view_height)
        assert x.id==y.id
    else: raise AssertionError(ty)

def compare(a,b):
    assert a.units==b.units==4 and a.dxfversion==b.dxfversion=="AC1032"
    assert a.styles.get("AP").dxf.font==b.styles.get("AP").dxf.font
    assert {s.name for s in a.layouts}=={s.name for s in b.layouts}
    for l in a.layers:
        k=b.layers.get(l.dxf.name)
        assert l.dxf.lineweight==k.dxf.lineweight and l.dxf.true_color==k.dxf.true_color
    for s in a.layouts:
        if s.name=='Model': continue
        r=b.layouts.get(s.name)
        close(s.dxf.paper_width,r.dxf.paper_width)
        close(s.dxf.paper_height,r.dxf.paper_height)
    count=0
    for block in a.blocks:
        new=b.blocks[block.name]
        assert len(block)==len(new),(block.name,len(block),len(new))
        by_id={e.dxf.handle:e for e in new}
        for e in block:
            try:entity(e,by_id[e.dxf.handle])
            except Exception:
                print("Mismatch",block.name,e.dxftype(),e.dxf.handle)
                raise
            count+=1
    return count

def check(gnu,dwg,inp,tmp):
    suffix='' if sys.platform!='win32' else '.exe'
    r=subprocess.run([gnu/("dwgread"+suffix),"-v2",dwg],capture_output=True,timeout=60)
    msg=(r.stderr+r.stdout).decode("utf-8",errors="replace")
    warnings=[x for x in msg.splitlines() if 'warning:' in x.lower() or 'error:' in x.lower()]
    assert not r.returncode and "SUCCESS 0x0" in msg and not warnings,(warnings[:5],msg[-170:])
    out=tmp/"reread.dxf"
    t=subprocess.run([gnu/("dwg2dxf"+suffix),"--as","r2018","-o",out,dwg],timeout=60,capture_output=True)
    assert t.returncode==0,t.stderr
    a=basic(inp)
    b=ezdxf.readfile(out)
    count=compare(a,b)
    audit=b.audit()
    assert not audit.errors and not audit.fixes,[str(x.message)for x in [*audit.errors,*audit.fixes]][:4]
    print(dwg.parent.name,dwg.name,'DWG R2018 verified',count,'objects with blocks,',len(b.modelspace()),'in model,',len(b.layouts)-1,'layouts')
def main():
    gnu=Path(sys.argv[1]).resolve()
    for name in sys.argv[2:]:
        dwg=Path(name).resolve()
        with tempfile.TemporaryDirectory() as t:check(gnu,dwg,dwg.with_suffix('.dxf'),Path(t))
if __name__=="__main__":main()
