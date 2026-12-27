"""Place labels and supply devices in the actual printable region of each room."""
from __future__ import annotations

from dataclasses import dataclass
from math import hypot
from collections import defaultdict
from shapely import box, Point, Polygon, LineString, union_all, maximum_inscribed_circle, STRtree
from .floor import world, require


@dataclass(frozen=True)
class Inlet:
    room: str
    xy: tuple
    angle: float
    flow: float
    symbol: Polygon
    sleeve: Polygon


def place_inlets(floor, demand, *, distance=295, bow=220, half=130):
    """Use wall beside a window. Neither the core nor the arrow may span two rooms."""
    windows=defaultdict(list)
    for k,x,y,w,a in floor.windows:
        windows[k].append((x,y,w,a))
    result={}
    used=[]
    for k,q in sorted(demand.items()):
        require(q>0 and k in windows, f'{k}: supply requires a facade opening')
        candidates=[]
        for x,y,w,a in windows[k]:
            u={0:(1,0),180:(-1,0),90:(0,1),-90:(0,-1)}[a]
            v=(u[1],-u[0])
            for side in (1,-1):
                for margin in range(distance,half,-25):
                    base=world((x,y),u,v,side*(w/2+margin),0)
                    d=floor.external/2
                    outline=Polygon([world(base,u,v,t,z) for t,z in ((0,d),(-half,d+bow),(half,d+bow))])
                    core=Polygon([world(base,u,v,t,z) for t,z in ((-75,-d),(75,-d),(75,d),(-75,d))])
                    if not floor.painted.covers(core) or not floor.net[k].covers(outline):continue
                    if any(obj.distance(core.union(outline))<35 for obj in used):continue
                    if any(not obj.disjoint(outline) for obj in floor.obstacles):continue
                    if any(not d.sweep.disjoint(outline) for d in floor.doors):continue
                    candidates.append((margin, Inlet(k,base,a,q,outline,core)))
                    break
        require(candidates,f'{k}: cannot fit supply device without cutting a corner or window')
        item=max(candidates,key=lambda row:row[0])[1]
        result[k]=item
        used.append(item.symbol.union(item.sleeve))
    return result


