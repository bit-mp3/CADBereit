"""Axis-based apartment plans. All coordinates in mm, all floor areas in m²."""
from __future__ import annotations

from dataclasses import dataclass
from math import pi, sin, cos
from itertools import combinations
from collections import defaultdict, deque
from shapely import STRtree

from shapely import Polygon, Point, LineString, box, union_all
from shapely.geometry.polygon import orient

def parts(geom):
    if geom.is_empty:
        return
    if hasattr(geom, "geoms"):
        for member in geom.geoms:
            yield from parts(member)
    else:
        yield geom

def poly_points(p):
    return [list(c) for c in orient(p).exterior.coords[:-1]]

def band(g, half):
    return g.buffer(half, cap_style="flat", join_style="mitre")

def require(ok, message):
    if not ok:
        raise ValueError(message)

def flat_id(k):
    first=k.split('.')[0]
    return int(first) if first.isdigit() else 0

def world(a, u, v, s, t):
    return (a[0]+u[0]*s+v[0]*t, a[1]+u[1]*s+v[1]*t)

@dataclass(frozen=True)
class Wall:
    keys: tuple[str, str]
    line: LineString
    width: float

    @property
    def horizontal(self):
        return self.line.bounds[1]==self.line.bounds[3]

    @property
    def span(self):
        x,y,X,Y=self.line.bounds
        return (x,X,y) if self.horizontal else (y,Y,x)

    def cut(self, pos, width):
        a,b,c=self.span
        x,y=width/2,self.width/2
        if self.horizontal:
            return box(pos-x,c-y,pos+x,c+y)
        return box(c-y,pos-x,c+y,pos+x)

@dataclass
class Door:
    wall: Wall
    center: float
    width: int
    start: tuple
    along: tuple
    inward: tuple
    target: str
    sweep: Polygon

    @property
    def hole(self):
        return self.wall.cut(self.center,self.width)

    @property
    def tip(self):
        return world(self.start,self.along,self.inward,0,self.width)

