// Orthogonal floor editor. Coordinates are absolute millimetres measured
// from the lower left inner corner. A split divides one clear rectangle.
// Each split is a real wall. Its children stop at the two wall faces.
const faces=["west","east","south","north"];
const limits={W:[2000,24000],D:[2000,16000],H:[2300,6000],P:[60,400],T:[80,800]};
export const floorLimits={...limits,rooms:8,openings:13};
const range=(n,lo,hi)=>Number.isInteger(n)&&n>=lo&&n<=hi;
const need=(v,code)=>{if(!v)throw Error(code);};
const labelOK=(s,n)=>typeof s==="string"&&s===s.trim()&&s.length>0&&s.length<=n&&!/[\x00-\x1f]|%<|>%/.test(s);
const number=n=>String(n).padStart(2,"0");
const center=(a,b)=>(a+b)/2;
const box=(x,y,u,v)=>({x,y,u,v});
const overlaps=(a,b)=>a.x<b.u&&a.y<b.v&&a.u>b.x&&a.v>b.y;
const mark=(kind,n,lang)=>(lang==="en"?(kind==="window"?"W":"D"):(kind==="window"?"ОК":"Д"))+"-"+number(n);
const defaultBook=lang=>'job = album("builtin",first=3,next=3,locale="'+lang+'",code="",object="",organization="",section="",stage="",start="01")';
export function newFloor(language="ru",empty=false){
  const en=language==="en",lang=en?"en":"ru";
  const room=(n,name)=>({number:number(n),name});
  const data={W:10800,D:6200,H:3000,T:240,P:120,CX:5300,lang,labels:"room_numbers",book:defaultBook(lang),
    splits:{},rooms:{r:room(1,en?"Room":"Помещение")},openings:[]};
  if(empty)return data;
  data.splits={r:{axis:"y",at:1860},r1:{axis:"x",at:3520},r11:{axis:"x",at:7140}};
  data.rooms={r0:room(1,en?"Lobby":"Холл"),r10:room(2,en?"Office":"Кабинет"),
    r110:room(3,en?"Meeting room":"Переговорная"),r111:room(4,en?"Studio":"Ателье")};
  data.openings=[opening("south",2500,"door",1000),
    ...[860,4440,8060].map(x=>opening("r",x,"door",900,"out")),
    ...[1730,5300,9000].map(x=>opening("north",x,"window",1800))];
  return data;
}
function opening(wall,at,kind,width,swing="in"){
  return kind==="door"?{wall,at,kind,width,height:2100,sill:0,hinge:"start",swing}:
    {wall,at,kind,width,height:1500,sill:900};
}
function wall(id,axis,at,start,end,thickness,direction,outer=false){
  const vertical=axis==="x",delta=thickness/2;
  const bounds=vertical?box(at-delta,start,at+delta,end):box(start,at-delta,end,at+delta);
  return {id,axis,at,start,end,thickness,vertical,direction,outer,bounds};
}
function skeleton(data){
  for(const [key,[a,b]] of Object.entries(limits))need(range(data[key],a,b),"floorBounds");
  need(range(data.CX,1,data.W-1),"floorCut");
  need(["room_numbers","rooms","none"].includes(data.labels)&&["ru","en"].includes(data.lang),"floorData");
  const {W,D,T,P}=data;
  const walls=[wall("west","x",-T/2,0,D,T,-1,true),wall("east","x",W+T/2,0,D,T,1,true),
    wall("south","y",-T/2,0,W,T,-1,true),wall("north","y",D+T/2,0,W,T,1,true)];
  const rooms=[],numbers=new Set();
  function visit(id,b,refs,edges){
    need(b.u-b.x>=800&&b.v-b.y>=800,"floorNarrow");
    if(Object.hasOwn(data.splits,id)){
      need(id.length<floorLimits.rooms&&walls.length<floorLimits.rooms+3,"floorMaxRooms");
      const {axis,at}=data.splits[id],v=axis==="x";
      need((v||axis==="y")&&Number.isInteger(at),"floorData");
      const start=v?b.y:b.x,end=v?b.v:b.u,ref=axis.toUpperCase()+"_"+id;
      const item=wall(id,axis,at,start,end,P,v?-1:1);
      const [x,y,u,z]=refs;
      item.refs=v?["("+ref+","+y+")","("+ref+","+z+")"]:["("+x+","+ref+")","("+u+","+ref+")"];
      item.region=b;
      walls.push(item);
      visit(id+"0",v?{...b,u:at-P/2}:{...b,v:at-P/2},
        v?[x,y,ref+"-P/2",z]:[x,y,u,ref+"-P/2"],{...edges,[v?"east":"north"]:id});
      visit(id+"1",v?{...b,x:at+P/2}:{...b,y:at+P/2},
        v?[ref+"+P/2",y,u,z]:[x,ref+"+P/2",u,z],{...edges,[v?"west":"south"]:id});
    }else{
      const meta=data.rooms[id];
      need(meta&&labelOK(meta.number,8)&&labelOK(meta.name,36),"floorName");
      need(!numbers.has(meta.number),"floorNumber");numbers.add(meta.number);
      rooms.push({...meta,...b,id,refs,edges,area:(b.u-b.x)*(b.v-b.y)/1e6});
    }
  }
  visit("r",box(0,0,W,D),["0","0","W","D"],Object.fromEntries(faces.map(k=>[k,k])));
  need(rooms.length===Object.keys(data.rooms).length&&walls.length===Object.keys(data.splits).length+4,"floorData");
  return {walls,rooms};
}
// The swept leaf lies on the outer face for swing=out and on the
// inner face for swing=in. A partition directed along +Y faces -X.
export function doorGeometry(w,o){
  const near=o.at-o.width/2,far=near+o.width,first=o.hinge==="start";
  const q=first?near:far,end=first?far:near;
  const sign=w.direction*(o.swing==="out"?1:-1),at=w.at+sign*w.thickness/2;
  const point=(step,side)=>w.vertical?[side,step]:[step,side];
  const hinge=point(q,at),shut=point(end,at),leaf=point(q,at+sign*o.width);
  const x=[hinge[0],shut[0],leaf[0]],y=[hinge[1],shut[1],leaf[1]];
  return {pivot:hinge,shut,leaf,sweep:box(Math.min(...x),Math.min(...y),Math.max(...x),Math.max(...y))};
}
function neighbours(rooms,w,o){
  const lo=o.at-o.width/2,hi=o.at+o.width/2;
  return rooms.filter(r=>Object.values(r.edges).includes(w.id)&&
    (w.vertical?r.y:r.x)+60<=lo&&(w.vertical?r.v:r.u)-60>=hi);
}
export function floorGeometry(data){
  const {rooms,walls}=skeleton(data);
  need(Array.isArray(data.openings)&&data.openings.length<=floorLimits.openings,"floorMaxOpenings");
  const holes=[],paths=new Map(rooms.map(r=>[r.id,new Set()])),entrances=new Set(),alerts=[];
  const counts={window:0,door:0};
  for(const [id,o] of data.openings.entries()){
    const w=walls.find(w=>w.id===o.wall),door=o.kind==="door";
    need(w&&(door||o.kind==="window"),"floorData");
    need(range(o.width,300,4500)&&Number.isInteger(o.at)&&range(o.height,300,data.H)&&range(o.sill,0,data.H-o.height),"floorOpening");
    need(!door||o.sill===0&&["start","end"].includes(o.hinge)&&["in","out"].includes(o.swing),"floorData");
    const adjacent=neighbours(rooms,w,o);
    need(adjacent.length===(w.outer?1:2),"floorJunction");
    need(!holes.some(h=>h.wall===o.wall&&Math.abs(h.at-o.at)<(h.width+o.width)/2+60),"floorOverlap");
    const inCut=o.sill<=1200&&o.sill+o.height>1200;
    const hole={...o,id,vertical:w.vertical,host:w,inCut,adjacent:adjacent.map(r=>r.id),mark:mark(o.kind,++counts[o.kind],data.lang)};
    if(door){
      Object.assign(hole,doorGeometry(w,o));
      need(!walls.some(other=>other!==w&&overlaps(hole.sweep,other.bounds)),"floorLeaf");
      if(holes.some(h=>h.sweep&&overlaps(hole.sweep,h.sweep)))alerts.push("floorSwing");
      const [a,b]=hole.adjacent;
      if(w.outer)entrances.add(a);
      else{paths.get(a).add(b);paths.get(b).add(a);}
    }
    holes.push(hole);
  }
  const accessible=new Set(entrances);
  for(const id of accessible)for(const next of paths.get(id))accessible.add(next);
  const isolated=rooms.filter(r=>!accessible.has(r.id));
  if(isolated.length)alerts.push("floorIsolated");
  if(walls.some(w=>w.vertical&&!w.outer&&Math.abs(data.CX-w.at)<=data.P/2))alerts.push("floorCutWall");
  if(holes.some(h=>!h.inCut))alerts.push("floorAbove");
  const area=rooms.reduce((sum,r)=>sum+r.area,0);
  const scale=[50,75,100,150,200].find(n=>(data.W+2*data.T)/n<=271&&(data.D+2*data.T)/n<=110);
  return {rooms,walls,holes,area,scale,isolated,alerts:[...new Set(alerts)]};
}
// Every constraint on a sliding wall or opening changes at an end of a
// clear span or a keep-out zone. Include exact integer boundaries even when
// they fall between drag-grid ticks. Some spans admit just one position.
function candidates(target,lo,hi,edges){
  const sites=new Set([Math.round(target),Math.ceil(lo),Math.floor(hi)]);
  for(const n of edges){sites.add(Math.ceil(n));sites.add(Math.floor(n));}
  return [...sites].filter(n=>n>=lo&&n<=hi).sort((a,b)=>Math.abs(a-target)-Math.abs(b-target)||a-b);
}
export function splitRoom(state,id,axis,at){
  const data=structuredClone(state),g=floorGeometry(data);
  const r=g.rooms.find(r=>r.id===id);
  need(r&&["x","y"].includes(axis),"floorData");
  need(g.rooms.length<floorLimits.rooms,"floorMaxRooms");
  const taken=new Set(g.rooms.map(r=>r.number));
  let n=1;while(taken.has(number(n)))n++;
  data.splits[id]={axis,at:at??Math.round((axis==="x"?center(r.x,r.u):center(r.y,r.v))/10)*10};
  data.rooms[id+"0"]=data.rooms[id];
  data.rooms[id+"1"]={name:data.lang==="en"?"Room "+number(n):"Комната "+number(n),number:number(n)};
  delete data.rooms[id];
  if(at==null){
    const split=data.splits[id],start=axis==="x"?r.x:r.y,end=axis==="x"?r.u:r.v;
    const target=split.at;
    if(end-start<1600+data.P)throw Error("floorNarrow");
    const extra=data.P/2,edges=[];
    for(const o of g.holes){
      if(!o.adjacent.includes(id))continue;
      if(o.host.axis!==axis){
        const keep=o.width/2+60+extra;
        edges.push(o.at-keep,o.at+keep);
      }
      if(o.sweep)edges.push(o.sweep[axis]-extra,o.sweep[axis==="x"?"u":"v"]+extra);
    }
    for(const value of candidates(target,start+800+extra,end-800-extra,edges)){
      split.at=value;
      try{floorGeometry(data);return data;}catch(e){
        if(!["floorJunction","floorLeaf","floorNarrow"].includes(e.message))throw e;
      }
    }
    throw Error("floorSplitSpace");
  }
  floorGeometry(data);return data;
}
export function mergeRoom(state,id){
  const data=structuredClone(state);
  need(data.splits[id]&&data.rooms[id+"0"]&&data.rooms[id+"1"],"floorMerge");
  data.rooms[id]=data.rooms[id+"0"];
  delete data.rooms[id+"0"];delete data.rooms[id+"1"];delete data.splits[id];
  data.openings=data.openings.filter(o=>o.wall!==id);
  floorGeometry(data);return data;
}
export function addOpening(state,id,kind,position){
  const g=floorGeometry(state),w=g.walls.find(w=>w.id===id);
  need(w&&["window","door"].includes(kind),"floorData");
  need(g.holes.length<floorLimits.openings,"floorMaxOpenings");
  const data=structuredClone(state);
  const target=position??Math.round(center(w.start,w.end)/50)*50;
  const size=kind==="door"?900:1200,margin=size/2+60,edges=[];
  for(const r of g.rooms){
    if(Object.values(r.edges).includes(id))edges.push((w.vertical?r.y:r.x)+margin,(w.vertical?r.v:r.u)-margin);
  }
  for(const h of g.holes){
    if(h.wall===id)edges.push(h.at-h.width/2-margin,h.at+h.width/2+margin);
  }
  const sites=candidates(target,w.start+margin,w.end-margin,edges);
  // Try the closest span first, keeping the previous valid plan on failure.
  data.openings.push(null);
  for(const at of sites){
    const o=opening(id,at,kind,size,!w.outer&&!w.vertical?"out":"in");
    o.height=Math.min(o.height,data.H-o.sill);
    if(neighbours(g.rooms,w,o).length!==(w.outer?1:2))continue;
    if(g.holes.some(h=>h.wall===id&&Math.abs(h.at-at)<(h.width+size)/2+60))continue;
    for(const swing of [o.swing,o.swing==="in"?"out":"in"]){
      if(kind==="door")o.swing=swing;
      data.openings[data.openings.length-1]=o;
      try{floorGeometry(data);return data;}catch(e){if(e.message!=="floorLeaf")throw e;}
    }
  }
  throw Error("floorNoSpace");
}

