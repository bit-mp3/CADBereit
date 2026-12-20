// Sketch selection in model coordinates. A dimension or an insertion can
// own several display shapes, but participates in an edit only once.
import {intersections,labelOverlap} from "./snap.mjs";
import {moved,placement,primitive,shapes,source,readSketch} from "./sketch.mjs";
import {symbol} from "./symbols.mjs";

export function windowSelection(shapes,a,b,identify=s=>s.entity.index){
  const crossing=a[0]>b[0],x=Math.min(a[0],b[0]),y=Math.min(a[1],b[1]);
  const u=Math.max(a[0],b[0]),v=Math.max(a[1],b[1]);
  const edges=[[[x,y],[u,y]],[[u,y],[u,v]],[[u,v],[x,v]],[[x,v],[x,y]]];
  // World axes are exact except for floating point trig at arc extrema.
  const eps=1e-8,inside=([i,j])=>i>=x-eps&&i<=u+eps&&j>=y-eps&&j<=v+eps;
  const matches=new Map();
  for(const s of shapes){
    const id=identify(s),[l,d,r,t]=s.bounds;
    if(matches.get(id)===crossing)continue;
    let hit=inside([l,d])&&inside([r,t]);
    if(crossing&&!hit&&r>=x-eps&&l<=u+eps&&t>=y-eps&&d<=v+eps){
      // Text has the same selection rectangle as a point pick. Other shapes
      // must touch an actual edge. A box inside a circle is not a hit.
      hit=s.point?inside(s.point):s.label?labelOverlap(s.label,[x,y,u,v]):s.parts.some(p=>{
        const pt=p.center?[p.center[0]+p.r*Math.cos(p.start),p.center[1]+p.r*Math.sin(p.start)]:p[0];
        return inside(pt)||(!p.center&&inside(p[1]))||edges.some(edge=>intersections(p,edge).length);
      });
    }
    matches.set(id,hit);
  }
  const found=[...matches].filter(([,hit])=>hit).map(([id])=>id);
  return typeof found[0]==="number"?found.sort((a,b)=>a-b):found;
}

function idsIn(items,ids){
  const out=[...new Set(ids)].sort((a,b)=>a-b);
  if(!out.length||out.some(i=>!Number.isInteger(i)||i<0||i>=items.length))throw Error("chooseShape");
  return out;
}
export function translateSelection(items,ids,dx,dy,copy){
  const indices=idsIn(items,ids);
  if(Math.hypot(dx,dy)<1e-5)throw Error("zeroShape");
  if(copy&&items.length+indices.length>512)throw Error("sketchSize");
  const next=items.slice();
  const result=indices.map(i=>{
    const j=copy?next.length:i;
    next[j]=moved(items[i],dx,dy);
    return j;
  });
  return {items:next,indices:result};
}

export const canDefine=item=>item.layer==="outline"&&["circle","arc","line","polyline","polygon"].includes(item.type);
export const canExplode=item=>item.type==="symbol"&&!item.sym.builtin;
export function sketchBlocks(items){
  const seen=new Set(),blocks=[];
  for(const item of items){
    if(!canExplode(item))continue;
    const key=JSON.stringify([item.sym.tag,item.sym.parts]);
    if(!seen.has(key)){seen.add(key);blocks.push(item.sym);}
  }
  return blocks;
}

export function defineBlock(items,ids,origin,rawName){
  const indices=idsIn(items,ids),name=rawName.trim().normalize("NFC");
  if(!/^[a-zа-яё0-9][a-zа-яё0-9_]{0,29}$/i.test(name))throw Error("blockTag");
  if(items.some(i=>i.sym?.tag.toLowerCase()===name.toLowerCase()))throw Error("blockExists");
  if(indices.length>128||!indices.every(i=>canDefine(items[i])))throw Error("blockTypes");
  const parts=indices.map(i=>shapes(moved(items[i],-origin[0],-origin[1]))[0]);
  if(parts.reduce((n,p)=>n+(p[0]==="V"?p[1].length:0),0)>480)throw Error("blockVertices");
  const block=placement({...symbol(name,parts),tag:name},origin);
  // Only replace the selection if the block fits our editable AP subset.
  const code=source([block],{lang:"en",title:"Block",scale:1});
  if(!readSketch(code))throw Error("unsupportedSymbol");
  const skip=new Set(indices.slice(1)),first=indices[0];
  return {items:items.map((item,i)=>i===first?block:item).filter((_,i)=>!skip.has(i)),indices:[first]};
}

export function explodeBlocks(items,ids){
  const selected=new Set(idsIn(items,ids)),next=[],indices=[];
  for(const [i,item] of items.entries()){
    if(!selected.has(i)){next.push(item);continue;}
    if(!canExplode(item))throw Error("unsupportedSymbol");
    for(const shape of shapes(item)){
      const part={...primitive(shape),layer:"outline"};
      if(part.points.length>480)throw Error("badChain");
      if(next.length>=512)throw Error("sketchSize");
      indices.push(next.length);next.push(part);
    }
  }
  if(next.length>512)throw Error("sketchSize");
  const code=source(indices.map(i=>next[i]),{lang:"en",title:"Block",scale:1});
  if(!readSketch(code))throw Error("unsupportedSymbol");
  return {items:next,indices};
}