class Floor:
    """Build walls once from shared room edges and cut openings only after validation."""

    def __init__(self, envelope, rooms, external=400, internal=100, separation=200, widths=None, inset=None):
        require(envelope.is_valid and not envelope.is_empty,"invalid floor envelope")
        self.cells=rooms
        self.envelope=envelope
        self.doors=[]
        self.windows=[]
        self.holes=[]
        self.reserved={}
        self.obstacles=[]
        self.adjacent=defaultdict(dict)
        self.walls=[]
        self.external=external
        self.inset=external/2 if inset is None else inset
        require(0<self.inset<external,'invalid external wall offset')
        self.separation=separation
        self.proposals=[]
        for key,p in rooms.items():
            require(p.is_valid and p.geom_type=='Polygon' and not p.interiors and p.area>0,f"room {key}: disconnected or invalid polygon")
            for a,b in zip(p.exterior.coords,list(p.exterior.coords)[1:]):
                require(a[0]==b[0] or a[1]==b[1],f"room {key}: non-orthogonal boundary")
        full=union_all(list(rooms.values()))
        require(full.symmetric_difference(envelope).area<.01,"reported rooms do not cover the floor")
        require(abs(full.area-sum(g.area for g in rooms.values()))<.01,"overlapping room cells")
        for (a,p),(b,q) in combinations(rooms.items(),2):
            s=p.boundary.intersection(q.boundary)
            if s.length<.01:
                continue
            width=internal if flat_id(a)==flat_id(b) and flat_id(a) else separation
            width=(widths or {}).get(frozenset((a,b)),width)
            for ln in parts(s):
                if ln.length<.01:continue
                for v,t in zip(ln.coords,list(ln.coords)[1:]):
                    self.walls.append(Wall((a,b),LineString((v,t)),width))
            self.adjacent[a][b]=self.adjacent[b][a]=round(s.length*.001,6)
        for q in parts(self.envelope):
            for a,b in zip(q.exterior.coords,list(q.exterior.coords)[1:]):
                ln=LineString((a,b))
                self.walls.append(Wall(('', ''),ln,external))
        # Cap each segment at T-joints. Clip all shared-wall ends to the envelope.
        self.inner=envelope.buffer(-self.inset,join_style="mitre")
        self.outer=envelope.buffer(external-self.inset,join_style="mitre")
        thick=[band(w.line,w.width/2) for w in self.walls if w.keys[0]]
        self.solid=union_all([self.outer.difference(self.inner),*thick])
        self.base={k:p.difference(self.solid) for k,p in rooms.items()}
        self.refresh()

    def refresh(self):
        cut=union_all(list(self.reserved.values()))
        self.net={k:g.difference(cut).simplify(.001) for k,g in self.base.items()}
        self.axes={k:g.intersection(self.inner).difference(cut) for k,g in self.cells.items()}
        for k,r in self.net.items():
            require(r.geom_type=='Polygon' and r.area>0 and not r.interiors,f'room {k}: invalid free region')
        self.painted=self.solid.difference(union_all(self.holes)).simplify(.001)

    def reserve(self, key, rect):
        require(key not in self.reserved,"duplicate reserved zone "+key)
        require(self.base[key].covers(rect),f"{key}: riser outside room or in wall {rect.bounds} {self.base[key].bounds}")
        self.reserved[key]=rect
        self.obstacles.append(rect)

    def window(self, key, x, y, width, angle):
        u={0:(1,0),180:(-1,0),90:(0,1),-90:(0,-1)}[angle]
        v=(u[1],-u[0])
        ln=LineString([world((x,y),u,v,d,0) for d in (-width/2,width/2)])
        require(self.envelope.boundary.covers(ln),f"window {key} outside facade")
        face=LineString([world((x,y),u,v,d,self.inset+.1) for d in (-width/2,width/2)])
        require(self.net[key].covers(face),f"window {key} crosses a partition {face.bounds}, room {self.net[key].bounds}")
        center=world((x,y),u,v,0,self.inset-self.external/2)
        g=band(LineString([world(center,u,v,d,0)for d in (-width/2,width/2)]),self.external/2)
        require(self.solid.covers(g),f"window {key} breaks a corner")
        require(all(g.disjoint(other) for other in self.holes),f"overlapping window {key}")
        self.holes.append(g);self.windows.append((key,*center,width,angle))

    def door(self, a, b, width, near=None, *, into=None, entry=False, fixed=False):
        require(a in self.cells and b in self.cells,f"unknown rooms {a} / {b}")
        require(not entry or (not flat_id(a) and flat_id(b) and b==entry),f"entry must lead to the declared hall of {b}")
        require(not (flat_id(a) and flat_id(b) and flat_id(a)!=flat_id(b)),f"cross-apartment door {a} / {b}")
        require(not (bool(flat_id(a))!=bool(flat_id(b)) and not entry),f"undeclared entry {a} / {b}")
        require(width>0,f'invalid width {a} / {b}')
        self.proposals.append((a,b,width,near,into or b,fixed))

    def options(self, spec, blocked):
        a,b,width,near,into,fixed=spec
        areas=self.net
        found=[]
        for wall in self.walls:
            if set(wall.keys)!={a,b}:continue
            low,high,c=wall.span
            if high-low<width:continue
            lo,hi=low+width/2,high-width/2
            want=near if near is not None else (lo+hi)/2
            points={want} if fixed else {want,(lo+hi)/2,*range(int((lo+50)//50*50),int(hi)+1,50)}
            for mid in sorted(points,key=lambda x:(abs(x-want),x)):
                if not lo<=mid<=hi:continue
                hole=wall.cut(mid,width)
                if blocked.distance(hole)<15:continue
                origin=(mid,c) if wall.horizontal else (c,mid)
                arms=[(1,0),(-1,0)] if wall.horizontal else [(0,1),(0,-1)]
                for sign in (-1,1):
                    inward=(0,sign) if wall.horizontal else (sign,0)
                    d=wall.width/2+.2
                    side=Point(world(origin,arms[0],inward,0,d))
                    target=b if areas[b].contains(side) else a
                    other=a if target==b else b
                    def edge(s):
                        return LineString([world(origin,arms[0],inward,t,s*d) for t in (-(width/2+20),width/2+20)])
                    if not (areas[target].covers(edge(1)) and areas[other].covers(edge(-1))):continue
                    free=areas[target].union(hole)
                    for u in arms:
                        start=world(origin,u,inward,-width/2,0)
                        curve=[world(start,u,inward,width*cos(t*pi/120),width*sin(t*pi/120)) for t in range(61)]
                        sweep=Polygon([start,*curve])
                        if sweep.difference(free).area>.002 or sweep.distance(blocked)<15:continue
                        if areas[target].boundary.distance(Point(curve[-1]))<25:continue
                        score=abs(mid-want)+(0 if target==into else 2500)
                        found.append((score,Door(wall,mid,width,start,u,inward,target,sweep)))
                        if len(found)>48:break
                if len(found)>48:break
        return [v for _,v in sorted(found,key=lambda z:z[0])]

    def solve_doors(self):
        blocked=union_all([*self.holes,*self.obstacles])
        candidates=[self.options(s,blocked) for s in self.proposals]
        missing=[s[:3] for s,c in zip(self.proposals,candidates) if not c]
        require(not missing,"no clear swing for "+str(missing))
        zones={id(d):d.sweep.union(d.hole) for choices in candidates for d in choices}
        chosen={}
        adjacent={i:set() for i in range(len(candidates))}
        groups=[union_all([zones[id(d)].envelope for d in choices]).envelope.buffer(20)for choices in candidates]
        index=STRtree(groups)
        for i,area in enumerate(groups):adjacent[i]=set(index.query(area))-{i}
        def solve(todo):
            if not todo:return True
            i=min(todo,key=lambda j:len(todo[j]))
            for d in todo[i]:
                new={}
                for j,others in todo.items():
                    if j==i:continue
                    remain=others if j not in adjacent[i] else [q for q in others if zones[id(d)].distance(zones[id(q)])>=20]
                    if not remain:break
                    new[j]=remain
                else:
                    chosen[i]=d
                    if solve(new):return True
            return False
        require(solve(dict(enumerate(candidates))),"door motion conflict")
        self.doors=[chosen[j] for j in range(len(chosen))]
        self.holes.extend(d.hole for d in self.doors)
        self.refresh()
        self.verify_access()

    def verify_access(self):
        graph=defaultdict(set)
        entries=defaultdict(list)
        for d in self.doors:
            a,b=d.wall.keys
            graph[a].add(b);graph[b].add(a)
            if bool(flat_id(a)) != bool(flat_id(b)):
                home=a if flat_id(a) else b
                entries[flat_id(home)].append(home)
        for i in sorted(set(map(flat_id,self.cells))-{0}):
            require(len(entries[i])==1,f"apartment {i} has {len(entries[i])} entries")
            todo=deque(entries[i]);seen=set()
            while todo:
                k=todo.popleft()
                if k in seen:continue
                seen.add(k);todo.extend(x for x in graph[k] if flat_id(x)==i)
            require(seen=={k for k in self.cells if flat_id(k)==i},f"apartment {i}: isolated rooms")
        # Reconstruct the free regions independently after plugging the openings.
        free=self.outer.difference(union_all([self.painted,*self.holes,*self.reserved.values()]))
        recovered=list(parts(free))
        for key,room in self.net.items():
            same=[p for p in recovered if p.covers(room.representative_point())]
            require(len(same)==1 and same[0].symmetric_difference(room).area<.05,f"{key}: gaps or merged boundaries")

    def exposure(self):
        """Detect real exterior faces. An enclosed expansion joint is not a facade."""
        boundary=self.outer.buffer(-self.external,join_style="mitre").boundary
        result={}
        for k,r in self.net.items():
            runs=[list(line.coords) for line in parts(r.boundary.intersection(boundary)) if line.length>.5]
            result[k]=dict(exterior_mm=round(sum(LineString(x).length for x in runs),3),facade=runs)
        return result

    def snapshot(self):
        faces=self.exposure()
        return {key:dict(net=round(p.area*1e-6,9),axes=round(self.axes[key].area*1e-6,9),
                         adjacent=self.adjacent[key],points=poly_points(p),**faces[key],axes_points=poly_points(self.axes[key]),
                         axes_holes=[list(map(list, ring.coords[:-1])) for ring in orient(self.axes[key]).interiors])
                for key,p in self.net.items()}
