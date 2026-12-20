import {Viewer,prepare,color} from "./canvas.mjs";
import {applyChange,edits,dbxOperation,translation,points,reshapeable,vertexChange,canResizeText,canLayer,destination} from "./edits.mjs";
import {handleMessages,gripAt,gripAction,drawGrips} from "./handles.mjs";
import {creation,insertable} from "./additions.mjs";
import {attachInplace,hereMessages} from "./inplace.mjs";
import {attachPattern,patternMessages,canRepeat} from "./pattern.mjs";
import {windowSelection} from "./batch.mjs";
import {template,parameters,changeParameter,titleFields,setTitle} from "./templates.mjs";
import {reportMessages,attachReports,cell} from "./reports.mjs";
import {draftMessages,attachDrafting} from "./drafting.mjs";
import {readSketch,updateProject} from "./sketch.mjs";
import {pickerMessages} from "./picker.mjs";
import {modifyMessages} from "./modify.mjs";
import {reuseMessages,attachReuse} from "./reuse.mjs";
import {readFloor} from "./floor.mjs";
import {floorMessages,attachFloor} from "./floor-editor.mjs";
const $=id=>document.getElementById(id);
const all=s=>Array.from(document.querySelectorAll(s));
const icons={
  archive:"M3 4h18v5H3zM5 9v11h14V9M10 13h4",
  floor:"M3 3h18v18H3zM3 13h8m3 0h7M12 3v10M8 17v4",
  copy:"M8 8h13v13H8zM3 16V3h13v2",
  check:"M4 13l5 5L20 6",segment:"M5 19 19 5M3 17h4v4H3zM17 3h4v4h-4z",
  rect:"M3 5h18v14H3z",polyline:"M3 18 9 6l6 10 5-11M2 17h2v2H2zM19 4h2v2h-2z",
  circle:"M3 12a9 9 0 1 1 18 0 9 9 0 1 1-18 0M11 12h2m-1-1v2",
  arc:"M3 17Q4 4 20 6M2 16h3v3H2zM19 4h3v3h-3z",type:"M5 8V5h14v3M12 5v14M8 19h8",
  dimX:"M4 18V5m16 13V5M2 10h20M2 12l4-4m12 4 4-4",
  dimY:"M6 4h13M6 20h13M13 2v20M11 6l4-4m-4 20 4-4",
  folder:"M3 19V5a1 1 0 0 1 1-1h5l2 3h8a2 2 0 0 1 2 2v1M3 19h16l3-8H6z",
  sheet:"M5 3h9l5 5v13H5zM14 3v6h5M8 13h8M8 17h6",
  compare:"M10 5H3v14h7M14 5h7v14h-7M12 2v20M6 9h3M15 15h3",
  layers:"m12 3 10 5-10 5L2 8zM3 12l9 5 9-5M3 16l9 5 9-5",
  download:"M12 3v12m-5-5 5 5 5-5M4 15v5h16v-5",
  table:"M3 4h18v16H3zM3 9h18M3 14h18M10 4v16",
  picture:"M3 4h18v16H3zM3 17l6-6 4 4 3-3 5 5M15 8a1 1 0 1 0 2 0 1 1 0 1 0-2 0",
  globe:"M3 12a9 9 0 1 1 18 0 9 9 0 1 1-18 0M3 12h18M12 3c-5 4-5 14 0 18 5-4 5-14 0-18",
  down:"m6 9 6 6 6-6",close:"M6 6l12 12M6 18 18 6",sidebar:"M3 4h18v16H3zM9 4v16",
  search:"M16 10a6 6 0 1 1-12 0 6 6 0 0 1 12 0m-2 5 6 6",
  pointer:"M5 3l15 10-7 1-4 7z",hand:"M7 12V6a1.5 1.5 0 0 1 3 0v5-7a1.5 1.5 0 0 1 3 0v7-6a1.5 1.5 0 0 1 3 0v7-4a1.5 1.5 0 0 1 3 0v7a7 7 0 0 1-12 5l-4-6q0-3 2-2l2 2z",
  ruler:"M3 15 15 3l6 6L9 21zM6 12l3 3m0-6 2 2m1-5 3 3",
  polygon:"M5 7 18 5l1 14-14-2zM3 5h4v4H3zM16 3h4v4h-4zM17 17h4v4h-4zM3 15h4v4H3z",
  undo:"M9 5 4 10l5 5M4 10h10q6 0 6 6v2",redo:"m15 5 5 5-5 5m5-5H10q-6 0-6 6v2",
  plus:"M12 5v14M5 12h14",minus:"M5 12h14",
  fit:"M9 4H4v5m11-5h5v5M4 15v5h5m6 0h5v-5M8 9h8v6H8z",
  help:"M3 12a9 9 0 1 1 18 0 9 9 0 1 1-18 0M9 9a3 3 0 0 1 6 0c0 2-3 2-3 5m0 3v.1",
  info:"M3 12a9 9 0 1 1 18 0 9 9 0 1 1-18 0M12 11v6M12 7v.1",
  grid:"M4 4h16v16H4zM4 12h16M12 4v16",snap:"M4 4h16v16H4zM8 12h8M12 8v8",
  eye:"M2 12q10-15 20 0-10 15-20 0M9 12a3 3 0 1 0 6 0 3 3 0 1 0-6 0",
  off:"M3 3l18 18M6 6l-4 6q6 9 14 6M10 5q7-2 12 7l-3 4M9 11q0 5 5 4",
  isolate:"M8 4H4v4m12-4h4v4M4 16v4h4m8 0h4v-4M9 9h6v6H9z",
  edit:"m4 15 12-12 5 5L9 20l-5 1zM14 5l5 5",block:"m3 7 9-5 9 5v10l-9 5-9-5zM3 7l9 5 9-5M12 12v10"
};
function icon(name){
  const el=document.createElement("i");el.dataset.icon=name;el.setAttribute("aria-hidden","true");
  const svg=document.createElementNS("http://www.w3.org/2000/svg","svg");
  for(const [k,v] of Object.entries({viewBox:"0 0 24 24",fill:"none",stroke:"currentColor","stroke-linecap":"round","stroke-linejoin":"round","stroke-width":"1.75"}))svg.setAttribute(k,v);
  const p=document.createElementNS(svg.namespaceURI,"path");p.setAttribute("d",icons[name]);svg.append(p);el.append(svg);return el;
}
all("[data-icon]").forEach(el=>el.replaceWith(icon(el.dataset.icon)));
const messages={
  ru:{
    nativeSave:"Копия DWG через AutoCAD",nativeConfirm:"Доверяю файлу, создать копию",
    revisionSave:"Правки CADBereit JSON",revisionReady:"Пакет для команды revise сохранён. Исходник остался без изменений.",
    editLimits:"Лимит одной правки составляет 256 операций, 8192 новых вершины и 1 МиБ данных.",
    comparePending:"Для текущих правок нет сохранённой копии DWG. Сравнение начнётся с исходного файла. Правки из JSON не применяются.",
    nativeDetails:"AutoCAD Core Console откроет временную копию DWG на этом компьютере. Подтверждайте только для доверенного файла. После сохранения Studio повторно откроет копию, проверит объекты и запустит AUDIT. Исходник останется без изменений.",
    nativeBusy:"AutoCAD сохраняет и проверяет копию…",nativeOK:"Копия проверена в AutoCAD. AUDIT не нашёл ошибок.",
    nativeNote:"Можно получить проверенную копию DWG через AutoCAD или выгрузить JSON для предварительной проверки.",
    CORE_PATCH:"Для этой правки используйте пакет JSON. Проверьте тип объекта и блокировку слоёв.",
    CORE_VERIFY:"Проверка содержимого выявила расхождение. Копия не выдана.",
    CORE_DIMSTYLE:"Для размеров нужен десятичный стиль без допусков, префиксов, округления и второго набора единиц. Проверьте DIMLFAC = 1.",
    CORE_AUDIT:"Не удалось подтвердить нулевой результат AUDIT. Копия не выдана.",
    CORE_STALE:"Сверка с исходным DWG не прошла. Откройте его заново.",
    CORE_RUN:"AutoCAD не завершил операцию. Проверьте доступность Core Console и лицензии.",
    CORE_BUSY:"Подождите завершения предыдущей проверки.",CORE_LIMIT:"Превышен размер пакета или копии DWG.",
    CORE_IDENTITY:"Не удалось однозначно определить объекты DWG.",
    demo:"Пример",open:"Открыть",compare:"Сравнить",export:"Экспорт",language:"Switch to English",
    csv:"Ведомость объектов CSV",report:"Отчёт об изменениях JSON",png:"Снимок чертежа PNG",
    layers:"Слои",objects:"Объекты",changes:"Изменения",collapse:"Скрыть панель",search:"Поиск по чертежу",list:"Список чертежа",
    properties:"Свойства",clear:"Снять выделение",stage:"Чертёж",canvas:"Поле чертежа. Стрелки перемещают вид, плюс и минус меняют масштаб.",
    expand:"Показать панель",tools:"Инструменты",pick:"Выбор",pan:"Панорама",distance:"Расстояние",area:"Площадь",
    undo:"Отменить правку",redo:"Повторить правку",help:"Справка",zoomIn:"Приблизить",zoomOut:"Отдалить",fit:"Показать целиком",
    before:"До",overlay:"Наложение",after:"После",exitCompare:"Закрыть сравнение",finish:"Замкнуть",cancel:"Отмена",
    loading:"Читаю чертёж…",drop:"Откройте DWG, DXF или AP",layout:"Пространство",hint:"Колесо меняет масштаб. Зажмите колесо для сдвига.",
    grid:"Сетка",snap:"Привязка",compareTitle:"Сравнить ревизии",close:"Закрыть",choose:"Выбрать новую версию",
    demoDiff:"Сравнить с Flange-B.dxf",helpText:"Откройте DWG или текстовый DXF. Выберите объект на плане или найдите его на панели. Правки сохраняются в новой копии. Файлы обрабатываются локально.",
    limitNote:"Показана проекция на XY. Штриховка, видовые экраны и часть сложных объектов могут не отображаться. Перед выпуском проверьте оригинал в CAD.",
    restore:"Открыть пример",warnings:"Проверка чертежа",unsaved:"Есть несохранённые правки",discardText:"Продолжить и сбросить изменения в окне? Исходный файл сохранится.",discard:"Сбросить",
    basis:"Исходный файл",compareHint:"Выберите следующую ревизию того же чертежа. Объекты сопоставляются по идентификаторам, блоки по именам.",
    searchLayers:"Найти слой",searchObjects:"Тип, блок, текст или ID",searchChanges:"Найти изменение",visible:"Видимых слоёв",all:"Показать все",
    count:"Объектов",blocks:"Определений блоков",inserts:"Вставок блоков",units:"Единицы",groups:"Группы",layersCount:"Слоёв",sheets:"Листов",model:"Модель",
    type:"Тип",layer:"Слой",name:"Имя",rotation:"Поворот",scale:"Масштаб",radius:"Радиус",diameter:"Диаметр",length:"Длина",size:"Размер",point:"Точка",end:"Конец",
    text:"Текст",apply:"Применить",saveDXF:"Сохранить копию DXF",saveDWG:"Сохранить DWG",patch:"Правки для AutoCAD JSON",hideLayer:"Скрыть слой",showLayer:"Показать слой",isolate:"Изолировать слой",
    added:"Добавлено",removed:"Удалено",modified:"Изменено",noMatch:"Нет совпадений",more:"Показать ещё",first:"Укажите первую точку",next:"Укажите вторую точку",polygon:"Выберите вершины контура",measured:"Длина",unknown:"ед.",unscaled:"Единицы не заданы",
    noIssues:"В таблице объектов выбранного пространства нет пропусков или повторяющихся ID.",omitted:"Не отрисовано",ids:"Некорректные ID",noData:"В этом пространстве нет поддерживаемой геометрии.",
    source:"Исходник",exported:"Подготовлена проверенная копия DXF",savedPatch:"Пакет для AutoCAD подготовлен в режиме предварительной проверки.",changed:"Правка добавлена. При экспорте сохраните копию.",invalid:"Проверьте значение. Радиус должен быть положительным, текст не должен содержать поля AutoCAD.",
    failed:"Не удалось открыть файл. Выберите текстовый DXF в UTF-8 или поддерживаемый DWG.",needsRuntime:"Для DWG нужен адаптер CADBereit с .NET 8.",limit:"Превышен лимит. Откройте DXF до 16 МиБ или DWG до 8 МиБ.",
    compareWarning:"Есть пропуски идентификаторов или разные единицы. Проверьте сравнение в CAD.",incomplete:"Часть объектов не сравнивалась",same:"В пределах проверки изменений нет.",changeBlock:"Блок",also:"Сравнение учитывает объекты и определения блоков. Свойства таблиц и внешние ссылки не проверяются.",
    noEdit:"Правки доступны после выхода из сравнения.",dwgNote:"Для DWG экспортируется пакет правок с проверкой SHA-256. Для записи нужен AutoCAD.",
    hidden:"Слой скрыт",fitObject:"Показать на чертеже",working:"Чтение файла…",inputError:"Поддерживаются только файлы DWG и DXF.",chooseLayer:"Выделить слой",selected:"Выбрано",scaleBar:"Масштабная линейка",
    names:{Contour:"Контур",Bores:"Отверстия",Recess:"Уступы",Notes:"Выноски",Dims:"Размеры",Axes:"Осевые линии"},
    kinds:{LINE:"Отрезок",CIRCLE:"Окружность",INSERT:"Блок",ARC:"Дуга",DIMENSION:"Размер",TEXT:"Текст",MTEXT:"Многострочный текст",POLYLINE:"Полилиния",LWPOLYLINE:"Полилиния",ELLIPSE:"Эллипс",POINT:"Точка",SOLID:"Заливка"}
  },
  en:{
    nativeSave:"DWG copy via AutoCAD",nativeConfirm:"I trust this file, create copy",
    revisionSave:"CADBereit revision JSON",revisionReady:"Patch for the revise command saved. The original is unchanged.",
    editLimits:"One revision supports 256 operations, 8192 new vertices and up to 1 MiB of data.",
    comparePending:"There is no saved DWG copy for the current edits. Comparison will use the original file. JSON edits are not applied.",
    nativeDetails:"AutoCAD Core Console will open a temporary DWG copy on this computer. Confirm only for a trusted file. Studio reopens the saved copy, checks the objects and runs AUDIT. The original stays untouched.",
    nativeBusy:"AutoCAD is saving and checking the copy…",nativeOK:"Copy verified in AutoCAD. AUDIT found no errors.",
    nativeNote:"Save a verified DWG copy through AutoCAD or export JSON for a dry run.",
    CORE_PATCH:"Use the JSON request for this change. Check the entity type and locked layers.",
    CORE_VERIFY:"The saved content did not match the request. No copy was returned.",
    CORE_DIMSTYLE:"Use a decimal style with DIMLFAC = 1 and no tolerances, prefix, rounding increment or alternate units.",
    CORE_AUDIT:"A clean AUDIT could not be confirmed. No copy was returned.",
    CORE_STALE:"Source DWG mismatch. Reopen the drawing.",
    CORE_RUN:"AutoCAD did not complete the operation. Check Core Console and your AutoCAD license.",
    CORE_BUSY:"Wait for the previous check to finish.",CORE_LIMIT:"Edit list or DWG copy exceeds the limit.",
    CORE_IDENTITY:"Cannot identify DWG entities unambiguously.",
    demo:"Sample",open:"Open",compare:"Compare",export:"Export",language:"Переключить на русский",
    csv:"Object schedule CSV",report:"Change report JSON",png:"Drawing preview PNG",layers:"Layers",objects:"Objects",changes:"Changes",
    collapse:"Collapse panel",search:"Search drawing",list:"Drawing contents",properties:"Properties",clear:"Clear selection",stage:"Drawing",canvas:"Drawing viewport. Use arrow keys to pan and plus or minus to zoom.",
    expand:"Show panel",tools:"Tools",pick:"Select",pan:"Pan",distance:"Distance",area:"Area",undo:"Undo edit",redo:"Redo edit",help:"Help",zoomIn:"Zoom in",zoomOut:"Zoom out",fit:"Zoom extents",
    before:"Before",overlay:"Overlay",after:"After",exitCompare:"Exit comparison",finish:"Close polygon",cancel:"Cancel",loading:"Reading drawing…",drop:"Open a DWG, DXF or AP file",
    layout:"Space",hint:"Scroll to zoom. Hold the middle button to pan.",grid:"Grid",snap:"Snap",compareTitle:"Compare revisions",close:"Close",choose:"Select new revision",demoDiff:"Compare with Flange-B.dxf",
    helpText:"Open a DWG or text DXF. Pick an object on the drawing or find it in the side panel. Edits are saved to a new copy. Files are processed locally.",
    limitNote:"XY projection only. Hatches, viewports and some complex objects may be omitted. Verify the source in CAD before issuing.",restore:"Open sample",warnings:"Drawing checks",
    unsaved:"Unsaved edits",discardText:"Continue and discard the current edits? The source file stays intact.",discard:"Discard edits",basis:"Base file",compareHint:"Choose a revision of the same drawing. Entities are matched by handle, block definitions by name.",
    searchLayers:"Find a layer",searchObjects:"Type, block, text or ID",searchChanges:"Find a change",visible:"Visible layers",all:"Show all",count:"Objects",blocks:"Block definitions",inserts:"Block references",units:"Units",groups:"Groups",layersCount:"Layers",sheets:"Sheets",model:"Model",
    type:"Type",layer:"Layer",name:"Name",rotation:"Rotation",scale:"Scale",radius:"Radius",diameter:"Diameter",length:"Length",size:"Measurement",point:"Point",end:"End",text:"Text",apply:"Apply",
    saveDXF:"Save DXF copy",saveDWG:"Save DWG",patch:"AutoCAD edit request JSON",hideLayer:"Hide layer",showLayer:"Show layer",isolate:"Isolate layer",
    added:"Added",removed:"Removed",modified:"Modified",noMatch:"No matching items",more:"Show more",first:"Pick first point",next:"Pick second point",polygon:"Pick the polygon vertices",measured:"Length",unknown:"units",unscaled:"Unitless",
    noIssues:"No missing or duplicate IDs in this space.",omitted:"Not displayed",ids:"Invalid IDs",noData:"No supported geometry in this space.",
    source:"Source",exported:"Verified DXF copy is ready",savedPatch:"Prepared a dry-run request for AutoCAD.",changed:"Edit staged. Export a copy to save it.",invalid:"Use a positive radius or valid text without AutoCAD fields.",
    failed:"Cannot open this file. Select a UTF-8 text DXF or a supported DWG.",needsRuntime:"The DWG adapter requires .NET 8.",limit:"File too large. Open a DXF up to 16 MiB or DWG up to 8 MiB.",
    compareWarning:"Missing IDs or inconsistent units. Check the comparison in CAD.",incomplete:"Some entities were not compared",same:"No changes in the compared records.",changeBlock:"Block",also:"Comparison covers entities and block definitions. Table properties and external files are outside its scope.",
    noEdit:"Exit comparison to edit the drawing.",dwgNote:"Export a patch bound to the DWG's SHA-256. AutoCAD is required to apply it.",
    hidden:"Layer hidden",fitObject:"Zoom to object",working:"Reading file…",inputError:"Select a DWG or DXF file.",chooseLayer:"Select layer",selected:"Selected",scaleBar:"Scale bar",names:{},kinds:{}
  }
};
Object.assign(messages.ru,{
  reviewExport:"Отчёт проверки JSON",reviewOK:"Проверяемых отклонений не найдено.",reviewCount:"Проверено объектов",reviewInfo:"Проверка исходного файла. Нажмите на замечание, чтобы найти объект. Совпадения могут быть намеренными.",reviewLimit:"Показаны первые замечания. Полный список доступен через inspect с запросом audit.",
  rules:{invalid_handle:"Нет корректного ID",duplicate_handle:"Повтор ID",invalid_geometry:"Неполные координаты",invalid_radius:"Некорректный радиус",zero_length:"Нулевая длина",empty_text:"Пустой текст",dimension_override:"Размер задан вручную",missing_block:"Нет определения блока",zero_scale:"Нулевой масштаб блока",invalid_tag:"Пустой или повторный тег",coincident:"Совпадающая геометрия"},
  album:"Комплект из двух листов А4",titleFields:"Основная надпись и нумерация",
  titleLabels:{code:"Шифр",object:"Объект",organization:"Организация",section:"Раздел",stage:"Стадия",start:"Первый номер",total:"Всего листов",volume:"Номер в томе"},
  create:"Создать",template:"Шаблон",newProject:"Параметры чертежа",plate:"Монтажная пластина",room:"Помещение в плане и разрезе",custom:"Своя модель",
  build:"Построить",building:"Построение…",modelAP:"Исходник AP",modelDWG:"Чертёж DWG",modelPDF:"Листы PDF",modelProject:"Проект APROJ",
  issueSet:"Весь комплект ZIP",issueComplete:"В архиве DWG, DXF, PDF, проект и отчёт.",issueDXF:"Архив с DXF, PDF и проектом. DWG недоступен. Проверьте адаптер и .NET 8 x64.",
  issueWarnings:"Предупреждений в report.json",issueLimit:"Не удалось собрать полный комплект до 64 МиБ. Проверьте листы или экспортируйте файлы отдельно.",
  editModel:"Изменить параметры",inputError:"Выберите DWG, текстовый DXF, исходник AP или проект APROJ.",
  projectNote:"У проекта сохраняются стили и встроенные ресурсы. Меняйте параметры и поля штампа. Для изменения состава объектов откройте исходник AP.",drop:"Откройте DWG, DXF, AP или APROJ",
  invalidProject:"Не удалось открыть проект CADBereit.",
  params:{W:"Ширина",D:"Глубина",H:"Высота",T:"Стена",A:"Отступ",R:"Радиус",plateB:"Крепёж R",roomB:"Дверь"},
  invalidParam:"Укажите число для каждого параметра.",standalone:"Одна модель AP до 256 КиБ. Внешние файлы недоступны."
});
Object.assign(messages.en,{
  reviewExport:"Review report JSON",reviewOK:"No issues found by these checks.",reviewCount:"Entities checked",reviewInfo:"Original file review. Pick a finding to locate it. Overlaps can be intentional.",reviewLimit:"First findings shown. Use inspect with audit to page through all results.",
  rules:{invalid_handle:"Invalid ID",duplicate_handle:"Repeated ID",invalid_geometry:"Missing coordinates",invalid_radius:"Invalid radius",zero_length:"Zero length",empty_text:"Empty text",dimension_override:"Manual dimension text",missing_block:"Missing block definition",zero_scale:"Zero block scale",invalid_tag:"Empty or duplicate tag",coincident:"Coincident geometry"},
  album:"Two A4 sheets",titleFields:"Title block and sheet numbering",
  titleLabels:{code:"Drawing code",object:"Project",organization:"Organization",section:"Discipline",stage:"Stage",start:"First number",total:"Total sheets",volume:"Volume page"},
  create:"Create",template:"Template",newProject:"Drawing parameters",plate:"Mounting plate",room:"Room plan and section",custom:"Custom model",
  build:"Build drawing",building:"Building…",modelAP:"AP source",modelDWG:"DWG drawing",modelPDF:"PDF sheets",modelProject:"APROJ project",
  issueSet:"Full drawing set ZIP",issueComplete:"ZIP includes DWG, DXF, PDF, project and report.",issueDXF:"ZIP includes DXF, PDF and project. DWG unavailable. Check the adapter and .NET 8 x64.",
  issueWarnings:"Warnings in report.json",issueLimit:"Could not create a complete set within 64 MiB. Check the sheets or export individual files.",
  editModel:"Edit parameters",inputError:"Select a DWG, text DXF, AP source or APROJ project.",
  projectNote:"Styles and embedded assets stay with the project. Edit parameters and title fields here. To change the list of objects open the AP source.",drop:"Open DWG, DXF, AP or APROJ",
  invalidProject:"Could not open this CADBereit project.",
  params:{W:"Width",D:"Depth",H:"Height",T:"Wall",A:"Offset",R:"Radius",plateB:"Bolt radius",roomB:"Door"},
  invalidParam:"Enter a number for every parameter.",standalone:"One standalone AP model up to 256 KiB. No external files."
});
for(const language of ["ru","en"])Object.assign(messages[language],reportMessages[language],draftMessages[language],pickerMessages[language],modifyMessages[language],reuseMessages[language],floorMessages[language],handleMessages[language],hereMessages[language],patternMessages[language]);
let lang=new URL(window.location.href).searchParams.get("lang")==="en"?"en":"ru";
const t=k=>messages[lang][k]??k;
const label=(el,s)=>{el.title=s;el.setAttribute("aria-label",s);};
const pressed=(el,on)=>el.setAttribute("aria-pressed",on?"true":"false");
function element(tag,txt,cls){
  const el=document.createElement(tag);if(txt!=null)el.textContent=txt;if(cls)el.className=cls;return el;
}
function button(txt,action,symbol,cls){
  const b=element("button",null,cls);b.type="button";if(symbol)b.append(icon(symbol));if(txt)b.append(element("span",txt));b.onclick=action;return b;
}
function list(el,pairs){
  el.replaceChildren();
  for(const [key,v] of pairs)el.append(element("dt",key),element("dd",v));
  return el;
}
function num(n,max=3){return n.toLocaleString(lang,{maximumFractionDigits:max,useGrouping:false});}
function unit(code){
  const ru=lang==="ru";
  return ({1:ru?"дюйм":"in",2:ru?"фут":"ft",4:ru?"мм":"mm",5:ru?"см":"cm",6:ru?"м":"m",7:ru?"км":"km",13:ru?"мкм":"µm"})[code]||t("unknown");
}
const keyOf=e=>e?.handle?.toUpperCase();
let current=null,base=null,tab="layers",limit=160,busy=false,selected=null,undo=[],redo=[],toastTimer;
let space="Model",openedViaPanel=false;
let nativeAvailable=false;
let nextTemporary=0;
const pointChoice=new WeakMap();
const small=()=>matchMedia("(max-width:760px)").matches;
const view=new Viewer($("canvas"),{
  pick:(e,add)=>{
    if(add&&e&&canSelectMany()){
      const items=new Set(view.selection);if(items.has(e))items.delete(e);else items.add(e);
      selectMany([...items]);
    }else choose(e);
    if(e&&small())panel(true);
  },
  canBox:canSelectMany,
  box:(a,b,add)=>{
    const items=windowSelection(view.scene.shapes.filter(it=>view.visible(it)&&!it.clip),a,b,s=>s.entity);
    selectMany(add?[...new Set([...view.selection,...items])]:items);
    if(items.length&&small())panel(true);
  },
  grip:(q,r)=>canGrip()?gripAt(view,selected,q,r):null,
  release:g=>{
    if(!canGrip()||selected!==g.e)return;
    if(g.index!=null)pointChoice.set(g.e,g.index);
    if(g.target){
      const action=gripAction(g);
      if(action)commit([action]);else toast(t("badEdge"),true);
    }else if(g.index!=null){properties();$("vertexX")?.focus();}
  },
  overlay:c=>{if(canGrip())drawGrips(view,c,selected,pointChoice.get(selected));inplace.overlay(c);},
  draft:(q,click,shift)=>inplace.pointer(q,click,shift),
  bottomInset:()=>$("drawBar").hidden?0:$("drawBar").offsetHeight+30,
  leave:()=>inplace.leave(),
  move:p=>{$("coords").textContent="X "+num(p[0],2)+"　 Y "+num(p[1],2);},
  measure:measurement,scale:(pixels,value)=>{
    $("scale").firstElementChild.textContent=num(value,6)+" "+unit(activeScene()?.units);
    $("scale").lastElementChild.style.width=pixels+"px";
  }
});
function recordNew(entities){
  return commit(entities.map(e=>{
    e.handle="+"+(++nextTemporary);e.proposed=true;
    return {e,field:"create",doc:current.doc};
  }));
}
const activeModel=()=>canSelectMany()&&space==="Model"?current.doc:null;
const pattern=attachPattern({$,t,unit,element,main:view,active:activeModel,record:recordNew,operations});
const inplace=attachInplace({$,t,view,button,label,pressed,num,choose,tool,toast,
  active:activeModel,
  hidePanel:()=>{if(small())panel(false);},
  record:e=>recordNew([e])
});
function canSelectMany(){return !!current&&!base&&!current.code;}
function editable(e){
  return canSelectMany()&&e?.handle&&!e.layer.includes("|")&&!view.scene.locked.has(e.layer.toLowerCase())
    &&!e.block?.includes("|")&&e.layout===space;
}
function canTranslate(e){
  return editable(e)&&e.move_anchor&&e.shape&&!e.attributes?.some(a=>a.layer&&
    (a.layer.includes("|")||view.scene.locked.has(a.layer.toLowerCase())))&&
    !(current.doc.source_type==="DWG"&&e.attributes?.length);
}
function canGrip(){
  return !busy&&view.tool==="pick"&&selected&&view.selection.has(selected)&&canTranslate(selected)&&!selected.mirror_x
    &&view.scene.shapes.some(it=>it.entity===selected&&view.visible(it));
}
function selectMany(items){
  if(items.length<2){choose(items[0]||null);return;}
  selected=null;view.select(items);openedViaPanel=false;
  renderList();properties();
}
function toast(msg,error=false){
  clearTimeout(toastTimer);
  const el=$("toast");el.textContent=msg;el.classList.toggle("error",error);el.hidden=false;
  toastTimer=setTimeout(()=>el.hidden=true,error?7000:3600);
}
function reportError(e){
  const message=e.code==="LIMIT"||e.message==="SCENE_LIMIT"?t("limit"):e.code==="DWG_BACKEND_UNAVAILABLE"?t("needsRuntime"):e.code==="ISSUE_SET"?t("issueLimit"):
    e.code?e.code+" · "+e.message:e.message==="EXT"?t("inputError"):t("failed");
  toast(message,true);
}
async function working(fn){
  if(busy)return;
  busy=true;$("busy").hidden=false;$("stage").setAttribute("aria-busy","true");
  $("panel").inert=true;document.querySelector("header").inert=true;
  try{await fn();}catch(e){reportError(e);}
  finally{
    busy=false;$("busy").hidden=true;$("stage").setAttribute("aria-busy","false");
    $("panel").inert=false;document.querySelector("header").inert=false;
  }
}
async function post(path,file,other){
  const header=new Uint8Array(4);new DataView(header.buffer).setUint32(0,file.size,true);
  const res=await fetch("/api/"+path,{method:"POST",headers:{"X-CADBereit":"studio","X-CADBereit-Lang":lang,"Content-Type":"application/octet-stream"},
    body:new Blob([header,file,other||""])});
  if(!res.ok){
    let data;try{data=await res.json();}catch{}
    throw Object.assign(Error(data?.message||"Read failed"),{code:data?.error});
  }
  if((path==="build"||path==="project")&&other==="zip"){
    if(res.headers.get("Content-Type")!=="application/zip")throw Error("issueLimit");
    return {blob:await res.blob(),dwg:res.headers.get("X-CADBereit-Drawing")==="dwg",warnings:Number(res.headers.get("X-CADBereit-Warnings"))};
  }
  return ["scene","register"].includes(path)?res.json():res.blob();
}
function reviseFile(src,ops){
  return post("revise",src.file,JSON.stringify({source_sha256:src.doc.sha256,operations:ops}));
}
function comparisonSource(doc){
  const ops=doc===current?operations():[];
  if(!ops.length)return {file:doc.file};
  const key=JSON.stringify(ops);
  if(doc.savedFile&&doc.savedFileOps===key)return {file:doc.savedFile};
  // A proposal download is not a drawing. A DXF can be regenerated from
  // the exact exported proposal, a DWG requires explicit AutoCAD approval.
  if(doc.doc.source_type==="DWG")return {file:doc.file,pending:true};
  if(doc.savedOps===key)return {file:doc.file,rebuild:ops};
  return {file:doc.file};
}
function changed(){return Boolean(current?.unsaved||JSON.stringify(operations())!==(current?.savedOps||"[]"));}
async function confirmDiscard(dirty=changed()){
  if(!dirty)return true;
  if($("confirmBox").open)return false;
  const el=$("confirmBox");el.returnValue="cancel";el.showModal();
  return new Promise(done=>el.addEventListener("close",()=>done(el.returnValue==="yes"),{once:true}));
}
async function example(letter="a",compare=false){
  const res=await fetch("/demo-"+letter);
  if(!res.ok)throw Error("DEMO");
  return load(new File([await res.blob()],"Flange-"+letter.toUpperCase()+".dxf"),compare,true);
}
async function load(file,compare=false,demo=false){
  if(!file||busy)return;
  if(!compare&&/\.ap$/i.test(file.name)){
    return working(async()=>{
      if(file.size>262144)throw Object.assign(Error(t("standalone")),{code:"AP"});
      designer(await file.text(),"custom",file.name.slice(0,-3));
    });
  }
  if(!(await confirmDiscard()))return;
  await working(async()=>{
    if(file.size>16777216)throw Error("SCENE_LIMIT");
    if(!compare&&/\.aproj$/i.test(file.name)){
      const bytes=await post("project",file,"dxf");
      const project=JSON.parse(await file.text());
      if(typeof project.source!=="string"||!Number.isSafeInteger(project.rev))
        throw Object.assign(Error(t("invalidProject")),{code:"APROJ"});
      return display(new File([bytes],file.name.slice(0,-6)+".dxf"),{code:project.source,project});
    }
    if(!/\.(dxf|dwg)$/i.test(file.name))throw Error("EXT");
    let prior=compare?(base||current):null;
    if(prior&&(undo.length||redo.length||prior.savedFile)){
      const {file:input,rebuild}=comparisonSource(prior);
      const source=rebuild?new File([await reviseFile(prior,rebuild)],stem()+"-rev.dxf"):input;
      prior={...prior,file:source,doc:await post("scene",source),savedOps:"[]",savedFile:null,savedFileOps:null};
    }
    await display(file,{prior,demo});
  });
}
async function display(file,{prior=null,demo=false,code=null,preset="custom",project=null}={}){
  const doc=await post("scene",file,prior?.file);
  if(!doc.layouts?.length)doc.layouts=["Model"];
  const layout=doc.layouts.includes(prior?.space)?prior.space:doc.layouts.includes("Model")?"Model":doc.layouts[0];
  const scene=prepare(doc,layout),other=prior?prepare(prior.doc,layout):null;
  clearTimeout(toastTimer);$("toast").hidden=true;
  base=prior;current={file,demo,doc,space:layout,code,preset,project};space=layout;undo=[];redo=[];
  view.hidden=new Set(doc.layers.filter(l=>l.off).map(l=>l.name));
  view.load(scene,other);view.isolated=null;selected=null;
  tool("pick");panel(!small());setTab(base?"changes":"layers");sync();
  if(doc.comparison?.units_changed||doc.comparison?.partial)toast(t("compareWarning"),true);
  else if(!scene.shapes.length)toast(t("noData"),true);
}
function panel(on){
  document.body.classList.toggle("collapsed",!on&&!small());
  document.body.classList.toggle("panel-open",on&&small());
}
function download(blob,name){
  const link=element("a");const url=URL.createObjectURL(blob);
  link.href=url;link.download=name;document.body.append(link);link.click();link.remove();
  setTimeout(()=>URL.revokeObjectURL(url),4000);
}
function saveJSON(value,name){download(new Blob([JSON.stringify(value,null,2)],{type:"application/json"}),name);}
function stem(){return current.file.name.replace(/\.(dwg|dxf)$/i,"");}
function filename(){
  $("filename").textContent=(changed()?"* ":"")+(base?base.file.name+" → ":"")+current.file.name;
  $("filename").title=$("filename").textContent;
  document.title=(changed()?"* ":"")+current.file.name+" | CADBereit Studio";
  $("example").hidden=!current.demo;
  const ops=operations(),dwg=current.doc.source_type==="DWG";
  $("saveLabel").textContent=t(dwg?ops.length?"patch":"saveDWG":"saveDXF");
  $("revisionSave").hidden=!ops.length||!!base;
  $("addHere").hidden=!inplace.available();
  $("nativeSave").hidden=!nativeAvailable||!dwg||!ops.length||!!base;
  // ObjectDBX rejects curved, tapered or thick polylines. Keep these
  // edits in the lossless revision format understood by the Core writer.
  $("save").hidden=dwg&&ops.some(op=>{
    if(op.op==="dimension")return true;
    if(op.op!=="set_polyline")return false;
    const e=current.doc.entities.find(v=>v.handle===op.handle);
    return !e||!!e.thickness||!!e.constant_width||!!e.vertex_widths||e.shape[1].some(p=>p[2]);
  });
  $("report").disabled=!base;
  for(const b of all("[data-format]"))b.hidden=!current.code;
  $("undo").disabled=!undo.length;$("redo").disabled=!redo.length;
}
function sync(){
  document.documentElement.lang=lang;
  all("[data-t]").forEach(el=>el.textContent=t(el.dataset.t));
  all("[data-label]").forEach(el=>label(el,t(el.dataset.label)));
  $("languageText").textContent=lang==="ru"?"EN":"RU";
  list($("shortcuts"),[["V",t("pick")],["H",t("pan")],["D",t("distance")],["A",t("area")],["F",t("fit")],
    ["L",t("drawOnModel")],["R",t("repeatModel")],["L → B",t("hereInsert")],
    ["L → X / Y",t("skTools").dimX+" / "+t("skTools").dimY],
    ["N",t("drawSketch")],["Shift+N",t("floorNew")],["+ / −",t("zoomIn")+" / "+t("zoomOut")],["Ctrl+Z / Ctrl+Y",t("undo")+" / "+t("redo")],["Esc",t("cancel")]]);
  if(!current)return;
  filename();inplace.refresh();
  $("layout").replaceChildren(...Array.from(new Set([...current.doc.layouts,...(base?.doc.layouts||[])])).sort((a,b)=>a==="Model"?-1:b==="Model"?1:a.localeCompare(b)).map(name=>{
    const opt=element("option",name==="Model"?t("model"):name);opt.value=name;opt.selected=name===space;return opt;
  }));
  $("changes").hidden=!base;$("modes").hidden=!base;
  syncUnits();
  $("compareDemo").hidden=!(base||current).demo;
  $("compareNote").textContent=t("basis")+" · "+(base||current).file.name+". "+t("compareHint");
  for(const name of ["old","overlay","current"])pressed($(name),view.mode===name);
  renderList();properties();measurement(view.marks,view.finished);view.paint();
}
function choose(entity,focus=false,fromPanel=false){
  selected=entity;openedViaPanel=fromPanel;
  view.select(entity?[entity]:[],focus);
  renderList();properties();
  if(entity&&fromPanel&&small())panel(false);
}
function setTab(name){
  tab=name;limit=160;$("search").value="";$("list").scrollTop=0;
  renderList();
}
function activeScene(){return view.mode==="old"?view.other:view.scene;}
function mixedUnits(){return base&&view.mode==="overlay"&&view.other.units!==view.scene.units;}
function syncUnits(){
  const u=activeScene().units;
  const mixed=Boolean(mixedUnits());
  $("units").textContent=mixed?unit(view.other.units)+" / "+unit(u):unit(u);
  $("units").title=mixed?t("compareWarning"):u?"INSUNITS "+u:t("unscaled");
  $("scale").hidden=mixed;
  for(const btn of all('button[data-tool="distance"],button[data-tool="area"]')){
    btn.disabled=mixed;btn.title=mixed?t("compareWarning"):t(btn.dataset.label);
  }
}
function kind(e){return t("kinds")[e?.type]||e?.type||"";}
function layerName(n){return current.demo?t("names")[n]||n:n;}
function layerCounts(){
  const counts=new Map();
  for(const e of activeScene().entities)counts.set(e.layer,(counts.get(e.layer)||0)+1);
  for(const scene of view.sources())for(const item of scene.shapes){
    if(!counts.has(item.layer))counts.set(item.layer,0);
    for(const n of item.parentLayers)if(!counts.has(n))counts.set(n,0);
  }
  return counts;
}
function endIsolation(){
  if(view.isolated!=null)view.hidden=new Set(isolation);
  view.isolated=null;
}
function showLayer(name){
  if(view.isolated!==name)endIsolation();
  view.hidden.delete(name);
}
function showAll(){view.isolated=null;view.hidden.clear();view.paint();renderList();}
function layerRow(name,count,counts){
  const row=element("div",null,"row");
  const visible=!view.hidden.has(name);
  const title=layerName(name);
  row.classList.toggle("muted",!visible);
  const eye=button("",()=>{
    endIsolation();
    if(visible)view.hidden.add(name);else view.hidden.delete(name);
    view.paint();renderList(name,"eye");
  },visible?"eye":"off","eye");
  label(eye,t(visible?"hideLayer":"showLayer")+" · "+title);pressed(eye,visible);
  const swatch=element("span",null,"swatch");
  swatch.style.backgroundColor=color(view.scene.layers.get(name)||view.other?.layers.get(name));
  const select=button(title,()=>{
    showLayer(name);
    selected=null;
    const items=[...new Set(view.sources().flatMap(scene=>scene.entities.filter(e=>e.layer===name)))];
    view.select(items);properties();renderList(name,"choose");
    if(small())panel(false);
  },null,"choose");
  label(select,t("chooseLayer")+" · "+name);
  const iso=button("",()=>{
    if(view.isolated===name){endIsolation();}
    else{
      if(!view.isolated)isolation=new Set(view.hidden);
      view.isolated=name;view.hidden=new Set(Array.from(counts.keys()).filter(n=>n!==name));
    }
    view.paint();renderList(name,"isolate");
  },"isolate","isolate");
  label(iso,t("isolate")+" · "+title);pressed(iso,view.isolated===name);
  row.append(eye,swatch,select,element("span",String(count),"tally"),iso);
  return row;
}
let isolation=new Set();
function identify(e){
  if(e?.type==="INSERT")return e.block;
  if(e?.text&&e.text!=="<>")return e.text;
  return kind(e);
}
function renderList(focus,rowButton){
  if(!current)return;
  const container=$("list"),sum=$("summary"),q=$("search").value.trim().toLowerCase();
  const frag=document.createDocumentFragment(),matches=(...values)=>values.some(s=>String(s??"").toLowerCase().includes(q));
  sum.replaceChildren();
  $("search").placeholder=t(tab==="layers"?"searchLayers":tab==="objects"?"searchObjects":"searchChanges");
  for(const name of ["layers","objects","changes"])pressed($(name),name===tab);
  let rows,render;
  if(tab==="layers"){
    const counts=layerCounts();
    const available=Array.from(counts.keys());
    const visible=available.filter(n=>!view.hidden.has(n)).length;
    sum.append(element("span",t("visible")+" "+visible+" / "+available.length),button(t("all"),showAll));
    rows=available.filter(n=>matches(n,layerName(n)));
    render=n=>layerRow(n,counts.get(n),counts);
  }else if(tab==="objects"){
    rows=activeScene().entities.filter(e=>matches(e.handle,e.type,kind(e),e.layer,layerName(e.layer),e.block,e.text)
      ||e.attributes?.some(a=>matches(a.text,a.tag)));
    sum.append(element("span",t("count")+" · "+rows.length));
    render=e=>{
      const b=button("",()=>{
        showLayer(e.layer);choose(e,true,true);
      },e.type==="INSERT"?"block":"isolate","row");
      b.classList.toggle("selected",view.selection.has(e));b.title=kind(e)+" · "+e.layer;
      b.append(element("span",identify(e),"name"),element("span",e.handle||"","badge"));return b;
    };
  }else{
    const diff=current.doc.comparison;if(!diff)return;
    const totals=diff.entities;
    const counters=element("div",null,"counters");
    for(const k of ["added","removed","modified"]){
      const c=element("span",({added:"+",removed:"−",modified:"±"})[k]+(totals[k]+diff.definitions[k]),k);
      label(c,t(k));counters.append(c);
    }
    sum.append(counters,element("span",String(diff.total)));
    rows=diff.changes.filter(r=>matches(r.handle,r.definition,t(r.change),r.change,identify(findChange(r))));
    if(diff.partial||diff.next!=null||diff.units_changed)frag.append(element("p",t("compareWarning"),"note"));
    render=r=>{
      const e=findChange(r);
      const b=button("",()=>{
        setMode("overlay");
        if(r.definition){
          const items=new Set();
          for(const s of view.sources())for(const item of s.shapes)
            if(item.ancestors.includes(r.definition))items.add(item.entity);
          selected=null;view.select([...items],true);properties();
          if(!items.size)toast(t("noData"));
        }else if(e){
          if(e.layout!==space)switchLayout(e.layout);
          showLayer(e.layer);
          choose(e,true,true);
        }
      },({added:"plus",removed:"minus",modified:"edit"})[r.change],"row "+r.change);
      const info=r.definition?t("changeBlock")+" "+r.definition:identify(e)||r.handle;
      const title=t(r.change)+" · "+info;
      b.classList.toggle("selected",!!e&&e===selected);
      b.append(element("span",title,"name"),element("span",r.handle||"","badge"));
      label(b,title+(r.handle?" #"+r.handle:""));return b;
    };
  }
  let focusAfter=null;
  for(const value of rows.slice(0,limit)){
    const row=render(value);frag.append(row);
    if(value===focus&&rowButton)focusAfter=row.querySelector("."+rowButton);
  }
  if(!rows.length)frag.append(element("p",t(tab==="changes"&&!q?"same":"noMatch"),"note"));
  if(limit<rows.length)frag.append(button(t("more"),()=>{limit+=160;renderList();},null,"link"));
  const old=container.scrollTop;
  container.replaceChildren(frag);container.scrollTop=old;
  if(focusAfter)focusAfter.focus({preventScroll:true});
}
function findChange(r){
  if(!r.handle)return null;
  const source=r.change==="removed"?base:current;
  return source?.doc.entities.find(e=>keyOf(e)===r.handle);
}
function issueReport(){
  const s=activeScene();
  const output=[];
  for(const [name,n] of Object.entries(s.doc.review?.counts||{}))output.push([t("rules")[name]||name,n]);
  for(const [name,n] of s.issues)output.push([t("omitted")+" · "+name,n]);
  if(!s.units)output.push(["INSUNITS",t("unscaled")]);
  return output;
}
function properties(){
  const wrap=$("details"),s=activeScene(),doc=s.doc,e=selected;
  const identity=keyOf(e)||"";
  if(wrap.dataset.subject!==identity){wrap.scrollTop=0;wrap.dataset.subject=identity;}
  const reuse=()=>{
    if(!base&&!current.code&&space==="Model"){
      const b=button(t("reuse"),openReuse,"copy","link");b.id="copySketch";wrap.append(b);
    }
  };
  wrap.replaceChildren();
  function repeat(items){
    if(canRepeat(activeModel(),items)){
      const b=button(t("repeatModel"),()=>pattern(items),"copy","link");b.id="repeatModel";
      b.setAttribute("aria-haspopup","dialog");wrap.append(b);
    }
  }
  $("clear").hidden=!view.selection.size;
  if(!e){
    const details=[[t("type"),doc.source_type],[t("count"),s.entities.length],[t("inserts"),s.entities.filter(v=>v.type==="INSERT").length],
      [t("layersCount"),layerCounts().size],[t("sheets"),doc.layouts.filter(n=>n!=="Model").length]];
    if(doc.groups.length)details.push([t("groups"),doc.groups.length]);
    if(view.selection.size)details.unshift([t("selected"),view.selection.size]);
    wrap.append(list(element("dl"),details));
    if(canSelectMany()){
      const items=[...view.selection];
      if(!items.length)wrap.append(element("p",t("groupTip"),"note"));
      else if(items.length<=256){
        const movable=items.every(canTranslate),layers=items.every(x=>editable(x)&&canLayer(x));
        if(movable)wrap.append(translationForm(items));
        if(layers)layerField(wrap,items);
        repeat(items);
        if(!movable&&!layers)wrap.append(element("p",t("groupBlocked"),"note"));
      }else wrap.append(element("p","256 · "+t("limit"),"note"));
    }
    if(base)wrap.append(element("p",t("also"),"note"));
    if(current.code&&!base)wrap.append(button(t("editModel"),editCurrent,"edit","link"));
    reuse();
    const issues=issueReport();
    wrap.append(button(t("warnings")+(issues.length?" ("+issues.length+")":""),showIssues,"info","link"));
    return;
  }
  const u=" "+unit((base&&view.other.extents.has(e)?view.other:s).units);
  const pairs=[[t("type"),kind(e)+(e.proposed?" · "+t("newEntity"):" #"+(e.handle||"?"))],[t("layer"),e.layer]];
  if(e.block)pairs.push([t("name"),e.block],[t("rotation"),num(e.rotation_deg||0)+"°"],[t("scale"),e.scale.map(n=>num(n)).join(" × ")]);
  if(e.point)pairs.push([t("point"),e.point.map(n=>num(n)).join(" / ")]);
  if(e.end)pairs.push([t("end"),e.end.map(n=>num(n)).join(" / ")]);
  if(e.radius!=null)pairs.push([t("diameter"),num(e.radius*2)+u]);
  for(const [key,name] of [["length_xy","length"],["measurement","size"],["area_xy","area"]]){
    if(e[key]!=null)pairs.push([t(name),num(e[key])+u+(key==="area_xy"?"²":"")]);
  }
  const groups=doc.groups.filter(g=>g.members.includes(keyOf(e)));
  if(groups.length)pairs.push([t("groups"),groups.map(g=>g.name||g.handle).join(", ")]);
  if(base&&view.changes.get(keyOf(e))==="modified"){
    const a=view.other.index.get(keyOf(e)),b=view.scene.index.get(keyOf(e));
    if(a&&b){
      for(const field of ["text","layer","radius","point","end","block","rotation_deg","length_xy","measurement"]){
        const format=v=>typeof v==="number"?num(v,6):Array.isArray(v)?v.map(n=>num(n,6)).join(", "):v;
        const before=format(a[field]),after=format(b[field]);
        const name=t(({rotation_deg:"rotation",length_xy:"length",measurement:"size",block:"name"})[field]||field);
        if(before!==after)pairs.push([name+" · "+t("before"),before??"?"],[name+" · "+t("after"),after??"?"]);
      }
    }
  }
  const locked=name=>name&&(s.layers.get(name)?.locked||s.locked.has(name.toLowerCase())||name.includes("|"));
  const allowed=editable(e),canMove=canTranslate(e);
  const inputs=[];
  if(allowed&&e.radius>0)inputs.push([t("radius"),"radius",e.radius]);
  if(allowed&&e.type==="TEXT")inputs.push([t("text"),"text",e.text||""]);
  else if(e.text&&e.text!=="<>")pairs.push([t("text"),e.text]);
  if(allowed&&canResizeText(e))inputs.push([t("heightText"),"height",e.shape[2]]);
  for(const [index,a] of (e.attributes||[]).entries()){
    if(allowed&&!a.constant&&!locked(a.layer)&&e.attributes.filter(v=>v.tag.toLowerCase()===a.tag.toLowerCase()).length===1)inputs.push([a.tag,index,a.text]);
    else pairs.push([a.tag,a.text]);
  }
  wrap.append(list(element("dl"),pairs));
  for(const [title,field,value] of inputs)wrap.append(editor(e,title,field,value));
  if(allowed&&reshapeable(e))wrap.append(coordinateForm(e));
  if(canMove)wrap.append(translationForm([e]));
  if(allowed&&canLayer(e))layerField(wrap,[e]);
  if(allowed)repeat([e]);
  if(allowed&&e.type==="INSERT"&&inplace.available()&&doc.blocks.some(b=>b.name===e.block&&insertable(b))){
    const b=button(t("hereInsert"),()=>inplace.open("insert",e),"block","link");b.id="useBlock";wrap.append(b);
  }
  if(base)wrap.append(element("p",t("noEdit"),"note"));
  if(current.code&&!base)wrap.append(button(t("editModel"),editCurrent,"edit","link"));
  reuse();
  if(doc.source_type==="DWG"&&(inputs.length||canMove))wrap.append(element("p",t(nativeAvailable?"nativeNote":"dwgNote"),"note"));
  if(e.shape)wrap.append(button(t("fitObject"),()=>{view.fit([e]);if(small())panel(false);},"fit","link"));
}
function editor(e,title,field,value){
  const form=document.createElement("form"),input=document.createElement("input"),caption=element("label",title);
  input.id="edit-"+field;caption.htmlFor=input.id;input.value=value;input.maxLength=255;
  const size=field==="radius"||field==="height";
  if(size)input.inputMode="decimal";
  const send=element("button",t("apply"));send.type="submit";form.append(caption,input,send);
  form.onsubmit=event=>{
    event.preventDefault();
    if(busy)return;
    let next=input.value;
    if(size)next=Number(next.trim().replace(",","."));
    if((size&&!(Number.isFinite(next)&&next>0&&next<=1e9))||
        (typeof next==="string"&&(!next.trim()||next.includes("%<")||next.includes(">%")))){toast(t("invalid"),true);input.focus();return;}
    if(value===next)return;
    commit([{e,field,value,next}]);
  };
  return form;
}
function decimal(s){
  const value=s.trim().replace(",",".");
  return /^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d{1,3})?$/.test(value)?Number(value):NaN;
}
function layerField(wrap,items){
  const options=current.doc.layers.filter(l=>destination(l)&&items.some(e=>e.layer.toLowerCase()!==l.name.toLowerCase()));
  if(!options.length)return;
  const row=element("div",null,"layer-field"),caption=element("label",t("targetLayer")),select=element("select");
  select.id="edit-layer";caption.htmlFor=select.id;
  for(const l of options)select.append(new Option(l.name,l.name));
  const send=button(t("apply"),()=>{
    if(busy||!items.every(e=>editable(e)&&canLayer(e)))return;
    if(!options.some(l=>l.name===select.value)){toast(t("layerTip"),true);return;}
    const changed=items.filter(e=>e.layer.toLowerCase()!==select.value.toLowerCase());
    commit(changed.map(e=>({e,field:"layer",value:e.layer,next:select.value})));
  });
  send.id="applyLayer";row.append(caption,select,send);wrap.append(row);
}
function coordinateForm(e){
  const form=element("form",null,"geometry-fields"),select=element("select"),values=points(e);
  const title=element("label",t("editTarget"));
  select.id="vertexPick";title.htmlFor=select.id;
  for(let i=0;i<values.length;i++)select.append(new Option(e.type==="LINE"?t(i?"gripEnd":"gripStart"):
    t("vertexLabel")+" "+(i+1)+" / "+values.length,String(i)));
  select.selectedIndex=pointChoice.get(e)??0;
  form.append(title,select);
  const fields=["X","Y"].map(axis=>{
    const f=element("input"),l=element("label",axis);
    f.id="vertex"+axis;f.inputMode="decimal";f.maxLength=32;l.htmlFor=f.id;
    l.append(f);form.append(l);return f;
  });
  const update=()=>{
    const i=select.selectedIndex;pointChoice.set(e,i);
    fields.forEach((f,j)=>f.value=String(values[i][j]));
    view.paint();
  };
  select.onchange=update;update();
  const submit=element("button",t("apply"));submit.type="submit";
  form.append(submit,element("p",t("gripTip"),"note"));
  form.onsubmit=event=>{
    event.preventDefault();
    const p=fields.map(f=>decimal(f.value)),i=select.selectedIndex;
    if(p.every((v,j)=>v===values[i][j]))return;
    const change=vertexChange(e,i,p);
    if(!change){toast(t("badEdge"),true);return;}
    commit([change]);
  };
  return form;
}
function translationForm(items){
  const form=element("form",null,"translate"),submit=element("button",t("skMove"));
  const fields=["X","Y"].map(axis=>{
    const input=element("input");
    input.id="move"+axis;input.inputMode="decimal";input.placeholder="0";input.maxLength=28;
    const text=element("label","Δ"+axis);text.htmlFor=input.id;text.append(input);form.append(text);
    return input;
  });
  submit.type="submit";form.append(submit);
  form.onsubmit=event=>{
    event.preventDefault();
    if(busy||!items.every(canTranslate))return;
    const delta=fields.map(f=>f.value.trim()?decimal(f.value):0);
    if(delta.every(n=>n===0))return;
    const actions=items.map(e=>translation(e,delta));
    if(actions.includes(null)){toast(t("badNumber"),true);return;}
    commit(actions);
  };
  return form;
}
function commit(items){
  if(busy||base||!items.length||!items.every(a=>editable(a.e)))return false;
  const step={items};
  if(undo.length>=256){toast("256 · "+t("limit"),true);return false;}
  if(!apply(step,true,true))return false;
  undo.push(step);redo=[];filename();
  toast(items.length>1?t("changedMany")+" · "+items.length:t("changed"));
  return true;
}
function apply(step,forward,check=false){
  const {items}=step;
  const actions=forward?items:items.toReversed();
  for(const action of actions)applyChange(action,forward);
  let prepared;
  try{
    if(check){
      const ops=operations([...undo,step]);
      const vertices=ops.reduce((n,op)=>n+(op.handle?0:op.op==="polyline"?op.points.length:1),0);
      if(ops.length>256||vertices>8192||new TextEncoder().encode(JSON.stringify(ops)).length>1024*1024-512)throw Error("limit");
    }
    prepared=prepare(current.doc,space);
  }catch(error){
    for(const action of actions.toReversed())applyChange(action,!forward);
    toast(error.message==="limit"?t("editLimits"):t("invalid"),true);return false;
  }
  view.load(prepared,null,false);view.fitted=false;
  for(const {e,field} of items)if(field==="layer"||field==="create"&&forward)showLayer(e.layer);
  const visible=[...new Set(items.filter(a=>forward||a.field!=="create").map(a=>a.e).filter(e=>e.layout===space))];
  selected=visible.length===1?visible[0]:null;view.select(visible);
  renderList();properties();return true;
}
function historyStep(forward){
  if(busy||base)return;
  const source=forward?redo:undo,target=forward?undo:redo;
  const action=source.at(-1);if(!action||!apply(action,forward))return;
  target.push(source.pop());filename();
}
function operations(history=undo){
  const ops=edits(history);
  for(const step of history)for(const {e,field} of step.items)if(field==="create")ops.push(creation(e));
  return ops;
}
function nativeCopy(src,ops,suffix){
  if(!nativeAvailable||!ops.length||src!==current||src.doc.source_type!=="DWG"||$("nativeBox").open)return Promise.resolve(null);
  const box=$("nativeBox"),run=$("nativeConfirm"),cancel=$("nativeCancel"),info=$("nativeProgress");
  $("nativeFile").textContent=src.file.name+" · "+t("preview")+" "+ops.length;
  info.hidden=true;info.classList.remove("bad");cancel.disabled=run.disabled=false;
  box.showModal();
  return new Promise(resolve=>{
    box.oncancel=e=>{if(cancel.disabled)e.preventDefault();};
    cancel.onclick=()=>box.close();
    box.onclose=()=>{run.onclick=null;resolve(null);};
    run.onclick=async()=>{
      if(run.disabled)return;
      cancel.disabled=run.disabled=true;
      info.hidden=false;info.classList.remove("bad");info.textContent=t("nativeBusy");
      try{
        const data=await post("native",src.file,JSON.stringify({source_sha256:src.doc.sha256,operations:ops,trusted:true}));
        const file=new File([data],stem()+suffix+".dwg");
        download(file,file.name);resolve(file);box.close();
      }catch(e){
        info.classList.add("bad");info.textContent=t(e.code||"CORE_RUN");
        cancel.disabled=false;cancel.focus();
      }
    };
  });
}
$("nativeSave").onclick=async()=>{
  const ops=operations(),src=current;
  const copy=await nativeCopy(src,ops,"-rev");
  if(copy&&src===current){
    current.savedFile=copy;current.savedFileOps=current.savedOps=JSON.stringify(ops);filename();toast(t("nativeOK"));
  }
};
$("revisionSave").onclick=()=>{
  const ops=operations();if(!ops.length||busy||base)return;
  const body={drawing:current.file.name,source_sha256:current.doc.sha256,committed:false,proposal:{operations:ops}};
  const json=JSON.stringify(body);
  if(new TextEncoder().encode(json).length>1024*1024){toast(t("limit"),true);return;}
  download(new Blob([json],{type:"application/json"}),stem()+".revise.json");
  current.savedOps=JSON.stringify(ops);filename();toast(t("revisionReady"));
};
async function save(){
  await working(async()=>{
    const ops=operations(),stemName=stem();
    if(!ops.length){
      download(current.file,current.file.name);current.savedOps="[]";current.savedFile=null;current.savedFileOps=null;filename();return;
    }
    if(current.doc.source_type==="DWG"){
      const byHandle=new Map(current.doc.entities.map(e=>[e.handle,e]));
      const actions=ops.map(op=>dbxOperation(op,byHandle.get(op.handle)));
      saveJSON({action:"edit",drawing:current.file.name,source_sha256:current.doc.sha256,
        dry_run:true,operations:actions},stemName+".edits.json");
      toast(t("savedPatch"));
    }else{
      const data=await reviseFile(current,ops);
      current.savedFile=new File([data],stemName+"-rev.dxf");
      current.savedFileOps=JSON.stringify(ops);
      download(data,current.savedFile.name);toast(t("exported"));
    }
    current.savedOps=JSON.stringify(ops);filename();
  });
}
function exportCSV(){
  const fields=["layout","handle","layer","type","block","text","length_xy","area_xy","radius","measurement","insunits"];
  const lines=[fields.join(";")];
  const s=activeScene();
  for(const e of s.entities)lines.push(fields.map(key=>cell(key==="insunits"?s.units:e[key])).join(";"));
  download(new Blob(["\ufeff",lines.join("\r\n")],{type:"text/csv;charset=utf-8"}),stem()+".csv");
}
function png(){
  const dst=element("canvas"),src=$("canvas");
  dst.width=src.width;dst.height=src.height;
  const c=dst.getContext("2d");c.fillStyle="#1d2835";c.fillRect(0,0,dst.width,dst.height);
  c.drawImage(src,0,0);dst.toBlob(b=>{if(b)download(b,stem()+".png");});
}
function tool(id){
  if((id==="distance"||id==="area")&&mixedUnits()){toast(t("compareWarning"),true);return;}
  if(id!=="draw")inplace.close();
  view.setTool(id);view.finished=false;
  all("button[data-tool]").forEach(b=>pressed(b,b.dataset.tool===id));
  $("measurement").hidden=!view.measuring;measurement([],false);
}
function measurement(points,done){
  const area=view.tool==="area",u=" "+unit(activeScene()?.units);
  $("finish").hidden=!area||points.length<3||done;
  if(!view.measuring)return;
  let msg;
  if(area){
    if(points.length<3)msg=t("polygon")+" ("+points.length+")";
    else{
      const [x0,y0]=points[0];
      const size=Math.abs(points.reduce((sum,[x,y],i)=>{
        const [u,v]=points[(i+1)%points.length];return sum+(x-x0)*(v-y0)-(y-y0)*(u-x0);
      },0))/2;
      msg=t("area")+" "+num(size)+u+"²";
    }
  }else if(points.length===2){
    const [[x,y],[a,b]]=points;msg=t("measured")+" "+num(Math.hypot(x-a,y-b))+u;
  }else msg=t(points.length?"next":"first");
  $("reading").textContent=msg;
}
function switchLayout(name){
  const scene=prepare(current.doc,name),other=base?prepare(base.doc,name):null;
  endIsolation();current.space=space=name;view.load(scene,other);selected=null;tool("pick");sync();
  if(!view.sources().some(s=>s.shapes.length))toast(t("noData"));
}
function setMode(mode){
  view.mode=mode;tool("pick");syncUnits();choose(null);
  for(const name of ["old","overlay","current"])pressed($(name),mode===name);
  view.paint();
}
function showIssues(){
  const output=issueReport(),s=activeScene(),review=s.doc.review;
  const source=view.mode==="old"?base:current;
  $("auditInfo").textContent=source.file.name+" · "+t("reviewCount")+" "+review.checked_entities+". "+t("reviewInfo");
  $("issuesList").replaceChildren(output.length?list(element("dl"),output):element("p",t("reviewOK")));
  const container=$("findings");container.replaceChildren();
  for(const f of review.findings){
    const e=s.doc.entities[f.index];
    if(!e)continue;
    const old=view.mode==="old";
    const b=button((t("rules")[f.rule]||f.rule)+" · "+kind(e)+" #"+(f.handle||"?")+" · "+f.layout,()=>{
      $("issuesBox").close();
      try{
        if(e.layout!==space)switchLayout(e.layout);
        if(base)setMode(old?"old":"current");
        showLayer(e.layer);choose(e,true,true);
        if(f.related_index!==null){
          const other=s.doc.entities[f.related_index];
          if(other?.layout===space)view.select([e,other],true);
        }
      }catch(err){reportError(err);}
    },"isolate");
    container.append(b);
  }
  if(review.next!==null)container.append(element("p",t("reviewLimit")));
  $("reviewCSV").onclick=()=>saveJSON({drawing:source.file.name,source_sha256:s.doc.sha256,
    ...review,display:{layout:s.layout,omitted:Object.fromEntries(s.issues)}},source.file.name+".review.json");
  $("issuesBox").showModal();
}
function toggleMenu(on){$("downloads").hidden=!on;$("export").setAttribute("aria-expanded",String(on));}
function promptComparison(){
  if(!current)return;
  const prior=base||current;
  const {pending,file,rebuild}=comparisonSource(prior);
  $("compareNote").textContent=t("basis")+" · "+(rebuild?stem()+"-rev.dxf":file.name)+". "+t(pending?"comparePending":"compareHint");
  $("compareBox").showModal();
}
let draftName,draftOriginal,draftSelected,customCode,draftProject,editingCurrent;
function editCurrent(){designer(current.code,current.preset,stem(),true);}
function dirtyDraft(){
  return $("designer").open&&($("script").value!==draftOriginal||!!document.querySelector("#params :invalid"));
}
async function closeDesigner(){
  if(!busy&&await confirmDiscard(dirtyDraft()))$("designer").close();
}
function designer(code=template("plate",lang),preset="plate",name=preset,edit=false){
  editingCurrent=edit;draftProject=edit?current.project:null;
  $("preset").disabled=Boolean(draftProject);
  $("script").readOnly=Boolean(draftProject);
  $("projectNote").textContent=t(draftProject?"projectNote":"standalone");
  draftName=name||"model";draftOriginal=code;draftSelected=preset;customCode=preset==="custom"?code:"";
  $("preset").value=preset;$("script").value=code;$("buildError").hidden=true;
  $("titleBox").open=false;fields();$("designer").showModal();
}
function fields(){
  const wrap=$("params"),preset=$("preset").value;
  const sk=readSketch($("script").value);
  const plan=readFloor($("script").value);
  $("drawFloor").hidden=Boolean(draftProject&&!plan);
  $("drawFloor").lastElementChild.textContent=t(plan?"floorEdit":"floorNew");
  $("drawSketch").hidden=Boolean(draftProject&&!sk);
  $("drawSketch").lastElementChild.textContent=t(sk?"editSketch":"drawSketch");
  wrap.replaceChildren();
  for(const {index,name,value} of plan?[]:parameters($("script").value)){
    const key=name==="B"?(preset==="album"?"room":preset)+"B":name;
    const title=preset!=="custom"&&Object.hasOwn(t("params"),key)?t("params")[key]+" · "+name:name;
    const caption=element("label",title),input=element("input");
    input.id="param-"+index;input.name=name;input.value=value;input.inputMode="decimal";input.maxLength=32;
    caption.htmlFor=input.id;caption.append(input);wrap.append(caption);
    input.oninput=()=>{
      const code=changeParameter($("script").value,index,input.value);
      input.setCustomValidity(code==null?t("invalidParam"):"");
      if(code!=null)$("script").value=code;
      $("buildError").hidden=true;
    };
  }
  const stamp=titleFields($("script").value);
  $("titleBox").hidden=!stamp.length;$("stamp").replaceChildren();
  for(const {name,value} of stamp){
    const caption=element("label",t("titleLabels")[name]),field=element("input");
    field.value=value;field.name=name;field.id="stamp-"+name;field.maxLength=128;
    if(["start","total","volume"].includes(name)){field.inputMode="numeric";field.maxLength=8;}
    caption.htmlFor=field.id;caption.append(field);$("stamp").append(caption);
    field.oninput=()=>{
      const code=setTitle($("script").value,name,field.value);
      if(code!=null)$("script").value=code;
      $("buildError").hidden=true;
    };
  }
}
function validFields(){
  for(const input of all("#params input"))if(!input.reportValidity())return false;
  return true;
}
function saveSource(code,name){
  download(new Blob([code],{type:"text/plain;charset=utf-8"}),name+".ap");
  if(current?.code===code&&!current.project){current.unsaved=false;filename();}
}
$("create").onclick=()=>{if(!busy)designer();};
const openReuse=attachReuse({$,t,element,list,post,view,lang:()=>lang,openSketch:code=>{
  designer(code,"custom","detail");
  draftOriginal="";
  draft.open(readSketch(code));
}});
const editorBindings={$,t,button,label,element,num,pressed,confirmDiscard,getLang:()=>lang,current:()=>current,post,
  validate:async(code,reopen)=>{
    const project=reopen&&draftProject?updateProject(draftProject,code):null;
    await post(project?"project":"build",new Blob([project?JSON.stringify(project):code]),"aproj");
  },
  commit:(code,reopen)=>{
    if(!reopen){draftName=readFloor(code)?"floor":"sketch";draftOriginal="";editingCurrent=false;draftProject=null;}
    $("preset").value=draftSelected="custom";customCode=code;
    $("script").value=code;fields();$("buildError").hidden=true;
    $("build").focus();
  }
};
const draft=attachDrafting(editorBindings);
const floor=attachFloor(editorBindings);
$("drawFloor").onclick=async()=>{
  const plan=readFloor($("script").value);
  if(!plan&&!(await confirmDiscard(dirtyDraft())))return;
  floor.open(plan);
};
$("drawSketch").onclick=async()=>{
  await draft.ready;
  const sk=readSketch($("script").value);
  if(!sk&&!(await confirmDiscard(dirtyDraft())))return;
  draft.open(sk);
};
$("script").oninput=()=>{fields();$("buildError").hidden=true;};
$("preset").onchange=async()=>{
  const preset=$("preset").value;
  if(!(await confirmDiscard(dirtyDraft()))){$("preset").value=draftSelected;return;}
  if(draftSelected==="custom")customCode=draftOriginal;
  draftSelected=preset;
  draftName=preset==="custom"?"model":preset;
  $("script").value=preset==="custom"?customCode:template(preset,lang);
  draftOriginal=$("script").value;$("buildError").hidden=true;fields();
};
$("saveAp").onclick=()=>{if(validFields()){draftOriginal=$("script").value;saveSource(draftOriginal,draftName);}};
$("designer").oncancel=e=>{e.preventDefault();closeDesigner();};
$("build").onclick=async()=>{
  if(busy||!validFields())return;
  const code=$("script").value,preset=$("preset").value;
  const src=new Blob([code]);
  const error=$("buildError");
  if(!code.trim()||src.size>262144){error.hidden=false;error.textContent=t("standalone");return;}
  if(!(await confirmDiscard(changed()&&(!editingCurrent||preset!==current?.preset))))return;
  error.hidden=true;
  await working(async()=>{
    const controls=all("#designer button,#designer input,#designer select,#designer textarea");
    for(const c of controls)c.disabled=true;
    $("build").lastElementChild.textContent=t("building");
    try{
      const project=draftProject?updateProject(draftProject,code):null;
      const bytes=project?await post("project",new Blob([JSON.stringify(project)]),"dxf"):await post("build",src,"dxf");
      const wasUnsaved=editingCurrent&&current?.unsaved;
      const edited=project?code!==draftProject.source:code!==draftOriginal;
      await display(new File([bytes],draftName+".dxf"),{code,preset,project});
      current.unsaved=Boolean(wasUnsaved||edited||preset==="custom"&&draftName==="model");
      filename();$("designer").close();
    }catch(e){
      error.textContent=(e.code?e.code+" · ":"")+e.message;error.hidden=false;error.scrollIntoView({block:"nearest"});
    }finally{
      for(const c of controls)c.disabled=false;
      $("preset").disabled=Boolean(draftProject);
      $("build").lastElementChild.textContent=t("build");
    }
  });
};
for(const btn of all("[data-format]"))btn.onclick=()=>working(async()=>{
  const ext=btn.dataset.format,code=current.code,name=stem();
  if(!code)return;
  if(ext==="ap")return saveSource(code,name);
  const bytes=current.project?await post("project",new Blob([JSON.stringify(current.project)]),ext):
    await post("build",new Blob([code]),ext);
  if(ext==="zip"){
    download(bytes.blob,name+(bytes.dwg?"-dwg":"-dxf")+".zip");
    const text=t(bytes.dwg?"issueComplete":"issueDXF")+(bytes.warnings?" "+t("issueWarnings")+" "+bytes.warnings+".":"");
    toast(text,!bytes.dwg||bytes.warnings>0);
  }else download(bytes,name+"."+ext);
  if(ext==="aproj"||ext==="zip"){current.unsaved=false;filename();}
});
$("open").onclick=()=>$("source").click();
const showReports=attachReports({$,t,element,pressed,post,download,saveJSON,unit,num,kind,stem,
  nativeCopy,reviseFile,nativeAvailable:()=>nativeAvailable,
  active:()=>current,canRegister:()=>!base&&!current.code&&!operations().length,
  compare:f=>load(f,true),isBusy:()=>busy});
