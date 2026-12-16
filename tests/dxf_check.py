"""Reopen the output, without recovery, in a different CAD implementation."""
from pathlib import Path
import math,sys,collections
import ezdxf
from shapely.geometry import Polygon,LineString
from shapely.ops import unary_union
from shapely.affinity import translate

def close(a,b,t=.01):
    assert abs(a-b)<t,(a,b)
def tags(e):
    return [p.value for p in e.get_xdata("CADBEREIT")]
def poly(h):
    paths=h.paths.paths
    assert (h.pattern or h.dxf.solid_fill) and all(p.is_closed and len(p.vertices)>=3 for p in paths)
    pts=[[(x,y) for x,y,_ in p.vertices] for p in paths]
    p=Polygon(pts[0],pts[1:])
    assert p.is_valid and p.area>0
    return p
def intervals(shape,constant,vertical=False):
    a=1 if vertical else 0
    test=LineString([(constant,-1e6),(constant,1e6)] if vertical else [(-1e6,constant),(1e6,constant)])
    cut=shape.intersection(test)
    return sorted((round(x.bounds[a],4),round(x.bounds[a+2],4))
                  for x in getattr(cut,'geoms',[cut]) if x.length>.0001)
def basic(path):
    raw=Path(path).read_text(encoding="utf-8").splitlines()
    assert len(raw)%2==0
    pairs=[(int(k),v)for k,v in zip(raw[::2],raw[1::2])]
    handles=[v for i,(k,v)in enumerate(pairs) if k in (5,105) and pairs[i-1][1]!='$HANDSEED']
    insert=None
    for code,value in pairs:
        if code==0: kind=value
        if code==5 and kind=="INSERT":insert=value
        if code==330 and kind in ("ATTRIB","SEQEND"):assert value==insert,(kind,value,insert)
    ids=set(handles)
    assert len(ids)==len(handles)
    for k,v in pairs:
        if k in (330,331,340,350,390):assert v in ids or v=='0',(k,v)
    d=ezdxf.readfile(path)
    assert d.units==4 and d.dxfversion=="AC1032"
    assert all(d.styles.get(name).dxf.font=="arial.ttf" for name in ("AP","Standard"))
    # A DWG may pass AUDIT and still clip text on its very first plot.
    # Group 10 is the baseline start, group 11 is the middle-center anchor.
    for block in d.blocks:
        for t in list(block.query("TEXT")) + [a for e in block.query("INSERT") for a in e.attribs]:
            if (t.dxf.halign,t.dxf.valign)!=(1,2) or not t.dxf.text: continue
            delta=t.dxf.align_point-t.dxf.insert
            theta=math.radians(t.dxf.rotation)
            assert delta.x*math.cos(theta)+delta.y*math.sin(theta)>0
            close(delta.y*math.cos(theta)-delta.x*math.sin(theta),t.dxf.height/2,.001)
    m=d.modelspace()
    seen=set()
    for e in m:
        assert e.dxf.layer in d.layers
        view,role,*sources=tags(e)
        assert view and role and sources
        if e.dxftype()=='LINE':
            key=tuple(sorted((tuple(e.dxf.start),tuple(e.dxf.end))))
            assert key[0]!=key[1] and (view,role,key) not in seen,(view,role,key)
            seen.add((view,role,key))
        if e.dxftype()=='LWPOLYLINE':
            assert all(math.dist(a[:2],b[:2])>1e-6 for a,b in zip(e,list(e)[1:]))
        if e.dxftype()=='HATCH':poly(e)
        if e.dxftype()=='TEXT':assert e.dxf.style in d.styles
        if e.dxftype()=='INSERT':
            assert e.dxf.name in d.blocks
            if role!='library':assert e.attribs and list(d.blocks[e.dxf.name].attdefs())
        if e.dxftype()=='DIMENSION':
            assert e.dxf.text in ('<>','') and e.dxf.dimstyle in d.dimstyles
            assert e.dxf.geometry.startswith('*D')
            block=d.blocks[e.dxf.geometry]
            assert len(block.query("LINE"))>=3
            measured=e.get_measurement()
            delta=e.dxf.defpoint3-e.dxf.defpoint2
            angle=math.radians(e.dxf.angle)
            close(measured,abs(delta.x*math.cos(angle)+delta.y*math.sin(angle)))
            close(measured,e.dxf.actual_measurement)
            close(measured,float(block.query("TEXT")[0].dxf.text.replace(',','.')))
    audit=d.audit()
    assert not audit.errors and not audit.fixes,[(e.code,e.message)for e in [*audit.errors,*audit.fixes]][:5]
    return d

