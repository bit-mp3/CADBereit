// Analytic snaps use finite geometry in drawing coordinates. A tessellated
// outline from the renderer is never used to invent an intersection.
const tau=2*Math.PI;
const mod=a=>((a%tau)+tau)%tau;
export function inSweep(a,start,span){
  const n=mod(span>=0?a-start:start-a);
  return n<=Math.abs(span)+1e-10||tau-n<1e-10;
}
const len=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
// Mirror the engine's minimum detail threshold after coordinate translation.
export function hasLength(a,b){
  const magnitude=Math.max(Math.abs(a[0]),Math.abs(a[1]),Math.abs(b[0]),Math.abs(b[1]));
  return .001-len(a,b)<=2*Number.EPSILON*Math.min(1e8,magnitude);
}
const inside=(p,rect)=>!rect||p[0]>=rect[0]&&p[0]<=rect[2]&&p[1]>=rect[1]&&p[1]<=rect[3];
const onArc=(p,c)=>inSweep(Math.atan2(p[1]-c.center[1],p[0]-c.center[0]),c.start,c.span);
// The caller has already checked world X and Y. The two remaining axes of
// the separating-axis test follow the text baseline and its normal.
export function labelOverlap({v,angle,local},[x,y,u,t]){
  const c=Math.cos(angle),s=Math.sin(angle);
  const dx=(x+u)/2-v[0],dy=(y+t)/2-v[1],w=(u-x)/2,h=(t-y)/2;
  const a=dx*c+dy*s,b=dy*c-dx*s;
  const rx=Math.abs(c)*w+Math.abs(s)*h,ry=Math.abs(s)*w+Math.abs(c)*h;
  return a+rx>=local[0]&&a-rx<=local[2]&&b+ry>=local[1]&&b-ry<=local[3];
}
export function distanceToLine([x,y],[[a,b],[c,d]]){
  const u=c-a,v=d-b,t=Math.max(0,Math.min(1,((x-a)*u+(y-b)*v)/(u*u+v*v||1)));
  return Math.hypot(x-a-u*t,y-b-v*t);
}
export function lineCircle([[x,y],[p,q]],circle,extend=false){
  const {center:[a,b],r}=circle,dx=p-x,dy=q-y,length=Math.hypot(dx,dy);
  if(!length)return [];
  const u=dx/length,v=dy/length;
  const along=(a-x)*u+(b-y)*v,perp=(a-x)*v-(b-y)*u;
  const delta=(r-Math.abs(perp))*(r+Math.abs(perp));
  if(delta < -1e-12*r*r)return [];
  const offset=Math.sqrt(Math.max(0,delta));
  const roots=offset?[along-offset,along+offset]:[along];
  return roots.filter(t=>extend||t>=-length*1e-11&&t<=length*(1+1e-11))
    .map(t=>[x+u*t,y+v*t]).filter(p=>onArc(p,circle));
}
function twoCircles(a,b){
  const [x,y]=a.center,d=len(a.center,b.center);
  if(!d||d>a.r+b.r+1e-12*d||d<Math.abs(a.r-b.r)-1e-12*d)return [];
  const u=(b.center[0]-x)/d,v=(b.center[1]-y)/d;
  const along=((a.r-b.r)*(a.r+b.r)/d+d)/2;
  const h=Math.sqrt(Math.max(0,(a.r-along)*(a.r+along)));
  return (h?[-h,h]:[0]).map(t=>[x+u*along-v*t,y+v*along+u*t]).filter(p=>onArc(p,a)&&onArc(p,b));
}
export function intersections(a,b,extendFirst=false){
  if(a.center)return b.center?twoCircles(a,b):lineCircle(b,a);
  if(b.center)return lineCircle(a,b,extendFirst);
  const [[x,y],[x2,y2]]=a,[[p,q],[p2,q2]]=b;
  const ax=x2-x,ay=y2-y,bx=p2-p,by=q2-q;
  const div=ax*by-ay*bx;
  if(Math.abs(div)<=1e-13*Math.hypot(ax,ay)*Math.hypot(bx,by))return [];
  const t=((p-x)*by-(q-y)*bx)/div,u=((p-x)*ay-(q-y)*ax)/div;
  if((!extendFirst&&(t<-1e-11||t>1+1e-11))||u<-1e-11||u>1+1e-11)return [];
  return [[x+t*ax,y+t*ay]];
}
// Bound work in very dense details. Direct snaps (vertices, midpoints,
// centres and quadrants) are still checked even at the crossing limit.
export class Crossings{
  constructor(q){this.q=q;this.parts=[];}
  add(parts,clip,radius){
    for(const part of parts){
      if(this.parts.length>=64)break;
      const d=part.center?Math.abs(len(this.q,part.center)-part.r):distanceToLine(this.q,part);
      if(d<=radius)this.parts.push({part,clip});
    }
  }
  closest(radius){
    let hit=null;
    for(const [i,a] of this.parts.entries()){
      for(let j=0;j<i;j++){
        const b=this.parts[j];
        for(const v of intersections(a.part,b.part)){
          const d=len(this.q,v);
          if(d<radius&&inside(v,a.clip)&&inside(v,b.clip)){hit=v;radius=d;}
        }
      }
    }
    return hit;
  }
}