function grid(walls,axis,lang,scale){
  const horizontal=axis==="y",letters=lang==="en"?"ABCDEFGHJK":"АБВГДЕЖИКЛ";
  const all=walls.filter(w=>w.axis===axis).sort((a,b)=>a.at-b.at);
  const end=all.at(-1),list=[all[0]];
  // Keep the outside grid complete. Suppress only intermediate bubbles
  // that would overlap at the sheet's scale, never suppress a partition.
  for(const w of all.slice(1,-1)){
    if(w.at-list.at(-1).at>=14*scale&&end.at-w.at>=14*scale)list.push(w);
  }
  list.push(end);
  return list.map((w,index)=>{
    const ref=w.outer?(index===0?"-T/2":(horizontal?"D":"W")+"+T/2"):axis.toUpperCase()+"_"+w.id;
    return "grid_"+axis+(index+1)+" = axis("+axis+"="+ref+',label="'+(horizontal?letters[index]:index+1)+'")';
  });
}
export function floorSource(data){
  const {walls,rooms,holes,scale}=floorGeometry(data),en=data.lang==="en";
  const q=JSON.stringify;
  const lines=['units("mm")',...["W","D","H","T","P","CX"].map(k=>"param "+k+" = "+data[k])];
  for(const w of walls.slice(4))lines.push("param "+w.axis.toUpperCase()+"_"+w.id+" = "+w.at);
  lines.push("floor_level = level(z=0)","floor_outline = rect((0,0),(W,D))",
    'shell = wall_ring(floor_outline,side="outside",base=floor_level,height=H,thickness=T)',
    'slab_low = slab(outer(shell),z0=-200,z1=0)','slab_high = slab(outer(shell),z0=H,z1=H+200)');
  for(const w of walls.slice(4))lines.push("part_"+w.id+" = wall("+w.refs.join(",")+",base=floor_level,height=H,thickness=P)");
  for(const h of holes){
    const base=(h.host.outer?"shell.":"part_")+h.wall;
    const attrs=h.kind==="door"?',hinge="'+h.hinge+'",swing="'+h.swing+'"':"";
    lines.push("op_"+number(h.id+1)+" = "+h.kind+"("+base+",center_"+(h.vertical?"y":"x")+"="+h.at+
      ",width="+h.width+",height="+h.height+",sill="+h.sill+attrs+',mark="'+h.mark+'")');
  }
  const mid=(a,b)=>"("+a+"+"+b+")/2";
  for(const r of rooms){
    const [x,y,u,v]=r.refs;
    const seed="("+mid(x,u)+","+mid(y,v)+")";
    lines.push("space_"+r.id+" = auto_room(at="+seed+",level=floor_level,name="+q(r.name)+",number="+q(r.number)+")");
  }
  const label=data.labels==="none"?"":' | labels("'+data.labels+'")';
  const plan=en?"Floor plan":"План этажа",section=en?"Section 1-1":"Разрез 1-1";
  const facade=en?"North elevation":"Северный фасад",sched=en?"Room schedule":"Экспликация помещений";
  const openings=en?"Opening schedule":"Ведомость проёмов";
  const sheet=(id,list,title,n=scale)=>id+' = sheet("A3",scale='+n+',views=['+list+'],title='+q(title)+')';
  need(typeof data.book==="string"&&/^job = album\("builtin",first=3,next=3,locale="(?:ru|en)",[^\r\n]*\)$/.test(data.book),"floorData");
  lines.push(...grid(walls,"x",data.lang,scale),...grid(walls,"y",data.lang,scale),
    'floor_plan = plan(level=floor_level,cut=1200,title='+q(plan)+')',
    '  | grid("all") | dimensions("overall","grid","openings")'+label,
    'cross = section(x=CX,look="west",mark="1-1",title='+q(section)+') | elevations("all")',
    'front = facade(look="south",title='+q(facade)+') | elevations("all")',
    'room_list = schedule("rooms",title='+q(sched)+')',
    'opening_list = schedule("openings",title='+q(openings)+')',
    data.book,sheet("floor01","floor_plan",plan),sheet("floor02","cross,front",en?"Section and elevation":"Разрез и фасад",Math.max(75,scale)),
    sheet("floor03","room_list,opening_list",en?"Schedules":"Ведомости"));
  return lines.join("\n");
}

