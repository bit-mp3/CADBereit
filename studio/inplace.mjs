// Drawing directly into an existing model. Input is always in the
// drawing's own world coordinates. No paper/model scale is inferred.
import {prepare} from "./canvas.mjs";
import {coordinate,number} from "./sketch.mjs";
import {addition,insertable,dimensionLabel,suggestedHeight} from "./additions.mjs";
import {destination,xy} from "./edits.mjs";

export const hereMessages={
  ru:{addHere:"Дорисовать в модели (L)",drawOnModel:"Дорисовать в модели",hereBlock:"Блок",hereHeight:"Высота",hereInsert:"Вставить блок чертежа",
    newEntity:"Новый объект",hereRejected:"Проверьте параметры, слой и длину сегмента.",
    byStyle:"По стилю",matchHeight:"Предложена высота по размерам чертежа. Очистите поле, чтобы вернуть высоту по стилю.",
    hereInput:"Можно указать точку мышью, ввести X,Y, @ΔX,ΔY или @длину<угол.",hereCopied:"Создана копия"},
  en:{addHere:"Draw in model (L)",drawOnModel:"Draw in model",hereBlock:"Block",hereHeight:"Height",hereInsert:"Insert drawing block",
    newEntity:"New object",hereRejected:"Check the parameters, layer and segment length.",
    byStyle:"By style",matchHeight:"Suggested from existing dimensions. Clear this field to use the style height.",
    hereInput:"Pick a point, enter X,Y, @ΔX,ΔY or @length<angle.",hereCopied:"Copy created"}
};
const kinds={line:"segment",rect:"rect",polyline:"polyline",circle:"circle",arc:"arc",text:"type",insert:"block",dimX:"dimX",dimY:"dimY"};
const shortcuts={l:"line",r:"rect",p:"polyline",c:"circle",a:"arc",t:"text",b:"insert",x:"dimX",y:"dimY"};
const normalize=n=>(n%360+360)%360;
const direction=(a,b)=>normalize(Math.atan2(b[1]-a[1],b[0]-a[0])*180/Math.PI);
const distance=(a,b)=>Math.hypot(b[0]-a[0],b[1]-a[1]);
const required={line:2,rect:2,polyline:Infinity,arc:3,circle:2,text:1,insert:1,dimX:3,dimY:3};

export function describe(kind,layer,list,options={},closed=false){
  const [a,b,c]=list,base={op:kind,layer};
  if(kind==="line")return {...base,start:a,end:b};
  if(kind==="dimX"||kind==="dimY")return {op:"dimension",axis:kind==="dimX"?"x":"y",layer,
    start:a,end:b,at:c,...(options.height==null?{}:{height:options.height})};
  if(kind==="rect")return {op:"polyline",layer,points:[a,[b[0],a[1]],b,[a[0],b[1]]],closed:true};
  if(kind==="polyline")return {...base,points:list,closed};
  if(kind==="circle")return {...base,center:a,radius:distance(a,b)};
  if(kind==="arc"){
    if(distance(a,c)<1e-7)throw Error("zeroShape");
    return {...base,center:a,radius:distance(a,b),start_degrees:direction(a,b),end_degrees:direction(a,c)};
  }
  if(kind==="text")return {...base,at:a,value:options.value,height:options.height,degrees:normalize(options.degrees)};
  if(kind==="insert")return {...base,at:a,block:options.block,factor:options.factor,degrees:normalize(options.degrees)};
  throw Error("badPoint");
}