$("compare").onclick=promptComparison;
$("compareDemo").onclick=()=>{$("compareBox").close();example("b",true).catch(reportError);};
$("choose").onclick=()=>{$("compareBox").close();$("second").click();};
for(const name of ["source","second"])$(name).onchange=e=>{const f=e.target.files[0];e.target.value="";load(f,name==="second");};
$("help").onclick=()=>$("helpBox").showModal();
$("warnings").onclick=()=>{$("helpBox").close();showIssues();};
$("restore").onclick=()=>{$("helpBox").close();example().catch(reportError);};
for(const btn of all("[data-close]"))btn.onclick=()=>{
  const dialog=btn.closest("dialog");
  if(dialog===$("designer"))closeDesigner();else dialog.close();
};
$("language").onclick=()=>{
  lang=lang==="en"?"ru":"en";history.replaceState(null,"","/?lang="+lang);$("toast").hidden=true;sync();
};
for(const b of all("button[data-tool]"))b.onclick=()=>tool(b.dataset.tool);
for(const id of ["old","overlay","current"])$(id).onclick=()=>setMode(id);
$("exitCompare").onclick=()=>{
  current=base;base=null;space=current.space;selected=null;view.isolated=null;
  view.hidden=new Set(current.doc.layers.filter(l=>l.off).map(l=>l.name));
  view.load(prepare(current.doc,space));tool("pick");setTab("layers");sync();
};
$("addHere").onclick=()=>{if(view.tool==="draw")tool("pick");else if(!busy)inplace.open("line",selected);};
$("undo").onclick=()=>{if(!inplace.back())historyStep(false);};$("redo").onclick=()=>historyStep(true);
$("clear").onclick=()=>choose(null);
$("show").onclick=()=>{panel(true);$("hide").focus({preventScroll:true});};
$("hide").onclick=()=>{panel(false);$("show").focus({preventScroll:true});};
$("fit").onclick=()=>view.fit();
$("in").onclick=()=>view.zoomAt(1.33);$("out").onclick=()=>view.zoomAt(1/1.33);
$("layout").onchange=e=>{try{switchLayout(e.target.value);}catch(err){reportError(err);}};
$("search").oninput=()=>{limit=160;$("list").scrollTop=0;renderList();};
for(const id of ["layers","objects","changes"])$(id).onclick=()=>setTab(id);
for(const id of ["grid","snap"])$(id).onclick=()=>{view[id]=!view[id];if(id==="snap")view.activeSnap=null;pressed($(id),view[id]);view.paint();};
$("cancel").onclick=()=>tool("pick");
$("finish").onclick=()=>view.finish();
$("export").onclick=()=>{if(current)toggleMenu($("downloads").hidden);};
$("save").onclick=save;$("csv").onclick=exportCSV;$("png").onclick=png;
$("report").onclick=()=>saveJSON({before:base.file.name,after:current.file.name,
    before_sha256:base.doc.sha256,after_sha256:current.doc.sha256,...current.doc.comparison},stem()+".changes.json");