// No private JSON or comments are required to reopen an editable floor.
// The parser only accepts an exact round trip through its AP generator.
// Any manually added declaration or changed formula stays in the AP editor.
export function readFloor(code){
  if(typeof code!=="string"||!code.startsWith('units("mm")')||!code.includes("floor_outline = rect(")||code.length>65536)return null;
  try{
    const raw=code.trimEnd().replaceAll("\r\n","\n"),lines=raw.split("\n");
    const data={splits:{},rooms:{},openings:[],labels:"none"};
    const ids=[];
    for(const line of lines){
      if(line.length>4096)return null;
      const decl=/^(?:param )?([A-Za-z0-9_]+) = /.exec(line);
      if(decl)ids.push(decl[1]);
      const param=/^param (W|D|H|T|P|CX) = (\d+)$/.exec(line);
      if(param){data[param[1]]=+param[2];continue;}
      const split=/^param (X|Y)_(r[01]{0,6}) = (\d+)$/.exec(line);
      if(split){data.splits[split[2]]={axis:split[1].toLowerCase(),at:+split[3]};continue;}
      const room=/^space_(r[01]{0,7}) = auto_room\(at=[^"]+,name=("(?:[^"\\]|\\.)*"),number=("(?:[^"\\]|\\.)*")\)$/.exec(line);
      if(room){data.rooms[room[1]]={name:JSON.parse(room[2]),number:JSON.parse(room[3])};continue;}
      const op=/^op_\d+ = (door|window)\((?:shell\.|part_)([a-z01]+),center_[xy]=(\d+),width=(\d+),height=(\d+),sill=(\d+)(?:,hinge="(start|end)",swing="(in|out)")?,mark="[^"]+"\)$/.exec(line);
      if(op){
        const o={kind:op[1],wall:op[2],at:+op[3],width:+op[4],height:+op[5],sill:+op[6]};
        if(o.kind==="door"){o.hinge=op[7];o.swing=op[8];}
        data.openings.push(o);continue;
      }
      if(line.startsWith('  | grid('))data.labels=/labels\("(rooms|room_numbers)"\)/.exec(line)?.[1]||"none";
      if(line.startsWith("job = album(")){
        data.book=line;data.lang=/locale="(ru|en)"/.exec(line)?.[1];
      }
    }
    return floorSource(data)===raw?{data,ids}:null;
  }catch{return null;}
}
