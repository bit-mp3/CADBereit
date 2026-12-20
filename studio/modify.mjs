import {Viewer} from "./canvas.mjs";
import {coordinate,number,segment,placement,label} from "./sketch.mjs";
import {rotate,mirror,offset,polar,rectangular,cuts,optionsFor,applyChange,roundPart} from "./construction.mjs";

export const modifyMessages={
  ru:{
    skModify:"Изменить",skOperation:"Операция",skApply:"Применить",skLegend:"Пунктиром показан исходный объект. Сплошной линией выделен результат.",
    skOps:{properties:"Свойства",offset:"Смещение",rotate:"Поворот",mirror:"Зеркальная копия",rectArray:"Прямоугольный массив",
      polarArray:"Круговой массив",trim:"Обрезать отрезок",extend:"Удлинить до границы"},
    skFields:{a:"Точка 1",b:"Точка 2",origin:"Базовая точка",pivot:"Центр поворота",axisA:"Начало оси",axisB:"Конец оси",
      start:"Начальный угол, °",end:"Конечный угол, °",angle:"Угол, °",at:"Положение линии",r:"Радиус, мм",
      layer:"Слой",text:"Надпись",d:"Смещение, мм",cols:"Столбцов",rows:"Строк",dx:"Шаг X, мм",dy:"Шаг Y, мм",
      n:"Всего объектов",sweep:"Угол заполнения, °",turn:"Поворачивать копии",keep:"Оставить исходный объект",cut:"Удалить участок, мм",tip:"Удлинить конец",
      vertices:"Вершины X,Y по одной на строку",center:"Центр",height:"Высота на листе, мм"},
    badLabelSize:"Высота на листе от 1,5 до 20 мм. Проверьте угол поворота.",
    skHints:{properties:"Координаты в мм. Допустимы выражения, например 320/2.",rotate:"Положительный угол отсчитывается против часовой стрелки.",
      mirror:"Ось задаётся двумя разными точками.",rectArray:"Число строк и столбцов включает исходный объект. Шаг может быть отрицательным.",
      polarArray:"Полный круг распределяет объекты равномерно. Для дуги оба конца включены.",
      trim:"Расстояния отсчитываются от первой точки. Границы образуют пересечения с другой геометрией.",
      extend:"До ближайшего пересечения на продолжении отрезка.",parallel:"Положительное значение смещает влево по направлению отрезка.",
      offset:"Положительное значение увеличивает контур, отрицательное уменьшает. Многоугольник должен быть выпуклым."},
    fromStart:"Начало",fromEnd:"Конец",skAfter:"Всего после правки",offsetLimit:"Смещение неприменимо или контур схлопывается",
    arraySize:"От 2 до 512 объектов. Проверьте угол и шаг массива.",arrayOverlap:"Получаются совпадающие объекты. Проверьте центр и угол.",
    badTransform:"Такую геометрию изменить нельзя",unchangedEdit:"Задайте изменения",skVertices:"Замкнутый контур"
  },
  en:{
    skModify:"Modify",skOperation:"Operation",skApply:"Apply",skLegend:"Dashed lines show the original. Solid highlights show the result.",
    skOps:{properties:"Properties",offset:"Offset",rotate:"Rotate",mirror:"Mirror",rectArray:"Rectangular array",
      polarArray:"Polar array",trim:"Trim line",extend:"Extend to boundary"},
    skFields:{a:"Point 1",b:"Point 2",origin:"Base point",pivot:"Rotation centre",axisA:"Axis start",axisB:"Axis end",
      start:"Start angle, °",end:"End angle, °",angle:"Angle, °",at:"Dimension position",r:"Radius, mm",
      layer:"Layer",text:"Text",d:"Offset, mm",cols:"Columns",rows:"Rows",dx:"X spacing, mm",dy:"Y spacing, mm",
      n:"Total objects",sweep:"Fill angle, °",turn:"Rotate copies",keep:"Keep original",cut:"Remove interval, mm",tip:"End to extend",
      vertices:"Vertices X,Y, one per line",center:"Centre",height:"Paper height, mm"},
    badLabelSize:"Use a paper height of 1.5 to 20 mm and a valid rotation.",
    skHints:{properties:"Millimetres. You can enter expressions such as 320/2.",rotate:"Positive angles rotate counterclockwise.",
      mirror:"Specify two distinct points on the mirror axis.",rectArray:"Rows and columns include the original. Spacing may be negative.",
      polarArray:"A full circle spaces items evenly. A partial array includes both ends.",
      trim:"Distances measured from the first point. Intersections with other geometry form the boundaries.",
      extend:"Extend to the nearest intersection beyond the endpoint.",parallel:"Positive values offset to the left of the oriented line.",
      offset:"Positive values expand the contour. Negative values shrink it. Polygons must be convex."},
    fromStart:"Start",fromEnd:"End",skAfter:"Objects after edit",offsetLimit:"Offset not supported or the outline collapses",
    arraySize:"Use 2 to 512 objects. Check spacing and sweep.",arrayOverlap:"Coincident copies. Check the centre and sweep.",
    badTransform:"Unsupported geometry",unchangedEdit:"Enter a change",skVertices:"Closed outline"
  }
};
export function itemName(i,t){
  if(i.type==="symbol")return t("symbol");
  if(i.type==="polygon")return t("skVertices");
  return t("skTools")[i.type]||i.type;
}
export function attachModify({$,t,element,num,makeScene,commit}){
  const box=$("modifyBox"),tool=$("changeTool"),inputs=$("changeSettings"),ok=$("changeApply"),state=$("changeStatus");
  let items,id,cut,obj,view,timer,fields;
  function option(select,key,text){
    const op=element("option",text);op.value=key;select.append(op);
  }
  function field(key,value,choices=null){
    const label=element("label",t("skFields")[key]);
    const toggle=typeof value==="boolean";
    const e=element(choices?"select":key==="vertices"?"textarea":"input");
    fields[key]=e;e.id="modify-"+key;e.name=key;label.htmlFor=e.id;
    if(choices)for(const [v,s] of choices)option(e,v,s);
    if(toggle){e.type="checkbox";e.checked=value;label.prepend(e);}
    else{
      e.value=Array.isArray(value)?value.join(","):value;
      e.maxLength=key==="text"?128:key==="vertices"?14000:180;
      e.spellcheck=false;label.append(e);
    }
    if(["text","layer","vertices","tip","cut"].includes(key)||toggle)label.className=toggle?"toggle":"span";
    inputs.append(label);
  }
  function controls(){
    inputs.replaceChildren();fields={};
    const [a,b]=obj.points,op=tool.value;
    $("changeHelp").textContent=t("skHints")[op==="offset"&&obj.type==="line"?"parallel":op];
    switch(op){
      case "properties":{
        if(obj.type==="polyline"||obj.type==="polygon")field("vertices",obj.points.map(p=>p.join(",")).join("\n"));
        else if(obj.type==="note"){
          field("origin",a);field("angle",obj.rotation??0);field("height",obj.height??3.5);field("text",obj.text);
        }
        else if(obj.type==="symbol"){field("origin",a);field("angle",obj.rotation);}
        else if(obj.r!=null){
          field("center",a);field("r",obj.r);
          if(obj.type==="arc"){field("start",obj.start);field("end",obj.end);}
        }else{
          field("a",a);field("b",b);
          if(obj.at!=null)field("at",obj.at);
        }
        if(obj.layer)field("layer",obj.layer,[["outline",t("outline")],["grid",t("axisLayer")]]);
        break;
      }
      case "offset":field("d",5);break;
      case "rotate":field("pivot",[0,0]);field("angle",90);field("keep",false);break;
      case "mirror":field("axisA",[0,0]);field("axisB",[0,100]);field("keep",true);break;
      case "rectArray":field("cols",3);field("rows",2);field("dx",obj.r?obj.r*3:100);field("dy",obj.r?obj.r*3:100);break;
      case "polarArray":field("pivot",[0,0]);field("n",6);field("sweep",360);field("turn",true);break;
      case "trim":field("cut",0,cut.parts.map(({start,end},i)=>[i,num(start,6)+" … "+num(end,6)]));break;
      case "extend":field("tip",0,cut.extensions.map(({side,length},i)=>[i,t(side)+" (+"+num(length,6)+")"]));break;
    }
    update();
  }
  const val=k=>fields[k].value;
  const n=k=>number(val(k).replaceAll(",","."));
  const p=k=>coordinate(val(k));
  function edited(){
    const layer=fields.layer?.value;
    switch(obj.type){
      case "polygon": case "polyline":
        return segment(obj.type,val("vertices").trim().split(/\r?\n/).map(s=>coordinate(s)),layer);
      case "line":return segment("line",[p("a"),p("b")],layer);
      case "arc":return roundPart(p("center"),n("r"),layer,n("start"),n("end"));
      case "circle":return roundPart(p("center"),n("r"),layer);
      case "note":return label(p("origin"),val("text"),n("height"),n("angle"));
      case "symbol":return placement(obj.sym,p("origin"),n("angle"));
      case "dimX":case "dimY":return segment(obj.type,[p("a"),p("b"),[n("at"),n("at")]]);
      default:throw Error("badTransform");
    }
  }
  function change(){
    switch(tool.value){
      case "properties":return [edited()];
      case "offset":return [offset(obj,n("d"))];
      case "rotate":return [rotate(obj,p("pivot"),n("angle"))];
      case "mirror":return [mirror(obj,p("axisA"),p("axisB"))];
      case "rectArray":return rectangular(obj,n("cols"),n("rows"),n("dx"),n("dy"));
      case "polarArray":return polar(obj,p("pivot"),n("n"),n("sweep"),fields.turn.checked);
      case "trim":return cut.parts[n("cut")].build();
      case "extend":return cut.extensions[n("tip")].build();
      default:throw Error("badTransform");
    }
  }
  function preview(next){
    const scene=makeScene([obj,...next]);
    for(const it of scene.shapes){
      it.color=it.entity.index===0?"#f9b873":"#64f0c2";
      it.dash=it.entity.index===0;
    }
    view.load(scene);
  }
  function error(e){
    ok.disabled=true;state.classList.add("bad");state.textContent=t(e.message);
  }
  function update(apply=false){
    clearTimeout(timer);
    try{
      const changed=change();
      const keep=fields.keep?.checked||["rectArray","polarArray","offset"].includes(tool.value);
      const result=applyChange(items,id,changed,keep);
      if(!apply)preview(changed);
      if(changed.length===1&&JSON.stringify(changed[0])===JSON.stringify(obj)){
        ok.disabled=true;state.classList.remove("bad");state.textContent=t("unchangedEdit");return;
      }
      state.textContent=t("skAfter")+"  "+result.items.length;
      state.classList.remove("bad");ok.disabled=false;
      if(apply){commit(result);box.close();}
    }catch(e){if(!apply)preview([]);error(e);}
  }
  tool.onchange=controls;
  inputs.oninput=()=>{clearTimeout(timer);ok.disabled=true;timer=setTimeout(()=>update(),70);};
  $("modifyForm").onsubmit=e=>{e.preventDefault();update(true);};
  box.addEventListener("close",()=>{if(box.open)return;clearTimeout(timer);items=obj=cut=fields=null;inputs.replaceChildren();view.load(makeScene([]));});
  return (list,index)=>{
    id=index;items=list;obj=list[id];cut=cuts(items,id);
    $("modifyTitle").textContent=itemName(obj,t)+"  #"+(id+1);
    tool.replaceChildren();
    for(const k of optionsFor(obj,cut))option(tool,k,t("skOps")[k]);
    box.showModal();
    if(!view){
      view=new Viewer($("changeView"),{scale(){},move(){},pick(){}});
      view.setTool("pan");view.grid=false;
    }
    view.resize();controls();tool.focus({preventScroll:true});
  };
}
