// Read-only architectural evidence in model space. Do not equate tags,
// wall edges or an enclosed face with an approved room or a finished area.
const wall=/стен[аы]?|перегород|walls?|partition/i;
const roomLayer=/помещ|комнат|rooms?|spaces?/i;
const roomTag=/^(?:rmnum|room[-_ ]?(?:number|tag|no)|марка[-_ ]?помещ.*)$/i;
const axis=/оси|ось|axis|grid|координат/i;
const drawing=/план здания|план этажа|floor.?plan|^e-b-(core|shell?|furr)$/i;
const schematic=/аксоном|схем|узел|сечени|разрез|detail|diagram|section|isometric/i;
const door=/двер|door|(?:^|[-_ ])dr[-_ ]?\d/i;
const windowName=/окн|оконн|window|(?:^|[-_ ])wind?(?:$|[-_ \d])|glaz/i;
const shaft=/шахт|shaft|лифт|elevat|^e-b-elev$/i;
const num=/^(?:[a-zа-я]?[0-9]{1,6}(?:[.-]\d{1,4})?[a-zа-я]?)$/i;
const mm={1:25.4,2:304.8,4:1,5:10,6:1000,7:1000000,10:914.4,14:100,21:1200000/3937};
const xy=p=>Array.isArray(p)&&Number.isFinite(p[0])&&Number.isFinite(p[1]);
const point=p=>p.slice(0,2).map(n=>Math.round(n*1e5)/1e5);
const short=s=>String(s??"").slice(0,80);
const title=e=>e.block||e.shape[1];
const base=(e,p)=>({handle:short(e.handle),layer:short(e.layer),at:point(p)});
const bucket=()=>({count:0,samples:[]});
function add(group,item,max=6){
  group.count++;
  group.collect?.(item);
  if(group.samples.length<max)group.samples.push(item);
}
const cross=(p,a,b)=>(a[0]-p[0])*(b[1]-p[1])-(a[1]-p[1])*(b[0]-p[0]);
function between(p,a,b){
  return p[0]>=Math.min(a[0],b[0])&&p[0]<=Math.max(a[0],b[0])&&
    p[1]>=Math.min(a[1],b[1])&&p[1]<=Math.max(a[1],b[1]);
}
function intersects(a,b,c,d){
  const u=cross(a,b,c),v=cross(a,b,d),s=cross(c,d,a),t=cross(c,d,b);
  return u*v<0&&s*t<0||u===0&&between(c,a,b)||v===0&&between(d,a,b)||
    s===0&&between(a,c,d)||t===0&&between(b,c,d);
}
function inside(ring,p){
  let odd=false;
  for(let i=0;i<ring.length;i++){
    const a=ring[i],b=ring.at(i-1);
    if(cross(a,b,p)===0&&between(p,a,b))return false;
    if((a[1]>p[1])!==(b[1]>p[1])&&p[0]<(b[0]-a[0])*(p[1]-a[1])/(b[1]-a[1])+a[0])odd=!odd;
  }
  return odd;
}
// Reject ambiguous rings (including nonadjacent touches). Translate to the
// first vertex before summation for survey coordinates far from the origin.
function polygon(pts,face,spend){
  if(pts.length<3||!spend(pts.length))return;
  const low=[Infinity,Infinity],high=[-Infinity,-Infinity];
  let area=0;
  for(let i=0;i<pts.length;i++){
    const a=pts[i],b=pts.at(i-1);
    if(!xy(a)||!xy(b)||a[2]||a[0]===b[0]&&a[1]===b[1])return;
    area+=cross(pts[0],b,a)/2;
    for(const k of [0,1]){low[k]=Math.min(low[k],a[k]);high[k]=Math.max(high[k],a[k]);}
    if(!face){
      if(!spend(i))return;
      for(let j=0;j<i-1;j++){
        if(j===0&&i===pts.length-1)continue;
        if(intersects(b,a,pts.at(j-1),pts[j]))return;
      }
    }
  }
  if(!Number.isFinite(area)||!area||face&&area<0)return;
  return {pts,low,high,area:Math.abs(area)};
}

// Split orthogonal wall linework at actual intersections, then walk each
// directed edge once. Never bridge a missing edge or close a doorway.
function faces(edges,accept,spend){
  const nodes=new Map();
  function node(x,y){
    const key=x+","+y;
    if(!nodes.has(key))nodes.set(key,{xy:[x,y],links:new Map(),seen:new Set()});
    return nodes.get(key);
  }
  const lines=edges.map(([a,b,handle])=>{
    const vertical=a[0]===b[0],k=vertical?1:0;
    const min=Math.min(a[k],b[k]),max=Math.max(a[k],b[k]);
    return {vertical,min,max,handle,fixed:a[1-k],cuts:new Set([min,max])};
  });
  for(let i=0;i<lines.length;i++){
    if(!spend(i))return;
    const a=lines[i];
    for(let j=0;j<i;j++){
      const b=lines[j];
      if(a.vertical===b.vertical){
        if(a.fixed===b.fixed){
          for(const [p,q] of [[a,b],[b,a]])for(const x of [p.min,p.max])if(x>q.min&&x<q.max&&!q.cuts.has(x)){
            if(!spend(96))return;
            q.cuts.add(x);
          }
        }
      }else if(a.fixed>=b.min&&a.fixed<=b.max&&b.fixed>=a.min&&b.fixed<=a.max){
        if(!spend(96))return;
        a.cuts.add(b.fixed);b.cuts.add(a.fixed);
      }
    }
  }
  for(const l of lines){
    if(!spend(l.cuts.size*16))return;
    let prev=null;
    for(const u of [...l.cuts].sort((a,b)=>a-b)){
      const next=l.vertical?node(l.fixed,u):node(u,l.fixed);
      if(prev){
        prev.links.set(next,l.handle);next.links.set(prev,l.handle);
      }
      prev=next;
    }
  }
  const queue=[...nodes.values()].filter(n=>n.links.size<2);
  for(const v of queue){
    for(const u of v.links.keys()){
      u.links.delete(v);
      if(u.links.size===1)queue.push(u);
    }
    v.links.clear();
  }
  for(const v of nodes.values()){
    const angle=u=>Math.atan2(u.xy[1]-v.xy[1],u.xy[0]-v.xy[0]);
    v.order=[...v.links.keys()].sort((a,b)=>angle(a)-angle(b));
  }
  for(const v of nodes.values())for(const w of v.order){
    if(v.seen.has(w))continue;
    const path=new Set(),sources=new Set();
    let a=v,b=w;
    while(!a.seen.has(b)){
      if(!spend(1))return;
      path.add(a);
      a.seen.add(b);sources.add(a.links.get(b));
      const next=b.order.at(b.order.indexOf(a)-1);
      a=b;b=next;
      if(a===v||path.has(a))break;
    }
    if(a===v&&b===w&&path.size>=4){
      const shape=polygon([...path].map(n=>n.xy),true,spend);
      if(shape)accept({...shape,source:"wall_face",handles:[...sources].slice(0,4).map(short)});
    }
  }
}

