// Dependency-free geometry for the two-dimensional detail editor. A saved
// sketch is ordinary CADBereit source, with one operation per line.
import {symbol,placed} from "./symbols.mjs";
import {readFloor} from "./floor.mjs";
import {hasLength} from "./snap.mjs";
export const availableSymbols=new Map();
const DIM=1e7;
const num=n=>Math.round(n*1e6)/1e6+0;
const pt=q=>q.map(num);
const valid=x=>Number.isFinite(x)&&Math.abs(x)<=DIM;
const pair=q=>Array.isArray(q)&&q.length===2&&q.every(valid);
const dist=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
const point=q=>"("+pt(q).join(",")+")";
const angle=(a,b)=>num((Math.atan2(b[1]-a[1],b[0]-a[0])*180/Math.PI+360)%360)%360;
const rad=a=>a*Math.PI/180;
const dPoint=(a,r,t)=>[a[0]+r*Math.cos(rad(t)),a[1]+r*Math.sin(rad(t))];
const layers=new Set(["outline","grid"]);
export const scales=[1,2,5,10,20,25,50,100,200,500,1000,2000];
// Arithmetic input never passes through a JavaScript evaluator.
export function number(text){
  if(typeof text!=="string"||text.length>90)throw Error("badNumber");
  let i=0;
  function take(s){
    while(text[i]===" ")i++;
    if(text[i]===s){i++;return true;}
    return false;
  }
  function atom(){
    if(take("-"))return -atom();
    if(take("+"))return atom();
    if(take("(")){
      const v=sum();
      if(!take(")"))throw Error("badNumber");
      return v;
    }
    const match=/^(?:\d+(?:\.\d*)?|\.\d+)/.exec(text.slice(i));
    if(!match)throw Error("badNumber");
    i+=match[0].length;
    return Number(match[0]);
  }
  function product(){
    let v=atom();
    while(true){
      if(take("*"))v*=atom();
      else if(take("/"))v/=atom();
      else return v;
    }
  }
  function sum(){
    let v=product();
    while(true){
      if(take("+"))v+=product();
      else if(take("-"))v-=product();
      else return v;
    }
  }
  const v=sum();
  if(i!==text.length||!valid(v))throw Error("badNumber");
  return num(v);
}
export function coordinate(input,origin=null){
  let s=input.trim(),relative=s.startsWith("@");
  if(relative&&!pair(origin))throw Error("noOrigin");
  if(relative)s=s.slice(1);
  // x,y or x;y. The second form also accepts a decimal comma.
  const polar=s.includes("<"),sep=polar?"<":s.includes(";")?";":",";
  if(sep!==",")s=s.replaceAll(",",".");
  const parts=s.split(sep);
  if(parts.length!==2)throw Error("badPoint");
  const [x,y]=parts.map(number),q=relative?origin:[0,0];
  const result=pt(polar?dPoint(q,x,y):[q[0]+x,q[1]+y]);
  if(!pair(result))throw Error("badPoint");
  return result;
}
export function segment(tool,coords,layer="outline",text="",maxVertices=480){
  const points=coords.map(pt),[a,b,c]=points;
  if(!points.every(pair)||!a||!layers.has(layer))throw Error("badPoint");
  if(tool==="note"){
    if(!text.trim()||text.length>128||/[\u0000-\u001f]/.test(text)||text.includes("%<")||text.includes(">%"))throw Error("badLabel");
    return {type:tool,points:[a],text};
  }
  if(!b||!hasLength(a,b))throw Error("zeroShape");
  if(tool==="rect"){
    if(!a.every((n,i)=>hasLength([n,0],[b[i],0])))throw Error("zeroShape");
    return {type:"polygon",points:[a,[b[0],a[1]],b,[a[0],b[1]]],layer};
  }
  if(tool==="line")return {type:tool,points:[a,b],layer};
  if(tool==="circle"||tool==="arc"){
    const r=num(dist(a,b));
    if(!valid(r))throw Error("badNumber");
    if(tool==="circle")return {type:tool,points:[a],r,layer};
    if(!c||!hasLength(c,a)||angle(a,b)===angle(a,c))throw Error("zeroShape");
    return {type:tool,points:[a],r,layer,start:angle(a,b),end:angle(a,c)};
  }
  if(tool==="polyline"||tool==="polygon"){
    if(tool==="polygon"&&dist(a,points.at(-1))<1e-5)points.pop();
    if(points.length<(tool==="polygon"?3:2)||points.length>maxVertices||
       points.some((p,i)=>i>0&&!hasLength(points[i-1],p))||
       !hasLength(points[0],points.at(-1)))throw Error("badChain");
    return {type:tool,points,layer};
  }
  if(tool==="dimX"||tool==="dimY"){
    const x=tool==="dimX";
    if(!c||!hasLength([a[x?0:1],0],[b[x?0:1],0]))throw Error("zeroShape");
    return {type:tool,points:[a,b],at:c[x?1:0]};
  }
  throw Error("badPoint");
}
// Height is measured on the printed page, rotation in world degrees.
// The default form retains the original note object and AP representation.
export function label(point,text,height=3.5,rotation=0){
  if(!valid(height)||height<1.5||height>20||!valid(rotation))throw Error("badLabelSize");
  const item=segment("note",[point],"outline",text);
  const angle=num(((rotation%360)+360)%360)%360;
  if(num(height)!==3.5)item.height=num(height);
  if(angle)item.rotation=angle;
  return item;
}
export function moved(item,dx,dy){
  const copy={...item,points:item.points.map(([x,y])=>pt([x+dx,y+dy]))};
  if(!copy.points.every(pair))throw Error("badPoint");
  if(item.at!=null){
    copy.at=num(item.at+(item.type==="dimX"?dy:dx));
    if(!valid(copy.at))throw Error("badPoint");
  }
  return copy;
}
function command(item){
  const {type,points,r,layer,at,text,start,end}=item;
  const [a,b]=points.map(point),suffix=layer==="grid"?',layer="grid"':"";
  switch(type){
    case "line":return "line("+a+","+b+suffix+")";
    case "circle":return "circle("+a+","+r+suffix+")";
    case "arc":return "arc("+a+","+r+","+start+","+end+suffix+")";
    case "polygon":case "polyline":
      return "polyline(["+points.map(point).join(",")+']'+(type==="polygon"?',closed="yes"':"")+suffix+")";
    case "dimX":case "dimY":return 'measure("'+(type==="dimX"?"x":"y")+'",'+a+","+b+",at="+at+")";
    case "note":return 'note('+JSON.stringify(text)+",at="+a+",height="+(item.height??3.5)+(item.rotation?",rotation="+item.rotation:"")+")";
    default:throw Error("badPoint");
  }
}
export function primitive(s){
  if(s[0]==="L")return {type:"line",points:s.slice(1)};
  if(s[0]==="V")return {type:s[2]?"polygon":"polyline",points:s[1]};
  if(s[0]==="C")return {type:"circle",points:[s[1]],r:s[2]};
  if(s[0]==="A")return {type:"arc",points:[s[1]],r:s[2],start:s[3],end:num((s[3]+s[4])%360)};
  throw Error("unsupportedSymbol");
}
function definition(sym){
  if(sym.builtin)return "catalog("+JSON.stringify(sym.name)+")";
  const size=sym.size.map(n=>Math.max(.001,n));
  const body=sym.parts.map(s=>command(primitive(s))).join(",");
  if(body.length>17000)throw Error("unsupportedSymbol");
  return 'block("custom",size=('+size[0]+","+size[1]+",1),geometry=["+body+"])";
}
function readSymbol(line){
  const m=/^(part\d+_([A-Za-zА-Яа-яЁё0-9_]+)) = (.+)$/.exec(line);
  if(!m)throw Error("unsupportedSymbol");
  const [_,key,tag,command]=m;
  if(command.startsWith("catalog(")){
    const name=JSON.parse(command.slice(8,-1)),item=availableSymbols.get(name);
    if(!item)throw Error("unsupportedSymbol");
    return [key,item];
  }
  const body=command.split(",geometry=[")[1]?.slice(0,-2);
  if(!body)throw Error("unsupportedSymbol");
  const parts=body.split(/,(?=line\(|polyline\(|circle\(|arc\()/).map(s=>{
    const item=parseCommand(s,480);
    if(item.layer!=="outline")throw Error("unsupportedSymbol");
    return shapes(item)[0];
  });
  return [key,{...symbol(tag,parts),tag}];
}
export function placement(sym,point,rotation=0){
  if(!pair(point)||!Number.isFinite(rotation)||!sym)throw Error("badPoint");
  return {type:"symbol",points:[pt(point)],rotation:num(((rotation%360)+360)%360)%360,sym};
}
function parseCommand(line,maxVertices=480){
  const text=/^note\(("(?:[^"\\]|\\.)*"),at=\(([-.\d]+),([-.\d]+)\),height=([\d.]+)(?:,rotation=([\d.]+))?\)$/.exec(line);
  if(text)return label([+text[2],+text[3]],JSON.parse(text[1]),+text[4],Number(text[5]||0));
  const layer=line.endsWith(',layer="grid")')?"grid":"outline";
  const points=Array.from(line.matchAll(/\(([-.\d]+),([-.\d]+)\)/g),m=>[+m[1],+m[2]]);
  let item;
  if(line.startsWith("measure(")){
    const at=Number(line.split("at=")[1]?.slice(0,-1));
    item=segment(line.startsWith('measure("x"')?"dimX":"dimY",[...points,[at,at]]);
  }else if(line.startsWith("polyline(")){
    item=segment(line.includes('closed="yes"')?"polygon":"polyline",points,layer,"",maxVertices);
  }else if(line.startsWith("line("))item=segment("line",points,layer);
  else{
    const type=line.startsWith("circle(")?"circle":"arc";
    const [r,start,end]=line.split("),")[1].replace(',layer="grid"',"").slice(0,-1).split(",").map(Number);
    if(!pair(points[0])||!valid(r)||r<=0||type==="arc"&&(![start,end].every(a=>a>=0&&a<360)||start===end))throw Error("badPoint");
    item={type,points,r,layer,...(type==="arc"?{start,end}:{})};
  }
  return item;
}
export function source(items,{title,scale,lang,album}){
  if(!items.length||items.length>512)throw Error("sketchSize");
  if(!scales.includes(scale)||!autoScale(items))throw Error("sketchScaleLimit");
  if(!title.trim()||title.length>100||/[\u0000-\u001f]/.test(title))throw Error("badTitle");
  const name=JSON.stringify(title),locale=lang==="en"?"en":"ru";
  const defs=[],keys=new Map();
  const operations=items.map(item=>{
    if(item.type!=="symbol")return "  | "+command(item);
    const def=definition(item.sym),id=item.sym.tag+"."+def;
    if(!keys.has(id)){
      const key="part"+(defs.length+1)+"_"+item.sym.tag;
      defs.push(key+" = "+def);keys.set(id,key);
    }
    return "  | place("+keys.get(id)+",at="+point(item.points[0])+",rotation="+item.rotation+")";
  });
  const header="drawing = detail(title="+name+",scale="+scale;
  const drawing=operations.length<=48?[header+")",...operations]:[
    header+",items=[",
    ...operations.map((s,i)=>"  "+s.slice(4)+(i===operations.length-1?"":",")),
    "])"
  ];
  const code=['units("mm")',...defs,...drawing,
    album||'job = album("builtin",first=3,next=3,locale="'+locale+'",code="",object="",organization="",section="",stage="",start="01")',
    'page = sheet("A3",scale='+scale+',views=[drawing],title='+name+')'
  ].join("\n");
  if(new TextEncoder().encode(code).length>262144)throw Error("sketchSize");
  return code;
}
// A hand-edited program is only opened graphically if re-serializing it
// preserves every source line. All other programs stay in the AP editor.
export function readSketch(code){
  if(!code?.startsWith('units("mm")')||code.length>262144)return null;
  try{
    const raw=code.trimEnd().replaceAll("\r\n","\n"),lines=raw.split("\n");
    if(lines.length<5||lines.length>1028||lines.some(s=>s.length>18000))return null;
    const first=lines.findIndex(s=>s.startsWith("drawing = detail("));
    if(first<1)return null;
    const defs=new Map(lines.slice(1,first).map(readSymbol));
    const flat=lines[first].endsWith(",items=[");
    const head=flat?lines[first].slice(0,-8)+")":lines[first];
    const m=/^drawing = detail\(title=("(?:[^"\\]|\\.)*"),scale=(\d+)\)$/.exec(head);
    const album=lines.at(-2);
    if(!m||!/^job = album\("builtin",first=3,next=3,locale="(?:ru|en)",.*\)$/.test(album))return null;
    const settings={title:JSON.parse(m[1]),scale:+m[2],lang:album.includes('locale="en"')?"en":"ru",album};
    const items=lines.slice(first+1,flat?-3:-2).map(line=>{
      const s=flat?line.slice(2).replace(/,$/,""):line.slice(4);
      const ref=/^place\((part\d+_[A-Za-zА-Яа-яЁё0-9_]+),at=\(([-.\d]+),([-.\d]+)\),rotation=([.\d]+)\)$/.exec(s);
      if(ref)return placement(defs.get(ref[1]),[+ref[2],+ref[3]],+ref[4]);
      return parseCommand(s);
    });
    if(source(items,settings)!==raw)return null;
    return {items,settings,ids:[...defs.keys(),"drawing","job","page"]};
  }catch{return null;}
}
// An APROJ stores declaration order as well as source. Only rebuild that
// index for a round-trippable sketch or plan. Other forms edit values in place
// and the engine still validates all incoming snapshots independently.
export function updateProject(snapshot,code){
  if(code===snapshot.source)return snapshot;
  const parsed=readSketch(code)??readFloor(code);
  return {...snapshot,source:code,rev:snapshot.rev+1,ids:parsed?.ids??snapshot.ids};
}
// Preview shapes share the viewer's world coordinates and snapping. A real
// DIMENSION is built by the engine on commit, not flattened into these lines.
export function shapes(i,scale=1){
  const {type,points,r,start,end,at,text}=i,[a,b]=points;
  switch(type){
    case "symbol":return placed(i.sym,a,i.rotation);
    case "line":return [["L",a,b]];
    case "polygon":case "polyline":return [["V",points,type==="polygon"]];
    case "circle":return [["C",a,r]];
    case "arc":return [["A",a,r,start,(end-start+360)%360]];
    case "note":return [["T",a,(i.height??3.5)*scale,i.rotation??0,text,1,2]];
    case "dimX":case "dimY":{
      const x=type==="dimX",u=x?[a[0],at]:[at,a[1]],v=x?[b[0],at]:[at,b[1]],k=x?0:1;
      const mid=x?[(u[0]+v[0])/2,at+3*scale]:[at-3*scale,(u[1]+v[1])/2];
      return [["L",a,u],["L",b,v],["L",u,v],...[u,v].map(([px,py])=>["L",[px-1.6*scale,py-1.6*scale],[px+1.6*scale,py+1.6*scale]]),
        ["T",mid,3*scale,x?0:90,String(num(Math.abs(v[k]-u[k]))),1,2]];
    }
    default:throw Error("badPoint");
  }
}
export function autoScale(items){
  let x=Infinity,y=Infinity,u=-Infinity,v=-Infinity;
  function add([a,b]){x=Math.min(x,a);u=Math.max(u,a);y=Math.min(y,b);v=Math.max(v,b);}
  for(const item of items){
    for(const shape of shapes(item)){
      if(shape[0]==="V")shape[1].forEach(add);
      else if(["A","C"].includes(shape[0])){
        const [,[cx,cy],r]=shape;add([cx-r,cy-r]);add([cx+r,cy+r]);
      }else{
        add(shape[1]);if(shape[0]==="L")add(shape[2]);
      }
    }
  }
  return scales.find(scale=>(u-x)<=335*scale&&(v-y)<=175*scale)??null;
}
