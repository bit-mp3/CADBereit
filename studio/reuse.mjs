// Make a new drawing from explicitly selected 2D geometry. The original
// file, its metadata and unsupported objects are never rewritten here.
import {segment,placement,autoScale,source,readSketch,label} from "./sketch.mjs";
import {roundPart} from "./construction.mjs";
import {extractSymbols,mmPerUnit} from "./symbols.mjs";

export const reuseMessages={
  ru:{
    reuse:"Скопировать в эскиз",reuseTitle:"Новый эскиз из модели",reuseScope:"Что взять",reuseUnits:"Единицы исходника",
    reuseSelected:"Выделение",reuseAll:"Вся модель",reuseShow:"Видимые слои",reuseLayer:"Слой",reuseTaken:"Принято объектов",
    reuseCount:"Элементов в эскизе",reuseSkip:"Пропущено",reuseSplit:"Разобрано на отрезки и дуги",
    reuseNote:"Отдельная копия XY в мм. Слои сводятся к контуру и осям. Обычные надписи и размеры X/Y оформляются заново. Штриховки и вставки с атрибутами пропускаются. Цвета, стили и связи не переносятся.",
    reuseEmpty:"В выборке нет подходящей геометрии",reuseOpen:"Открыть эскиз",reuseLimit:"Слишком большая выборка. Выберите один слой или часть объектов.",
    reuseHead:"Деталь",reuseDropped:"Типы пропущенных объектов"
  },
  en:{
    reuse:"Copy to sketch",reuseTitle:"New sketch from model",reuseScope:"Source",reuseUnits:"Source units",
    reuseSelected:"Selection",reuseAll:"Entire model",reuseShow:"Visible layers",reuseLayer:"Layer",reuseTaken:"Accepted objects",
    reuseCount:"Sketch items",reuseSkip:"Skipped",reuseSplit:"Split into lines and arcs",
    reuseNote:"Separate XY copy in mm. Layers map to outline and axes. Plain text and X/Y dimensions are restyled. Hatches and attributed blocks are skipped. Colours, styles and relationships do not transfer.",
    reuseEmpty:"No compatible geometry in this selection",reuseOpen:"Open sketch",reuseLimit:"Selection too large. Choose a layer or a smaller selection.",
    reuseHead:"Detail",reuseDropped:"Skipped object types"
  }
};

function polyline(s,convert,layer){
  const vertices=s[1],closed=s[2];
  if(vertices.length<2||vertices.length>512)throw Error("unsupported");
  const points=vertices.map(convert);
  if(!vertices.some(q=>q[2])&&points.length<=480)
    return [segment(closed?"polygon":"polyline",points,layer)];
  const out=[];
  for(let i=0;i<points.length-(closed?0:1);i++){
    const [x,y]=points[i],q=points[(i+1)%points.length],b=vertices[i][2]||0;
    if(!b){out.push(segment("line",[points[i],q],layer));continue;}
    const dx=q[0]-x,dy=q[1]-y,f=(1-b*b)/(4*b),cx=x+dx/2-dy*f,cy=y+dy/2+dx*f;
    const a=180/Math.PI*Math.atan2(y-cy,x-cx),end=a+720/Math.PI*Math.atan(b);
    out.push(roundPart([cx,cy],Math.hypot(x-cx,y-cy),layer,Math.min(a,end),Math.max(a,end)));
  }
  return out;
}

// A custom AP sketch writes two hidden identifiers on each placement.
// Only recognize our exact pair with matching XDATA. Do not silently drop
// a user's extra attributes (including invisible ones) or any displayed tag.
function sketchReference(e){
  if(e.role!=="reference"||e.attributes?.length!==2||e.labels?.length)return null;
  const key=e.attributes.find(a=>a.tag==="BLOCK")?.text;
  const part=e.attributes.find(a=>a.tag==="PART")?.text;
  const match=/^part\d+_([A-Za-zА-Яа-яЁё0-9_]{1,30})$/.exec(key);
  if(!match||part!=="KEY_"+key||!e.sources?.includes(key)||!e.block?.startsWith("AP_"+part+"_"))return null;
  return match[1];
}

