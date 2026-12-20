// Sketch edits stay in millimetres. A complete operation returns a new
// collection so that an entire array or cut is one history entry.
import {segment,placement,shapes,moved,label} from "./sketch.mjs";
import {intersections} from "./snap.mjs";

const d2r=Math.PI/180;
const nearZero=n=>Math.abs(n)<.001;
const valid=n=>Number.isFinite(n)&&Math.abs(n)<=1e7;
const num=n=>Math.round(n*1e6)/1e6+0;
const pt=p=>p.map(num);
const degrees=a=>num(((a%360)+360)%360)%360;
const direction=(a,b)=>Math.atan2(b[1]-a[1],b[0]-a[0])/d2r;
const sub=(a,b)=>[a[0]-b[0],a[1]-b[1]];
const move=(a,b,t)=>[a[0]+b[0]*t,a[1]+b[1]*t];
const dot=(a,b)=>a[0]*b[0]+a[1]*b[1];
const cross=(a,b)=>a[0]*b[1]-a[1]*b[0];
function unit(a,b){
  const v=sub(b,a),d=Math.hypot(...v);
  if(!Number.isFinite(d)||nearZero(d))throw Error("zeroShape");
  return [v[0]/d,v[1]/d];
}
const normal=d=>[-d[1],d[0]];
export function roundPart(p,r,layer,start,end){
  if(!(valid(r)&&r>=.001&&p.every(valid))||!["outline","grid"].includes(layer))throw Error("badNumber");
  const part={type:"circle",points:[pt(p)],r:num(r),layer};
  if(start==null)return part;
  if(!valid(start)||!valid(end)||degrees(start)===degrees(end))throw Error("zeroShape");
  return {...part,type:"arc",start:degrees(start),end:degrees(end)};
}
const boundary=i=>["line","polygon","polyline","circle","arc","symbol"].includes(i.type);
function transform(item,point,angle,mirror=false){
  const pts=item.points.map(point),[a]=pts;
  if(item.type==="note"&&!mirror)return label(a,item.text,item.height,angle(item.rotation??0));
  if(item.type==="symbol"){
    if(mirror)throw Error("badTransform");
    return placement(item.sym,a,angle(item.rotation));
  }
  if(item.type==="arc"){
    let {start,end}=item;
    if(mirror)[start,end]=[end,start];
    return roundPart(a,item.r,item.layer,angle(start),angle(end));
  }
  if(item.type==="circle")return roundPart(a,item.r,item.layer);
  if(["line","polyline","polygon"].includes(item.type))return segment(item.type,pts,item.layer);
  throw Error("badTransform");
}
export function rotate(item,center,degreesCCW){
  const a=degreesCCW*d2r,u=Math.cos(a),v=Math.sin(a);
  return transform(item,p=>{
    const [x,y]=sub(p,center);
    return [center[0]+x*u-y*v,center[1]+x*v+y*u];
  },ang=>ang+degreesCCW);
}
export function mirror(item,a,b){
  const d=unit(a,b),phi=direction(a,b);
  return transform(item,p=>move(p,normal(d),-2*cross(d,sub(p,a))),angle=>2*phi-angle,true);
}
// Offset outward on a strict convex polygon, left of an oriented segment,
// or radially out on a circular arc. Reject collapsed or ambiguous corners.
export function offset(item,distance){
  if(!valid(distance)||nearZero(distance))throw Error("zeroShape");
  const {type,layer,points:p}=item;
  if(type==="circle"||type==="arc")
    return roundPart(p[0],item.r+distance,layer,item.start,item.end);
  if(type==="line"){
    const d=normal(unit(p[0],p[1]));
    return segment("line",p.map(v=>move(v,d,distance)),layer);
  }
  if(type!=="polygon")throw Error("offsetLimit");
  const n=p.length,t=p.map((v,i)=>unit(v,p[(i+1)%n]));
  const sign=Math.sign(cross(t[0],t[1]));
  for(let i=0;i<n;i++)for(let j=0;j<n;j++){
    if(i===j||(i+1)%n===j)continue;
    if(sign*cross(t[i],sub(p[j],p[i]))<1e-8)throw Error("offsetLimit");
  }
  const q=p.map((v,i)=>{
    const a=normal(t[(i+n-1)%n]),b=normal(t[i]),den=1+dot(a,b);
    if(den<1e-8)throw Error("offsetLimit");
    return pt(move(v,[a[0]+b[0],a[1]+b[1]],-distance*sign/den));
  });
  if(q.some((v,i)=>dot(sub(q[(i+1)%n],v),t[i])<.001))throw Error("offsetLimit");
  return segment("polygon",q,layer);
}
function count(n){
  if(!Number.isInteger(n)||n<1||n>512)throw Error("arraySize");
  return n;
}
export function rectangular(item,cols,rows,dx,dy){
  const total=count(cols)*count(rows);
  if(total<2||total>512||!valid(dx)||!valid(dy)||cols>1&&nearZero(dx)||rows>1&&nearZero(dy))
    throw Error("arraySize");
  return Array.from({length:total-1},(_,k)=>{
    const i=k+1;
    return moved(item,dx*(i%cols),dy*Math.floor(i/cols));
  });
}
// Ignore direction and the starting vertex of closed straight contours.
// Sorting undirected edges also handles shapes with repeated vertices.
function geometryKey(item){
  if(item.type==="symbol")return JSON.stringify([item.points,item.rotation]);
  if(!["line","polygon","polyline"].includes(item.type))return JSON.stringify(shapes(item));
  const pts=item.points.map(p=>JSON.stringify(p)),edges=[];
  if(item.type==="polygon")pts.push(pts[0]);
  for(let i=1;i<pts.length;i++){
    const a=pts[i-1],b=pts[i];
    edges.push(a<b?a+b:b+a);
  }
  return edges.sort().join("|");
}
export function polar(item,center,n,sweep,turn){
  if(count(n)<2||!Number.isFinite(sweep)||nearZero(sweep)||Math.abs(sweep)>360)throw Error("arraySize");
  const step=sweep/(Math.abs(sweep)===360?n:n-1);
  const a=item.points[0];
  const add=Array.from({length:n-1},(_,i)=>{
    const angle=(i+1)*step,rotated=rotate(item,center,angle);
    if(turn)return rotated;
    const [x,y]=sub(rotated.points[0],a);
    return moved(item,x,y);
  });
  const keys=new Set();
  for(const p of [item,...add]){
    const key=geometryKey(p);
    if(keys.has(key))throw Error("arrayOverlap");
    keys.add(key);
  }
  return add;
}
function* primitives(item){
  if(!boundary(item))return;
  for(const s of shapes(item)){
    if(s[0]==="L")yield [s[1],s[2]];
    if(s[0]==="V"){
      for(let i=1;i<s[1].length;i++)yield [s[1][i-1],s[1][i]];
      if(s[2])yield [s[1].at(-1),s[1][0]];
    }
    if(s[0]==="A"||s[0]==="C")
      yield {center:s[1],r:s[2],start:(s[3]??0)*d2r,span:(s[4]??360)*d2r};
  }
}
// Find actual cutting edges. No implicit intersections with extensions
// of the cutting object, dimensions or text.
export function cuts(items,id){
  const line=items[id];
  if(line.type!=="line")return {parts:[],extensions:[]};
  const [a,b]=line.points,d=unit(a,b),size=Math.hypot(...sub(b,a));
  let prev=-Infinity,next=Infinity;
  const inner=[];
  for(const [i,other] of items.entries()){
    if(i===id)continue;
    for(const boundary of primitives(other)){
      for(const point of intersections(line.points,boundary,true)){
        const t=dot(d,sub(point,a));
        if(t<=-.001)prev=Math.max(t,prev);
        else if(t>=size+.001)next=Math.min(next,t);
        else if(t>=.001&&t<=size-.001)inner.push(t);
      }
    }
  }
  const stops=[0],parts=[],extensions=[];
  for(const t of inner.sort((x,y)=>x-y))if(t-stops.at(-1)>=.001)stops.push(t);
  stops.push(size);
  const part=(x,y)=>segment("line",[move(a,d,x),move(a,d,y)],line.layer);
  if(stops.length>2)for(let i=1;i<stops.length;i++){
    const start=stops[i-1],end=stops[i];
    parts.push({start,end,build:()=>[...(start?[part(0,start)]:[]),...(end<size?[part(end,size)]:[])]});
  }
  if(Number.isFinite(prev))extensions.push({side:"fromStart",length:-prev,build:()=>[part(prev,size)]});
  if(Number.isFinite(next))extensions.push({side:"fromEnd",length:next-size,build:()=>[part(0,next)]});
  return {parts,extensions};
}
export function optionsFor(item,cut){
  const out=["properties"];
  if(["line","circle","arc","polygon"].includes(item.type))out.push("offset");
  if(boundary(item)||item.type==="note")out.push("rotate");
  if(boundary(item)&&item.type!=="symbol")out.push("mirror");
  out.push("rectArray");
  if(boundary(item)||item.type==="note")out.push("polarArray");
  if(cut.parts.length)out.push("trim");
  if(cut.extensions.length)out.push("extend");
  return out;
}
export function applyChange(items,id,change,keep){
  if(!Array.isArray(change)||!change.length||!items[id])throw Error("badTransform");
  if(keep&&change.length===1&&geometryKey(change[0])===geometryKey(items[id]))throw Error("arrayOverlap");
  if(change.length+items.length-(keep?0:1)>512)throw Error("sketchSize");
  if(keep)return {items:[...items,...change],selected:items.length};
  const list=items.slice();
  list.splice(id,1,...change);
  return {items:list,selected:id};
}
