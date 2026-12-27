"""Hydronic paired branches in mm. Fit real concentric bends before measuring lengths."""
from dataclasses import dataclass
from math import hypot, atan, tan, pi, isclose
from itertools import combinations
from shapely import LineString, Point, STRtree
from ezdxf.math import Vec2
from ezdxf.path import make_path
import ezdxf
from .floor import require, parts

def line_length(el):
    if el.dxftype()=='LINE':
        return (el.dxf.end-el.dxf.start).magnitude
    if el.dxftype()=='ARC':
        return (el.dxf.end_angle-el.dxf.start_angle)%360*pi/180*el.dxf.radius
    return sum(line_length(item) for item in el.virtual_entities())

def projection(el, delta=(0,0)):
    return LineString([(p.x-delta[0],p.y-delta[1]) for p in make_path(el).flattening(.04,segments=12)])

def square(points):
    clean=[]
    for p in points:
        v=Vec2(p)
        if clean and v==clean[-1]:continue
        if len(clean)>1:
            a,b=clean[-1]-clean[-2],v-clean[-1]
            if abs(a.det(b))<1e-6:
                require(a.dot(b)>0,'line reverses over itself')
                clean.pop()
        clean.append(v)
    require(len(clean)>1,'empty route')
    return clean

def bend(points, offset=0, radius=205, minimum=128, first_y=None, last_y=None):
    """Offset a centre trace to its left. Arc centres are common to both pipes."""
    src=square(points)
    d=[(b-a).normalize() for a,b in zip(src,src[1:])]
    require(all(abs(u.x*u.y)<1e-8 for u in d),'pipe legs must be orthogonal')
    pts=[src[0]+d[0].orthogonal()*offset]
    for j in range(1,len(src)-1):
        pts.append(src[j]+(d[j-1]+d[j]).orthogonal()*offset)
    pts.append(src[-1]+d[-1].orthogonal()*offset)
    if first_y is not None:
        require(d[0].x==0,'tap to header must be perpendicular')
        pts[0]=Vec2(pts[0].x,first_y)
    if last_y is not None:
        require(d[-1].x==0,'header inlet must be perpendicular')
        pts[-1]=Vec2(pts[-1].x,last_y)
    verts=[(*pts[0],0)]
    for j in range(1,len(src)-1):
        sign=d[j-1].det(d[j])
        r=radius-sign*offset
        before=pts[j]-d[j-1]*r
        after=pts[j]+d[j]*r
        require(r>=minimum and (before-Vec2(verts[-1][:2])).dot(d[j-1])>=-1e-4,
                f'cannot fit bend, increase straight length {points} {offset}')
        if before.distance(Vec2(verts[-1][:2]))<.001:verts.pop()
        verts.extend([(*before,sign*tan(pi/8)),(*after,0)])
    require((pts[-1]-Vec2(verts[-1][:2])).dot(d[-1])>=-.0001,f'last bend outside run {points}')
    if pts[-1].distance(Vec2(verts[-1][:2]))>.001:verts.append((*pts[-1],0))
    return verts

@dataclass
class Pipe:
    group:str
    circuit:str
    kind:str
    verts:list
    terminal:str=''
    @property
    def a(self):return self.verts[0][:2]
    @property
    def b(self):return self.verts[-1][:2]
    @property
    def length(self):
        return sum(hypot(a[0]-b[0],a[1]-b[1])*(atan(a[2])*(1+a[2]**2)/a[2] if a[2] else 1)
                   for a,b in zip(self.verts,self.verts[1:]))/1000
    def entity(self,layout,base=(0,0),layer=None):
        attrs={'layer':layer or ('OV-'+self.circuit)}
        if self.circuit=='T2' and 'TGV_BACK' in layout.doc.linetypes:attrs['linetype']='TGV_BACK'
        return layout.add_lwpolyline([(base[0]+x,base[1]+y,b)for x,y,b in self.verts],
                                     format='xyb',dxfattribs=attrs)

