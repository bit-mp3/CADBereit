import {Viewer,prepare} from "./canvas.mjs";
import {coordinate,number,segment,moved,source,scales,shapes,autoScale,placement} from "./sketch.mjs";
import {attachPicker,displayName} from "./picker.mjs";
import {attachModify,itemName} from "./modify.mjs";
import {hasLength} from "./snap.mjs";
import {windowSelection,translateSelection,sketchBlocks,canDefine,canExplode,defineBlock,explodeBlocks} from "./batch.mjs";

export const draftMessages={
  ru:{
    skBatch:"Выбрано",skAdd:"Добавлять",skAll:"Все",skBlocks:"В эскизе",skBlock:"Создать блок",skBlockName:"Имя блока",
    skExplode:"Разобрать",skOrigin:"Укажите базовую точку блока",skDefaultName:"Деталь",
    skSelectHelp:"Слева направо выбирается всё внутри рамки. Справа налево также выбираются пересечения. Shift меняет выбор.",
    skBlockHelp:"Буквы, цифры и знак _ в имени. Точку можно задать мышью или координатами.",
    blockTag:"Начните с буквы или цифры. Допустимо до 30 букв, цифр и знаков _",
    blockExists:"Такой блок уже есть в эскизе. Выберите другое имя.",
    blockVertices:"В одном блоке допускается до 480 вершин полилиний суммарно.",
    blockTypes:"Для блока выберите до 128 линий, контуров, окружностей или дуг на слое контура.",
    sketch:"Эскиз",skTitle:"Название вида и листа",printScale:"Масштаб на A3",autoScale:"А3 · Авто",
    sketchComplex:"Превышен лимит модели. Уменьшите число копий, вершин или блоков.",
    finishPath:"Без замыкания",sketchScaleLimit:"Деталь не помещается на А3. Максимальный масштаб уменьшения 1:2000.",
    drawSketch:"Начертить с нуля",editSketch:"Править эскиз",applySketch:"К модели",
    outline:"Контур",axisLayer:"Оси",oneMM:"Шаг 1 мм",ortho:"Орто",skMove:"Перенести",skCopy:"Копия",
    skRemove:"Удалить",closeLoop:"Замкнуть",resetStep:"Сбросить",xyInput:"Введите координаты точки",
    enterPoint:"Ввод",skNote:"Текст надписи",draftHelp:"X,Y   ·   @ΔX,ΔY   ·   @длина<угол   ·   Esc сбрасывает шаг",
    skTools:{select:"Выбрать",line:"Отрезок",polyline:"Полилиния",rect:"Прямоугольник",circle:"Окружность",
      arc:"Дуга",note:"Надпись",dimX:"Размер X",dimY:"Размер Y"},
    skFirst:"Первая точка",skSecond:"Вторая точка",skChain:"Следующая вершина",skCenter:"Центр",skCorner:"Противоположный угол",
    skRadius:"Радиус или точка окружности",skStart:"Начальная точка дуги",skEnd:"Конец дуги против часовой стрелки",
    skAt:"Положение размерной линии",skPlace:"Точка надписи",skSelect:"Выберите объект",skBase:"Базовая точка",
    skDestination:"Куда перенести",skSelected:"Выбран объект",skPart:"объектов",
    badNumber:"Проверьте число или выражение",badPoint:"Введите X,Y или укажите точку на чертеже",
    noOrigin:"Для смещения укажите исходную точку",badLabel:"Введите текст надписи",zeroShape:"Точки должны задавать ненулевой размер",
    badChain:"Проверьте вершины полилинии",badTitle:"Введите название чертежа",sketchSize:"Нужно от 1 до 512 объектов, до 256 КиБ",
    unfinished:"Завершите или сбросьте построение",chooseShape:"Укажите объект на чертеже"
  },
  en:{
    skBatch:"Selected",skAdd:"Add to selection",skAll:"All",skBlocks:"In sketch",skBlock:"Make block",skBlockName:"Block name",
    skExplode:"Explode",skOrigin:"Specify the block base point",skDefaultName:"Part",
    skSelectHelp:"Drag right to enclose objects or left to include crossings. Shift toggles objects.",
    skBlockHelp:"Use letters, numbers and _ in the name. Pick a point or enter coordinates.",
    blockTag:"Use up to 30 English or Russian letters, numbers and underscores. Start with a letter or number.",
    blockExists:"This name is in use. Choose another block name.",
    blockVertices:"A block can contain up to 480 polyline vertices in total.",
    blockTypes:"Choose up to 128 outline lines, polylines, circles or arcs to make a block.",
    sketch:"Sketch",skTitle:"View and sheet title",printScale:"Scale on A3",autoScale:"A3 · Auto",
    sketchComplex:"Model limit reached. Reduce the number of copies, vertices or blocks.",
    finishPath:"Finish open",sketchScaleLimit:"The detail does not fit on A3 at the smallest scale of 1:2000.",
    drawSketch:"Draw from scratch",editSketch:"Edit sketch",applySketch:"Use sketch",
    outline:"Outline",axisLayer:"Axes",oneMM:"Step 1 mm",ortho:"Ortho",skMove:"Move",skCopy:"Copy",
    skRemove:"Delete",closeLoop:"Close path",resetStep:"Reset",xyInput:"Point coordinates",
    enterPoint:"Enter",skNote:"Note text",draftHelp:"X,Y   ·   @ΔX,ΔY   ·   @length<angle   ·   Esc resets the step",
    skTools:{select:"Select",line:"Line",polyline:"Polyline",rect:"Rectangle",circle:"Circle",
      arc:"Arc",note:"Text",dimX:"Dimension X",dimY:"Dimension Y"},
    skFirst:"First point",skSecond:"Second point",skChain:"Next vertex",skCenter:"Center",skCorner:"Opposite corner",
    skRadius:"Radius or point on circle",skStart:"Arc start point",skEnd:"End direction, counterclockwise",
    skAt:"Dimension line position",skPlace:"Text position",skSelect:"Select an object",skBase:"Base point",
    skDestination:"Destination",skSelected:"Selected object",skPart:"objects",
    badNumber:"Check the number or expression",badPoint:"Enter X,Y or choose a point in the drawing",
    noOrigin:"Specify a base point for relative input",badLabel:"Enter a text label",zeroShape:"Specify a nonzero size",
    badChain:"Check the polyline vertices",badTitle:"Enter a drawing title",sketchSize:"Use 1 to 512 objects, up to 256 KiB",
    unfinished:"Finish or reset the current tool",chooseShape:"Pick an object in the drawing"
  }
};

