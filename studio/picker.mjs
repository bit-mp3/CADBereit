import {builtins,extractSymbols,drawPreview} from "./symbols.mjs";
import {availableSymbols} from "./sketch.mjs";

export const pickerMessages={
  ru:{
    symbol:"Блок",pickSymbol:"Выбрать блок",symbolTitle:"Библиотека блоков",chooseSymbol:"Вставить",
    symbolBuilt:"Встроенные",symbolOpen:"Из чертежа",symbolLoad:"Загрузить DXF или DWG",symbolSource:"Источник",
    symbolUnits:"Для импорта нужны единицы модели. Выберите их вручную.",symbolUnit:"Единицы исходного блока",
    symbolInfo:"Размеры в мм. Блоки из файла переносятся как плоская геометрия с базовой точкой, без атрибутов, цветов, динамических свойств и связей. Проверьте размер перед вставкой.",
    symbolSearch:"Найти блок",unsupportedSymbol:"Эту геометрию нельзя перенести без потерь",omittedSymbols:"Пропущено определений",
    symbolsReady:"Доступно блоков",symbolEmpty:"Подходящих блоков нет",symbolAt:"Точка вставки",autoUnits:"По файлу",
    symbolRotation:"Поворот блока в градусах",symbolInserted:"Выбран блок",namePrefix:"Коллектор",
    libraryNames:{Стояк_110:"Стояк 110",Трап:"Трап",Диффузор:"Диффузор",Шахта:"Шахта",Решётка:"Решётка",Коллектор:"Коллектор"}
  },
  en:{
    symbol:"Block",pickSymbol:"Choose block",symbolTitle:"Block library",chooseSymbol:"Insert",
    symbolBuilt:"Built-in",symbolOpen:"From drawing",symbolLoad:"Load DXF or DWG",symbolSource:"Source",
    symbolUnits:"The source drawing has no supported units. Specify its units.",symbolUnit:"Source block units",
    symbolInfo:"Sizes are in mm. Imported blocks retain planar geometry and a base point. Attributes, colours, dynamic behaviour and links are discarded. Verify the size before insertion.",
    symbolSearch:"Find a block",unsupportedSymbol:"Unsupported block geometry",omittedSymbols:"Skipped definitions",
    symbolsReady:"Available blocks",symbolEmpty:"No matching blocks",symbolAt:"Insertion point",autoUnits:"From file",
    symbolRotation:"Block rotation in degrees",symbolInserted:"Selected block",namePrefix:"Manifold",
    libraryNames:{Стояк_110:"Riser 110",Трап:"Floor drain",Диффузор:"Diffuser",Шахта:"Shaft",Решётка:"Grille",Коллектор:"Manifold"}
  }
};
export function displayName(s,t){
  if(!s.builtin)return s.name;
  const raw=s.name.split("_AP_").pop(),map=t("libraryNames");
  if(Object.hasOwn(map,raw))return map[raw];
  const [base,n]=raw.split("_");
  return Object.hasOwn(map,base)?map[base]+" "+n:raw;
}
export function attachPicker({$,t,element,button,pressed,num,post,current,local,onPick}){
  let loaded=null,generation=0,external=false,list=[],selected=null;
  let custom=[];
  const dialog=$("symbolsBox"),search=$("symbolFilter"),container=$("symbolList"),status=$("symbolStatus");
  const info=$("symbolContext"),units=$("symbolUnits");
  const ready=fetch("/catalog.json").then(res=>res.json()).then(data=>{
    const all=builtins(data);
    for(const s of all)availableSymbols.set(s.name,s);
    return all;
  }).catch(()=>[]);
  function pick(item){
    selected=item;$("useSymbol").disabled=!item;
    for(const [index,b] of [...container.querySelectorAll("button")].entries())pressed(b,list[index]===item);
    info.textContent=item?displayName(item,t)+" · "+item.size.map(q=>num(q)).join(" × ")+" mm":"";
  }
  function render(){
    const filter=search.value.toLowerCase().trim();
    let symbols=Array.from(availableSymbols.values()),omitted=[];
    const ext=external===true?loaded:null,draft=external==="draft";
    if(draft)symbols=custom;
    $("symbolDraft").hidden=!custom.length;
    $("symbolUnits").hidden=!ext;$("symbolOpen").disabled=!loaded;
    pressed($("symbolOpen"),!!ext);pressed($("symbolBuilt"),!external);pressed($("symbolDraft"),draft);
    const cap=$("symbolCaption");
    cap.textContent=draft?t("skBlocks"):ext?.name||"CADBereit";
    container.replaceChildren();list=[];pick(null);status.classList.remove("bad");
    if(ext){
      try{({symbols,omitted}=extractSymbols(ext.doc,Number(units.value)||ext.doc.insunits));}
      catch(e){status.textContent=t(e.message);status.classList.add("bad");return;}
    }
    list=symbols.filter(s=>!filter||[displayName(s,t),s.name].some(n=>n.toLowerCase().includes(filter)));
    status.textContent=(list.length?t("symbolsReady")+" "+list.length:t("symbolEmpty"))+
      (omitted.length?" · "+t("omittedSymbols")+" "+omitted.length:"");
    for(const s of list){
      const b=button("",()=>pick(s),null,"symbol-card"),canvas=element("canvas");
      canvas.width=300;canvas.height=148;canvas.setAttribute("aria-hidden","true");b.title=s.name;
      b.append(canvas,element("strong",displayName(s,t)),element("small",s.size.map(n=>num(n)).join(" × ")+" mm"));
      b.ondblclick=()=>{pick(s);$("useSymbol").click();};
      container.append(b);drawPreview(canvas,s);pressed(b,false);
    }
    if(list.length===1)pick(list[0]);
    container.scrollTop=0;
  }
  function tab(ext){
    external=ext;search.value="";render();
  }
  $("symbolBuilt").onclick=()=>tab(false);
  $("symbolDraft").onclick=()=>tab("draft");
  $("symbolOpen").onclick=()=>tab(true);
  $("loadSymbols").onclick=()=>$("symbolFile").click();
  $("symbolFile").onchange=async e=>{
    const file=e.target.files[0];e.target.value="";
    if(!file)return;
    const id=++generation;
    try{
      if(!/\.(dxf|dwg)$/i.test(file.name)||file.size>16777216)throw Error(t("inputError"));
      $("symbolPanel").inert=true;status.textContent=t("loading");$("useSymbol").disabled=true;
      const doc=await post("scene",file);
      if(id!==generation)return;
      loaded={doc,name:file.name};units.value="0";tab(true);
    }catch(error){
      if(id===generation){
        status.textContent=error.code==="DWG_BACKEND_UNAVAILABLE"?t("needsRuntime"):error.message;
        status.classList.add("bad");pick(null);
      }
    }finally{if(id===generation)$("symbolPanel").inert=false;}
  };
  units.onchange=render;search.oninput=render;
  $("useSymbol").onclick=()=>{
    if(!selected)return;
    const s=selected;dialog.close();onPick(s);
  };
  dialog.onclose=()=>{generation++;container.replaceChildren();list=[];selected=null;};
  async function open(){
    await ready;
    const active=current();custom=local();
    if(!loaded&&active){loaded={doc:active.doc,name:active.file.name};units.value="0";}
    $("symbolPanel").inert=false;search.placeholder=t("symbolSearch");tab(false);
    dialog.showModal();
  }
  function release(){loaded=null;custom=[];}
  return {open,ready,release};
}
