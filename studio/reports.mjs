// File names and tag values are plain text. A register is a blank, literal
// template. Unlike a read-only CSV it must round-trip without cell rewriting.
export function cell(value) {
  let s=String(value??"");
  if(typeof value==="string"&&/^\s*[=+\-@\t\r]/.test(s))s="'"+s;
  return '"'+s.replaceAll('"','""')+'"';
}
export function csv(rows) {
  return new Blob(["\ufeff",rows.map(row=>row.map(cell).join(";")).join("\r\n"),"\r\n"],
    {type:"text/csv;charset=utf-8"});
}
function safe(s) {
  return typeof s==="string"&&s.trim()&&!/[\u0000-\u001f]/.test(s)&&!/^\s*[=+\-@]/.test(s);
}
export function attributes(doc,name) {
  const groups=new Map();
  for(const e of doc.entities){
    if(e.type!=="INSERT"||!e.block||!e.attributes?.length)continue;
    const key=e.block.toUpperCase();
    if(!groups.has(key))groups.set(key,{name:e.block,rows:[],tags:new Set()});
    const group=groups.get(key);
    const values=new Map();
    for(const a of e.attributes){
      const tag=a.tag.toUpperCase();
      if(values.has(tag)||!safe(tag)||tag.trim()!==tag||tag.length>255||
        ["DRAWING","LAYOUT","BLOCK","HANDLE"].includes(tag))group.unsupported=true;
      values.set(tag,a.text);
      group.tags.add(tag);
    }
    const ids=[name,e.layout,e.block,e.handle];
    if(!ids.every(safe)||group.tags.size>60)group.unsupported=true;
    group.rows.push({ids,values});
  }
  return [...groups.values()].sort((a,b)=>b.tags.size-a.tags.size||a.name.localeCompare(b.name));
}
export function register(group,blank=true) {
  if(!group||group.unsupported||group.rows.length>4096)throw Error("REGISTER");
  const tags=[...group.tags].sort();
  const header=["DRAWING","LAYOUT","BLOCK","HANDLE",...tags];
  const result=csv([header,...group.rows.map(row=>[...row.ids,...tags.map(k=>blank?"":row.values.get(k))])]);
  if(result.size>262144)throw Error("REGISTER");
  return result;
}

function entryKey(r) {
  return JSON.stringify([r.space,r.units,r.layer.toUpperCase(),r.type,r.block.toUpperCase()]);
}
function add(acc,key,source) {
  let row=acc.get(key);
  if(!row){
    row={layer:source.layer,type:source.type,block:source.block,space:source.space,units:source.units,
      count:0,length:0,area:0,lines:0,areas:0,byFile:new Map()};
    acc.set(key,row);
  }
  return row;
}
export function summarize(doc,name) {
  const papers=new Map((doc.papers||[]).map(p=>[p.name,p.units])),data=new Map();
  for(const e of doc.entities){
    const model=e.layout==="Model",key=e.layout.toLowerCase();
    const units=model?doc.insunits:papers.get(e.layout)??(Object.hasOwn(doc.paper_units||{},key)?doc.paper_units[key]:0);
    const row={...e,space:model?"model":"sheets",units,block:e.block||""};
    const item=add(data,entryKey(row),row);
    item.count++;
    if(Number.isFinite(e.length_xy)){item.length+=e.length_xy;item.lines++;}
    if(Number.isFinite(e.area_xy)){item.area+=e.area_xy;item.areas++;}
  }
  return {name,data,sha256:doc.sha256,total:doc.entities.length,issues:doc.review.total};
}
export function groupFiles(files,space,shared,search=""){
  const acc=new Map(),q=search.toLowerCase().trim();
  for(const [i,file] of files.entries()){
    for(const [key,r] of file.data){
      if(r.space!==space||q&&![r.block,r.layer,r.type].some(s=>s.toLowerCase().includes(q)))continue;
      const item=add(acc,key,r);
      item.count+=r.count;item.byFile.set(i,r.count);
      item.length+=r.length;item.lines+=r.lines;
      item.area+=r.area;item.areas+=r.areas;
    }
  }
  return [...acc.values()].filter(r=>!shared||r.byFile.size>=2)
    .sort((a,b)=>b.byFile.size-a.byFile.size||b.count-a.count||a.layer.localeCompare(b.layer));
}
export function inventoryCSV(rows,files){
  const header=["SPACE","INSUNITS","LAYER","TYPE","BLOCK","FILES","COUNT","LENGTH_XY","LENGTH_COUNT",
    "AREA_XY","AREA_COUNT",...files.map(f=>f.name)];
  return csv([header,...rows.map(r=>[
    r.space,r.units,r.layer,r.type,r.block,r.byFile.size,r.count,
    r.lines?r.length:null,r.lines,r.areas?r.area:null,r.areas,
    ...files.map((_,i)=>r.byFile.get(i)||0)
  ])]);
}

