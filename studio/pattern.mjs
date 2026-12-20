// Repeat supported model geometry through the same typed write path as drawing.
// Each INSERT remains a reference to its original local definition.
import {addition,creation,insertable} from "./additions.mjs";
import {destination,xy} from "./edits.mjs";
import {number} from "./sketch.mjs";
import {prepare,Viewer} from "./canvas.mjs";

export const patternMessages={
  ru:{repeatModel:"Массив в модели",repeatRow:"Вдоль вектора",repeatCopies:"Добавить копий",
    repeatStep:"Шаг",repeatPlaces:"Всего позиций",repeatNew:"Новых объектов",repeatOccupied:"Совпадений на том же слое",
    repeatInfo:"Оранжевым показан выбор, зелёным показаны копии. Копируется геометрия. Оформление берётся со слоя. Блоки остаются вставками.",
    repeatLimits:"Превышен остаток операций или вершин. Сохраните копию или уменьшите массив.",
    repeatInvalid:"Проверьте число позиций, шаг и угол. Нужна хотя бы одна новая позиция.",
    repeatBlocked:"Нужна простая геометрия в плоскости XY или статический блок без атрибутов.",
    repeatCenter:"Центр",repeatOriginal:"Включая исходную позицию",repeatFit:"Показать весь массив"},
  en:{repeatModel:"Array in model",repeatRow:"Along a vector",repeatCopies:"Copies to add",
    repeatStep:"Spacing",repeatPlaces:"Total positions",repeatNew:"New objects",repeatOccupied:"Duplicates on the same layer",
    repeatInfo:"Orange is the original selection, green shows new geometry. Copies use layer properties. Blocks remain references.",
    repeatLimits:"Not enough operations or vertices left. Save a copy or create fewer items.",
    repeatInvalid:"Check counts, spacing and angle. At least one new position is required.",
    repeatBlocked:"Choose simple geometry in the XY plane or a static block without attributes.",
    repeatCenter:"Centre",repeatOriginal:"Includes the original position",repeatFit:"Fit array"}
};

const angle=a=>(a%360+360)%360;
const near=n=>Math.abs(n)<1e-12?0:n;
const positiveInt=n=>Number.isSafeInteger(n)&&n>=1;
const size=ops=>ops.reduce((n,op)=>n+(op.op==="polyline"?op.points.length:1),0);
const repeatable=new Set(["LINE","LWPOLYLINE","CIRCLE","ARC","INSERT"]);

export function canRepeat(doc,rows){
  if(!doc?.additions?.model||!rows.length||rows.length>256)return false;
  const layers=new Set(doc.layers.filter(destination).map(l=>l.name));
  return rows.every(e=>{
    if(!repeatable.has(e.type)||!layers.has(e.layer)||e.layout!=="Model"||!e.move_anchor||!e.shape||
       e.hidden||e.line_z||e.mirror_x||e.thickness||e.elevation||e.constant_width||e.vertex_widths)return false;
    if(e.type==="LWPOLYLINE")return e.shape[1].length<=1024&&!e.shape[1].some(p=>p[2]);
    if(e.type==="INSERT")return !e.attributes?.length&&e.scale?.length===3&&e.scale[0]>0&&
      e.scale.every(n=>n===e.scale[0])&&doc.blocks.some(b=>b.name===e.block&&insertable(b));
    return true;
  });
}

// Compare like geometry on the same layer, independent of line direction
// and of the first vertex of a closed linear polyline.
function key(op){
  const pt=p=>p.map(x=>Math.round(x*1e7)).join(",");
  const edge=(a,b)=>a<b?a+";"+b:b+";"+a;
  const base=[op.op,op.layer];
  switch(op.op){
    case "line":base.push(edge(pt(op.start),pt(op.end)));break;
    case "polyline":{
      const v=op.points.map(pt);
      if(op.closed)v.push(v[0]);
      base.push(op.closed,v.slice(1).map((p,i)=>edge(v[i],p)).sort());break;
    }
    case "circle":base.push(pt(op.center),op.radius);break;
    case "arc":base.push(pt(op.center),op.radius,pt([op.start_degrees,op.end_degrees]));break;
    case "insert":base.push(pt(op.at),op.block,op.factor,pt([op.degrees]));break;
  }
  return JSON.stringify(base);
}
export function occupied(doc,rows){
  const targets=new Set(rows.map(e=>JSON.stringify([e.type,e.layer]))),seen=new Set();
  for(const e of doc.entities){
    if(e.layout!=="Model"||!targets.has(JSON.stringify([e.type,e.layer]))||!e.shape||e.mirror_x||
       e.elevation||e.line_z||e.thickness||e.attributes?.length||e.constant_width||e.vertex_widths)continue;
    if(e.type==="LWPOLYLINE"&&(e.shape[1].length>1024||e.shape[1].some(p=>p[2])))continue;
    if(e.type==="INSERT"&&!e.scale?.every(n=>n===e.scale[0]))continue;
    seen.add(key(creation(e)));
  }
  return seen;
}
function transform(op,point,delta){
  const out={...op};
  for(const k of ["start","end","center","at"])if(op[k])out[k]=point(op[k]);
  if(op.points)out.points=op.points.map(point);
  for(const k of ["degrees","start_degrees","end_degrees"])if(k in op)out[k]=angle(op[k]+delta);
  return out;
}

