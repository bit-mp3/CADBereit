// Typed additions to the model space of an existing drawing. No file
// lookups, style imports, block loading, command strings or user handles.
import {coord,xy,destination,validPoints,setPoints} from "./edits.mjs";

const names=new Set(["line","circle","arc","polyline","text","insert","dimension"]);
export const isAddition=op=>names.has(op?.op);
const demand=ok=>{if(!ok)throw Object.assign(Error("CORE_PATCH"),{problem:"CORE_PATCH"});};
const literal=s=>typeof s==="string"&&!!s.trim()&&s.length<=255&&!/[\u0000-\u001f\u007f-\u009f\ud800-\udfff]|%<|>%/.test(s);
const positive=n=>coord(n)&&n>1e-7;
const angle=n=>coord(n)&&n>=0&&n<360;
const keys=(op,required,optional=[])=>{
  const allowed=new Set(["op","layer",...required,...optional]);
  demand(required.every(k=>Object.hasOwn(op,k))&&Object.keys(op).every(k=>allowed.has(k)));
};
export function insertable(b){
  return b.insertable===true&&literal(b.name)&&!/^[*]|[|/\\:]|\.\.|\.(?:dxf|dwg|dwt)$/i.test(b.name)&&b.items?.length;
}
export function dimensionLabel(span,format){
  if(!format)return String(Number(span.toFixed(5)));
  const {precision,decimal,trim,suppress_leading}=format,scale=10**precision;
  let text=(Math.round(span*scale)/scale).toFixed(precision);
  if(trim&&precision)text=text.replace(/0+$/,"").replace(/\.$/,"");
  if(suppress_leading)text=text.replace(/^0\./,".");
  return text.replace(".",decimal);
}
// A style may be overridden on every existing dimension. Only propose a
// size when there are at least two unambiguous examples in model space.
export function suggestedHeight(doc){
  if(!doc.additions?.custom_dimension_height)return null;
  const defs=new Map(doc.blocks.map(b=>[b.name,b]));
  let chosen=null,count=0;
  for(const e of doc.entities){
    if(e.layout!=="Model"||e.proposed||e.hidden||!e.linear_dimension||e.shape?.[0]!=="I")continue;
    const labels=defs.get(e.shape[1])?.items?.filter(it=>!it.hidden&&it.shape?.[0]==="T");
    if(labels?.length!==1)continue;
    const h=labels[0].shape[2];
    if(!positive(h)||chosen!==null&&Math.abs(h-chosen)>1e-7)return null;
    chosen=h;count++;
  }
  if(count<2||Math.abs(chosen-doc.additions.dimension_height)<1e-7)return null;
  return Math.round(chosen*1e6)/1e6||null;
}
function dimension(e,op,doc){
  keys(op,["start","end","axis","at"],["height"]);
  const {start:a,end:b,axis,at}=op;
  demand(xy(a)&&xy(b)&&xy(at)&&["x","y"].includes(axis));
  const i=axis==="x"?0:1,j=1-i;
  const span=Math.abs(a[i]-b[i]);
  demand(positive(span)&&Math.abs(at[j]-a[j])>1e-7&&Math.abs(at[j]-b[j])>1e-7);
  const u=a.slice(),v=b.slice();u[j]=v[j]=at[j];
  e.linear_dimension={axis,a:a.slice(),b:b.slice(),base:v};
  e.measurement=span;e.shape=["I","*PREVIEW",[0,0],1,1,0];
  // Preview only. The saved database owns the dimension, text and
  // anonymous graphics. A measurement is never accepted from the UI.
  if(Object.hasOwn(op,"height")){
    demand(positive(op.height)&&doc.additions?.custom_dimension_height!==false);
    e.dimension_height=op.height;
  }
  const h=e.dimension_height||doc.additions?.dimension_height||2.5;
  const items=[],add=shape=>items.push({type:shape[0]==="T"?"TEXT":"LINE",layer:"0",shape});
  add(["L",u,v]);
  for(const [p,q] of [[a,u],[b,v]]){
    if(Math.abs(q[j]-p[j])>.4*h){
      const tip=q.slice(),start=p.slice(),ext=Math.sign(q[j]-p[j])*.54*h;
      tip[j]+=ext;start[j]+=ext/2;add(["L",start,tip]);
    }
    const dx=(i?-1:1)*.46*h;
    add(["L",[q[0]-dx,q[1]-.46*h],[q[0]+dx,q[1]+.46*h]]);
  }
  const mid=[(u[0]+v[0])/2,(u[1]+v[1])/2];mid[j]+=(i===0?1:-1)*h*1.04;
  add(["T",mid,h,i*90,dimensionLabel(span,doc.additions?.dimension_format),1,2]);
  e.previewBlock={name:"*PREVIEW",base:[0,0],items};
  return e;
}
export function addition(doc,op){
  demand(isAddition(op)&&literal(op.layer));
  const layers=doc.layers.filter(l=>l.name.toUpperCase()===op.layer.toUpperCase());
  demand(layers.length===1&&layers[0].name===op.layer&&destination(layers[0]));
  const e={type:op.op.toUpperCase(),layout:"Model",layer:op.layer};
  switch(op.op){
    case "dimension":return dimension(e,op,doc);
    case "line":
      keys(op,["start","end"]);demand(validPoints([op.start,op.end]));
      e.point=op.start.slice();e.end=op.end.slice();
      e.shape=["L",op.start.slice(),op.end.slice()];setPoints(e,[op.start,op.end]);break;
    case "polyline":{
      keys(op,["points","closed"]);
      demand(typeof op.closed==="boolean"&&validPoints(op.points,op.closed)&&(!op.closed||op.points.length>=3));
      e.type="LWPOLYLINE";e.shape=["V",op.points.map(p=>[...p,0]),op.closed];
      setPoints(e,op.points);break;
    }
    case "circle":
    case "arc":{
      const arc=op.op==="arc",r=op.radius;
      keys(op,arc?["center","radius","start_degrees","end_degrees"]:["center","radius"]);
      demand(xy(op.center)&&positive(r));
      e.point=op.center.slice();e.radius=r;
      if(arc){
        const a=op.start_degrees,b=op.end_degrees;
        demand(angle(a)&&angle(b)&&Math.abs(b-a)>1e-7&&360-Math.abs(b-a)>1e-7);
        const span=(b-a+360)%360;
        e.shape=["A",op.center.slice(),r,a,span];e.length_xy=span*Math.PI/180*r;
      }else{
        e.shape=["C",op.center.slice(),r];e.length_xy=2*Math.PI*r;e.area_xy=Math.PI*r*r;
      }
      break;
    }
    case "text":{
      keys(op,["at","height","value"],["degrees"]);
      const a=Object.hasOwn(op,"degrees")?op.degrees:0;
      demand(xy(op.at)&&positive(op.height)&&literal(op.value)&&angle(a));
      e.point=op.at.slice();e.text=op.value;e.shape=["T",op.at.slice(),op.height,a,op.value,0,0];break;
    }
    case "insert":{
      keys(op,["at","block"],["degrees","factor"]);
      const f=Object.hasOwn(op,"factor")?op.factor:1,a=Object.hasOwn(op,"degrees")?op.degrees:0;
      demand(xy(op.at)&&literal(op.block)&&coord(f)&&f>=1e-6&&f<=1e6&&angle(a));
      const matches=doc.blocks.filter(b=>b.name.toUpperCase()===op.block.toUpperCase());
      demand(matches.length===1&&insertable(matches[0])&&matches[0].name===op.block);
      e.point=op.at.slice();e.block=op.block;e.scale=[f,f,f];e.rotation_deg=a;e.normal=[0,0,1];
      e.shape=["I",op.block,op.at.slice(),f,f,a];break;
    }
  }
  e.move_anchor=(e.point||e.shape[1][0]).slice(0,2);
  return e;
}
// Recover the final geometry after edits to an uncommitted item. Temporary
// UI identifiers must never leave the browser as persistent CAD handles.
export function creation(e){
  const op={op:e.type.toLowerCase(),layer:e.layer},s=e.shape;
  switch(e.type){
    case "DIMENSION":{
      const {axis,a,b,base}=e.linear_dimension;
      return {...op,axis,start:a.slice(),end:b.slice(),at:base.slice(),...(e.dimension_height?{height:e.dimension_height}:{})};
    }
    case "LINE":return {...op,start:e.point.slice(),end:e.end.slice()};
    case "LWPOLYLINE":return {...op,op:"polyline",points:s[1].map(p=>p.slice(0,2)),closed:s[2]};
    case "ARC":return {...op,center:e.point.slice(),radius:e.radius,start_degrees:s[3],end_degrees:(s[3]+s[4])%360};
    case "CIRCLE":return {...op,center:e.point.slice(),radius:e.radius};
    case "TEXT":return {...op,at:e.point.slice(),height:s[2],degrees:s[3],value:e.text};
    case "INSERT":return {...op,at:e.point.slice(),block:e.block,degrees:e.rotation_deg,factor:e.scale[0]};
    default:throw Error("CORE_PATCH");
  }
}
