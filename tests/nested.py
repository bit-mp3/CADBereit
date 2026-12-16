"""Independent test of a composite air grille with circular arcs, nested
inserts, a nonzero block origin, rotations and reflected assembly components."""
import argparse, math, sys, os, subprocess, tempfile, hashlib
from pathlib import Path
import ezdxf
from ezdxf.disassemble import recursive_decompose
from stdio import process, binary
from dxf_check import basic

def rounded(blk,x,y,w,h,r,ink=256):
    b = math.tan(math.pi/8)
    blk.add_lwpolyline([(x+r,y,0),(x+w-r,y,b),(x+w,y+r,0),(x+w,y+h-r,b),
                        (x+w-r,y+h,0),(x+r,y+h,b),(x,y+h-r,0),(x,y+r,b)],
                       format="xyb",close=True,dxfattribs={"color":ink})

def grille(path):
    doc=ezdxf.new("R2018",units=4)
    doc.header['$DIMSTYLE']='Standard'
    grille=doc.blocks.new("ОВ_Решётка_560x280",base_point=(300,200))
    fan=doc.blocks.new("Секция",base_point=(30,40))
    louver=doc.blocks.new("Жалюзи",base_point=(100,10))
    # A straight shoulder with semicircular ends. Reverse the traversal.
    louver.add_lwpolyline([(100,4,-1),(100,16,0),(302,16,-1),(302,4,0)],format="xyb",
                          close=True,dxfattribs={"color":5})
    louver.add_line((102,10),(292,10))
    for j in range(9):
        fan.add_blockref("Жалюзи",(30,40+24*j))
    rounded(grille,20,60,560,280,16)
    rounded(grille,38,78,524,244,11)
    rounded(grille,290,78,20,244,3)
    grille.add_blockref("Секция",(61,104))
    grille.add_blockref("Секция",(539,104),dxfattribs={"xscale":-1})
    for x in (34,566):
        for y in (74,326):
            grille.add_circle((x,y),3.5)
    doc.modelspace().add_blockref(grille.name,(0,0))
    doc.saveas(path)
    return grille.name

def geometry(items):
    def xy(p):
        return round(p.x,6),round(p.y,6)
    for e in recursive_decompose(items):
        t=e.dxftype()
        if t in ('ATTRIB','ATTDEF'):continue
        if t in ('LWPOLYLINE','POLYLINE'):
            yield from geometry(e.virtual_entities())
        elif t=='LINE':
            yield t,*sorted([xy(e.dxf.start),xy(e.dxf.end)])
        elif t=='CIRCLE':
            yield t,xy(e.ocs().to_wcs(e.dxf.center)),round(e.dxf.radius,6)
        elif t=='ARC':
            a,m,b = list(e.vertices(e.angles(3)))
            yield t,xy(e.ocs().to_wcs(e.dxf.center)),xy(m),*sorted([xy(a),xy(b)])
        else: raise AssertionError(t)

def compare(a,b):
    from collections import Counter
    left,right=Counter(geometry(a)),Counter(geometry(b))
    if left!=right:raise AssertionError((list((left-right).items())[:3],list((right-left).items())[:3]))

def run(folder, dwg):
    fixture=folder/"grille.dxf"
    name=grille(fixture)
    doc=ezdxf.readfile(fixture)
    expected=sorted(geometry(doc.modelspace()))
    assert sum(e[0]=='ARC' for e in expected)==48
    source=fixture
    if dwg:
        source=fixture.with_suffix(".dwg")
        net=Path(os.environ["ProgramFiles"])/"dotnet/dotnet.exe" if os.name=='nt' else Path("/usr/bin/dotnet")
        adapter=binary.parent/'dwg/CADBereitDwg.dll'
        r=subprocess.run([net,adapter],input=fixture.read_bytes(),capture_output=True,timeout=30)
        assert not r.returncode,r.stderr[:300]
        with source.open('xb') as f:f.write(r.stdout)
    original=hashlib.sha256(source.read_bytes()).digest()
    code=f'''units("mm")
b=cadblock("{source.name}",name="{name}")
p=detail(title="Решётка приточная",scale=5)
  | place(b,at=(0,0))
  | place(b,at=(580,0),rotation=90)
  | measure("x",(-280,-140),(280,-140),at=-220)
  | measure("y",(-280,-140),(-280,140),at=-355)
  | note("Поворот на 90°",at=(580,-325))
s=sheet("A3",scale=5,views=[p],title="Разбор внешнего блока")'''
    with process(folder,*(["--dwg"] if dwg else [])) as (tool,_):
        result=tool('inspect',dict(library=source.name,query="Решётка"))
        assert result["count"]==1,result
        block=result['blocks'][0]
        assert block["complete_geometry"] and block["entities"]==len(expected),block
        assert block['size']==[560,280],block
        opts=["model.dxf","s.png","proof.aproj"]+(["model.dwg"]if dwg else [])
        r=tool('eval',dict(code=code,out=opts))
        assert not r['warnings'],r['warnings']
    d=basic(folder/'model.dxf')
    refs=d.modelspace().query('INSERT')
    assert len(refs)==2 and len({e.dxf.name for e in refs})==1
    assert len(d.blocks.get(refs[0].dxf.name).query("ARC"))==48
    assert sorted(e.dxf.rotation for e in refs)==[0,90]
    for e in refs:
        original_ref=doc.modelspace().query('INSERT').first
        original_ref.dxf.insert=e.dxf.insert
        original_ref.dxf.rotation=e.dxf.rotation
        compare([original_ref],[e])
    assert hashlib.sha256(source.read_bytes()).digest()==original
    print(source.suffix,len(expected),'primitives, 48 analytic arcs, mirrored nested louvers, two rotations, exact geometry')
    # Also test the underlay route for the same assembly.
    with process(folder,*(["--dwg"] if dwg else [])) as (tool,_):
        code=f'''L=level(z=0)
u=underlay("{source.name}")
v=plan(level=L,cut=1200)'''
        r=tool("eval",dict(code=code,out=["underlay.dxf"]))
        assert not r['warnings'],r['warnings']
    d=basic(folder/'underlay.dxf')
    assert len(d.modelspace().query("INSERT"))==1
    compare(ezdxf.readfile(fixture).modelspace(),d.modelspace())
if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument('binary')
    parser.add_argument('--dwg',action='store_true')
    parser.add_argument('--save',type=Path)
    opt=parser.parse_args()
    if opt.save:
        opt.save.mkdir(parents=True,exist_ok=False)
        run(opt.save.resolve(),opt.dwg)
    else:
        with tempfile.TemporaryDirectory() as td:run(Path(td),opt.dwg)