export function copyGeometry(doc,rows,units=doc.insunits){
  const factor=mmPerUnit(units);
  const point=([x,y])=>[x*factor,y*factor];
  const layers=new Map(doc.layers.map(l=>[l.name,l]));
  let defs=null,accepted=0,split=0;
  const items=[],skipped=new Map(),notes=[];
  function convert(e){
    if(e.layout!=="Model"||e.mirror_x||e.hidden||e.layer.includes("|"))return [];
    if(e.type==="DIMENSION"){
      const dim=e.linear_dimension;
      if(!dim||!["x","y"].includes(dim.axis))return [];
      return [segment(dim.axis==="x"?"dimX":"dimY",[dim.a,dim.b,dim.base].map(point))];
    }
    const s=e.shape;
    if(!s)return [];
    const lineType=!e.line_type||/^bylayer$/i.test(e.line_type)?layers.get(e.layer)?.line_type:e.line_type;
    const layer=/CENTER|CHAIN|ОСЕВ/i.test(lineType||"")?"grid":"outline";
    switch(e.type){
      case "TEXT":{
        const [kind,[x,y],height,angle,text,h,v]=s;
        if(kind!=="T"||!Number.isFinite(e.text_width)||!(height>0)||![0,1,2].includes(h)||![0,1,2,3].includes(v))return [];
        const dx=(1-h)*e.text_width/2,dy=(v===0?1:2-v)*height/2;
        const a=angle*Math.PI/180,u=Math.cos(a),w=Math.sin(a);
        const item=label(point([x+dx*u-dy*w,y+dx*w+dy*u]),text,3.5,angle);
        notes.push([items.length,height*factor]);
        return [item];
      }
      case "LINE":return [segment("line",[point(s[1]),point(s[2])],layer)];
      case "CIRCLE":return [roundPart(point(s[1]),s[2]*factor,layer)];
      case "ARC":return [roundPart(point(s[1]),s[2]*factor,layer,s[3],s[3]+s[4])];
      case "LWPOLYLINE":case "POLYLINE":return polyline(s,point,layer);
      case "INSERT":{
        if(s[0]!=="I"||s[3]!==1||s[4]!==1||e.labels?.length)return [];
        const tag=sketchReference(e);
        if(e.attributes?.length&&!tag)return [];
        if(!defs)defs=new Map(extractSymbols(doc,units).symbols.map(b=>[b.name.toUpperCase(),b]));
        const def=defs.get(s[1].toUpperCase());
        return def?[placement(tag?{...def,tag,name:tag}:def,point(s[2]),s[5])]:[];
      }
      default:return [];
    }
  }
  for(const row of rows){
    let parts;
    try{parts=convert(row);}catch{parts=[];}
    if(!parts.length){skipped.set(row.type,(skipped.get(row.type)||0)+1);continue;}
    if(items.length+parts.length>512)throw Error("reuseLimit");
    items.push(...parts);accepted++;
    if(parts.length>1)split++;
  }
  // Match model text height at the initial scale when possible. The AP
  // language bounds printed height to 1.5..20 mm at every scale.
  const scale=autoScale(items);
  if(scale)for(const [index,height] of notes){
    const item=items[index];
    items[index]=label(item.points[0],item.text,Math.min(20,Math.max(1.5,height/scale)),item.rotation);
  }
  return {accepted,items,skipped,split};
}

export function attachReuse({$,t,element,list,post,view,lang,openSketch}){
  const box=$("reuseBox"),scope=$("reuseScope"),units=$("reuseUnits"),open=$("reuseOpen"),status=$("reuseError");
  let choices=[],code=null,reading=false;
  function reset(){
    code=null;open.disabled=true;status.hidden=true;
    $("reuseStats").replaceChildren();$("reuseTypes").textContent="";
  }
  function error(e){
    status.hidden=false;status.textContent=e.code==="LIMIT"?t("reuseLimit"):e.code?e.code+" · "+e.message:t(e.message);
  }
  function preview(){
    reset();
    const rows=choices[Number(scope.value)];
    try{
      const data=copyGeometry(view.scene.doc,rows,Number(units.value));
      list($("reuseStats"),[[t("reuseTaken"),data.accepted+" / "+rows.length],[t("reuseCount"),data.items.length],
        [t("reuseSplit"),data.split],[t("reuseSkip"),rows.length-data.accepted]]);
      $("reuseTypes").textContent=[...data.skipped].map(([k,v])=>k+" × "+v).join("  ·  ");
      if(!data.items.length)throw Error("reuseEmpty");
      const scale=autoScale(data.items);
      if(!scale)throw Error("sketchScaleLimit");
      code=source(data.items,{lang:lang(),scale,title:t("reuseHead")});
      if(!readSketch(code))throw Error("badTransform");
      open.disabled=false;
    }catch(e){error(e);}
  }
  scope.onchange=units.onchange=preview;
  box.oncancel=e=>{if(reading)e.preventDefault();};
  box.onclose=()=>{choices=[];reset();scope.replaceChildren();};
  open.onclick=async()=>{
    if(!code||reading)return;
    const value=code;
    reading=true;box.setAttribute("aria-busy","true");
    for(const el of box.querySelectorAll("button,select"))el.disabled=true;
    try{
      await post("build",new Blob([value]),"aproj");
      box.close();openSketch(value);
    }catch(e){error(e);}
    finally{
      for(const el of box.querySelectorAll("button,select"))el.disabled=false;
      reading=false;box.removeAttribute("aria-busy");
    }
  };
  return ()=>{
    if(box.open||view.scene.layout!=="Model"||view.other)return;
    const {entities:rows,units:unit}=view.scene;
    choices=[];scope.replaceChildren();
    function option(name,collection){
      const o=element("option",name+" ("+collection.length+")");
      o.value=String(choices.length);scope.append(o);choices.push(collection);
    }
    const selected=rows.filter(e=>view.selection.has(e));
    if(selected.length)option(t("reuseSelected"),selected);
    const visible=rows.filter(e=>!e.hidden&&(view.isolated!=null?e.layer===view.isolated:!view.hidden.has(e.layer)));
    if(visible.length<rows.length)option(t("reuseShow"),visible);
    option(t("reuseAll"),rows);
    const layers=new Map();
    for(const e of rows){
      if(!layers.has(e.layer))layers.set(e.layer,[]);
      layers.get(e.layer).push(e);
    }
    for(const [name,items] of layers)option(t("reuseLayer")+" · "+name,items);
    units.value=[1,2,4,5,6].includes(unit)?String(unit):"0";
    preview();box.showModal();
  };
}