// A group rotates as a rigid body. With rotation disabled, translate
// the whole group by the orbit of its common reference point.
export function makePattern(doc,rows,opts,base,prior=[]){
  if(!canRepeat(doc,rows))throw Error("repeatBlocked");
  const {mode,n,cols,rows:ny,dx,dy,center,sweep,turn}=opts,grid=mode==="rectArray",polar=mode==="polarArray";
  const count=grid?cols*ny:polar?n:n+1;
  if(!positiveInt(count)||count<2||
    (!grid&&!polar&&(mode!=="row"||!positiveInt(n)))||
    (grid&&(!positiveInt(cols)||!positiveInt(ny)||(cols>1&&!dx)||(ny>1&&!dy)))||
    (!polar&&(!xy([dx,dy])||(!dx&&!dy)))||
    (polar&&(!xy(center)||!xy(base)||!Number.isFinite(sweep)||Math.abs(sweep)<1e-7||Math.abs(sweep)>360)))
    throw Error("repeatInvalid");
  const source=rows.map(creation);
  if((count-1)*source.length+prior.length>256||(count-1)*size(source)+size(prior.filter(op=>!op.handle))>8192)
    throw Error("repeatLimits");
  const seen=new Set(source.map(key)),out=[];
  for(let i=1;i<count;i++){
    let map,deg=0;
    if(polar){
      const theta=sweep*i/(Math.abs(sweep)===360?count:count-1);
      const c=near(Math.cos(theta*Math.PI/180)),s=near(Math.sin(theta*Math.PI/180));
      const orbit=([x,y])=>[center[0]+(x-center[0])*c-(y-center[1])*s,center[1]+(x-center[0])*s+(y-center[1])*c];
      if(turn){map=orbit;deg=theta;}
      else{
        const q=orbit(base);
        map=([x,y])=>[x+(q[0]-base[0]),y+(q[1]-base[1])];
      }
    }else{
      const a=dx*(grid?i%cols:i),b=dy*(grid?Math.floor(i/cols):i);
      map=([x,y])=>[x+a,y+b];
    }
    for(const src of source){
      const op=transform(src,map,deg),k=key(op);
      if(seen.has(k))throw Error("arrayOverlap");
      seen.add(k);
      out.push(addition(doc,op));
    }
  }
  return out;
}