class LabelField:
    """Reserve ink in plan coordinates. Fail explicitly instead of moving a mark through a wall."""
    def __init__(self, floor, obstacles=(),*,show_services=True):
        self.floor=floor
        self.immobile=[*(floor.obstacles if show_services else floor.reserved.values()),*obstacles]
        self.immobile.extend(d.sweep for d in floor.doors)
        self.index=STRtree(self.immobile)
        self.extra=[]

    def available(self,k,margin=40):
        g=self.floor.net[k]
        blockers=[self.immobile[j] for j in self.index.query(g)]
        blockers.extend(x for x in self.extra if x.intersects(g))
        return g.difference(union_all(blockers).buffer(margin)) if blockers else g

    def badge(self,k,max_radius=335,min_radius=262):
        g=self.available(k,32)
        require(not g.is_empty,f'{k}: no room for label')
        mic=maximum_inscribed_circle(g,tolerance=1.5)
        pt=Point(mic.coords[0])
        radius=min(max_radius,mic.length-12)
        require(radius>=min_radius, f'{k}: label needs {min_radius}, only {radius:.1f} mm available at {pt}')
        # A long corridor can have several equivalent maxima. Prefer its centre line.
        c=g.centroid
        if g.contains(c) and g.boundary.distance(c)>radius+25:pt=c
        obj=pt.buffer(radius,quad_segs=32)
        require(g.covers(obj),f'{k}: escaped room')
        self.extra.append(obj)
        return pt.x,pt.y,radius

    def nearby(self,k,goal,w,h,*,angle=0,limit=2050):
        """Find a footprint for a short label, maximising proximity with a small edge margin."""
        g=self.available(k,35)
        if angle%180:w,h=h,w
        x,y=goal
        best=None
        for radius in range(0,int(limit)+1,55):
            r=radius//55
            for j in range(-r,r+1):
                for dx,dy in ([(0,0)] if r==0 else [(j,r),(j,-r),(r,j),(-r,j)]):
                    dist=hypot(dx,dy)*55
                    if dist>limit or (best and dist>=best[0]):continue
                    X,Y=x+55*dx,y+55*dy
                    b=box(X-w/2,Y-h/2,X+w/2,Y+h/2)
                    if g.covers(b):
                        best=(dist,X,Y,b)
            if best and radius>=best[0]:break
        require(best is not None, f'{k}: label footprint {w} x {h} would overlap')
        self.extra.append(best[3])
        return best[1:3]

    def beside(self,room,fixture,width,height,*,gap=95,limit=800):
        """Keep a mark beside its own device, in the same room and with a clear line of sight."""
        x,y,X,Y=fixture.bounds
        g=self.available(room,35).intersection(self.floor.net[room].buffer(-36))
        # Prefer a lateral mark on a long cabinet, centring its visible footprint.
        candidates=[]
        for axis in (0,1):
            d=(width,height)[axis]
            for sign in (-1,1):
                for extra in range(0,limit+1,55):
                    if candidates and extra>min(c[0] for c in candidates): break
                    for shift in range(-275,276,55):
                        cost=extra+abs(shift)+axis*175
                        if candidates and cost>=min(c[0] for c in candidates):continue
                        a,b=(x+X)/2,(y+Y)/2
                        ref=(x if sign<0 else X) if axis==0 else (y if sign<0 else Y)
                        center=ref+sign*(gap+extra+d/2)
                        if axis==0:a,b=center,b+shift
                        else:a,b=a+shift,center
                        mark=box(a-width/2,b-height/2,a+width/2,b+height/2)
                        if not g.covers(mark):continue
                        join=box(*((min(ref+sign*44,a),b-12,max(ref+sign*44,a),b+12)
                                   if axis==0 else (a-12,min(ref+sign*44,b),a+12,max(ref+sign*44,b))))
                        if g.covers(join):candidates.append((cost,a,b,mark))
        require(candidates,f'{room}: no unambiguous placement beside the fixture')
        _,a,b,mark=min(candidates,key=lambda x:x[0])
        self.extra.append(mark)
        return a,b

    def paired(self,k,width,height,*,radii=(322,302,280,255,242,232)):
        """Place an ID and a load as one group, so neither escapes into another room."""
        g=self.available(k,38).intersection(self.floor.net[k].buffer(-43))
        require(not g.is_empty,f'{k}: no room for a label pair')
        mic=maximum_inscribed_circle(g,tolerance=1.)
        goal=Point(mic.coords[0])
        if g.contains(g.centroid) and g.boundary.distance(g.centroid)>radii[0]+30:
            goal=g.centroid
        for radius in radii:
            if mic.length<radius+7:continue
            usable=g.buffer(-radius-6,quad_segs=12)
            if usable.is_empty:continue
            candidates=[goal,usable.representative_point()]
            for group in getattr(usable,'geoms',[usable]):
                center=group.centroid
                if hasattr(group,'exterior'):
                    candidates += [center]+[Point(pt)for pt in group.exterior.coords]
            for pt in sorted(candidates,key=lambda pt:pt.distance(goal)):
                x,y=pt.coords[0]
                if not g.covers(pt.buffer(radius+3,quad_segs=24)):continue
                for u,v in [(0,-1),(1,0),(-1,0),(0,1),(.78,-.78),(-.78,-.78),(.78,.78),(-.78,.78)]:
                    X=x+u*(radius+width/2+68)
                    Y=y+v*(radius+height/2+62)
                    q=box(X-width/2,Y-height/2,X+width/2,Y+height/2)
                    if g.covers(q) and pt.distance(q)>=radius+23:
                        self.extra.extend((pt.buffer(radius),q))
                        return x,y,radius,X,Y
        raise ValueError(f'{k}: no collision-free placement for room and load')

def block_edges(insert, *, origin=(0.,0.), scale=1., depth=0):
    """Expand actual transformed block lines to avoid labels on symbol outlines.
    Coordinates returned in drawing mm divided by the current view denominator.
    """
    from ezdxf import path as cad_path
    from itertools import pairwise
    require(scale>0 and depth<12,'invalid viewport scale or cyclic block definition')
    for e in insert.virtual_entities():
        if e.dxftype()=='INSERT':
            yield from block_edges(e,origin=origin,scale=scale,depth=depth+1)
        elif e.dxftype() in ('LINE','ARC','CIRCLE','ELLIPSE','LWPOLYLINE','POLYLINE','SPLINE'):
            pts=cad_path.make_path(e).flattening(distance=.025*scale,segments=4)
            for a,b in pairwise(pts):
                yield tuple(((p.x-origin[0])/scale,(p.y-origin[1])/scale) for p in (a,b))