document.addEventListener("click",e=>{
  if(!e.target.closest("#export"))toggleMenu(false);
  if(small()&&!e.target.closest("#panel,#show,dialog,#canvas"))panel(false);
});
document.addEventListener("keydown",e=>{
  if(document.querySelector("dialog[open]"))return;
  if(!busy&&inplace.key(e)){e.preventDefault();return;}
  if(e.key==="Escape"){
    if(!$("downloads").hidden){toggleMenu(false);$("export").focus();return;}
    if(small())panel(false);
    if(e.target.matches("input")){e.target.blur();return;}
    tool("pick");choose(null);return;
  }
  if(e.target.matches("input,textarea,select")||busy)return;
  if(e.ctrlKey||e.metaKey){
    if(e.key.toLowerCase()==="z"||e.key.toLowerCase()==="y"){
      e.preventDefault();historyStep(e.shiftKey||e.key.toLowerCase()==="y");
    }
    return;
  }
  if(e.altKey||!current)return;
  const key=e.key.toLowerCase(),id=({v:"pick",h:"pan",d:"distance",a:"area"})[key];
  if(key==="l"&&inplace.available()){inplace.open("line",selected);return;}
  if(key==="r"&&view.tool==="pick"&&canRepeat(activeModel(),[...view.selection])){
    e.preventDefault();pattern([...view.selection]);return;
  }
  if(key==="n"){designer();if(e.shiftKey)floor.open(null);else draft.open(null);return;}
  if(id)tool(id);
  if(key==="f")view.fit();
  if(key==="+"||key==="=")view.zoomAt(1.3);
  if(key==="-")view.zoomAt(1/1.3);
  if(key==="enter"&&e.target===$("canvas"))view.finish();
});
let depth=0;
document.addEventListener("dragenter",e=>{if(e.dataTransfer?.types.includes("Files")){e.preventDefault();depth++;$("drop").hidden=false;}});
document.addEventListener("dragleave",()=>{depth=Math.max(0,depth-1);if(!depth)$("drop").hidden=true;});
document.addEventListener("dragover",e=>e.preventDefault());
document.addEventListener("drop",e=>{
  e.preventDefault();depth=0;$("drop").hidden=true;
  if(document.querySelector("dialog[open]"))return;
  const files=e.dataTransfer.files;
  if(files.length===1)load(files[0]);else if(files.length>1)showReports(Array.from(files));else toast(t("inputError"));
});
window.addEventListener("beforeunload",e=>{if(changed()||dirtyDraft()||draft.dirty()||floor.dirty()){e.preventDefault();e.returnValue="";}});
matchMedia("(max-width:760px)").addEventListener("change",()=>panel(!small()));
sync();example().catch(reportError);
fetch("/api/capabilities").then(r=>r.json()).then(data=>{
  nativeAvailable=data.core===true;
  if(data.session){
    let connection;
    const connect=()=>{if(!connection)connection=new EventSource("/api/session");};
    connect();window.addEventListener("pageshow",connect);
    window.addEventListener("pagehide",()=>{connection?.close();connection=null;});
  }
  if(current){filename();properties();}
}).catch(()=>{nativeAvailable=false;});
