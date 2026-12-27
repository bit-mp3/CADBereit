"""Place a wet-core riser against a measured partition, not a grille at an arbitrary offset."""
from dataclasses import dataclass
from math import hypot
from shapely import Polygon, Point, LineString, union_all
from .floor import world, require
from .ventilation import select_feed

@dataclass(frozen=True)
class Outlet:
    room: str
    kind: str
    face: tuple
    direction: tuple
    flow: float
    diameter: int
    grid: int
    spine: tuple
    @property
    def icon(self):
        u,v=self.direction
        p=world(self.face,(u,v),(-v,u),235,0)
        return Polygon([self.face,(p[0]-140*v,p[1]+140*u),(p[0]+140*v,p[1]-140*u)])
    @property
    def length(self):
        return LineString(self.spine).length/1000

class WetCore:
    """U runs along the back of the kitchen. V leads through WC to bathroom."""
    def __init__(self, floor, number, ids, origin, u, v, wc_depth, flow, kitchen_tail=620, wc_tail=310):
        require(u in [(1,0),(-1,0),(0,1),(0,-1)] and v in [(1,0),(-1,0),(0,1),(0,-1)] and u[0]*v[0]+u[1]*v[1]==0,
                'riser requires orthonormal cardinal axes')
        self.number=number
        self.ids=ids
        self.origin=origin
        self.u,self.v=u,v
        self.flow=flow
        self.kitchen_d=select_feed(flow-75,'satellite')
        self.sanitary_d=select_feed(75,'satellite')
        self.feed={name:select_feed(q) for name,q in [('kitchen',flow-75),('bath',50),('wc',25)]}
        self.shaft=self.rect(50,-770,1170,-50)
        self.clear=self.rect(110,-710,1110,-110)
        self.main=self.rect(410,-660,810,-160)
        self.k_axis=self.point(1010,-410)
        self.s_axis=self.point(210,-410)
        self.center=self.point(610,-410)
        self.tee=self.point(210,wc_depth*.5)
        self.branch=self.point(210,wc_depth+50)
        floor.reserve(ids[0],self.shaft)
        for pt,r in [(self.k_axis,self.kitchen_d/2),(self.s_axis,self.sanitary_d/2)]:
            duct=Point(pt).buffer(r)
            require(self.clear.contains(duct) and duct.disjoint(self.main) and duct.disjoint(floor.solid),f"riser {number}: duct in wall")
        a=self.point(1010+kitchen_tail,-410)
        b=self.point(210+wc_tail,wc_depth*.5)
        self.outlets=[
            Outlet(ids[0],"kitchen",a,u,flow-75,self.feed["kitchen"],200 if flow==150 else 175,(self.k_axis,a)),
            Outlet(ids[1],"wc",b,u,25,self.feed["wc"],125,(self.tee,b)),
            Outlet(ids[2],"bath",self.branch,v,50,self.feed["bath"],175,(self.tee,self.branch))]
        self.common_m=LineString([self.s_axis,self.tee]).length/1000
        self.paths=[(self.k_axis,a,self.feed["kitchen"]),(self.s_axis,self.tee,self.sanitary_d),
                    (self.tee,self.branch,self.feed["bath"]),(self.tee,b,self.feed["wc"])]
        self.boxing=[self.rect(1170,-560,1010+kitchen_tail,-260),self.rect(65,50,355,wc_depth-50)]
        floor.obstacles.extend(self.boxing)
        self.occupied=union_all([self.shaft,*self.boxing,*[s.icon for s in self.outlets]])
        for s in self.outlets:
            allowed=floor.base[s.room].difference(self.shaft)
            require(allowed.covers(s.icon),f"grille {number} {s.room} outside its own room {allowed.bounds}, tip {s.face}")
            floor.obstacles.append(s.icon)
            require(s.icon.disjoint(floor.solid.buffer(-.1)),f"grille {s.room} intersects a wall")
        for (src,end,d) in self.paths:
            line=LineString([src,end])
            require(line.difference(union_all([floor.cells[k]for k in ids])).length<.01,
                    f"riser {number}: duct crosses into another dwelling")
    def point(self,x,y):
        return world(self.origin,self.u,self.v,x,y)
    def rect(self,x,y,X,Y):
        return Polygon([self.point(a,b) for a,b in [(x,y),(X,y),(X,Y),(x,Y)]])
    def lengths(self):
        return {s.kind:s.length for s in self.outlets}