def pair_tree(group, spine, tails, polarity=1, pitch=100, radius=205):
    """One manifold port, a header, and identified radiator terminals."""
    group=str(group)
    result={};pipework=[]
    for sign,circuit,key in [(1,'T1','supply_m'),(-1,'T2','return_m')]:
        h=sign*pitch/2
        y=spine[-1][1]+h*polarity
        horizontal=spine[-1][1]==spine[-2][1]
        heading=(1 if spine[-1][0]>spine[-2][0] else -1) if horizontal else 1
        verts=bend(spine,heading*h*polarity,radius,last_y=None if horizontal else y)
        main=Pipe(group,circuit,'main',verts)
        pipework.append(main)
        x0=main.b[0]
        xs=[x0];data={}
        for name,(route,side) in tails.items():
            tail=Pipe(group,circuit,'tail',bend(route,side*h,radius,first_y=y),name)
            require(abs(tail.a[1]-y)<.01,'header mismatch')
            pipework.append(tail)
            xs.append(tail.a[0])
            data[name]=dict(main=main.length,offset=(xs[-1]-x0)/1000,tail=tail.length)
        # Keep consecutive takeoffs at least one nominal pipe pitch apart.
        require(all(abs(a-b)>=max(pitch,40)-.01 for a,b in combinations(xs,2)),f'{group}: close header taps {xs}')
        header=Pipe(group,circuit,'header',[(min(xs),y,0),(max(xs),y,0)])
        pipework.append(header)
        result[key+'_branches']=data
        result[key],result[key+'_to']=max((v['main']+abs(v['offset'])+v['tail'],k)for k,v in data.items())
    return pipework,result

def common_pair(group,branches,pitch=100):
    pipes=[]; result={}
    for sign,circuit,key in [(1,'T1','supply_m'),(-1,'T2','return_m')]:
        data={}
        for name,(path,side) in branches.items():
            pipe=Pipe(group,circuit,'tail',bend(path,side*sign*pitch/2),name)
            pipes.append(pipe);data[name]=dict(main=0,offset=0,tail=pipe.length)
        result[key+'_branches']=data
        result[key],result[key+'_to']=max((v['tail'],k)for k,v in data.items())
    return pipes,result

def collisions(lines, clearance=32):
    """Return conflicts, distinct-level crossings and the real near-miss list."""
    geos=[line for pipe,line in lines]
    index=STRtree(geos)
    conflicts=[];crossings=[];near=[]
    for i,(p,line) in enumerate(lines):
        if not line.is_simple:conflicts.append(('self',i))
        for j in sorted(map(int,index.query(line,predicate='dwithin',distance=clearance))):
            if j<=i:continue
            q,other=lines[j]
            same=p.group==q.group and p.circuit==q.circuit
            hit=line.intersection(other)
            if hit.is_empty:
                near.append((i,j,round(line.distance(other),3)));continue
            for z in parts(hit):
                if z.length>.01:
                    conflicts.append(('overlap',i,j,round(z.length,2)));continue
                ends=[g.boundary.distance(z)<.01 for g in (line,other)]
                if same and any(ends) and 'header' in (p.kind,q.kind):continue
                detail=(i,j,round(z.centroid.x,2),round(z.centroid.y,2))
                if p.circuit==q.circuit or any(ends):conflicts.append(('cross',*detail))
                else:crossings.append(detail)
    return conflicts,crossings,near

def measure(pipes,zones=()):
    doc=ezdxf.new('R2018')
    data=[]
    for p in pipes:
        e=p.entity(doc.modelspace())
        require(isclose(p.length*1000,line_length(e),abs_tol=.001),f'arc length mismatch {p.group}')
        data.append((p,projection(e)))
    bad,ok,near=collisions(data)
    for i,(p,l) in enumerate(data):
        for j,g in enumerate(zones):
            if l.distance(g)<28:bad.append(('shaft',i,j+1,round(l.intersection(g).length)))
    return bad,ok,near
