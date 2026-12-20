import {newFloor,floorSource,readFloor,floorGeometry,splitRoom,mergeRoom,addOpening,floorLimits} from "./floor.mjs";

export const floorMessages={
  ru:{
    floorNew:"План этажа",floorEdit:"Править план",floorHeading:"План этажа",floorSelection:"Объект",floorShell:"Параметры этажа",
    floorPreview:"Предварительный план с помещениями, перегородками и проёмами",floorBlank:"Пустой контур",
    floorHint:"Выберите на плане комнату, стену или проём. Тяните перегородку за ось, проём вдоль стены. Шаг 50 мм. Точное положение задайте в полях.",
    floorArea:"Площадь",floorSquare:"м²",floorCount:"Помещений",floorSheet:"Листов",floorScale:"План",floorDim:"Внутренние размеры, мм",
    floorW:"Ширина",floorD:"Глубина",floorT:"Наружная стена",floorP:"Перегородки",floorH:"Высота",floorCX:"Разрез 1-1 по X",
    floorLabels:"На печатном плане",floorNone:"Без подписей",floorNumbers:"Только номера",floorAll:"Номер, название и площадь",
    floorRoom:"Помещение",floorWall:"Перегородка",floorDoor:"Дверь",floorWindow:"Окно",floorNameLabel:"Название",floorNum:"Номер",
    floorNames:{west:"Западная стена",east:"Восточная стена",south:"Южная стена",north:"Северная стена"},
    floorSplitX:"Разделить по X",floorSplitY:"Разделить по Y",floorMergeButton:"Убрать стену с её проёмами",
    floorPlaceDoor:"Добавить дверь",floorPlaceWindow:"Добавить окно",floorRemove:"Убрать проём",
    floorWidth:"Ширина, мм",floorHeight:"Высота, мм",floorSill:"Низ проёма, мм",floorHinge:"Петли",floorSwingLabel:"Открывание",
    floorStart:"В начале",floorEnd:"В конце",floorAt:"Положение оси",floorOpeningAt:"Центр проёма",floorIn:"Внутрь",floorOut:"Наружу",
    floorDir:{west:"Влево",east:"Вправо",south:"Вниз",north:"Вверх"},floorEnds:["Слева","Справа","Снизу","Сверху"],
    floorData:"Проверьте конфигурацию плана.",floorBounds:"Размеры в целых мм. Проверьте диапазон поля.",
    floorCut:"Проведите разрез в пределах этажа.",floorCutWall:"Линия разреза проходит вдоль перегородки.",
    floorNarrow:"После изменения чистый размер помещения меньше 800 мм. Измените положение перегородки.",
    floorMaxRooms:"В редакторе доступно до 8 помещений.",floorMaxOpenings:"В редакторе доступно до 13 проёмов.",
    floorName:"Введите название и номер без специальных полей.",floorNumber:"Такой номер уже есть у другого помещения.",
    floorOpening:"Проверьте высоту и ширину проёма. Верх должен помещаться в стене.",
    floorJunction:"Проём попал на стык или край стены. Оставьте 60 мм с обеих сторон.",
    floorOverlap:"Между проёмами должно остаться 60 мм.",floorLeaf:"Створка задевает другую стену. Измените размер или положение.",
    floorIsolated:"Нет прохода от входа к помещениям",floorSwing:"Зоны открывания дверей могут пересекаться. Проверьте ход створок.",
    floorAbove:"Часть проёмов вне плоскости плана на высоте 1200 мм.",floorMerge:"Сначала уберите примыкающие дочерние перегородки.",
    floorNoSpace:"Для нового проёма не хватает свободного места.",floorSplitSpace:"Проёмы мешают поставить перегородку. Сдвиньте их или выберите другое направление.",
    floorBadInput:"Исправьте отмеченные поля или нажмите Esc для возврата.",floorLength:"Длина",floorLevel:"Этаж",floorRoomsLabel:"Комнаты",
    floorWallsLabel:"Стены",floorHolesLabel:"Проёмы",floorSection:"Разрез",floorReset:"Вернуть пример",floorInvalid:"Не удалось открыть план. Попробуйте сохранить исходный AP."
  },
  en:{
    floorNew:"Floor plan",floorEdit:"Edit floor plan",floorHeading:"Floor plan",floorSelection:"Object",floorShell:"Floor settings",
    floorPreview:"Floor preview with rooms, partitions and openings",floorBlank:"Empty shell",
    floorHint:"Select a room, wall or opening in the plan. Drag a partition by its axis or an opening along its wall. The drag step is 50 mm. Use the fields for exact positions.",
    floorArea:"Floor area",floorSquare:"m²",floorCount:"Rooms",floorSheet:"Sheets",floorScale:"Plan",floorDim:"Inside dimensions, mm",
    floorW:"Width",floorD:"Depth",floorT:"Outer wall",floorP:"Partitions",floorH:"Height",floorCX:"Section 1-1 at X",
    floorLabels:"Printed room labels",floorNone:"No labels",floorNumbers:"Numbers only",floorAll:"Number, name and area",
    floorRoom:"Room",floorWall:"Partition",floorDoor:"Door",floorWindow:"Window",floorNameLabel:"Name",floorNum:"Number",
    floorNames:{west:"West wall",east:"East wall",south:"South wall",north:"North wall"},
    floorSplitX:"Divide along X",floorSplitY:"Divide along Y",floorMergeButton:"Remove partition and its openings",
    floorPlaceDoor:"Add door",floorPlaceWindow:"Add window",floorRemove:"Remove opening",
    floorWidth:"Width, mm",floorHeight:"Height, mm",floorSill:"Sill height, mm",floorHinge:"Hinge",floorSwingLabel:"Opens",
    floorStart:"At start",floorEnd:"At end",floorAt:"Axis position",floorOpeningAt:"Opening centre",floorIn:"Inside",floorOut:"Outside",
    floorDir:{west:"Left",east:"Right",south:"Down",north:"Up"},floorEnds:["Left","Right","Bottom","Top"],
    floorData:"Check the floor configuration.",floorBounds:"Use whole millimetres within the field limits.",
    floorCut:"Keep the section inside the floor.",floorCutWall:"The section plane runs along a partition.",
    floorNarrow:"The change leaves less than 800 mm of clear space. Adjust the partition position.",
    floorMaxRooms:"The editor supports up to 8 rooms.",floorMaxOpenings:"The editor supports up to 13 openings.",
    floorName:"Enter a name and a number without fields or special commands.",floorNumber:"A different room already has this number.",
    floorOpening:"Check the opening size. Its top must fit below the wall height.",
    floorJunction:"Opening touches a wall joint or edge. Leave 60 mm on each side.",
    floorOverlap:"Leave 60 mm between openings.",floorLeaf:"Door leaf hits another wall. Change size or position.",
    floorIsolated:"Rooms without a path from an entrance",floorSwing:"Swing zones may overlap. Check the door leaves.",
    floorAbove:"Some openings lie outside the plan cut at 1200 mm.",floorMerge:"Remove attached child partitions first.",
    floorNoSpace:"Not enough clear space for a new opening.",floorSplitSpace:"Openings prevent the split. Move them or choose another direction.",
    floorBadInput:"Fix the marked fields or press Esc to revert.",floorLength:"Length",floorLevel:"Floor",floorRoomsLabel:"Rooms",
    floorWallsLabel:"Walls",floorHolesLabel:"Openings",floorSection:"Section",floorReset:"Restore example",floorInvalid:"Could not open this plan. Try saving the AP source."
  }
};

