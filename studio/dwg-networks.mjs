// Read-only evidence from a flattened DWG. A symbol touching a line in plan
// does not prove a port connection. Crossing interiors are never joined.
const scale=new Map([[1,25.4],[2,304.8],[4,1],[5,10],[6,1000],[10,914.4]]);
const clean=s=>String(s??"").slice(0,160).toLowerCase().replace(/ё/g,"е").replace(/[_./\\\s-]+/g," ").trim();
const short=s=>String(s??"").slice(0,48);
const pos=p=>Array.isArray(p)&&Number.isFinite(p[0])&&Number.isFinite(p[1]);
const dist=(a,b)=>Math.hypot(a[0]-b[0],a[1]-b[1]);
const dot=(x,y,u,v)=>x*u+y*v;
const point=(p,t)=>[p[0],p[1]].map(n=>Number(n.toFixed(t)));
const count=(obj,key)=>{obj[key]=(obj[key]||0)+1;};
const excluded=/(?:аксоном|(?:^| )акс(?: |$)|фрагмент|схем|сборочн|заготов|легенд|обознач|таблиц|выноск|надпис|текст|размер|границ|сечени|оформлен|штамп|подписи|контур|(?:^| )(?:legend|callout|text|dim|anno|tag|note|leader|detail|symbol|sheet|schematic|axon|diagram)s?(?: |$))/;
const riser=/(?:^| )(?:стояк|riser|ст[ .-]?(?:[вкбт]\d+|\d+))(?:\d+| |$)/;
function service(s){
  if(/отопл|радиатор|(?:^| )(?:со|ов от|[тt][12]|heating|hws|hwr|htg)(?: |$)/.test(s))return "heating";
  if(/канализ|(?:^| )(?:[кk]\d+|sewer|drain|sanitary|waste)(?: |$)/.test(s))return "sewer";
  if(/хвс|холодн.*вод|(?:^| )(?:[вb]\d+|cw|dcw|cold water)(?: |$)/.test(s))return "cold_water";
  if(/гвс|горяч.*вод|(?:^| )(?:[тt][34]|dhw|hot water)(?: |$)/.test(s))return "hot_water";
  if(/водопров|водоснаб|водомер|(?:^| )(?:water|ws)(?: |$)/.test(s))return "water";
  if(/вент|воздуховод|вытяж|(?:^| )(?:ве\d*|ов|[пв]\d+|hvac|ducts?|vent|air duct)(?: |$)/.test(s))return "ventilation";
  if(/сантех|(?:^| )(?:вк|plumbing|plmb)(?: |$)/.test(s))return "plumbing";
}
function symbol(name,layer){
  const system=service(layer)||service(name);
  if(riser.test(name)||riser.test(layer))return [system||"unknown","riser"];
  if(/радиатор|radiator|конвектор/.test(name))return ["heating","radiator"];
  if(/коллектор|manifold/.test(name+" "+layer))return [system||"unknown","manifold"];
  if(/водомер|счетчик|water meter/.test(name))return [system||"water","meter"];
  if(/задвиж|вентиль|shutoff|gate valve/.test(name))return [system||"unknown","valve"];
  if(/насос|pump/.test(name))return [system||"unknown","pump"];
  if(/унитаз|умывальник|раковин|ванна|мойка|sink|bathtub|toilet|посудомоеч|(?:^| )трап(?: |$)/.test(name))return ["plumbing","fixture"];
  if(/решетк|grille|диффузор|diffuser/.test(name))return ["ventilation","air_terminal"];
  if(/вентилятор|(?:^| )fan(?: |$)/.test(name))return ["ventilation","fan"];
  if(/вентшахт|шахта вент|vent shaft/.test(name))return ["ventilation","shaft"];
  if(!system)return;
  if(/тройник|(?:^| )tee(?: |$)/.test(name))return [system,"tee"];
  if(/поворот|отвод|elbow|bend/.test(name))return [system,"elbow"];
  if(/перехо[дж]|reducer|transition/.test(name))return [system,"transition"];
  if(/клапан|valve|damper/.test(name))return [system,"valve"];
  // A short name such as "вент" alone does not distinguish a fan from a shaft.
  if(name==="вент"||name==="vent")return ["ventilation","vent_symbol"];
}
function lineService(s){
  if(excluded.test(s)||/стен|план|узлы|арматур|оборуд|прибор|штрих|ниши|тройник|фитинг|решетк|коллектор|границ|defpoints|insulation|fitting/.test(s))return;
  const system=service(s);
  if(!system||system==="plumbing"&&!/труб|pipe/.test(s))return;
  const id=s.match(/(?:^| )([вкпт]\d+|ве\d+)(?: |$)/)?.[1];
  if(system==="ventilation"&&!/ос[ьи]|center|axis|трасс|duct|воздуховод|(?:^| )line/.test(s))return;
  const role=/обрат|return|(?:^| )(?:т2|hwr)(?: |$)/.test(s)?"return":
    /подач|supply|(?:^| )(?:т1|hws)(?: |$)/.test(s)?"supply":id||"unspecified";
  return [system,role];
}
function projection(p,a,b){
  const x=b[0]-a[0],y=b[1]-a[1],t=Math.min(1,Math.max(0,dot(p[0]-a[0],p[1]-a[1],x,y)/(x*x+y*y||1)));
  return [a[0]+x*t,a[1]+y*t];
}
function components(n){
  const root=Array.from({length:n},(_,i)=>i);
  const find=i=>{while(root[i]!==i)i=root[i]=root[root[i]];return i;};
  return {join(i,j){root[find(i)]=find(j);},size:()=>new Set(root.map((_,i)=>find(i))).size};
}