def check(path,w):
    d=basic(path)
    m=d.modelspace()
    for k in ('WALL-CUT','WALL-VIEW','SLAB','DOOR','WIND','GRID','HATCH','DIMS','TEXT','SECT','LEVEL','SHEET'):
        assert 'A-'+k in d.layers
    text={t.dxf.text for t in m.query('TEXT')} | {a.dxf.text for e in m.query('INSERT') for a in e.attribs}
    assert {"Кабинет","Д-01","ОК-01","А","Б","24,00 м²" if w==6000 else "28,80 м²"}<=text
    arc=m.query('ARC')[0]
    assert tuple(arc.dxf.center)==(1000,0,0)
    assert (arc.dxf.start_angle,arc.dxf.end_angle,arc.dxf.radius)==(0,90,900)
    dims=[e.get_measurement() for e in m.query('DIMENSION')]
    assert sorted(dims)==sorted([w,4000,4400,w+400,1000,900,w-1900,(w-1500)/2,1500,(w-1500)/2])
    plan=[]
    for h in m.query('HATCH'):
        if tags(h)[0]=='p1':plan.append(poly(h))
    cut=unary_union(plan)
    close(cut.area/1e6,3.68 if w==6000 else 4.16,.0001)
    close(cut.area,sum(p.area for p in plan))
    assert cut.bounds==(-200,-200,w+200,4200)
    assert intervals(cut,-100)==[(-200,1000),(1900,w+200)]
    assert intervals(cut,4100)==[(-200,(w-1500)/2),((w+1500)/2,w+200)]
    sheet=d.layouts.get("sheet1")
    assert sheet.dxf.paper_width==420 and sheet.dxf.paper_height==297
    inserts=list(sheet.query("INSERT"))
    forms=[b for b in inserts if b.dxf.name.startswith("AP_STAMP_F3_")]
    if forms:
        assert len(forms)==1 and len(inserts)==2
        assert sum(b.dxf.name.startswith("AP_FRAME_") for b in inserts)==1
        title=forms[0]
        assert title.get_attrib_text("NUMBER")=="" and title.get_attrib_text("TOTAL")=="1"
        assert title.get_attrib_text("TITLE")=="План и разрезы"
        assert len(m.query('LINE[layer=="A-GRID"]'))>=4
    else:
        assert len(inserts)>=4
    ports=[v for v in sheet.query('VIEWPORT') if v.dxf.id>1]
    assert len(ports)==3
    for v in ports:close(v.dxf.view_height/v.dxf.height,50)
    for id in ('a1','b1'):
        parts=[poly(e) for e in m.query('HATCH') if tags(e)[0]==id and any(x.startswith('walls.') for x in tags(e)[2:])]
        wall=unary_union(parts)
        dx=wall.bounds[0]+200
        assert dx>w+200
        local=translate(wall,xoff=-dx)
        assert intervals(local,4100,True)==([(0,900),(2400,3000)] if (id=='a1')==(w==6000) else [(0,3000)])
        assert any(abs(v.dxf.view_center_point.x-dx-2000)<1200 for v in ports)
    print(Path(path).name,'OK',len(m),'entities',len(dims),'native dimensions',len(ports),'ports','wall area',cut.area/1e6)
if __name__=="__main__":
    check(sys.argv[1],6000)
    check(sys.argv[2],7200)