const SVG="http://www.w3.org/2000/svg";
function svg(name,attrs={},content){
  const node=document.createElementNS(SVG,name);
  for(const [k,v] of Object.entries(attrs))node.setAttribute(k,String(v));
  if(content!=null)node.textContent=content;
  return node;
}
function preview(canvas,data,g,selected,t,num){
  const w=canvas.clientWidth,h=canvas.clientHeight,small=w<540||h<400;
  if(!w||!h)return;
  const {W,D,T}=data,pad=small?38:78,top=small?50:90;
  const k=Math.max(.0001,Math.min((w-pad*2)/(W+2*T),(h-top*2)/(D+2*T)));
  const x=a=>w/2+(a-W/2)*k,y=b=>h/2-(b-D/2)*k;
  const root=document.createDocumentFragment(),cyan="#6fe1ed",accent="#ffab70",stroke="#d6e5f4";
  function group(key,drag=false){
    const attrs={"data-pick":key};if(drag)attrs["data-drag"]=1;
    const target=svg("g",attrs);root.append(target);return target;
  }
  function line(node,a,b,color,width=1,dash="none"){
    node.append(svg("line",{x1:x(a[0]),y1:y(a[1]),x2:x(b[0]),y2:y(b[1]),stroke:color,"stroke-width":width,"stroke-dasharray":dash}));
  }
  function text(node,cx,cy,s,size=13,color=stroke,opts={}){
    node.append(svg("text",{x:cx,y:cy,"font-size":size,fill:color,"text-anchor":"middle","dominant-baseline":"central",...opts},s));
  }
  function rect(node,r,fill,border="none",width=1){
    node.append(svg("rect",{x:x(r.x),y:y(r.v),width:(r.u-r.x)*k,height:(r.v-r.y)*k,fill,stroke:border,"stroke-width":width}));
  }
  for(const r of g.rooms){
    const key="room:"+r.id,node=group(key),sel=selected===key;
    const isolated=g.isolated.includes(r);
    rect(node,r,sel?"#294c67":isolated?"#3e3330":"#1c2938");
    const cx=x((r.u+r.x)/2),cy=y((r.v+r.y)/2),width=(r.u-r.x)*k,height=(r.v-r.y)*k;
    const maxWidth=width-12,size=small?11:14;
    const name=r.number+"   "+r.name,full=maxWidth>name.length*size*.73&&height>48;
    const roomName=full?name:r.number;
    if(maxWidth>=roomName.length*size*.61&&height>size+5){
      text(node,cx,cy-(full?11:0),roomName,size,isolated?"#ffbb86":sel?"#9df4ff":"#e6eff9",{"font-weight":600});
      if(full)text(node,cx,cy+12,num(r.area,2)+" "+t("floorSquare"),size-1,"#b7cde0");
    }
  }
  for(const wall of g.walls){
    const key="wall:"+wall.id,node=group(key,!wall.outer),sel=selected===key;
    const b={...wall.bounds};
    if(wall.outer&&!wall.vertical){b.x-=T;b.u+=T;}
    rect(node,b,sel?"#f59958":"#62798e",sel?accent:"#b7cada",1.3);
    const a=wall.vertical?[wall.at,wall.start]:[wall.start,wall.at],z=wall.vertical?[wall.at,wall.end]:[wall.end,wall.at];
    line(node,a,z,"transparent",Math.max(14,wall.thickness*k));
    if(sel&&!wall.outer){
      // The midpoint can be occupied by an opening. Put the grip on the
      // longest solid span so that the door does not take pointer capture.
      const gaps=g.holes.filter(o=>o.wall===wall.id).sort((a,b)=>a.at-b.at);
      let start=wall.start,span=0,at=start;
      for(const o of [...gaps,{at:wall.end,width:0}]){
        const end=o.at-o.width/2;
        if(end-start>span){span=end-start;at=(start+end)/2;}
        start=o.at+o.width/2;
      }
      const p=wall.vertical?[wall.at,at]:[at,wall.at];
      node.append(svg("circle",{cx:x(p[0]),cy:y(p[1]),r:5,stroke:"#1d2835",fill:accent,"stroke-width":1.5}));
    }
  }
  for(const o of g.holes){
    const key="hole:"+o.id,node=group(key,true),sel=selected===key,c=sel?accent:cyan;
    const a=o.at-o.width/2,b=o.at+o.width/2,s=o.host.at,d=o.host.thickness/2;
    const point=(u,v)=>o.vertical?[v,u]:[u,v];
    const box=o.vertical?{x:s-d,y:a,u:s+d,v:b}:{x:a,y:s-d,u:b,v:s+d};
    if(!o.inCut){
      line(node,point(a,s),point(b,s),sel?accent:"#ffe4a3",3,"6 4");
      line(node,point(a,s),point(b,s),"transparent",Math.max(18,2*d*k));
      continue;
    }
    rect(node,box,sel?"#45372f":"#1c2938","#1c2938",1.6);
    for(const edge of [a,b])line(node,point(edge,s-d),point(edge,s+d),c,1.6);
    if(o.kind==="window"){
      for(const offset of [-.56,0,.56])line(node,point(a,s+d*offset),point(b,s+d*offset),c,1.15);
      line(node,point(o.at,s-d),point(o.at,s+d),c);
    }else{
      const [x0,y0]=o.pivot,[x1,y1]=o.shut,[x2,y2]=o.leaf;
      const sweep=(x1-x0)*(y2-y0)-(y1-y0)*(x2-x0)<0?1:0,r=k*o.width;
      line(node,o.pivot,o.leaf,c,1.7);
      node.append(svg("path",{d:"M"+x(x1)+" "+y(y1)+" A "+r+" "+r+" 0 0 "+sweep+" "+x(x2)+" "+y(y2),fill:"none",stroke:c,"stroke-width":1.2}));
    }
    line(node,point(a,s),point(b,s),"transparent",Math.max(18,2*d*k));
    if(sel)line(node,point(a,s),point(b,s),c,3);
  }
  const dimColor="#a1c0de",offset=(small?18:32)/k,base=D+T+offset,left=-T-offset;
  const dim=group("floor");
  line(dim,[0,base],[W,base],dimColor);line(dim,[left,0],[left,D],dimColor);
  for(const x1 of [0,W])line(dim,[x1,D+T+3/k],[x1,base+5/k],dimColor);
  for(const y1 of [0,D])line(dim,[-T-3/k,y1],[left-5/k,y1],dimColor);
  const midX=x(W/2),cutX=x(data.CX);
  const widthLabel=Math.abs(midX-cutX)<48?midX+(cutX<=midX?52:-52):midX;
  text(dim,widthLabel,y(base)-10,W,small?11:14,dimColor);
  const a=x(left)-10,b=y(D/2);
  text(dim,a,b,D,small?11:14,dimColor,{transform:"rotate(-90 "+a+" "+b+")"});
  const section=group("section",true),color=selected==="section"?accent:"#84dda6";
  for(const [y1,j] of [[D+T,1],[-T,-1]]){
    const yy=y1+j*(small?12:22)/k;
    line(section,[data.CX,y1+j*2/k],[data.CX,yy],color,2);
    line(section,[data.CX,yy],[data.CX-12/k,yy],color,1.6);
    const t1=x(data.CX)-12,t2=y(yy);
    section.append(svg("path",{d:"M"+t1+" "+t2+"l5 -3v6z",fill:color}));
    const cx=x(data.CX),cy=y(yy)-j*(small?10:14);
    section.append(svg("circle",{cx,cy,r:small?8:11,stroke:color,fill:"#1d2835","stroke-width":1.25}));
    text(section,cx,cy,"1",small?10:12,color);
  }
  if(selected==="section")line(section,[data.CX,0],[data.CX,D],accent,1,"8 6 2 6");
  canvas.setAttribute("viewBox","0 0 "+w+" "+h);
  canvas.replaceChildren(root);
  return k;
}