// Name-neutral architectural underlays often consist entirely of segments.
// Report paired edges as evidence only, never as a measured wall quantity.
function wallPairs(edges,unit,group,spend){
  if(!unit)return;
  for(const k of [0,1]){
    const parallel=edges.filter(([a,b,,plan])=>plan&&a[k]===b[k]&&Math.abs(a[1-k]-b[1-k])*unit>=1500)
      .map(([a,b,h])=>({fixed:a[k],min:Math.min(a[1-k],b[1-k]),max:Math.max(a[1-k],b[1-k]),handle:h}))
      .sort((a,b)=>a.fixed-b.fixed);
    for(let i=0;i<parallel.length;i++){
      const a=parallel[i];
      for(let j=i+1;j<parallel.length;j++){
        if(!spend(1))return;
        const b=parallel[j],gap=(b.fixed-a.fixed)*unit;
        if(gap>640)break;
        const lo=Math.max(a.min,b.min),hi=Math.min(a.max,b.max);
        if(gap<75||(hi-lo)*unit<Math.max(1500,gap*3))continue;
        const p=[a.fixed,lo],q=[b.fixed,hi];
        add(group,{evidence:"parallel_plan_edges",handles:[short(a.handle),short(b.handle)],
          bounds:[...point(k?p.reverse():p),...point(k?q.reverse():q)],gap_mm:Math.round(gap*100)/100});
        break;
      }
    }
  }
}