export const reportMessages={
  ru:{
    reports:"Таблицы",reviewSet:"Ведомость",attrTab:"Атрибуты",selectSet:"Выбрать файлы",scope:"Область",
    sheetScope:"Все листы",shared:"Только в нескольких файлах",findRow:"Слой, тип или блок",
    selectedSet:"Файлов",members:"Кол-во",sumLength:"Длина XY",sumArea:"Площадь XY",fileCount:"Файлы",
    setHelp:"До 16 DWG или DXF, суммарно до 64 МиБ. Считаются объекты верхнего уровня. Длины и площади даны в единицах чертежа для поддерживаемых фигур.",
    inventorySave:"Выгрузить CSV",sharedHelp:"Значения с разными единицами идут отдельными строками.",
    setError:"Выберите от 1 до 16 разных DWG или DXF общим объёмом до 64 МиБ.",
    setLimit:"Слишком много групп. Разделите комплект.",issues:"Замечания",original:"Открытый файл",
    attrHelp:"Выберите блок и скачайте пустой бланк. Заполните только изменяемые поля в CSV UTF-8. Оставьте имена файлов, листов и ID без изменений. Храните номера с ведущими нулями как текст.",
    attrNone:"В этом файле нет вставок с атрибутами.",attrUnready:"Для работы с CSV откройте отдельный DWG или DXF без правок. Параметры созданной модели меняются в редакторе.",
    attrFile:"Загрузить CSV",newReg:"Пустой бланк",oldReg:"Текущие значения",selectBlock:"Имя блока",tag:"Тег",preview:"Изменений",
    templateLimit:"Для бланка нужны однозначные теги и безопасные для таблицы имена. Пределы составляют 60 тегов и 256 КиБ.",
    regPreview:"Правки не применены. Проверьте каждую строку и размещение текста.",compareCopy:"Сравнить копию",reviewSource:"Исходный файл",noChange:"В CSV нет изменённых значений.",
    regError:"Проверьте кодировку и размер CSV.",regStale:"Файл изменился. Откройте его заново.",sheetTag:"Блок",byFile:"Состав комплекта",groupCount:"Строк",firstPage:"Назад",nextPage:"Далее"
  },
  en:{
    reports:"Tables",reviewSet:"Inventory",attrTab:"Attributes",selectSet:"Choose files",scope:"Scope",
    sheetScope:"All layouts",shared:"In multiple files only",findRow:"Layer, type or block",
    selectedSet:"Files",members:"Count",sumLength:"Length XY",sumArea:"Area XY",fileCount:"Files",
    setHelp:"Up to 16 DWG or DXF files and 64 MiB total. Counts cover top-level objects. XY lengths and areas are in drawing units for supported shapes.",
    inventorySave:"Export CSV",sharedHelp:"Different units are listed in separate rows.",
    setError:"Select 1 to 16 different DWG or DXF files, up to 64 MiB total.",
    setLimit:"Too many groups. Split the set.",issues:"Findings",original:"Current drawing",
    attrHelp:"Choose a block and download a blank register. Fill only the cells you want to change in the UTF-8 CSV. Keep drawing names, layouts and IDs. Store numbers with leading zeros as text.",
    attrNone:"No inserts with attributes in this file.",attrUnready:"Open a standalone DWG or DXF with no pending edits to use a register. Edit generated model parameters in the designer.",
    attrFile:"Load CSV",newReg:"Blank register",oldReg:"Current values",selectBlock:"Block name",tag:"Tag",preview:"Changes",
    templateLimit:"Use unique tags and spreadsheet-safe identifiers. Maximum 60 tags and 256 KiB.",
    regPreview:"The edits are staged. Review each row and check the text fit.",compareCopy:"Compare copy",reviewSource:"Source file",noChange:"No changed values in the register.",
    regError:"Check CSV encoding and size.",regStale:"The source changed. Reopen it.",sheetTag:"Block",byFile:"Files in set",groupCount:"Rows",firstPage:"Previous",nextPage:"Next"
  }
};