export function attachFloor({$,t,element,button,num,confirmDiscard,getLang,validate,commit}){
  const dialog=$("floorDialog"),canvas=$("floorPreview"),pick=$("floorPick"),props=$("floorProps");
  const apply=$("floorApply"),error=$("floorError"),warning=$("floorWarning");
  let state,g,selected="floor",start,reopen=false,undo=[],redo=[],drag=null,k=1,busy=false,pending=false,flush=null;
  const dirty=()=>dialog.open&&(pending||JSON.stringify(state)!==start);
  const invalid=()=>props.querySelector('[aria-invalid="true"]');
  function problem(e){
    error.hidden=false;error.textContent=e.code?e.code+" · "+e.message:t(e.message);
    if(error.textContent===e.message&&!Object.hasOwn(floorMessages.en,e.message))error.textContent=t("floorInvalid");
    error.scrollIntoView({block:"nearest"});
  }
  function paint(data=state,geo=g){
    k=preview(canvas,data,geo,selected,t,num)||k;
    $("floorReadout").textContent=t("floorCount")+" "+geo.rooms.length+"    ·    "+t("floorArea")+" "+num(geo.area,2)+" "+t("floorSquare");
    $("floorBrief").textContent=t("floorScale")+" 1:"+geo.scale+"    ·    A3    ·    "+t("floorSheet")+" 3";
    warning.hidden=!geo.alerts.length;
    warning.textContent=geo.alerts.map(s=>t(s)+(s==="floorIsolated"?" "+geo.isolated.map(r=>r.number).join(", "):"")).join("  ");
  }
  function set(key="floor"){
    if(busy)return;
    selected=key;pending=false;flush=null;error.hidden=true;
    pick.replaceChildren();
    function option(parent,value,title){
      const el=element("option",title);el.value=value;parent.append(el);
    }
    function group(name){
      const el=element("optgroup");el.label=t(name);pick.append(el);return el;
    }
    option(pick,"floor",t("floorShell"));option(pick,"section",t("floorSection")+" 1-1");
    const rooms=group("floorRoomsLabel"),walls=group("floorWallsLabel"),openings=group("floorHolesLabel");
    for(const r of g.rooms)option(rooms,"room:"+r.id,r.number+" · "+r.name);
    for(const w of g.walls)option(walls,"wall:"+w.id,w.outer?t("floorNames")[w.id]:t("floorWall")+" · "+w.axis.toUpperCase()+" "+w.at);
    for(const h of g.holes)option(openings,"hole:"+h.id,h.mark+" · "+t(h.kind==="door"?"floorDoor":"floorWindow")+" "+h.width+"×"+h.height);
    pick.value=selected;
    if(!pick.value)pick.value=selected="floor";
    props.replaceChildren();
    const [kind,id]=selected.split(":");
    const meta=value=>props.append(element("div",value,"floor-meta wide"));
    function action(name,fn,cls=""){
      const b=button(t(name),()=>{
        if(invalid()){invalid().focus();return;}
        try{fn();}catch(e){problem(e);}
      },null,cls);b.id=name;props.append(b);
    }
    function field(name,title,value,change,opt={}){
      const {choices,wide=false,range,limit=8}=opt;
      const row=element("label",title,wide?"wide":"");
      const input=element(choices?"select":"input");
      input.id="fl-"+name;row.htmlFor=input.id;
      if(choices)for(const [v,s] of choices)option(input,v,s);
      else if(typeof value==="number"){
        input.type="number";input.step=1;input.inputMode="numeric";
        if(range){input.min=range[0];input.max=range[1];input.title=range.join(" ... ");}
      }else input.maxLength=limit;
      input.value=value;row.append(input);props.append(row);
      input.oninput=()=>{pending=true;flush=save;};
      function save(){
        if(busy||!input.isConnected||flush!==save)return;
        const next=structuredClone(state),v=typeof value==="number"?input.valueAsNumber:input.value.trim();
        try{
          if(!input.checkValidity()||typeof v==="number"&&!Number.isInteger(v))throw Error("floorBounds");
          change(next,v);
          const focused=document.activeElement===input;
          // Replacing a focused field can itself dispatch a change event.
          // Validate first, detach the handler, then rebuild the panel once.
          floorGeometry(next);
          input.onchange=null;
          revise(next);
          if(focused)$(input.id)?.focus({preventScroll:true});
        }catch(e){
          input.setAttribute("aria-invalid","true");input.setAttribute("aria-describedby","floorError");
          pending=true;problem(e);
        }
      }
      input.onchange=()=>{if(!pending)flush=save;save();};
      input.onkeydown=e=>{
        if(e.key==="Enter"&&!choices){e.preventDefault();save();}
      };
    }
    if(kind==="floor"||kind==="section"){
      meta(t("floorDim"));
      for(const key of ["W","D","H","T","P","CX"])field(key,t("floor"+key),state[key],(p,v)=>{p[key]=v;},
        {range:key==="CX"?[1,state.W-1]:floorLimits[key]});
      field("labels",t("floorLabels"),state.labels,(p,v)=>{p.labels=v;},
        {wide:true,choices:[["none",t("floorNone")],["room_numbers",t("floorNumbers")],["rooms",t("floorAll")]]});
    }else if(kind==="room"){
      const r=g.rooms.find(item=>item.id===id);
      meta(num(r.u-r.x)+" × "+num(r.v-r.y)+"   ·   "+num(r.area,2)+" "+t("floorSquare"));
      field("name",t("floorNameLabel"),r.name,(p,v)=>{p.rooms[id].name=v;},{wide:true,limit:36});
      field("number",t("floorNum"),r.number,(p,v)=>{p.rooms[id].number=v;},{wide:true});
      for(const axis of ["X","Y"])action("floorSplit"+axis,()=>revise(splitRoom(state,id,axis.toLowerCase()),"wall:"+id));
      for(const [side,wall] of Object.entries(r.edges)){
        action("floorSide"+side,()=>set("wall:"+wall));
        $("floorSide"+side).textContent=t("floorNames")[side];
      }
    }else if(kind==="wall"){
      const w=g.walls.find(item=>item.id===id);
      meta(t("floorLength")+" "+num(w.end-w.start)+"   ·   "+t("floorWidth")+" "+w.thickness);
      if(!w.outer)field("at",t("floorAt")+" "+w.axis.toUpperCase()+", "+(getLang()==="en"?"mm":"мм"),
        w.at,(p,v)=>{p.splits[id].at=v;},{wide:true});
      for(const name of ["Door","Window"])action("floorPlace"+name,()=>revise(addOpening(state,id,name.toLowerCase()),"hole:"+g.holes.length));
      if(!w.outer)action("floorMergeButton",()=>revise(mergeRoom(state,id),"room:"+id),"wide remove");
    }else{
      const o=g.holes[Number(id)],host=o.host;
      const change=key=>(p,v)=>{p.openings[id][key]=v;};
      meta(o.mark+"   ·   "+(host.outer?t("floorNames")[host.id]:t("floorWall")+" "+host.axis.toUpperCase()+" "+host.at));
      field("at",t("floorOpeningAt")+" "+(host.vertical?"Y":"X")+", "+(getLang()==="en"?"mm":"мм"),o.at,change("at"),{wide:true});
      field("width",t("floorWidth"),o.width,change("width"),{range:[300,4500]});
      field("height",t("floorHeight"),o.height,change("height"),{range:[300,state.H]});
      if(o.kind==="window")field("sill",t("floorSill"),o.sill,change("sill"),{wide:true,range:[0,state.H-o.height]});
      else{
        const i=host.vertical?2:0,ends=t("floorEnds"),side=t("floorDir");
        field("hinge",t("floorHinge"),o.hinge,change("hinge"),{choices:[["start",ends[i]],["end",ends[i+1]]]});
        field("swing",t("floorSwingLabel"),o.swing,change("swing"),{choices:host.outer?
          [["in",t("floorIn")],["out",t("floorOut")]]:
          [["in",host.vertical?side.east:side.south],["out",host.vertical?side.west:side.north]]});
      }
      action("floorRemove",()=>{
        const next=structuredClone(state);next.openings.splice(Number(id),1);revise(next,"wall:"+o.wall);
      },"wide remove");
    }
    $("floorUndo").disabled=!undo.length;$("floorRedo").disabled=!redo.length;
    paint();
  }
  function revise(next,key=selected){
    const geo=floorGeometry(next);
    if(JSON.stringify(next)!==JSON.stringify(state)){
      undo.push({state,selected});if(undo.length>80)undo.shift();redo=[];
    }
    state=next;g=geo;set(key);
  }
  function history(forward){
    if(busy||drag)return;
    const from=forward?redo:undo,to=forward?undo:redo;
    if(pending){set(selected);return;}
    if(!from.length)return;
    to.push({state,selected});
    const prev=from.pop();state=prev.state;g=floorGeometry(state);set(prev.selected);
  }
  function finishField(){
    if(pending)flush?.();
    if(pending||invalid()){
      invalid()?.focus({preventScroll:true});return false;
    }
    return true;
  }
  pick.onchange=()=>{
    const key=pick.value;
    if(finishField())set(key);else pick.value=selected;
  };
  $("floorUndo").onclick=()=>history(false);
  $("floorRedo").onclick=()=>history(true);
  $("floorShell").onclick=()=>{if(finishField())set();};
  $("floorBlank").onclick=()=>{
    if(!finishField())return;
    const next=newFloor(state.lang,true);
    for(const key of ["book","W","D","H","P","T","CX","labels"])next[key]=state[key];
    revise(next,"floor");
  };
  canvas.onpointerdown=e=>{
    if(busy||drag||e.button!==0)return;
    const hit=e.target.closest("[data-pick]"),key=hit?.dataset.pick||"floor";
    if(!finishField()){e.preventDefault();return;}
    set(key);
    if(!hit?.dataset.drag)return;
    const [kind,id]=key.split(":");
    const vertical=kind==="section"||kind==="wall"&&g.walls.find(w=>w.id===id).vertical||kind==="hole"&&!g.holes[Number(id)].vertical;
    drag={kind,id,x:e.clientX,y:e.clientY,vertical,pointer:e.pointerId};
    canvas.setPointerCapture(e.pointerId);
  };
  canvas.onpointermove=e=>{
    if(!drag||drag.pointer!==e.pointerId||busy)return;
    const delta=drag.vertical?e.clientX-drag.x:drag.y-e.clientY;
    if(Math.abs(delta)<3&&!drag.moved)return;
    drag.moved=true;canvas.setAttribute("data-moving","");drag.next=null;
    const next=structuredClone(state);
    const target=drag.kind==="wall"?next.splits[drag.id]:drag.kind==="hole"?next.openings[drag.id]:next;
    const key=drag.kind==="section"?"CX":"at";
    target[key]=Math.abs(delta)<3?target[key]:Math.round((target[key]+delta/k)/50)*50;
    try{
      const geo=floorGeometry(next);
      paint(next,geo);error.hidden=true;drag.next=next;
      $(key==="at"?"fl-at":"fl-CX").value=target[key];
    }catch(err){
      paint();problem(err);
    }
  };
  function end(e,applyChange){
    if(!drag||drag.pointer!==e.pointerId)return;
    const {next,moved}=drag;drag=null;canvas.removeAttribute("data-moving");
    if(canvas.hasPointerCapture(e.pointerId))canvas.releasePointerCapture(e.pointerId);
    if(applyChange&&next)revise(next);
    else if(moved){
      const msg=error.hidden?null:error.textContent;
      set(selected);
      if(msg&&applyChange){error.hidden=false;error.textContent=msg;}
    }
  }
  canvas.onpointerup=e=>end(e,true);
  canvas.onpointercancel=canvas.onlostpointercapture=e=>end(e,false);
  new ResizeObserver(()=>{if(dialog.open&&state)paint();}).observe(canvas);
  async function close(){
    if(!busy&&await confirmDiscard(dirty()))dialog.close();
  }
  $("floorExit").onclick=close;
  dialog.oncancel=e=>{
    e.preventDefault();
    if(pending){if(invalid())invalid().onchange=null;set(selected);}
    else close();
  };
  props.addEventListener("focusin",e=>{
    const bad=invalid();
    if(bad&&bad!==e.target)bad.focus({preventScroll:true});
  });
  dialog.onkeydown=e=>{
    if(e.key==="Escape"&&drag){e.preventDefault();end({pointerId:drag.pointer},false);return;}
    if(e.target.matches("input,select"))return;
    if((e.ctrlKey||e.metaKey)&&["z","y"].includes(e.key.toLowerCase())){
      e.preventDefault();history(e.shiftKey||e.key.toLowerCase()==="y");
    }
  };
  apply.onclick=async()=>{
    if(busy||drag)return;
    if(invalid()||pending){problem(Error("floorBadInput"));invalid()?.focus();return;}
    busy=true;dialog.setAttribute("aria-busy","true");error.hidden=true;
    const disabled=Array.from(dialog.querySelectorAll("input,select,button")).filter(c=>!c.disabled);
    for(const c of disabled)c.disabled=true;
    try{
      const code=floorSource(state);
      if(!readFloor(code))throw Error("floorInvalid");
      await validate(code,reopen);
      dialog.close();commit(code,reopen);
    }catch(e){problem(e);}
    finally{
      for(const c of disabled)c.disabled=false;
      dialog.removeAttribute("aria-busy");busy=false;
    }
  };
  return {dirty,open(parsed){
    state=parsed?.data??newFloor(getLang());g=floorGeometry(state);reopen=!!parsed;
    undo=[];redo=[];drag=null;start=JSON.stringify(state);
    dialog.showModal();set("floor");pick.focus({preventScroll:true});
  }};
}