export function attachInplace({$,t,view,button,label,pressed,num,active,choose,tool,record,toast,hidePanel}){
  const bar=$("drawBar"),layer=$("hereLayer"),block=$("hereBlock"),input=$("herePoint"),note=$("hereText");
  const controls={},count=()=>chain.length;
  let kind="line",chain=[],cursor=null,modeDoc=null;
  const dimAxis=()=>kind==="dimX"?0:kind==="dimY"?1:null;
  function instructions(){
    const n=count();
    if(dimAxis()!==null){
      const style=modeDoc?.additions?.dimension_style;
      return t(["skFirst","skSecond","skAt"][n])+" · "+(style||t("preview"));
    }
    return t(({line:n?"skSecond":"skFirst",polyline:n?"skChain":"skFirst",rect:n?"skCorner":"skFirst",
      circle:n?"skRadius":"skCenter",arc:["skCenter","skStart","skEnd"][n],text:"skPlace",insert:"skBase"})[kind]);
  }
  function refresh(){
    if(bar.hidden)return;
    const poly=kind==="polyline",text=kind==="text",ref=kind==="insert";
    for(const [k,b] of Object.entries(controls)){
      label(b,k==="insert"?t("hereInsert"):t("skTools")[k==="text"?"note":k]);
      pressed(b,k===kind);
    }
    $("herePrompt").textContent=instructions()+(poly?" · "+count():"");
    input.title=t("hereInput");
    input.placeholder=kind==="circle"&&count()?t("radius")+" / X,Y":count()?"X,Y  ·  @ΔX,ΔY":"X,Y";
    $("hereFinish").hidden=$("hereClosed").hidden=!poly;
    $("hereFinish").disabled=count()<2;$("hereClosed").disabled=count()<3;
    $("hereBack").disabled=!count();
    for(const id of ["hereText","hereHeight"])$(id).parentElement.hidden=!text;
    const dim=$("hereDimHeight");
    dim.parentElement.hidden=dimAxis()===null||!modeDoc?.additions?.custom_dimension_height;
    dim.placeholder=t("byStyle");dim.title=dim.dataset.suggested?t("matchHeight"):t("byStyle");
    for(const id of ["hereBlock","hereScale"])$(id).parentElement.hidden=!ref;
    $("hereAngle").parentElement.hidden=!text&&!ref;
    if(view.fitted)view.fit();
    else view.paint();
  }
  function reset(){
    chain=[];cursor=null;view.activeSnap=null;input.value="";refresh();
  }
  function kindChange(k){
    if(controls[k].disabled)return;
    kind=k;reset();
    if(kind==="text")note.focus();else view.canvas.focus({preventScroll:true});
  }
  for(const [key,symbol] of Object.entries(kinds)){
    const b=button("",()=>kindChange(key),symbol);b.dataset.here=key;
    $("drawKinds").append(b);controls[key]=b;
  }
  function available(){
    const doc=active();
    return !!doc?.additions?.model&&doc.layers.some(destination);
  }
  function open(preferred="line",selected=null){
    if(!available())return;
    const doc=active(),same=modeDoc===doc,last=same?layer.value:null;
    const layers=doc.layers.filter(destination);
    layer.replaceChildren(...layers.map(l=>new Option(l.name,l.name)));
    const candidates=[selected?.layer,last,view.isolated,!view.hidden.has("0")?"0":null,
      ...layers.filter(l=>!view.hidden.has(l.name)&&l.plot!==false).map(l=>l.name)];
    layer.value=candidates.find(v=>v&&layers.some(l=>l.name===v))||layers[0].name;
    const refs=doc.blocks.filter(insertable);
    block.replaceChildren(...refs.map(b=>new Option(b.name,b.name)));
    if(selected?.block&&refs.some(b=>b.name===selected.block))block.value=selected.block;
    controls.insert.disabled=!refs.length;controls.text.disabled=!doc.additions.text;
    controls.dimX.disabled=controls.dimY.disabled=!doc.additions.dimension;
    if(!same){note.value="";$("hereScale").value="1";$("hereAngle").value="0";$("hereHeight").value="3.5";}
    if(!same){
      const dim=$("hereDimHeight");
      dim.value=dim.dataset.suggested=String(suggestedHeight(doc)??"");
    }
    modeDoc=doc;
    choose(null);hidePanel();tool("draw");
    bar.hidden=false;pressed($("addHere"),true);kindChange(controls[preferred]?.disabled?"line":preferred);
  }
  function close(){
    if(bar.hidden)return;
    bar.hidden=true;pressed($("addHere"),false);reset();
    if(view.fitted)view.fit();
  }
  function options(){
    const read=id=>number($(id).value.trim().replace(",","."));
    if(kind==="text")return {value:note.value,height:read("hereHeight"),degrees:read("hereAngle")};
    if(dimAxis()!==null&&$("hereDimHeight").value.trim())return {height:read("hereDimHeight")};
    if(kind==="insert")return {block:block.value,factor:read("hereScale"),degrees:read("hereAngle")};
    return {};
  }
  function make(list,closed=false){
    return addition(modeDoc,describe(kind,layer.value,list,options(),closed));
  }
  function finish(list=chain,closed=false){
    if(bar.hidden||active()!==modeDoc)return;
    try{
      const e=make(list,closed);
      if(!record(e))return;
      reset();view.canvas.focus({preventScroll:true});
    }catch(error){toast(t(error.message==="CORE_PATCH"?"hereRejected":error.message),true);}
  }
  function accept(q){
    if(!xy(q)||count()>=1024){toast(t("badPoint"),true);return;}
    if(count()&&distance(q,chain.at(-1))<=1e-7){toast(t("zeroShape"),true);return;}
    if(dimAxis()!==null&&count()===1&&Math.abs(q[dimAxis()]-chain[0][dimAxis()])<=1e-7){
      toast(t("zeroShape"),true);return;
    }
    if(kind==="polyline"&&count()>=3&&distance(q,chain[0])<1e-7){finish(chain,true);return;}
    if(count()+1===required[kind]){finish([...chain,q]);return;}
    chain.push(q);cursor=null;input.value="";refresh();
  }
  function pointer(q,click,shift){
    if(bar.hidden||active()!==modeDoc)return;
    let snap=view.snap&&view.pick(q,true);
    if(view.snap&&kind==="polyline"&&count()>=3&&distance(q,chain[0])*view.zoom<=10)snap=chain[0];
    const p=(snap||q).slice(0,2);
    if(shift&&!snap&&count()&&kind!=="rect"&&dimAxis()===null){
      const a=chain.at(-1),axis=Math.abs(p[0]-a[0])>Math.abs(p[1]-a[1])?1:0;
      p[axis]=a[axis];
    }
    view.activeSnap=snap;cursor=p;view.events.move(p);
    if(click)accept(p);
  }
  function exact(){
    const s=input.value.trim();
    if(!s&&kind==="polyline"&&count()>=2){finish();return;}
    try{
      if(kind==="circle"&&count()&&!/[@,;<]/.test(s)){
        const radius=number(s);
        if(radius<=0)throw Error("badNumber");
        accept([chain[0][0]+radius,chain[0][1]]);
      }else accept(coordinate(s,chain.at(-1)));
      if(!bar.hidden&&count())input.focus();
    }catch(error){toast(t(error.message),true);input.focus();}
  }
  function overlay(c){
    if(bar.hidden||active()!==modeDoc)return;
    c.save();c.lineWidth=1.5;c.strokeStyle="#77d9fc";c.fillStyle="#77d9fc";
    const list=cursor?[...chain,cursor]:chain,screen=p=>view.screen(p);
    if(list.length){
      let preview;
      if(list.length===required[kind]||kind==="polyline"&&list.length>=2){
        try{
          const e=make(list);
          preview=prepare({layers:modeDoc.layers,blocks:modeDoc.blocks,entities:[e]},"Model");
        }catch{/* An incomplete cursor position is a temporary guide. */}
      }
      if(preview){
        for(const it of preview.shapes){
          c.save();
          if(it.label){
            c.translate(...screen(it.label.v));c.rotate(-it.label.angle);
            c.textAlign=it.label.h===1?"center":it.label.h===2?"right":"left";
            c.textBaseline=it.label.vAlign===2?"middle":it.label.vAlign===3?"top":"alphabetic";
            c.font=Math.min(300,Math.max(1,it.label.size*view.zoom*1.24))+"px Arial";
            c.fillText(it.label.rows[0],0,0);
          }else if(it.p){
            c.translate(...view.origin);c.scale(view.zoom,-view.zoom);c.lineWidth=1.6/view.zoom;c.stroke(it.p);
          }
          c.restore();
        }
      }else{
        c.beginPath();list.forEach((v,i)=>i?c.lineTo(...screen(v)):c.moveTo(...screen(v)));c.stroke();
      }
      if(chain.length&&cursor){
        const a=chain.at(-1),[x,y]=screen(cursor);
        if(kind==="circle"||kind==="arc"){
          c.setLineDash([6,4]);c.beginPath();c.moveTo(...screen(chain[0]));c.lineTo(x,y);c.stroke();c.setLineDash([]);
        }
        const i=dimAxis();
        const value=i!==null?dimensionLabel(Math.abs((chain[1]||cursor)[i]-chain[0][i]),modeDoc.additions.dimension_format):num(distance(a,cursor),3);
        c.font="12px Segoe UI";c.fillStyle="#152131";c.fillRect(x+11,y-26,c.measureText(value).width+14,21);
        c.fillStyle="#b6edff";c.fillText(value,x+18,y-11);
      }
      for(const p of chain){const [x,y]=screen(p);c.fillRect(x-3,y-3,6,6);}
      if(view.activeSnap&&cursor){const [x,y]=screen(cursor);c.strokeStyle="#56edb7";c.strokeRect(x-6,y-6,12,12);}
    }
    c.restore();
  }
  function back(){
    if(bar.hidden||!chain.length)return false;
    chain.pop();cursor=null;refresh();return true;
  }
  function exit(){tool("pick");view.canvas.focus({preventScroll:true});}
  $("hereFinish").onclick=()=>finish();$("hereClosed").onclick=()=>finish(chain,true);
  $("hereBack").onclick=back;$("hereExit").onclick=exit;
  bar.onsubmit=e=>{e.preventDefault();exact();};
  bar.oninput=()=>view.paint();
  function key(e){
    if(bar.hidden)return false;
    if(e.key==="Escape"){if(count())reset();else exit();return true;}
    if(e.target.matches("input,textarea,select,button"))return false;
    if(e.key==="Backspace"||((e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==="z"&&!e.shiftKey))return back();
    if(e.key==="Enter"){if(kind==="polyline"&&count()>=2)finish();else input.focus();return true;}
    if(!chain.length&&!e.altKey&&!e.ctrlKey&&!e.metaKey&&Object.hasOwn(shortcuts,e.key.toLowerCase())){
      kindChange(shortcuts[e.key.toLowerCase()]);return true;
    }
    if(!e.altKey&&!e.ctrlKey&&!e.metaKey&&/^[\d@+.-]$/.test(e.key)){input.focus();input.value=e.key;return true;}
    return false;
  }
  return {open,close,available,refresh,overlay,pointer,key,back,leave:()=>{cursor=null;}};
}