function levelName(raw){
  const s=raw.trim().toLowerCase();
  const floor=s.match(/^(?:план\s+)?(-?\d{1,3})(?:-?(?:й|го|st|nd|rd|th))?\s*(?:этаж[а]?|эт\.?|floor|level)$/)
    ||s.match(/^(?:этаж|эт\.?|floor|level)\s*(-?\d{1,3})$/);
  if(floor)return String(Number(floor[1]));
  if(/^(?:подвал|basement|цоколь|чердак|attic|мансарда|ground floor)$/.test(s))return s;
}
function attrNumber(e,name){
  const context=roomTag.test(name)||roomLayer.test(name+" "+e.layer);
  for(const a of (e.attributes||[]).slice(0,32)){
    const n=String(a.text||"").trim();
    if(num.test(n)&&(roomLayer.test(a.tag)||roomTag.test(a.tag)||context&&/num|номер|марка|^no$|^id$|^#$/i.test(a.tag)))return n;
  }
}
function ringOf(e){
  const pts=e.shape[1];
  if(pts.length<3||!xy(pts[0])||!xy(pts.at(-1)))return;
  if(pts[0][0]===pts.at(-1)[0]&&pts[0][1]===pts.at(-1)[1])return pts.slice(0,-1);
  if(e.shape[2])return pts;
}
const dist=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
// Match each swing to one radial leaf, independent of LINE direction.
// The radius is a leaf length, not a measured clear opening.
function swingDoors(parts,out,spend){
  const leaves=new Set(parts.filter(e=>e.shape[0]==="L"&&xy(e.shape[2])));
  for(const arc of parts){
    const [type,p,r,start,sweep]=arc.shape;
    if(type!=="A"||!(r>0)||!(Math.abs(sweep)>=25&&Math.abs(sweep)<=180))continue;
    const ends=[start,start+sweep].map(a=>[p[0]+r*Math.cos(a*Math.PI/180),p[1]+r*Math.sin(a*Math.PI/180)]);
    const eps=r*.005;
    for(const leaf of leaves){
      if(!spend(1))return;
      const [,a,b]=leaf.shape;
      const tip=dist(p,a)<=eps?b:dist(p,b)<=eps?a:null;
      if(!tip||!ends.some(end=>dist(end,tip)<=eps))continue;
      add(out,{...base(arc,p),evidence:"swing_and_leaf",handles:[short(arc.handle),short(leaf.handle)],leaf_length:r});
      leaves.delete(leaf);
      break;
    }
  }
}
// A named window may be flanked by separate wall returns. A pair of
// nearby jambs from different windows can mimic a narrow glazing group.
// Exclude lines containing a complete frame side in their interior.
function jamb(line,frames,spend){
  const {a,b,len}=line;
  const dx=(b[0]-a[0])/len,dy=(b[1]-a[1])/len,eps=len*1e-5;
  function internal(p){
    const x=p[0]-a[0],y=p[1]-a[1],t=x*dx+y*dy;
    return t>eps&&t<len-eps&&Math.abs(x*dy-y*dx)<=eps;
  }
  for(const ring of frames){
    if(!spend(ring.length))return true;
    for(let i=0;i<ring.length;i++){
      const p=ring[i],q=ring.at(i-1);
      if(internal(p)&&internal(q)&&dist(p,q)>eps)return true;
    }
  }
  return false;
}
// Glazing lines span the width of a window. Group only matching end
// stations with a small transverse offset, also in rotated references.
function glazing(parts,out,unit,spend,frames){
  const lines=parts.filter(e=>e.shape[0]==="L"&&xy(e.shape[2])).map(e=>{
    const [,a,b]=e.shape;
    return {e,a,b,len:dist(a,b)};
  }).filter(l=>l.len>0&&(!unit||l.len*unit>=300)&&!jamb(l,frames,spend)).sort((a,b)=>b.len-a.len);
  const used=new Set();
  for(let i=0;i<lines.length;i++){
    const first=lines[i];
    if(used.has(first))continue;
    const {a,b,len}=first,ux=(b[0]-a[0])/len,uy=(b[1]-a[1])/len;
    const eps=len*.005,depth=Math.min(.4*len,unit?600/unit:Infinity);
    const project=p=>(p[0]-a[0])*ux+(p[1]-a[1])*uy;
    const offset=p=>(p[1]-a[1])*ux-(p[0]-a[0])*uy;
    const members=[first];
    let lo=0,hi=0;
    for(let j=i+1;j<lines.length;j++){
      if(!spend(1))return;
      const line=lines[j];
      if(line.len<len-eps)break;
      if(used.has(line))continue;
      const u=project(line.a),v=project(line.b),m=offset(line.a),n=offset(line.b);
      if(Math.abs(Math.min(u,v))>eps||Math.abs(Math.max(u,v)-len)>eps||Math.abs(m-n)>eps)continue;
      const y=(m+n)/2;
      if(Math.max(hi,y)-Math.min(lo,y)>depth)continue;
      members.push(line);
      lo=Math.min(lo,y);hi=Math.max(hi,y);
    }
    for(const line of members)used.add(line);
    if(hi-lo<=eps)continue;
    const center=[(a[0]+b[0]-uy*(hi+lo))/2,(a[1]+b[1]+ux*(hi+lo))/2];
    add(out,{...base(first.e,center),evidence:"parallel_glazing",span:len,
      handles:members.slice(0,8).map(l=>short(l.e.handle))});
  }
}
// A number on a generic annotation layer alone is ambiguous. Look for an
// aligned name between the number and an explicit area in square metres.
function roomStack(e,labels,spend){
  const [,p,h,angle]=e.shape;
  if(!(h>0)||!labels||!spend(labels.length))return;
  const r=angle*Math.PI/180,c=Math.cos(r),s=Math.sin(r);
  const nearby=[];
  for(const label of labels){
    const [,q,size,rotation]=label.e.shape;
    const dx=q[0]-p[0],dy=q[1]-p[1],down=(dx*s-dy*c)/h;
    if(size<.6*h||size>1.8*h||Math.abs(rotation-angle)>.1||Math.abs(dx*c+dy*s)>.6*h||down<1||down>9)continue;
    nearby.push({...label,down});
  }
  const [name,area]=nearby.sort((a,b)=>a.down-b.down);
  if(!name||name.area||!area?.area||name.down>4.5||area.down-name.down<1||area.down-name.down>4.5)return;
  return {label:name.raw,label_handle:short(name.e.handle),label_area_m2:area.area,area_handle:short(area.e.handle)};
}
// An off layer can carry measured room boundaries. Keep those separate
// from visible geometry and never expand hidden block definitions.
const areaBasis="closed straight outlines, no deductions for holes; not net floor area";
const areaLayer=/(?:^|[ _.-])(?:площад(?:ь|и|ей)|areas?|nfa|netarea|чистоте)(?:[ _.-]|$)/i;
const auxiliary=/архив|демонт|предыдущ|чернов|вариант|копия|балкон|здани|обмер.*ос[ья]|по.осям|(?:^|[ _.-])(?:axis|gross|old|archiv\w*|copy|demo|draft|xref|building)(?:[ _.-]|$)/i;
function referenceLayer(name){
  return !auxiliary.test(name)&&!schematic.test(name)&&!axis.test(name)&&
    (areaLayer.test(name)||/^(?:a[-_ ])?(?:rooms?|spaces?|помещения|комнаты)$/i.test(name));
}
function areaLabel(raw,layer){
  const cleaned=raw.replace(/%%u|\\[Ll]/gi,"").trim();
  const match=cleaned.match(/^(?:[sS]\s*=\s*)?(\d{1,7})(?:[.,](\d{1,6}))?\s*([мm](?:²|2|\^2))?$/i);
  if(!match||(!match[3]&&!(match[2]&&areaLayer.test(layer))))return;
  const fraction=match[2]||"";
  const area=Number(match[1]+"."+fraction);
  if(area>0)return {area,precision:fraction.length};
}
function enclosed(poly,p,spend){
  const {low,high,pts}=poly;
  return p[0]>low[0]&&p[0]<high[0]&&p[1]>low[1]&&p[1]<high[1]&&spend(pts.length)&&inside(pts,p);
}
// The first CADBereit attribute is a short JSON identity, not a schedule.
// Neither area_xy nor any embedded calculated quantity is an area source.
const keyId=s=>typeof s==="string"&&s.length>0&&s.length<=80&&s.trim()===s;
const indexId=n=>Number.isSafeInteger(n)&&n>=0;
function identity(e){
  if(e.parent||typeof e.view!=="string"||e.view.length>1024||!e.view.startsWith("["))return;
  let a;
  try{a=JSON.parse(e.view);}catch{return;}
  if(!Array.isArray(a))return;
  const [kind,key,id]=a;
  switch(kind){
    case "room":return a.length===3&&keyId(key)&&indexId(id)?a:null;
    case "label":return a.length===2&&keyId(key)?a:null;
    case "gross":case "lift":case "void":return [kind];
    case "door":case "window":{
      const door=kind==="door";
      if((key!=="h"&&key!=="v")||e.type!=="INSERT"||e.shape?.[0]!=="I"||!keyId(e.shape[1]))return null;
      const valid=door?a.length===7&&indexId(id)&&keyId(a[3])&&keyId(a[4])&&keyId(a[6]):
        a.length===5&&keyId(id)&&indexId(a[3]);
      const width=a[door?5:4];
      return valid&&Number.isFinite(width)&&width>0?a:null;
    }
  }
}
// Pairs on heating and ventilation views must agree on identity, block,
// orientation and a common translation. Reused room numbers alone never
// identify two inserts. Unpaired items remain visible as candidates.
function planOpenings(groups,openings){
  const translations=new Map();
  for(const g of groups.values()){
    const [a,b]=g;
    if(g.length!==2||a.view===b.view)continue;
    const h=a.view==="h"?a:b,v=h===a?b:a;
    const shift=point([h.at[0]-v.at[0],h.at[1]-v.at[1]]).join(",");
    translations.set(shift,(translations.get(shift)||0)+1);
    g.shift=shift;
  }
  let best=0,common=null;
  for(const [shift,count] of translations){
    if(count>best){best=count;common=shift;}
    else if(count===best)common=null;
  }
  for(const g of groups.values()){
    const pair=g.shift!=null&&g.shift===common;
    for(const entry of g){
      const {kind,...item}=entry;
      if(pair&&item.view==="v")continue;
      if(pair)item.secondary_handle=g.find(e=>e.view==="v").handle;
      if(!pair)openings[kind].unpaired_views=(openings[kind].unpaired_views||0)+1;
      add(openings[kind],{...item,evidence:pair?"paired_plan_inserts":"single_plan_insert"});
    }
  }
}
// Resolve the closed side of a simple swing from the displayed block.
// Do not use the room IDs or nominal width as measurement inputs.
function doorRooms(doors,flat,hits,unit,spend){
  if(!doors.length||!unit||!hits.size)return 0;
  const members=new Map(doors.filter(q=>q.handle.length<80).map(q=>[q.handle,[]]));
  for(const e of flat)if(e.parent&&e.layout==="Model"&&!e.hidden&&!e.elevation&&!e.line_z&&
      (e.shape?.[0]==="A"||e.shape?.[0]==="L"))members.get(e.parent)?.push(e.shape);
  let paired=0;
  for(const item of doors){
    const parts=members.get(item.handle);
    if(parts?.length!==2)continue;
    const arc=parts.find(s=>s[0]==="A"),line=parts.find(s=>s[0]==="L");
    if(!arc||!line||!xy(line[1])||!xy(line[2])||!xy(arc[1]))continue;
    const [,p,r,start,sweep]=arc;
    if(!(r*unit>=350&&r*unit<=2600&&Math.abs(sweep)>=25&&Math.abs(sweep)<=180))continue;
    const eps=.5/unit;
    const leaf=dist(line[1],p)<=eps?line[2]:dist(line[2],p)<=eps?line[1]:null;
    if(!leaf)continue;
    const ends=[start,start+sweep].map(d=>[Math.cos(d*Math.PI/180),Math.sin(d*Math.PI/180)]);
    const side=ends.findIndex(([x,y])=>dist(leaf,[p[0]+x*r,p[1]+y*r])<=eps);
    if(side<0)continue;
    const [x,y]=ends[1-side];
    const sample=(t,off)=>[p[0]+x*r*t-y*off/unit,p[1]+y*r*t+x*off/unit];
    const rooms=[];
    for(const sign of [-1,1]){
      let m;
      for(const depth of [15,35,55,80,105,145,200,260,320,460]){
        if(!spend(hits.size))return paired;
        let ambiguous=false;
        for(const [mark,poly] of hits)if(enclosed(poly,sample(.5,depth*sign),spend)){
          if(m){ambiguous=true;break;}
          m=mark;
        }
        if(ambiguous){m=null;break;}
        if(!m)continue;
        if(![.2,.8].every(t=>enclosed(hits.get(m),sample(t,depth*sign),spend)))m=null;
        break;
      }
      rooms.push(m);
    }
    item.hinge=point(p);
    item.closed_end=point(sample(1,0));
    item.leaf_mm=Math.round(r*unit*100)/100;
    item.width_check=item.declared_width==null?"undeclared":
      Math.abs(item.declared_width-r)<=eps?"consistent":"mismatch";
    if(!rooms[0]||!rooms[1]||rooms[0]===rooms[1]){
      item.adjacency_check="unconfirmed";
      continue;
    }
    item.room_marks=rooms.map(m=>m.handle);
    item.rooms=rooms.map(m=>m.number);
    item.adjacency_check=!item.declared_rooms?"inferred":
      JSON.stringify([...item.rooms].sort())===JSON.stringify([...item.declared_rooms].sort())?"consistent":"mismatch";
    if(item.adjacency_check!=="mismatch")paired++;
  }
  return paired;
}
// Match exposed wall returns on arbitrary plan rotations. A gap on a
// partition layer indicates a passage, never a door leaf or swing direction.
// Check both faces and the clear throat. Three face ends suffice at a corner
// only when separate numbered rooms independently support the opening.
function wallOpenings(lines,unit,hits,existing,openings,spend){
  if(!unit||!lines.length)return;
  const eps=.5/unit,sub=(a,b)=>[a[0]-b[0],a[1]-b[1]];
  const dot=(a,b)=>a[0]*b[0]+a[1]*b[1],mul=(p,x)=>[p[0]*x,p[1]*x];
  const shift=(p,u,t)=>[p[0]+t*u[0],p[1]+t*u[1]];
  const candidates=[],groups=new Map();
  for(const e of lines){
    const [,a,b]=e.shape,len=dist(a,b);
    if(!(len>eps&&Number.isFinite(len)))continue;
    const named=door.test(e.layer);
    const n=mul(sub(b,a),1/len),v=[n[1],-n[0]];
    const k=e.parent||"";
    if(!groups.has(k))groups.set(k,{faces:[],jambs:[],tips:new Map()});
    const {faces,jambs,tips}=groups.get(k);
    const edge={e,a,b,n,v,len,named};
    if(!named){
      faces.push(edge);
      for(const [p,q] of [[a,b],[b,a]]){
        const id=Math.floor(p[0]/eps)+","+Math.floor(p[1]/eps);
        if(!tips.has(id))tips.set(id,[]);
        tips.get(id).push({p,q});
      }
    }
    // Broad search limits for residential plan evidence, not a code check.
    if(len*unit>=55&&len*unit<=900)jambs.push(edge);
  }
  function insideRoom(a,b,normal,station){
    if(!spend(hits.size))return;
    const p=shift(shift(a,sub(b,a),station),normal,12/unit);
    let room=null;
    for(const [m,outline] of hits)if(enclosed(outline,p,spend)){
      if(room)return;
      room=m;
    }
    return room;
  }
  function adjacent(a,b,normal){
    const m=insideRoom(a,b,normal,.5);
    if(m&&[.18,.82].every(s=>insideRoom(a,b,normal,s)===m))return m;
  }
  for(const {faces,jambs,tips} of groups.values()){
    const supported=(p,v)=>{
      const x=Math.floor(p[0]/eps),y=Math.floor(p[1]/eps);
      for(const i of [x-1,x,x+1])for(const j of [y-1,y,y+1]){
        for(const tip of tips.get(i+","+j)||[]){
          if(!spend(1))return;
          if(dist(tip.p,p)>eps)continue;
          const d=sub(tip.q,tip.p),t=dot(d,v);
          if(t>2*eps&&Math.abs(d[0]*v[1]-d[1]*v[0])<=eps+.001*t)return true;
        }
      }
      return false;
    };
    for(let i=0;i<jambs.length;i++){
      const left=jambs[i],{e,a,b,len,n,named}=left;
      const minus=mul(n,-1);
      for(let j=0;j<i;j++){
        if(!spend(1))return;
        const right=jambs[j];
        if(e.layer!==right.e.layer||Math.abs(len-right.len)>eps)continue;
        const [c,d]=dot(n,right.n)>0?[right.a,right.b]:[right.b,right.a];
        const diff=sub(c,a),width=dist(a,c);
        if(width*unit<420||width*unit>3000||Math.abs(dot(diff,n))>eps||
           dist(shift(b,diff,1),d)>eps)continue;
        const v=mul(diff,1/width),reverse=mul(v,-1);
        const support=[supported(a,reverse),supported(b,reverse),supported(c,v),supported(d,v)].filter(Boolean).length;
        if(support<3)continue;
        // Reject lines closing a wall face or cutting the throat. Ignore
        // short round-off at the two jamb stations.
        if(!spend(faces.length+existing.length))return;
        const inBox=(p,q)=>{
          const u=sub(p,a),w=sub(q,a);
          let lo=0,hi=1;
          for(const [axis,min,max] of [[v,eps,width-eps],[n,-eps,len+eps]]){
            const x=dot(u,axis),dx=dot(w,axis)-x;
            if(Math.abs(dx)<eps*1e-5){if(x<min||x>max)return false;continue;}
            const t=(min-x)/dx,h=(max-x)/dx;
            lo=Math.max(lo,Math.min(t,h));hi=Math.min(hi,Math.max(t,h));
            if(lo>hi)return false;
          }
          return true;
        };
        if(faces.some(f=>f!==left&&f!==right&&inBox(f.a,f.b)))continue;
        if(existing.some(p=>{
          const u=sub(p,a),x=dot(u,v),y=dot(u,n);
          return x>=-eps&&x<=width+eps&&y>=-eps&&y<=len+eps;
        }))continue;
        const m=adjacent(a,c,minus),o=adjacent(b,d,n);
        if(m&&o&&m===o)continue;
        if((!named||support<4)&&(!m||!o))continue;
        const center=point([(a[0]+d[0])/2,(a[1]+d[1])/2]);
        const data={...base(e,center),handles:[short(e.handle),short(right.e.handle)],
          evidence:named?"door_layer_jambs":"partition_gap_between_rooms",
          width_mm:Math.round(width*unit*100)/100,wall_depth_mm:Math.round(len*unit*100)/100,
          faces_supported:support,room_marks:[m?.handle??null,o?.handle??null],
          rooms:[m?.number??null,o?.number??null]};
        candidates.push({left,right,data,named});
      }
    }
  }
  // An ambiguous return cannot justify picking one of multiple gaps.
  const uses=new Map();
  for(const c of candidates)for(const edge of [c.left,c.right])uses.set(edge,(uses.get(edge)||0)+1);
  for(const {left,right,data,named} of candidates){
    if(uses.get(left)!==1||uses.get(right)!==1)continue;
    add(named?openings.doors:openings.passages,data);
  }
}
function analyze(doc,flat,pageOffset,openingOffset=null){
  const unit=mm[doc.insunits]||null;
  const levels=new Map(),marks=[],polys=[],edges=[],circles=new Map(),texts=[];
  const components={walls:bucket(),doors:bucket(),windows:bucket(),shafts:bucket(),plan_edges:bucket()};
  const openings={doors:bucket(),windows:bucket(),passages:bucket()},parts=new Map(),labels=new Map();
  const wallLines=[],occupied=[],openingItems=[],openingSources={},doorInserts=[];
  let openingTotal=0,roomLinks=0;
  for(const [kind,b] of Object.entries(openings)){
    Object.defineProperty(b,"collect",{value:item=>{
      if(xy(item.at)&&!item.room_marks)occupied.push(item.at);
      if(kind==="doors"&&item.block)doorInserts.push(item);
      if(item.room_marks?.every(Boolean))roomLinks++;
      openingSources[item.evidence]=(openingSources[item.evidence]||0)+1;
      if(openingOffset!=null&&openingTotal>=openingOffset&&openingItems.length<25)openingItems.push({kind,item});
      openingTotal++;
    }});
  }
  const groupOf=e=>e.parent||"";
  const off=new Set(doc.layers.filter(l=>l.off).map(l=>l.name.toUpperCase()));
  const areas=[],windowIds=new Set(),frames=[];
  let budget=6000000,truncated=false;
  function spend(n){if((budget-=n)<0){truncated=true;return false;}return true;}
  function mark(e,p,number,evidence,details){
    marks.push({...base(e,p),number,evidence,...details});
  }
  const cap=60000,paired=new Map(),typedRooms=[];
  let typedLabels=0,badTags=0;
  // Off layers are absent from flat. Only inspect the root-level model
  // identities here. A contour will still need a visible matching label.
  for(const e of (doc.entities||[]).slice(0,cap)){
    if(e.layout!=="Model"||e.hidden||e.line_z||e.elevation)continue;
    const id=identity(e);
    if(id===null){badTags++;continue;}
    if(id?.[0]==="room")typedRooms.push([e,id[1]]);
  }
  if(flat.length>cap)truncated=true;
  for(const e of flat.slice(0,cap)){
    if(e.layout!=="Model"||e.hidden||off.has(e.layer.toUpperCase())||e.line_z||e.elevation)continue;
    if(e.ancestors?.some(n=>roomTag.test(n)))continue;
    const s=e.shape;
    if(!s||!["I","L","V","A","T","C"].includes(s[0]))continue;
    const p=s[0]==="I"?s[2]:s[0]==="V"?s[1][0]:s[1];
    if(!xy(p))continue;
    const tag=identity(e);
    if(s[0]==="T"){
      const raw=short(s[4]).trim(),level=levelName(raw);
      if(tag?.[0]==="label"){
        typedLabels++;
        const valid=raw===tag[1];
        if(!valid)badTags++;
        mark(e,p,raw,"tagged_label",{tagged:true,...(!valid&&{inconsistent:true})});
        continue;
      }
      if(level){
        if(!levels.has(level))levels.set(level,{...base(e,p),label:raw,level,occurrences:0});
        levels.get(level).occurrences++;
      }
      if(axis.test(e.layer)||e.ancestors?.some(n=>schematic.test(n)||axis.test(n)))continue;
      const area=areaLabel(raw,e.layer);
      if(area)areas.push({...area,at:p,handle:short(e.handle)});
      if(!area&&num.test(raw)){
        if(roomLayer.test(e.layer))mark(e,p,raw,"number_on_room_layer");
        else texts.push([e,p,raw]);
      }else{
        if(area||/^[а-яёa-z][а-яёa-z0-9 .()/-]+$/i.test(raw)){
          const key=groupOf(e);
          if(!labels.has(key))labels.set(key,[]);
          labels.get(key).push({e,raw,area:area?.area??null});
        }
      }
      continue;
    }
    if(s[0]==="C"&&s[2]>0&&!axis.test(e.layer)){
      const key=groupOf(e);
      if(!circles.has(key))circles.set(key,[]);
      circles.get(key).push(s);
      continue;
    }
    if(s[0]==="I"){
      if(e.type!=="INSERT")continue;
      const name=short(title(e)),number=attrNumber(e,name);
      if(number){
        const label=e.labels?.find(t=>t[0]==="T"&&t[4]===number&&xy(t[1]));
        mark(e,label?.[1]||p,number,"block_attribute");
      }
      const layer=e.layer+" "+name;
      if(tag?.[0]==="window"||tag?.[0]==="door"){
        const kind=tag[0]==="door"?"doors":"windows";
        const key=JSON.stringify([kind,tag.slice(2),name,s.slice(3),!!e.mirror_x]);
        if(!paired.has(key))paired.set(key,[]);
        paired.get(key).push({...base(e,p),block:name,kind,view:tag[1],
          declared_rooms:kind==="doors"?[tag[3],tag[4]]:[tag[2]],declared_width:tag[kind==="doors"?5:4]});
        if(kind==="windows"&&e.handle)windowIds.add(e.handle);
        add(components[kind],{...base(e,p),block:name,evidence:"tagged_insert"});
        continue;
      }
      const kind=door.test(layer)?"doors":windowName.test(layer)?"windows":shaft.test(layer)?"shafts":wall.test(layer)?"walls":null;
      if(openings[kind]&&!e.ancestors?.some(n=>door.test(n)||windowName.test(n)||schematic.test(n))&&
        !e.parentLayers?.some(n=>door.test(n)||windowName.test(n))){
        if(kind==="windows"&&e.handle)windowIds.add(e.handle);
        add(openings[kind],{...base(e,p),block:name,evidence:"named_insert"});
      }
      if(kind)add(components[kind],{...base(e,p),block:name,evidence:"named_insert"});
      else if(/^вент$/i.test(name)&&/узлы квартир|ниш/i.test(e.layer))add(components.shafts,
        {...base(e,p),block:name,evidence:"vent_insert_candidate"});
      continue;
    }
    if(!["V","L","A"].includes(s[0]))continue;
    if(tag!==undefined||/^CB-(?:AREA|ROOM|VOID|OPEN|CHECK)$/i.test(e.layer))continue;
    const onWall=wall.test(e.layer),onPlan=drawing.test(e.layer),onRoom=roomLayer.test(e.layer);
    if(s[0]==="V"&&windowIds.has(e.parent)&&s[1].length<=5){
      const ring=ringOf(e);
      if(ring?.length===4&&ring.every(p=>xy(p)&&!p[2]))frames.push(ring);
      continue;
    }
    if(e.ancestors?.some(n=>door.test(n)||windowName.test(n)||shaft.test(n)||schematic.test(n)))continue;
    const item={...base(e,p),evidence:"layer_geometry"};
    const kind=door.test(e.layer)?"doors":windowName.test(e.layer)?"windows":null;
    if(pageOffset==null&&s[0]==="L"&&xy(s[2])&&(onWall||kind==="doors")&&
      !schematic.test(e.layer)&&!e.parentLayers?.some(n=>door.test(n)||windowName.test(n)))wallLines.push(e);
    if(kind){
      add(components[kind],item);
      if(!e.parentLayers?.some(n=>door.test(n)||windowName.test(n))){
        const key=groupOf(e)+"\0"+e.layer.toLowerCase();
        if(!parts.has(key))parts.set(key,{kind,items:[]});
        parts.get(key).items.push(e);
      }
    }
    else if(shaft.test(e.layer))add(components.shafts,item);
    else if(onWall)add(components.walls,item);
    else if(onPlan)add(components.plan_edges,item);
    if(s[0]==="A")continue;
    if(s[0]==="V"){
      const ring=ringOf(e);
      if(ring&&!(onWall||onPlan||door.test(e.layer)||windowName.test(e.layer)||shaft.test(e.layer))){
        const shape=polygon(ring,false,spend);
        if(shape)polys.push({...shape,layer:short(e.layer),source:onRoom?"room_layer":"closed_polyline",handles:[short(e.handle)]});
      }
    }
    if((onWall||onPlan||onRoom)&&(s[0]==="L"||!s[2])){
      const pts=s[0]==="V"?s[1]:[s[1],s[2]];
      if(!spend(pts.length))continue;
      for(let j=1;j<pts.length;j++){
        const a=pts[j-1],b=pts[j];
        if(!xy(a)||!xy(b)||a[2]||b[2])continue;
        if(edges.length>=2500){truncated=true;break;}
        const u=point(a),v=point(b);
        if((u[0]===v[0])!==(u[1]===v[1]))edges.push([u,v,e.handle,onPlan]);
      }
    }
  }
  planOpenings(paired,openings);
  const tagged=typedRooms.length>0||typedLabels>0;
  for(const {kind,items} of parts.values()){
    if(kind==="doors")swingDoors(items,openings.doors,spend);
    else glazing(items,openings.windows,unit,spend,frames);
  }
  // Skip whole blocks of notes or dimensions with no area annotations.
  for(const [key,items] of labels)if(!items.some(x=>x.area))labels.delete(key);
  // An isolated numeric callout may also be a detail identifier. Preserve
  // its source and treat it as a candidate, even when perfectly centred.
  for(const [e,p,raw] of texts){
    const same=circles.get(groupOf(e))||[];
    if(!spend(same.length))break;
    if(same.some(c=>e.shape[2]>=.2*c[2]&&e.shape[2]<=1.7*c[2]&&Math.hypot(p[0]-c[1][0],p[1]-c[1][1])<=c[2]*.32)){
      mark(e,p,raw,"centred_in_circle");
    }else{
      const details=roomStack(e,labels.get(groupOf(e)),spend);
      if(details)mark(e,p,raw,"number_name_area",details);
    }
  }
  const room_marks=bucket(),room_outlines=bucket(),floor_markers=bucket();
  for(const m of levels.values())add(floor_markers,m,16);
  wallPairs(edges,unit,components.walls,spend);
  if(marks.length&&edges.length&&!truncated)faces(edges,p=>polys.push(p),spend);
  const hits=new Map(),unmarked=[],ambiguous=new Set();
  function candidate(poly){
    if(!spend(marks.length))return;
    let marker;
    for(const m of marks){
      if(poly.tagged&&!m.tagged)continue;
      if(!enclosed(poly,m.at,spend))continue;
      if(marker)return;
      marker=m;
    }
    if(truncated)return;
    if(!marker){
      if(poly.source==="room_layer"&&!poly.tagged)unmarked.push(poly);
      return;
    }
    const old=hits.get(marker);
    // A reference never replaces a visible contour. Two competing
    // references for the same marker do not establish which is current.
    if(!!marker.tagged!==!!poly.tagged||marker.inconsistent||(poly.tagged&&marker.number!==poly.key))return;
    if(poly.source==="reference_layer"||poly.tagged){
      if(ambiguous.has(marker)||(old&&!poly.tagged&&old.source!=="reference_layer"))return;
      if(old){hits.delete(marker);ambiguous.add(marker);return;}
    }
    if(!old||poly.area<old.area)hits.set(marker,poly);
  }
  for(const poly of polys){
    if(truncated)break;
    candidate(poly);
  }
  for(const [e,key] of typedRooms){
    if(truncated)break;
    const ring=!e.mirror_x&&e.shape?.[0]==="V"&&ringOf(e);
    const shape=ring&&polygon(ring,false,spend);
    if(!shape){badTags++;continue;}
    candidate({...shape,key,tagged:true,source:off.has(e.layer.toUpperCase())?"reference_layer":"room_layer",
      layer:short(e.layer),handles:[short(e.handle)]});
  }
  if(marks.length>hits.size&&off.size&&!truncated){
    const entities=doc.entities||[];
    if(entities.length>cap)truncated=true;
    for(const e of entities.slice(0,cap)){
      if(truncated)break;
      if(e.layout!=="Model"||e.hidden||e.line_z||e.elevation||e.mirror_x||e.shape?.[0]!=="V"||
          !off.has(e.layer.toUpperCase())||!referenceLayer(e.layer)||identity(e)!==undefined||
          tagged&&/^CB-(?:AREA|ROOM|VOID|OPEN|CHECK)$/i.test(e.layer))continue;
      const ring=ringOf(e),shape=ring&&polygon(ring,false,spend);
      if(shape)candidate({...shape,source:"reference_layer",layer:short(e.layer),handles:[short(e.handle)]});
    }
  }
  // A numbered circle alone may instead be an axonometric section
  // index. In a mixed drawing keep such generic marks only when a
  // separate untagged boundary confirms the interpretation.
  const selected=tagged?marks.filter(m=>m.evidence!=="centred_in_circle"||hits.has(m)):marks;
  for(const m of selected)add(room_marks,m,24);
  const area_summary={measured:0,reference_outlines:0,total_m2:null,labels_checked:0,mismatches:0,ambiguous:ambiguous.size};
  if(tagged||badTags){
    const pairedRooms=[...hits.values()].filter(p=>p.tagged).length;
    area_summary.tagged=pairedRooms;
    area_summary.unmatched_outlines=typedRooms.length-pairedRooms;
    area_summary.unmatched_labels=typedLabels-pairedRooms;
    area_summary.invalid_tags=badTags;
    area_summary.incomplete=!!(!unit||badTags||area_summary.unmatched_outlines||area_summary.unmatched_labels||truncated);
  }
  const items=[];
  let total=0,sum=0;
  function record(marker,poly){
    const show=pageOffset!=null&&total>=pageOffset&&items.length<25;
    total++;
    const tag=marker?{number:marker.number,mark:marker.handle,at:marker.at,mark_layer:marker.layer,
      evidence:marker.evidence,label:marker.label}:null;
    if(!poly){
      if(show)items.push({...tag,source:"marker_only",area_m2:null,confidence:ambiguous.has(marker)?"ambiguous":"unmeasured"});
      return;
    }
    const {source,layer,handles,low,high,area}=poly;
    const reference=source==="reference_layer";
    const m2=unit?area*unit*unit/1e6:null;
    const value={source,handles,layer,...(poly.tagged&&{tagged:true}),bounds:[...point(low),...point(high)],area_drawing_units2:area,
      outline_m2:unit?Math.round(m2*1000)/1000:null,layer_off:reference};
    let label,check="no_label";
    if(!truncated&&spend(areas.length)){
      for(const a of areas){
        if(!enclosed(poly,a.at,spend))continue;
        if(label){label=null;check="ambiguous_labels";break;}
        label=a;
      }
    }
    if(truncated){label=null;check="incomplete";}
    if(label){
      if(m2==null)check="unknown_units";
      else{
        area_summary.labels_checked++;
        // Compare with the displayed precision rather than a fixed tolerance.
        check=Math.abs(m2-label.area)<=.5*10**(-label.precision)+1e-9?"within_rounding":"mismatch";
        if(check==="mismatch")area_summary.mismatches++;
      }
    }
    if(m2!=null){sum+=m2;area_summary.measured++;}
    if(reference)area_summary.reference_outlines++;
    const confidence=check==="mismatch"?"conflicting":!marker?"unnumbered":
      check==="within_rounding"?"label_consistent":reference?"reference_only":"candidate";
    if(show)items.push({...value,...tag,confidence,area_m2:m2,label_area_m2:label?.area,area_handle:label?.handle,area_check:check});
    add(room_outlines,{...value,number:marker?.number,mark:marker?.handle,area_check:check},24);
  }
  for(const m of selected)record(m,hits.get(m));
  for(const poly of unmarked)record(null,poly);
  if(tagged&&truncated)area_summary.incomplete=true;
  if(area_summary.measured)area_summary.total_m2=Math.round(sum*1e9)/1e9;
  if(pageOffset!=null){
    const page={scope:"model_space_room_candidates",units:doc.insunits,mm_per_unit:unit,
      area_basis:areaBasis,requires_review:true,truncated,area_summary,
      marks_without_outline:selected.length-hits.size,total,items,next:null};
    while(items.length&&new TextEncoder().encode(JSON.stringify(page)).length>33000)items.pop();
    if(items.length&&pageOffset+items.length<total)page.next=pageOffset+items.length;
    return page;
  }
  let jambWork=6000000,limited=false;
  const jambSpend=n=>{if((jambWork-=n)<0){limited=true;return false;}return true;};
  if(!truncated){
    roomLinks+=doorRooms(doorInserts,flat,hits,unit,jambSpend);
    wallOpenings(wallLines,unit,hits,occupied,openings,jambSpend);
  }
  const linkErrors=doorInserts.filter(d=>d.adjacency_check==="mismatch"||d.width_check==="mismatch").length;
  if(openingOffset!=null){
    const items=openingItems.map(({kind,item})=>({kind,...item}));
    const page={scope:"model_space_opening_candidates",units:doc.insunits,mm_per_unit:unit,
      requires_review:true,truncated:truncated||limited,by_evidence:openingSources,room_links:roomLinks,
      counts:Object.fromEntries(Object.entries(openings).map(([k,b])=>[k,b.count])),
      total:openingTotal,items,next:null,conflicting_doors:linkErrors};
    while(items.length&&new TextEncoder().encode(JSON.stringify(page)).length>33000)items.pop();
    if(items.length&&openingOffset+items.length<openingTotal)page.next=openingOffset+items.length;
    return page;
  }
  const report={scope:"model_space_candidates",units:doc.insunits,mm_per_unit:unit,
    area_basis:areaBasis,
    component_basis:"insert or layer geometry evidence, not quantities",
    opening_basis:"insert, swing, glazing and supported wall return candidates. Partition gaps do not establish doors",
    opening_evidence:openingSources,room_links:roomLinks,conflicting_doors:linkErrors,
    floor_markers,room_marks,room_outlines,area_summary,marks_without_outline:selected.length-hits.size,components,openings,truncated:truncated||limited};
  // Keep the summary compact even with very long or escaped names.
  for(const group of [room_outlines,room_marks,...Object.values(components),...Object.values(openings),floor_markers]){
    if(new TextEncoder().encode(JSON.stringify(report)).length<=34000)break;
    group.samples.length=0;
    report.truncated=true;
  }
  return report;
}
export function building(doc,flat=doc.entities){return analyze(doc,flat,null);}
export function openingPage(doc,flat=doc.entities,offset=0){
  if(!Number.isSafeInteger(offset)||offset<0||offset>80000)throw new RangeError("opening offset");
  return analyze(doc,flat,null,offset);
}
export function roomPage(doc,flat=doc.entities,offset=0){
  if(!Number.isSafeInteger(offset)||offset<0||offset>80000)throw new RangeError("room offset");
  return analyze(doc,flat,offset);
}