export function attachReports({$,t,element,pressed,post,download,saveJSON,unit,num,kind,stem,active,canRegister,compare,isBusy,nativeAvailable,nativeCopy,reviseFile}){
  const dialog=$("reportBox"),pageSize=40;
  let generation=0,files=[],rows=[],page=0,groups=[],cache=null;
  function hideMessages(){$("reportError").hidden=true;$("reportStatus").hidden=true;}
  function notice(msg,error=false){
    hideMessages();
    const el=$(error?"reportError":"reportStatus");
    el.textContent=msg;el.hidden=false;
  }
  function tab(attrs){
    pressed($("inventoryTab"),!attrs);pressed($("attrsTab"),attrs);
    $("inventory").hidden=attrs;$("attributeEditor").hidden=!attrs;
    hideMessages();
  }
  function table(where,heads,data){
    const grid=element("table"),head=element("thead"),tr=element("tr");
    for(const title of heads){
      const th=element("th",title);
      th.scope="col";tr.append(th);
    }
    head.append(tr);grid.append(head);
    const body=element("tbody");
    for(const cells of data){
      const row=element("tr");
      for(const value of cells)row.append(element("td",value));
      body.append(row);
    }
    grid.append(body);
    where.replaceChildren(data.length?grid:element("p",t("noMatch")));
    where.scrollTop=0;where.scrollLeft=0;
  }
  function render(){
    const pages=Math.max(1,Math.ceil(rows.length/pageSize));
    const start=page*pageSize;
    const titles=["layer","type","sheetTag","fileCount","members","sumLength","sumArea","units"].map(t);
    table($("reportGrid"),titles,rows.slice(start,start+pageSize).map(r=>[
      r.layer,kind(r),r.block,r.byFile.size,r.count,
      r.lines?num(r.length):"",r.areas?num(r.area):"",unit(r.units)
    ]));
    $("reportPage").textContent=(page+1)+" / "+pages;
    $("reportBack").disabled=!page;$("reportNext").disabled=page+1>=pages;
    $("saveSet").disabled=!rows.length;
    $("setTitle").textContent=t("selectedSet")+" "+files.length+" · "+t("groupCount")+" "+rows.length+" · "+
      t("count")+" "+rows.reduce((n,r)=>n+r.count,0);
  }
  function filter(){
    page=0;
    rows=groupFiles(files,$("reportSpace").value,$("commonRows").checked,$("filterSet").value);
    render();
  }
  function update(data){
    files=data;
    $("commonRows").checked=false;
    $("commonRows").disabled=files.length===1;
    $("filterSet").value="";
    $("fileList").replaceChildren(...files.map(f=>element("li",f.name+" · "+t("count")+" "+f.total+" · "+t("issues")+" "+f.issues)));
    $("setDetails").open=files.length>1;
    filter();
  }
  async function readFiles(input){
    if(!input.length)return;
    if(input.length>16||new Set(input.map(f=>f.name.toLowerCase())).size!==input.length||
       input.some(f=>!/\.(dwg|dxf)$/i.test(f.name)||f.size>16777216)||
       input.reduce((n,f)=>n+f.size,0)>67108864){notice(t("setError"),true);return;}
    const id=++generation,pending=[];
    let total=0;
    $("pickFiles").disabled=$("attrsTab").disabled=true;
    try{
      for(const [i,file] of input.entries()){
        notice((i+1)+" / "+input.length+" · "+file.name);
        const doc=await post("scene",file);
        if(id!==generation)return;
        const summary=summarize(doc,file.name);
        total+=summary.data.size;
        if(total>100000)throw Error(t("setLimit"));
        pending.push(summary);
      }
      update(pending);hideMessages();
    }catch(error){
      if(id===generation)notice((input[pending.length]?.name||"")+" · "+error.message,true);
    }finally{
      if(id===generation)$("pickFiles").disabled=$("attrsTab").disabled=false;
    }
  }
  $("filterSet").oninput=filter;
  $("reportSpace").onchange=$("commonRows").onchange=filter;
  $("reportBack").onclick=()=>{if(page){page--;render();}};
  $("reportNext").onclick=()=>{if((page+1)*pageSize<rows.length){page++;render();}};
  $("saveSet").onclick=()=>download(inventoryCSV(rows,files),"CADBereit-"+$("reportSpace").value+".csv");
  $("pickFiles").onclick=()=>$("inputSet").click();
  $("inputSet").onchange=e=>{const files=Array.from(e.target.files);e.target.value="";readFiles(files);};
  $("inventoryTab").onclick=()=>tab(false);
  $("attrsTab").onclick=()=>tab(true);

  function clearRegister(){
    cache=null;
    $("registerActions").hidden=true;
    $("changeGrid").hidden=true;
    $("changeGrid").replaceChildren();
    hideMessages();
  }
  function exportRegister(blank){
    clearRegister();
    try{
      const group=groups[$("namedBlock").selectedIndex];
      download(register(group,blank),stem()+(blank?"-blank.csv":"-attributes.csv"));
    }catch{notice(t("templateLimit"),true);}
  }
  $("namedBlock").onchange=clearRegister;
  $("getBlank").onclick=()=>exportRegister(true);
  $("getRegister").onclick=()=>exportRegister(false);
  $("pickRegister").onclick=()=>$("inputRegister").click();
  $("inputRegister").onchange=async e=>{
    const file=e.target.files[0];e.target.value="";
    if(!file)return;
    clearRegister();
    if(file.size>262144){notice(t("regError"),true);return;}
    const id=++generation,src=active(),dwg=src.doc.source_type==="DWG";
    $("registerInputs").inert=true;$("inventoryTab").disabled=true;
    notice(t("loading"));
    try{
      const csv=new TextDecoder("utf-8",{fatal:true}).decode(await file.arrayBuffer());
      const plan=await post("register",src.file,JSON.stringify({name:src.file.name,csv}));
      if(id!==generation)return;
      if(plan.source_sha256!==src.doc.sha256)throw Error(t("regStale"));
      if(!plan.change_count){notice(t("noChange"));return;}
      const operations=plan.proposal.operations;
      const copy=dwg?null:new File([await reviseFile(src,operations)],stem()+"-fields.dxf");
      if(id!==generation)return;
      const map=new Map(src.doc.entities.map(item=>[item.handle?.toUpperCase(),item]));
      table($("changeGrid"),[t("layout"),t("sheetTag"),"ID",t("tag"),t("before"),t("after")],operations.map(op=>{
        const item=map.get(op.handle.toUpperCase());
        return [item?.layout,item?.block,op.handle,op.tag,op.old,op.value];
      }));
      cache={plan,copy};
      $("writeCopy").lastElementChild.textContent=t(dwg?"patch":"saveDXF");
      $("checkCopy").hidden=dwg;$("changeGrid").hidden=false;$("registerActions").hidden=false;
      $("nativeFields").hidden=!dwg||!nativeAvailable();
      notice(t("preview")+" "+plan.change_count+". "+t("regPreview")+(dwg?" "+t(nativeAvailable()?"nativeNote":"dwgNote"):""));
    }catch(err){
      if(id===generation)notice(err instanceof TypeError?t("regError"):err.message,true);
    }finally{
      if(id===generation){$("registerInputs").inert=false;$("inventoryTab").disabled=false;}
    }
  };
  $("writeCopy").onclick=()=>{
    if(!cache)return;
    const {plan,copy}=cache;
    if(copy)download(copy,copy.name);
    else saveJSON({action:"edit",drawing:plan.drawing,source_sha256:plan.source_sha256,
      dry_run:true,operations:plan.proposal.operations},stem()+".edits.json");
  };
  $("nativeFields").onclick=async()=>{
    if(!cache)return;
    const target=cache;
    const file=await nativeCopy(active(),target.plan.proposal.operations,"-fields");
    if(file&&cache===target){
      cache.copy=file;$("checkCopy").hidden=false;
      $("nativeFields").hidden=true;$("writeCopy").lastElementChild.textContent=t("saveDWG");
      notice(t("nativeOK"));
    }
  };
  $("checkCopy").onclick=()=>{
    const copy=cache?.copy;
    if(!copy)return;
    dialog.close();compare(copy);
  };
  dialog.addEventListener("close",()=>{
    generation++;files=[];rows=[];groups=[];cache=null;
    for(const name of ["reportGrid","fileList","changeGrid","namedBlock"])$(name).replaceChildren();
  });
  function show(input){
    if(!active()||isBusy()||dialog.open)return;
    const {file,doc}=active();
    clearRegister();tab(false);$("filterSet").placeholder=t("findRow");
    $("registerInputs").inert=$("inventoryTab").disabled=$("attrsTab").disabled=$("pickFiles").disabled=false;
    $("reportSpace").value="model";
    update([summarize(doc,file.name)]);
    const allowed=canRegister();
    groups=allowed?attributes(doc,file.name):[];
    $("registerInputs").hidden=!groups.length;
    $("registerFile").textContent=file.name+" · "+t(!allowed?"attrUnready":!groups.length?"attrNone":"reviewSource");
    for(const group of groups)$("namedBlock").append(element("option",group.name+" ("+group.rows.length+")"));
    dialog.showModal();
    if(input)readFiles(input);
  }
  $("tables").onclick=()=>show();
  return show;
}