export function attachPattern({$,t,unit,element,main,active,record,operations}){
  const box=$("repeatBox"),tool=$("repeatKind"),inputs=$("repeatSettings"),ok=$("repeatApply"),status=$("repeatStatus");
  let view,doc,rows,base,step,fields,timer,existing,pivot;
  function overlay(c){
    if(!pivot)return;
    const [x,y]=view.screen(pivot),radius=Math.hypot(pivot[0]-base[0],pivot[1]-base[1])*view.zoom;
    c.save();c.lineWidth=1;c.strokeStyle="#bfdaed";c.beginPath();
    c.moveTo(x-6,y);c.lineTo(x+6,y);c.moveTo(x,y-6);c.lineTo(x,y+6);c.stroke();
    if(radius>1&&radius<1e6){
      c.strokeStyle="#b6dafe77";c.setLineDash([5,6]);c.beginPath();c.arc(x,y,radius,0,Math.PI*2);c.stroke();
    }
    c.restore();
  }
  function preview(copies,duplicates=new Set(),center=null){
    const scene=prepare({layers:doc.layers,blocks:doc.blocks,entities:[...rows,...copies]},"Model");
    const old=new Set(rows);
    for(const it of scene.shapes) {
      it.dash=old.has(it.entity);it.color=it.dash?"#f9b873":duplicates.has(it.entity)?"#ff8c80":"#64f0c2";
    }
    // Keep a subdued view of the existing geometry behind proposed
    // copies, without extending the preview to the full drawing.
    const background=[];
    for(const it of main.scene.shapes){
      if(!it.p||it.label||it.fill||it.pattern||old.has(it.entity)||!main.visible(it))continue;
      const [x,y,x2,y2]=it.bounds,[a,b,u,v]=scene.bounds;
      if(x>u||x2<a||y>v||y2<b)continue;
      background.push({...it,color:"#415467"});
      if(background.length===1200)break;
    }
    scene.shapes=background.concat(scene.shapes);
    pivot=center;
    view.load(scene);
  }
  function update(apply=false){
    clearTimeout(timer);
    try{
      const opts={mode:tool.value};
      for(const [k,e] of Object.entries(fields))
        opts[k]=e.type==="checkbox"?e.checked:number(e.value.trim().replace(",","."));
      if(tool.value==="polarArray")opts.center=[opts.cx,opts.cy];
      const result=makePattern(doc,rows,opts,base,operations());
      const duplicates=new Set(result.filter(e=>existing.has(key(creation(e)))));
      if(!apply)preview(result,duplicates,opts.center);
      if(duplicates.size){
        status.classList.add("bad");status.textContent=t("repeatOccupied")+" · "+duplicates.size;
        ok.disabled=true;return;
      }
      status.classList.remove("bad");status.textContent=t("repeatNew")+" · "+result.length;
      ok.disabled=false;
      if(apply){
        if(doc!==active()||!record(result))throw Error("repeatLimits");
        box.close();main.fit();
      }
    }catch(error){
      if(!apply)preview([]);
      ok.disabled=true;status.classList.add("bad");
      status.textContent=t(["repeatLimits","arrayOverlap","repeatBlocked","badNumber"].includes(error.message)?error.message:"repeatInvalid");
    }
  }
  function controls(){
    inputs.replaceChildren();fields={};
    const type=tool.value;
    function field(k,name,value,wide=false){
      const label=element("label",name),input=element("input");
      fields[k]=input;input.id="repeat-"+k;label.htmlFor=input.id;
      if(typeof value==="boolean"){
        input.type="checkbox";input.checked=value;label.className="toggle";label.prepend(input);
      }else{
        input.value=value;input.maxLength=80;input.spellcheck=false;input.inputMode="decimal";
        if(wide)label.className="span";label.append(input);
      }
      inputs.append(label);
    }
    const units=" ("+unit(doc.insunits)+")";
    if(type==="row")field("n",t("repeatCopies"),1,true);
    if(type==="rectArray"){
      field("cols",t("skFields").cols,2);field("rows",t("skFields").rows,2);
    }
    if(type==="polarArray"){
      const mid=main.scene.bounds;
      const center=base.map((v,i)=>Math.round((mid[i]+mid[i+2])*5e5)/1e6);
      const clearance=1.5*Math.max(...step);
      if(Math.hypot(center[0]-base[0],center[1]-base[1])<clearance){
        center[0]=Math.round((base[0]-clearance)*1e6)/1e6;center[1]=Math.round(base[1]*1e6)/1e6;
      }
      field("cx",t("repeatCenter")+" X"+units,center[0]);field("cy",t("repeatCenter")+" Y"+units,center[1]);
      field("n",t("repeatPlaces"),4);field("sweep",t("skFields").sweep,360);field("turn",t("skFields").turn,true);
    }else{
      field("dx",t("repeatStep")+" X"+units,step[0]);
      field("dy",t("repeatStep")+" Y"+units,type==="row"?0:step[1]);
    }
    $("repeatHelp").textContent=type==="row"?"":(type==="polarArray"?t("repeatOriginal")+". ":"")+t("skHints")[type];
    update();
  }
  inputs.oninput=()=>{clearTimeout(timer);ok.disabled=true;timer=setTimeout(()=>update(),70);};
  tool.onchange=controls;
  $("repeatFit").onclick=()=>view.fit();
  $("repeatForm").onsubmit=e=>{e.preventDefault();update(true);};
  box.addEventListener("close",()=>{
    // The browser may deliver the close event after a keyboard reopen.
    if(box.open)return;
    clearTimeout(timer);fields=rows=doc=existing=pivot=null;inputs.replaceChildren();
    view.load(prepare({layers:[],blocks:[],entities:[]},"Model"));
  });
  return items=>{
    doc=active();if(!canRepeat(doc,items))return;
    rows=items;existing=occupied(doc,rows);
    tool.replaceChildren(new Option(t("repeatRow"),"row"),...["rectArray","polarArray"].map(k=>new Option(t("skOps")[k],k)));
    const bounds=prepare({layers:doc.layers,blocks:doc.blocks,entities:rows},"Model").bounds;
    base=rows.length===1&&["CIRCLE","ARC","INSERT"].includes(rows[0].type)?rows[0].point.slice(0,2):
      [0,1].map(i=>(bounds[i]+bounds[i+2])/2);
    step=[0,1].map(i=>Math.max(1,Math.ceil(1.25*(bounds[i+2]-bounds[i]))));
    box.showModal();
    if(!view){view=new Viewer($("repeatView"),{scale(){},move(){},pick(){},compact:true,overlay});view.setTool("pan");view.grid=false;}
    view.resize();controls();tool.focus({preventScroll:true});
  };
}
