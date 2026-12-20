// Planar symbol geometry shared by the picker and the AP sketch editor.
import {hasLength} from "./snap.mjs";
const rad=a=>a*Math.PI/180;
const near=(a,b)=>Math.abs(a-b)<1e-8;
const round=n=>Math.round(n*1e6)/1e6+0;
const clean=p=>p.map(round);
const valid=p=>p.length===2&&p.every(n=>Number.isFinite(n)&&Math.abs(n)<=1e7);
const angle=a=>round(((a%360)+360)%360)%360;
const makeTag=s=>s.normalize("NFKC").replace(/[^a-zA-Z0-9_]+/g,"_").replace(/^_+/,"").slice(0,30).replace(/_+$/,"")||"PART";
function bounds(parts){
  let x=Infinity,y=Infinity,u=-Infinity,v=-Infinity;
  function add(p){
    if(!valid(p))throw Error("unsupportedSymbol");
    x=Math.min(x,p[0]);y=Math.min(y,p[1]);u=Math.max(u,p[0]);v=Math.max(v,p[1]);
  }
  for(const s of parts){
    if(s[0]==="V")s[1].forEach(add);
    else if(s[0]==="L"){add(s[1]);add(s[2]);}
    else if(["C","A"].includes(s[0])){
      const [,[x,y],r]=s;
      if(!(r>=0.001))throw Error("unsupportedSymbol");
      if(s[0]==="C"){add([x-r,y-r]);add([x+r,y+r]);}
      else{
        for(const a of [s[3],s[3]+s[4],0,90,180,270]){
          if(a===s[3]+s[4]||angle(a-s[3])<=s[4]+1e-8)add([x+r*Math.cos(rad(a)),y+r*Math.sin(rad(a))]);
        }
      }
    }else throw Error("unsupportedSymbol");
  }
  if(![x,y,u,v].every(Number.isFinite)||!hasLength([x,y],[u,v]))throw Error("unsupportedSymbol");
  return [x,y,u,v];
}
export function symbol(name,parts,builtin=false,colors=[]){
  if(!parts.length||parts.length>128)throw Error("unsupportedSymbol");
  const box=bounds(parts),size=[round(box[2]-box[0]),round(box[3]-box[1])];
  return {name,builtin,tag:makeTag(name),parts,box,size,colors};
}
export function builtins(entries){
  return Object.entries(entries).map(([name,list])=>symbol(name,list.map(([,e])=>{
    if(e.Line)return ["L",...e.Line];
    if(e.Circle)return ["C",...e.Circle];
    if(e.Poly)return ["V",...e.Poly];
    if(e.Arc)return ["A",e.Arc[0],e.Arc[1],e.Arc[2],angle(e.Arc[3]-e.Arc[2])];
    throw Error("unsupportedSymbol");
  }),true,list.map(([c])=>c))).sort((a,b)=>a.name.localeCompare(b.name,"ru",{numeric:true}));
}
function transform(p,a,k,offset){
  const c=Math.cos(rad(a)),s=Math.sin(rad(a));
  return clean([offset[0]+k*(p[0]*c-p[1]*s),offset[1]+k*(p[0]*s+p[1]*c)]);
}
function apply(shape,a,k,offset){
  const q=p=>transform(p,a,k,offset);
  switch(shape[0]){
    case "L":return ["L",q(shape[1]),q(shape[2])];
    case "V":return ["V",shape[1].map(q),!!shape[2]];
    case "C":return ["C",q(shape[1]),round(shape[2]*k)];
    case "A":return ["A",q(shape[1]),round(shape[2]*k),angle(shape[3]+a),round(shape[4])];
    default:throw Error("unsupportedSymbol");
  }
}
export function placed(sym,p,rotation){
  return sym.parts.map(s=>apply(s,rotation,1,p));
}
// Import only a complete subset. No raw file, scripts or original drawing
// metadata are embedded. Nested uniform 2D transforms are flattened into one
// editable, re-usable block with its original base as the local origin.
export function mmPerUnit(units){
  const convert=({1:25.4,2:304.8,4:1,5:10,6:1000})[units];
  if(!(convert>0))throw Error("symbolUnits");
  return convert;
}
export function extractSymbols(doc,units=doc.insunits){
  const convert=mmPerUnit(units);
  if(!convert)throw Error("symbolUnits");
  const defs=new Map(),duplicate=new Set(),result=[],omitted=[];
  for(const b of doc.blocks){
    if(!b.name)continue;
    const key=b.name.toUpperCase();
    if(defs.has(key))duplicate.add(key);
    else defs.set(key,b);
  }
  let remaining=60000;
  for(const [key,def] of defs){
    if(key.startsWith("*")||key.includes("|"))continue;
    if(result.length>=256||remaining<=0){omitted.push(def.name);continue;}
    const parts=[];
    let vertices=0;
    function add(name,a,k,pos,depth){
      const b=defs.get(name);
      if(!b||duplicate.has(name)||depth>10||!b.items.length||!valid(b.base))throw Error();
      const base=transform(b.base,a,k,[0,0]),shift=pos.map((n,i)=>n-base[i]);
      for(const e of b.items){
        if(--remaining<0||parts.length>=128||e.mirror_x||e.hidden||!e.shape||e.labels?.length)throw Error();
        const s=e.shape;
        if(s[0]==="I"){
          if(!(s[3]>0)||!near(s[3],s[4])||s[1].startsWith("*")||s[1].includes("|"))throw Error();
          add(s[1].toUpperCase(),a+s[5],k*s[3],transform(s[2],a,k,shift),depth+1);
          continue;
        }
        if(s[0]==="V"){
          if(s[1].some(p=>p[2])||(vertices+=s[1].length)>480)throw Error();
        }
        const part=apply(s,a,k,shift);
        if(part[0]==="L"&&!hasLength(part[2],part[1]))throw Error();
        if(part[0]==="V"&&part[1].some((v,i,seq)=>{
          if(!i&&!part[2])return false;
          const p=i?seq[i-1]:seq.at(-1);
          return !hasLength(v,p);
        }))throw Error();
        parts.push(part);
      }
    }
    try{
      add(key,0,convert,[0,0],0);
      result.push(symbol(def.name,parts));
    }catch{omitted.push(def.name);}
  }
  return {symbols:result,omitted};
}
export function drawPreview(canvas,item){
  const [x,y,u,v]=item.box,w=canvas.width,h=canvas.height;
  const z=Math.min((w-44)/Math.max(u-x,.01),(h-34)/Math.max(v-y,.01));
  const ctx=canvas.getContext("2d");
  ctx.save();ctx.translate(w/2-(u+x)*z/2,h/2+(v+y)*z/2);ctx.scale(z,-z);
  ctx.lineWidth=2.3/z;ctx.lineJoin="round";ctx.lineCap="round";
  for(const [i,s] of item.parts.entries()){
    ctx.strokeStyle=({1:"#ce372f",5:"#2868bd",6:"#9757af"})[item.colors[i]]||"#253e59";
    ctx.beginPath();
    if(s[0]==="V"){
      for(const p of s[1])ctx.lineTo(...p);
      if(s[2])ctx.closePath();
    }else if(s[0]==="L"){ctx.moveTo(...s[1]);ctx.lineTo(...s[2]);}
    else if(s[0]==="C")ctx.arc(...s[1],s[2],0,Math.PI*2);
    else if(s[0]==="A")ctx.arc(...s[1],s[2],rad(s[3]),rad(s[3]+s[4]));
    ctx.stroke();
  }
  ctx.restore();
}