const tools={select:"pointer",line:"segment",polyline:"polyline",rect:"rect",circle:"circle",arc:"arc",
  note:"type",dimX:"dimX",dimY:"dimY",symbol:"block"};
const hotkeys={v:"select",l:"line",p:"polyline",r:"rect",c:"circle",a:"arc",t:"note",x:"dimX",y:"dimY",b:"symbol"};
const delta=(a,b)=>a.map((n,k)=>n-b[k]);
function documentFor(items,scale){
  return {insunits:4,blocks:[],layers:[],entities:items.flatMap((item,index)=>
    shapes(item,scale).map((shape,k)=>({shape,index,layout:"Model",layer:item.layer||"notes",type:"SKETCH",
      line_type:item.layer==="grid"?"CENTER":"CONTINUOUS",rgb:item.sym?
        (({1:0xfa8179,5:0x7fbaff,6:0xd9a5ef})[item.sym.colors[k]]||0xe6edf7):
        item.layer==="grid"?0xf68c7f:!item.layer?0x8bc4ff:0xe6edf7})))};
}
export function attachDrafting({$,t,button,label,element,num,pressed,confirmDiscard,getLang,validate,commit,current,post}){
  const dialog=$("draft"),input=$("sketchPoint"),title=$("sketchName"),status=$("draftStatus"),scale=$("sketchScale");
  const layer=$("sketchLayer"),note=$("sketchNote"),buttons={};
  const rotation=$("symbolAngle");
  let chosen=null;
  const picker=attachPicker({$,t,button,element,num,pressed,current,post,local:()=>sketchBlocks(items),onPick:item=>{
    chosen=item;rotation.value="0";setMode("symbol",true);
    $("sketchSymbol").textContent=displayName(chosen,t);
    $("drawing").focus({preventScroll:true});
  }});
  const modify=attachModify({$,t,element,num,makeScene,commit:result=>{
    revise(result.items);select(result.selected);view.fit();
  }});
  dialog.addEventListener("close",()=>{picker.release();chosen=null;});
  rotation.oninput=()=>view.paint();
  $("sketchSymbol").onclick=()=>picker.open();
  let view,items=[],undo=[],redo=[],marks=[],mode="line",selected=-1,settings,original="",reopen=false;
  let indices=[],adding=false;
  let ortho=false,snap=true,step=false,cursor=null,snapped=false,last=null;
  for(const n of scales){
    const option=element("option","A3 · 1:"+n);option.value=n;scale.append(option);
  }
  for(const [key,name] of Object.entries(tools)){
    const b=button("",()=>setMode(key),name);
    b.dataset.draw=key;b.append(element("span"));
    buttons[key]=b;$("sketchTools").append(b);
  }
  const scaleValue=(list=items)=>Number(scale.value)||autoScale(list)||scales.at(-1);
  const titleValue=()=>title.value.trim();
  const state=()=>JSON.stringify([items,title.value,scale.value]);
  const dirty=()=>dialog.open&&(state()!==original||marks.length>0||!!input.value);
  const moving=()=>mode==="move"||mode==="copy";
  const activeSelection=()=>moving()||mode==="base";
  function instruction(){
    if(moving())return marks.length?"skDestination":"skBase";
    if(mode==="base")return "skOrigin";
    if(mode==="symbol")return "symbolAt";
    if(mode==="select")return indices.length>1?"skBatch":selected<0?"skSelect":"skSelected";
    if(mode==="note")return "skPlace";
    if(!marks.length)return mode==="circle"||mode==="arc"?"skCenter":"skFirst";
    if(mode==="arc")return marks.length===1?"skStart":"skEnd";
    if(mode==="circle")return "skRadius";
    if(mode==="rect")return "skCorner";
    if(mode==="polyline")return "skChain";
    return marks.length===2?"skAt":"skSecond";
  }
  function message(error){
    status.classList.toggle("bad",!!error);
    const count=indices.length>1?" "+indices.length:selected>=0?" #"+(selected+1):"";
    status.textContent=error?t(error):t(instruction())+(mode==="select"?count:"");
  }
  function sync(){
    for(const [name,b] of Object.entries(buttons))pressed(b,name===mode||name==="select"&&activeSelection());
    const movingNow=activeSelection(),picking=mode==="select";
    $("sketchUndo").disabled=!undo.length&&!marks.length;
    $("sketchRedo").disabled=!redo.length||!!marks.length;
    for(const k of ["Move","Copy","Remove"])$("sketch"+k).hidden=selected<0||!picking;
    for(const k of ["Snap","Ortho","Step"])$("sketch"+k).hidden=picking;
    $("sketchObjects").hidden=$("sketchAdd").hidden=$("sketchAll").hidden=!picking||!items.length;
    pressed($("sketchAdd"),adding);
    $("sketchObjects").value=String(indices.length>1?-2:selected);
    const summary=$("sketchObjects").querySelector('[value="-2"]');
    if(summary)summary.textContent=t("skBatch")+" "+indices.length;
    $("sketchModify").hidden=!picking||indices.length!==1;
    $("sketchBlock").hidden=!picking||!indices.length||indices.length>128||!indices.every(i=>canDefine(items[i]));
    $("sketchExplode").hidden=!picking||!indices.length||!indices.every(i=>canExplode(items[i]));
    $("sketchBlockLabel").hidden=mode!=="base";
    note.hidden=mode!=="note";
    $("sketchSymbol").hidden=$("rotationInput").hidden=mode!=="symbol";
    layer.hidden=!note.hidden||mode==="symbol"||mode==="select"||movingNow||mode.startsWith("dim");
    $("sketchCancel").hidden=!marks.length&&!movingNow;
    $("sketchEnd").hidden=mode!=="polyline"||marks.length<2;
    $("sketchClosePath").hidden=mode!=="polyline"||marks.length<3;
    const unit=getLang()==="ru"?({one:"объект",few:"объекта"})[new Intl.PluralRules("ru").select(items.length)]:
      items.length===1?"object":null;
    $("sketchCount").textContent=items.length+" "+(unit||t("skPart"))+"   ·   A3   1:"+scaleValue();
    $("sketchUse").disabled=!items.length;
    const submit=$("sketchEntry").querySelector("button");
    input.disabled=input.hidden=submit.disabled=submit.hidden=picking;
    $("draftHelp").textContent=t(picking?"skSelectHelp":mode==="base"?"skBlockHelp":"draftHelp");
    input.placeholder=mode==="circle"&&marks.length?"R / X,Y":"X,Y";
    pressed($("sketchSnap"),snap);pressed($("sketchOrtho"),ortho);pressed($("sketchStep"),step);
    message();view.paint();
  }
  function selectMany(next,add=false,toggle=false){
    const ids=new Set(add?indices:[]);
    for(const id of next){
      if(id<0||id>=items.length)continue;
      if(toggle&&ids.has(id))ids.delete(id);
      else ids.add(id);
    }
    indices=[...ids].sort((a,b)=>a-b);selected=indices[0]??-1;
    view.select(view.scene.entities.filter(e=>ids.has(e.index)));
    sync();
  }
  function select(index){selectMany([index]);}
  function setMode(name,existing=false){
    if(marks.length||input.value){message("unfinished");return;}
    if(name==="symbol"&&!existing){picker.open();return;}
    mode=name;cursor=null;marks=[];input.value="";snapped=false;
    view.setTool(mode==="select"?"pick":"draw");
    selectMany(activeSelection()?indices:[]);
    if(mode==="note"&&!note.value)note.focus();
  }
  function makeScene(list){
    const scene=prepare(documentFor(list,scaleValue(list)),"Model");
    if(!list.length)scene.bounds=[-30,-35,260,155];
    return scene;
  }
  function update(fit=false,scene=makeScene(items)){
    view.load(scene,null,fit);
    const empty=element("option",t("skSelect"));empty.value="-1";
    const summary=element("option","");summary.value="-2";summary.hidden=summary.disabled=true;
    $("sketchObjects").replaceChildren(empty,summary,...items.map((item,k)=>{
      const option=element("option","#"+(k+1)+"  "+(item.sym?displayName(item.sym,t):itemName(item,t)));option.value=k;
      return option;
    }));
    selectMany(indices);
  }
  function revise(next){
    if(next.length>512)throw Error("sketchSize");
    const scene=makeScene(next);
    undo.push(items);if(undo.length>128)undo.shift();
    items=next;redo=[];indices=[];selected=-1;marks=[];cursor=null;input.value="";
    update(false,scene);
  }
  function history(forward){
    if(!forward&&marks.length){marks.pop();sync();return;}
    const source=forward?redo:undo;
    if(!source.length)return;
    (forward?undo:redo).push(items);items=source.pop();
    input.value="";setMode(activeSelection()?"select":mode,true);last=null;update();
  }
  function reset(){
    marks=[];cursor=null;input.value="";
    if(activeSelection())setMode("select");
    else select(-1);
  }
  function append(item,anchor){
    revise([...items,item]);last=anchor;
  }
  function finish(close){
    if(mode!=="polyline"||marks.length<2)return;
    try{append(segment(close?"polygon":"polyline",marks,layer.value),close?marks[0]:marks.at(-1));}
    catch(e){message(e.message);}
  }
  function applyPoint(q){
    if(mode==="select"){message("chooseShape");return;}
    if(mode==="base"){
      const result=defineBlock(items,indices,q,$("sketchBlockName").value);
      revise(result.items);last=q;setMode("select");selectMany(result.indices);
      $("drawing").focus({preventScroll:true});return;
    }
    if(mode==="symbol"){
      const item=placement(chosen,q,rotation.valueAsNumber);
      if(!input.value&&cursor===null)throw Error("badPoint");
      append(item,q);
      // Repeated clicks keep a stable origin. Fit the first symbol or one
      // entered by coordinates beyond the current field of view.
      const [x,y]=view.screen(q);
      if(items.length===1||x<0||y<0||x>view.w||y>view.h)view.fit();
      return;
    }
    const chain=mode==="polyline",count=mode==="note"?1:mode==="arc"||mode.startsWith("dim")?3:2;
    if(chain&&marks.length>=3&&Math.hypot(...delta(q,marks[0]))<1e-6){finish(true);return;}
    if(chain||marks.length+1<count){
      if(chain&&marks.length>=480)throw Error("badChain");
      if(marks.length&&!hasLength(q,marks.at(-1)))throw Error("zeroShape");
      marks.push(q);input.value="";sync();return;
    }
    if(moving()){
      const result=translateSelection(items,indices,...delta(q,marks[0]),mode==="copy");
      revise(result.items);last=q;setMode("select");selectMany(result.indices);
      $("drawing").focus({preventScroll:true});return;
    }
    const next=segment(mode,[...marks,q],layer.value,note.value);
    append(next,q);
  }
  function cursorAt(q,shift){
    let pt=snap?view.pick(q,true):null;
    if(snap){
      for(const v of [[0,0],...marks]){
        const d=Math.hypot(...delta(v,q));
        if(d<=12/view.zoom&&(!pt||d<Math.hypot(...delta(pt,q))))pt=v;
      }
    }
    snapped=!!pt;
    const p=(pt||q).map(n=>Number((!pt&&step?Math.round(n):n).toFixed(6)));
    if(marks.length&&(shift||ortho)&&!["rect","dimX","dimY"].includes(mode)){
      const a=mode==="arc"?marks[0]:marks.at(-1),d=delta(p,a).map(Math.abs);
      const k=d[0]>d[1]?1:0;
      if(p[k]!==a[k])snapped=false;
      p[k]=a[k];
    }
    return p;
  }
  function coords(q){$("sketchPos").textContent="X "+num(q[0],3)+"    Y "+num(q[1],3)+"    "+(getLang()==="ru"?"мм":"mm");}
  function pointer(q,done,shift){
    cursor=cursorAt(q,shift);coords(cursor);
    if(done){
      try{applyPoint(cursor);}catch(e){message(e.message);}
      view.paint();
    }
  }
  function overlay(c){
    if(!dialog.open)return;
    const [ox,oy]=view.screen([0,0]);
    c.save();c.lineWidth=1;
    for(const [x,y,colour] of [[36,0,"#fa8179"],[0,-36,"#85ddb6"]]){
      c.strokeStyle=colour;c.beginPath();c.moveTo(ox,oy);c.lineTo(ox+x,oy+y);c.stroke();
    }
    if(mode!=="select"&&(marks.length||cursor&&(mode==="note"||mode==="symbol"))){
      let coords=cursor?[...marks,cursor]:marks;
      let ghost=[];
      try{
        const list=mode==="symbol"?[placement(chosen,cursor,rotation.valueAsNumber)]:
          moving()?indices.map(i=>moved(items[i],...delta(cursor,marks[0]))):
          [segment(mode==="polyline"?"polyline":mode,coords,layer.value,note.value)];
        ghost=prepare(documentFor(list,scaleValue()),"Model").shapes;
      }catch{}
      c.strokeStyle="#ffcc72";c.lineWidth=1.5;
      if(ghost.length){
        for(const it of ghost){
          c.save();
          if(it.label){
            c.font=Math.min(150,Math.max(10,it.label.size*view.zoom*1.22))+"px Arial";
            c.fillStyle="#ffcc72";c.textAlign="center";c.textBaseline="middle";
            c.fillText(it.label.rows[0],...view.screen(it.label.v));
          }else{
            c.translate(...view.origin);c.scale(view.zoom,-view.zoom);c.lineWidth=1.5/view.zoom;c.stroke(it.p);
          }
          c.restore();
        }
      }else{
        c.setLineDash([6,4]);c.beginPath();
        coords.forEach((v,k)=>k?c.lineTo(...view.screen(v)):c.moveTo(...view.screen(v)));
        c.stroke();c.setLineDash([]);
      }
      c.fillStyle="#ffcc72";
      for(const v of marks){c.beginPath();c.arc(...view.screen(v),3.2,0,Math.PI*2);c.fill();}
    }
    if(cursor&&mode!=="select"){
      const [x,y]=view.screen(cursor);c.strokeStyle=snapped?"#66f3bb":"#becddd";
      if(snapped)c.strokeRect(x-6,y-6,12,12);
      c.beginPath();c.moveTo(x-15,y);c.lineTo(x+15,y);c.moveTo(x,y-15);c.lineTo(x,y+15);c.stroke();
      if(marks.length){
        const d=delta(cursor,marks.at(-1)),val=mode==="rect"?num(Math.abs(d[0]))+" × "+num(Math.abs(d[1])):num(Math.hypot(...d));
        c.textAlign="left";c.font="13px Segoe UI";c.textBaseline="middle";
        const len=c.measureText(val).width+14,left=x+len+18>view.w?x-len-16:x+16;
        c.fillStyle="#ffdc96";c.fillRect(left,y-32,len,24);c.fillStyle="#1d2835";c.fillText(val,left+7,y-20);
      }
    }
    c.restore();
  }
  $("sketchEntry").onsubmit=e=>{
    e.preventDefault();
    try{
      const s=input.value.trim();
      if(!s&&mode==="polyline"){finish(false);return;}
      let q;
      if(mode==="circle"&&marks.length&&!/[;@<]/.test(s)&&!s.includes(",")){
        const r=number(s);
        if(r<=0)throw Error("zeroShape");
        q=[marks[0][0]+r,marks[0][1]];
      }else q=coordinate(s,marks.at(-1)||last);
      applyPoint(q);coords(q);
      if(!input.disabled)input.focus({preventScroll:true});
    }catch(error){message(error.message);input.select();}
  };
  $("sketchUndo").onclick=()=>history(false);
  $("sketchRedo").onclick=()=>history(true);
  $("sketchEnd").onclick=()=>finish(false);
  $("sketchClosePath").onclick=()=>finish(true);
  $("sketchCancel").onclick=reset;
  $("sketchObjects").onchange=()=>{
    const index=Number($("sketchObjects").value);
    selectMany([index],adding&&index>=0);
  };
  $("sketchAdd").onclick=()=>{adding=!adding;sync();};
  function selectAll(){selectMany(items.map((_,i)=>i));}
  $("sketchAll").onclick=selectAll;
  $("sketchModify").onclick=()=>{if(mode==="select"&&indices.length===1)modify(items,selected);};
  function startBlock(){
    if(mode!=="select"||!indices.length)return;
    if(indices.length>128||!indices.every(i=>canDefine(items[i]))){message("blockTypes");return;}
    const used=new Set(items.filter(i=>i.sym).map(i=>i.sym.tag.toLowerCase()));
    let n=1;
    while(used.has((t("skDefaultName")+"_"+n).toLowerCase()))n++;
    setMode("base");
    const field=$("sketchBlockName");
    field.value=t("skDefaultName")+"_"+n;field.focus();field.select();
  }
  $("sketchBlock").onclick=startBlock;
  $("sketchBlockName").onkeydown=e=>{
    if(e.key==="Enter"){e.preventDefault();input.focus();}
  };
  $("sketchExplode").onclick=()=>{
    try{
      const result=explodeBlocks(items,indices);
      revise(result.items);selectMany(result.indices);
    }catch(error){message(error.message);}
  };
  $("sketchMove").onclick=()=>setMode("move");
  $("sketchCopy").onclick=()=>setMode("copy");
  $("sketchRemove").onclick=()=>{
    const ids=new Set(indices);
    if(mode==="select"&&ids.size)revise(items.filter((_,i)=>!ids.has(i)));
  };
  $("sketchOrtho").onclick=()=>{ortho=!ortho;sync();};
  $("sketchStep").onclick=()=>{step=!step;sync();};
  $("sketchSnap").onclick=()=>{snap=!snap;sync();};
  $("sketchFit").onclick=()=>view.fit();
  $("sketchPlus").onclick=()=>view.zoomAt(1.3);
  $("sketchMinus").onclick=()=>view.zoomAt(1/1.3);
  scale.onchange=()=>update();
  let validating=false;
  $("sketchUse").onclick=async()=>{
    if(validating)return;
    const panels=[...dialog.children];
    try{
      if(marks.length||input.value||activeSelection()){message("unfinished");return;}
      const code=source(items,{...settings,scale:scaleValue(),title:titleValue()});
      validating=true;
      dialog.setAttribute("aria-busy","true");
      for(const panel of panels)panel.inert=true;
      message();status.textContent=t("building");
      await validate(code,reopen);
      dialog.close();commit(code,reopen);
    }catch(error){
      message(error.code==="LIMIT"?"sketchComplex":error.code?error.code+" · "+error.message:error.message);
    }finally{
      validating=false;
      for(const panel of panels)panel.inert=false;
      dialog.removeAttribute("aria-busy");
      if(dialog.open)$("drawing").focus({preventScroll:true});
    }
  };
  async function close(){if(await confirmDiscard(dirty()))dialog.close();}
  $("sketchExit").onclick=close;
  dialog.oncancel=e=>{
    e.preventDefault();if(validating)return;
    if(view.down?.box){view.down=null;view.paint();return;}
    if(marks.length||input.value||activeSelection()||indices.length)reset();else close();
  };
  dialog.onkeydown=e=>{
    if(validating)return;
    if(e.target.matches("input,select,textarea"))return;
    const k=e.key.toLowerCase();
    if(e.ctrlKey||e.metaKey){
      if(k==="z"||k==="y"){e.preventDefault();history(e.shiftKey||k==="y");}
      if(k==="a"&&mode==="select"){e.preventDefault();selectAll();}
      return;
    }
    if(e.altKey)return;
    if(k==="e"&&indices.length===1&&mode==="select"){e.preventDefault();$("sketchModify").click();return;}
    if(k==="k"&&mode==="select"){e.preventDefault();startBlock();return;}
    if(Object.hasOwn(hotkeys,k)){e.preventDefault();setMode(hotkeys[k]);return;}
    if(k==="delete"&&selected>=0&&mode==="select")$("sketchRemove").click();
    if(k==="f")view.fit();
    if(k==="enter"&&mode==="polyline"&&e.target===$("drawing"))finish(false);
    if(k==="f8"){e.preventDefault();$("sketchOrtho").click();}
    if(k==="f3"){e.preventDefault();$("sketchSnap").click();}
  };
  function open(sk){
    reopen=!!sk;items=sk?.items||[];undo=[];redo=[];selected=-1;indices=[];adding=false;marks=[];cursor=last=null;
    settings=sk?.settings||{lang:getLang()};input.value="";
    title.value=settings.title||t("sketch");scale.value=settings.scale||"auto";
    note.value="";note.placeholder=t("skNote");layer.value="outline";$("sketchPos").textContent="";
    for(const [key,b] of Object.entries(buttons)){
      const name=key==="symbol"?t("symbol"):t("skTools")[key];
      b.lastElementChild.textContent=name;
      const shortcut=Object.keys(hotkeys).find(h=>hotkeys[h]===key).toUpperCase();
      label(b,name+" ("+shortcut+")");
    }
    dialog.showModal();
    label($("sketchModify"),t("skModify")+" (E)");
    label($("sketchAll"),t("skAll")+" (Ctrl+A)");
    label($("sketchBlock"),t("skBlock")+" (K)");
    if(!view)view=new Viewer($("drawing"),{pick:(e,toggle)=>selectMany(e?[e.index]:[],adding||toggle,toggle),
      box:(a,b,toggle)=>selectMany(windowSelection(view.scene.shapes,a,b),adding||toggle,toggle),move:coords,scale:()=>{},
      overlay,draft:pointer,leave:()=>{cursor=null;}});
    view.resize();update(true);setMode(reopen?"select":"line");
    original=state();$("drawing").focus({preventScroll:true});
  }
  return {open,dirty,ready:picker.ready};
}