// Only straight non-elevated LINE and open polyline strokes contribute to
// topology. In a polyline the third vertex field is the bulge, not Z.
function geometry(e,outline=false){
  const s=e.shape;
  if(!s||e.line_z||e.elevation)return;
  if(s[0]==="L"&&pos(s[1])&&pos(s[2]))return [s[1],s[2]];
  if(s[0]==="V"&&(!s[2]||outline)&&s[1]?.length<=4096&&s[1].length>=2&&s[1].every(p=>pos(p)&&!p[2]))
    return s[2]?[...s[1],s[1][0]]:s[1];
}

export function networks(doc,flat){
  const mm=scale.get(doc.insunits),gap=mm?5/mm:0,eps=mm?1e-3/mm:1e-7;
  const hidden=new Set((doc.layers||[]).filter(l=>l.off||l.plot===false).map(l=>l.name));
  const bins=new Map(),types=new Map(),equipment=new Map(),routes=new Map();
  const issues=[],counts={},examples=[],labels=[],pairs=[];
  let budget=1800000,truncated=false,segments=0,symbolStrokes=0,ignored=0,skipped=0,markCount=0;
  const take=()=>{if(--budget>=0)return true;truncated=true;return false;};
  const problem=(kind,system,a,b,p,q)=>{
    count(counts,kind);
    if(issues.length<20)issues.push({kind,system,handles:b?[short(a),short(b)]:[short(a)],at:point(p,7),
      ...(q?{other:point(q,7),gap_mm:Number((dist(p,q)*mm).toFixed(4))}:{})});
  };
  for(let i=0;i<flat.length;i++){
    if(i>=100000){truncated=true;break;}
    const e=flat[i],s=e.shape;
    if(e.layout!=="Model"||e.hidden||hidden.has(e.layer))continue;
    const layer=clean(e.layer),parent=equipment.get(e.parent),name=clean(e.block||(s?.[0]==="I"?s[1]:""));
    // Keep component graphics as contact evidence only, never as route length.
    if(parent){
      const pts=geometry(e,true);
      if(pts)for(let k=1;k<pts.length;k++){
        if(++symbolStrokes>30000){truncated=true;break;}
        parent.lines.push([pts[k-1],pts[k]]);
      }
      continue;
    }
    if(e.ancestors?.some(a=>excluded.test(clean(a)))||e.parentLayers?.some(a=>excluded.test(clean(a)))){ignored++;continue;}
    if((e.type==="TEXT"||e.type==="MTEXT")&&pos(s?.[1])){
      const text=String(e.text||s[4]||"").slice(0,120),normalized=clean(text);
      const isRiser=riser.test(normalized);
      if(isRiser||/^(?:ве|в|п|к|т) ?\d{1,4}(?: \d{1,4})?$/.test(normalized)){
        markCount++;
        if(labels.length<16)labels.push({kind:isRiser?"riser_note":"system_mark",
          text:short(text),handle:short(e.handle),at:point(s[1],4)});
      }
      continue;
    }
    if(excluded.test(layer)){ignored++;continue;}
    if(e.type==="INSERT"&&pos(s?.[2])){
      if(excluded.test(name)&&!/счетчик|meter|коллект|контур/.test(name)){ignored++;continue;}
      const attr=(e.attributes||[]).slice(0,6).map(a=>clean(a.text)).join(" ");
      const match=symbol(name,layer)||attr&&symbol(attr,layer);
      if(!match)continue;
      const [system,kind]=match,key=system+"/"+kind;
      if(!types.has(key))types.set(key,{system,kind,count:0,examples:[]});
      const t=types.get(key);
      t.count++;
      if(t.examples.length<2)t.examples.push({handle:short(e.handle),at:point(s[2],4),name:short(e.block||s[1]),layer:short(e.layer)});
      const outlets=kind==="manifold"?name.match(/(?:^| )(\d{1,3}) (?:контур|circuits?|ports?)/):null;
      equipment.set(e.handle,{system,kind,at:s[2],lines:[],id:e.handle,outlets:outlets?Number(outlets[1]):null});
      continue;
    }
    if(e.type!=="LINE"&&e.type!=="LWPOLYLINE"&&e.type!=="POLYLINE"&&e.type!=="ARC"&&e.type!=="SPLINE")continue;
    const match=lineService(layer);
    if(!match)continue;
    const pts=geometry(e);
    if(!pts){skipped++;continue;}
    const [system,role]=match,key=system+"/"+role;
    if(!bins.has(key)){
      if(bins.size>=32){truncated=true;continue;}
      bins.set(key,{system,role,strokes:[],layers:new Set(),ids:new Set()});
    }
    const bin=bins.get(key);
    for(let k=1;k<pts.length;k++){
      if(++segments>16000){truncated=true;break;}
      const a=pts[k-1],b=pts[k],length=dist(a,b);
      if(length<=eps){problem("zero_length",system,e.handle,null,a);continue;}
      if(!Number.isFinite(length)){skipped++;continue;}
      bin.layers.add(e.layer);bin.ids.add(e.handle);routes.set(e.handle,key);
      bin.strokes.push({id:e.handle,a,b,length,x:Math.min(a[0],b[0]),end:Math.max(a[0],b[0]),links:[false,false],symbols:[null,null]});
    }
    if(segments>16000)break;
  }
  const graphs=[],terminals=new Map();
  for(const {system,role,strokes,ids,layers} of bins.values()){
    const graph=components(strokes.length),withSymbols=components(strokes.length);
    const candidateGaps=[],touches=new Map();
    strokes.sort((s,t)=>s.x-t.x);
    let length=0,complete=true,loose=0;
    outer:for(const [i,s] of strokes.entries()){
      length+=s.length;
      for(let j=i+1;j<strokes.length&&strokes[j].x<=s.end+gap+eps;j++){
        if(!take()){complete=false;break outer;}
        const t=strokes[j];
        if(Math.max(s.a[1],s.b[1])+gap+eps<Math.min(t.a[1],t.b[1])||Math.max(t.a[1],t.b[1])+gap+eps<Math.min(s.a[1],s.b[1]))continue;
        if((dist(s.a,t.a)<=eps&&dist(s.b,t.b)<=eps)||(dist(s.a,t.b)<=eps&&dist(s.b,t.a)<=eps))
          problem("coincident_segment",system,s.id,t.id,s.a);
        for(const [u,v] of [[s,t],[t,s]])for(const [k,p] of [u.a,u.b].entries()){
          const q=projection(p,v.a,v.b),d=dist(p,q);
          if(d<=eps){
            u.links[k]=true;
            graph.join(i,j);withSymbols.join(i,j);
          }else if(d<=gap&&u.id!==v.id){
            const prev=k?u.a:u.b;
            if(dot(q[0]-p[0],q[1]-p[1],p[0]-prev[0],p[1]-prev[1])>.98*d*u.length){
              if(candidateGaps.length<4096)candidateGaps.push({u,v,k,p,q});
              else truncated=true;
            }
          }
        }
      }
    }
    const byKind={};
    // Geometry at a symbol can indicate a fitting, but never a hydraulic
    // connection. Keep the two component counts separate in the report.
    contacts:for(const [i,s] of strokes.entries())for(const [k,p] of [s.a,s.b].entries()){
      let nearest=null,best=mm?1/mm:eps;
      for(const obj of equipment.values()){
        if(!take()){complete=false;break contacts;}
        if(obj.system!==system)continue;
        if(dist(p,obj.at)<=best){nearest=obj;best=dist(p,obj.at);}
        for(const [a,b] of obj.lines){
          if(!take()){complete=false;break contacts;}
          const d=dist(p,projection(p,a,b));
          if(d<best){nearest=obj;best=d;}
        }
      }
      if(nearest){
        s.symbols[k]=nearest.id;
        if(system==="heating"&&(nearest.kind==="radiator"||nearest.kind==="manifold")){
          if(!terminals.has(s.id))terminals.set(s.id,new Set());
          terminals.get(s.id).add(nearest.id);
        }
        count(byKind,nearest.kind);
        if(touches.has(nearest.id))withSymbols.join(i,touches.get(nearest.id));
        touches.set(nearest.id,i);
      }else if(!s.links[k]){
        loose++;
        if(examples.length<8)examples.push({system,role,handle:short(s.id),at:point(p,6)});
      }
    }
    if(complete){
      const emitted=new Set();
      for(const {u,v,k,p,q} of candidateGaps){
        if(u.links[k]||u.symbols[k])continue;
        const partner=dist(v.a,q)<=eps?0:dist(v.b,q)<=eps?1:-1;
        if(partner>=0&&(v.symbols[partner]||v.links[partner]))continue;
        const key=[p.slice(0,2).join(","),q.slice(0,2).join(",")].sort().join("/");
        if(!emitted.has(key)){problem("possible_gap",system,u.id,v.id,p,q);emitted.add(key);}
      }
    }
    graphs.push({system,role,layers:[...layers].slice(0,3).map(short),entities:ids.size,straight_segments:strokes.length,
      ...(complete?{projected_length:Number(length.toFixed(5)),components_xy:graph.size(),components_via_symbol_hints:withSymbols.size(),
        contacts:byKind,unmatched_ends:loose}:{incomplete:true})});
  }
  let grouped=0,matched=0;
  const outletCounts=new Map();
  for(const group of doc.groups||[]){
    if(!take())break;
    if(group.members?.length!==2)continue;
    const [a,b]=group.members;
    if([routes.get(a),routes.get(b)].sort().join(",")==="heating/return,heating/supply"){
      grouped++;
      const supply=terminals.get(a),back=terminals.get(b);
      if(supply?.size===2&&back?.size===2&&[...supply].every(id=>back.has(id))){
        const [manifold,radiator]=[...supply].map(id=>equipment.get(id)).sort((u,v)=>u.kind.localeCompare(v.kind));
        if(manifold.kind==="manifold"&&radiator.kind==="radiator"){
          matched++;
          outletCounts.set(manifold.id,1+(outletCounts.get(manifold.id)||0));
        }
      }
      if(pairs.length<4)pairs.push({name:short(group.name),handles:[short(a),short(b)]});
    }
  }
  const manifolds=[...outletCounts].slice(0,12).map(([id,paired])=>({handle:short(id),paired,marked:equipment.get(id).outlets}));
  const result={scope:"model_xy_straight_strokes",insunits:doc.insunits,mm_per_unit:mm||null,
    gap_threshold_mm:mm?5:null,contact_tolerance_mm:mm?1:null,
    topology:"projected_contacts_only_no_interior_crossings",requires_review:true,truncated,
    equipment:[...types.values()],mark_count:markCount,marks:labels,graphs,
    heating_pairs:{groups:grouped,same_terminal_hints:matched,manifolds,examples:pairs},
    findings:counts,examples:issues,unmatched_examples:examples,omitted_curves_or_nonplanar:skipped,excluded_annotations_or_schematics:ignored};
  // Cap even pathological Unicode handles, layers and block names.
  const bytes=()=>new TextEncoder().encode(JSON.stringify(result)).length;
  if(bytes()>29000){
    result.truncated=true;
    for(const entry of result.equipment)entry.examples=[];
    for(const entry of result.graphs)entry.layers=[];
    result.marks=[];result.examples.length=Math.min(6,result.examples.length);
    result.unmatched_examples=[];result.heating_pairs.examples=[];
  }
  return result;
}
