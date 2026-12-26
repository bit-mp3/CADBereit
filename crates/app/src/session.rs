use crate::fs::{Root, extension};
use base64::{Engine, engine::general_purpose::STANDARD};
use cadbereit_engine::{
    Error, Result,
    drawing::Style,
    err,
    geom::{Bounds, P},
    lang::Program,
    project::*,
};
use serde::Deserialize;
use serde_json::{Value as V, json};
use std::{
    collections::{BTreeMap as Map, VecDeque},
    sync::Arc,
    time::Instant,
};

pub fn spec(topic: &str) -> Result<&'static str> {
    Ok(match topic {
        "" | "overview" => crate::tr(
            "CADBereit. Начните с eval(source=\"examples/room.ap\"). Для выпуска по заданию см. inspect(topic=\"workflow\"). Темы environment, guide, sample, templates, album, continuation, paper, language, edits, selection, reference, sections, plans, building, detail, measure, blocks, library, networks, checks, review, import, inspect, export, limits.",
            r#"CADBereit. Start with eval(source="examples/room-en.ap",style="styles/en-arch.json"). For a complete drawing set, call inspect(topic="workflow"). Topics include environment, guide, sample, templates, album, continuation, paper, language, edits, selection, reference, sections, plans, building, detail, measure, blocks, library, networks, checks, review, import, inspect, export and limits."#,
        ),
        "guide" => crate::setup::guide(),
        "sample" => crate::tr(
            crate::setup::ROOM,
            include_str!("../../../examples/room-en.ap"),
        ),
        "album" => crate::setup::ALBUM,
        "continuation" => crate::setup::CONTINUATION,
        "paper" => crate::tr(
            "Список заготовок доступен через inspect(topic=\"paper\"). Для А3 откройте чистый бланк templates/paper/A3.ap. Для примера с видами А4 используйте examples/album.ap.",
            r#"List blank sheets with inspect(topic="paper"). Open templates/paper/A3.ap for a blank A3 sheet. See examples/album.ap for a set of A4 sheets with views."#,
        ),
        "templates" => crate::tr(
            r#"Запросите inspect(query="templates"), затем query="template:6" или query="template:2" с доступным номером. Возьмите готовый код из inspect(topic="album"). В нём first задаёт форму заглавного листа, next форму последующих листов. Для выпуска только продолжения запросите inspect(topic="continuation"). Список бланков из setup доступен через inspect(topic="paper"). s1=sheet("A3",scale=50,views=[p],title="План"). s2=sheet("A4",scale=1,views=[],title="Продолжение"). fill("job",code="УЧ-02",start="007") правит общие реквизиты, fill("s2",code="УЧ-02-А") только один лист. inspect(query="sheets") и inspect(view="s2",query="stamp") дают фактические номера и поля. Порядок как в сценарии. form=0 даёт рамку. Не выдумывайте подписи, должности и даты."#,
            r#"Call inspect(query="templates"), then inspect(query="template:6") or inspect(query="template:2") using an available form number. Start with inspect(topic="album"). first selects the first sheet form and next selects the continuation form. For continuation sheets only, use inspect(topic="continuation"). List blanks with inspect(topic="paper"). Define sheets in order with s1=sheet("A3",scale=50,views=[p],title="Plan") and s2=sheet("A4",scale=1,views=[],title="Continuation"). Use fill("job",code="УЧ-02",start="007") for the set and fill("s2",code="УЧ-02-А") for one sheet. Check numbers and fields with inspect(query="sheets") and inspect(view="s2",query="stamp"). Use form=0 for a frame only. Leave unknown names, roles and dates blank."#,
        ),
        "language" => crate::tr(
            "units(\"mm\") затем param W=6000. Выражения + - * /, ссылки, строки, списки, (x,y), комментарии #. L=level(z=0). r=rect((0,0),(W,4000)). w=wall_ring(r,base=L,thickness=200,height=3000).",
            r#"Start with units("mm") and param W=6000 on separate lines. Expressions support + - * /, references, strings, lists and (x,y) points. Use # for comments. Define L=level(z=0), then r=rect((0,0),(W,4000)) and w=wall_ring(r,base=L,thickness=200,height=3000)."#,
        ),
        "reference" => crate::tr(
            r#"Проверка чертежей без записи. Передайте inspect(drawing="input/a.dxf",query="audit"). Для DWG включите --dwg. Нужны данные объекта с геометрией XY, используйте geometry(type="LINE",limit=10). Запрос editable() показывает доступные слои и локальные блоки для revise. Сверьте source_sha256, old и move_anchor. Сначала используйте dry_run=true. Для записи задайте out с новым именем. Для DWG нужны --autocad и trusted=true. Ведомость inventory() считает верхний уровень модели. Для листа укажите layout. Для группы файлов задайте drawing="set.json" с {"version":1,"drawings":["a.dxf","b.dxf"]} и запрос inventory(min_files=2). Сравнение двух редакций одного чертежа выполняет compare(other="input/b.dxf") по handle и определениям блоков. Вызов groups() читает штатные группы. Запрос assemblies(profile="rules.json",anchor="unit",members=["part"],radius=500) ищет узлы по правилам classify, учитывает группы и близость. Проверяйте состав вручную. Запрос attributes(csv="input/fields.csv") готовит изменения атрибутов по колонкам DRAWING,LAYOUT,BLOCK,HANDLE и тегам. Проверяйте proposal и старые значения. Запросы чтения не меняют файлы. Для следующих страниц передавайте next в offset."#,
            r#"Read-only review. Try inspect(drawing="input/a.dxf",query="audit"). Enable --dwg for DWG. Use geometry(type="LINE",limit=10) for XY geometry. Use editable() for writable layers and local blocks. For revise, check source_sha256, old and move_anchor. Try dry_run=true first and supply a new out path for a copy. DWG requires --autocad and trusted=true. inventory() counts top-level model entities. Specify layout for a sheet. For multiple files pass drawing="set.json" containing {"version":1,"drawings":["a.dxf","b.dxf"]} and query inventory(min_files=2). To compare revisions of the same drawing use compare(other="input/b.dxf"). Matching uses handles and named definitions. groups() reads native groups. assemblies(profile="rules.json",anchor="unit",members=["part"],radius=500) uses classify rules, groups and proximity. Check membership manually. attributes(csv="input/fields.csv") previews attribute changes from DRAWING,LAYOUT,BLOCK,HANDLE and tag columns. Review proposal and old values. No inspection writes files. Use next as offset for subsequent pages."#,
        ),
        "selection" => crate::tr(
            r#"Поиск на чертеже. inspect(query="layers") возвращает используемые слои и числа объектов. Запрос entities(layer="A-DIMS",type="DIMENSION") возвращает объекты с handle, источником, видом и измерением. Фильтры layer, type, block, layout, view, handle, role, source, tag и text сочетаются. Строки сравниваются без учёта регистра. text ищет подстроку в тексте или атрибуте, остальные фильтры требуют совпадения. Примеры entities(text="Кабинет"), entities(tag="NUMBER",layout="s02"), entities(limit=10,offset=10). Смещение следующей страницы в next. Для правил из образцов используйте classify(profile="input/rules.json") с drawing. Для готового файла передайте drawing="input/plan.dxf" или DWG с --dwg, только чтение. В модели правьте по sources, а не по временному handle. Вызовите eval с edit("room1",name="Студия") или replace_text("Кабинет","Студия",field="name",type="room",expect=1). Проверьте dry_run=true и expect_rev."#,
            r#"Use inspect(query="layers") for layers and entity counts. The query entities(layer="A-DIMS",type="DIMENSION") returns handles, sources, views and measurements. Combine layer, type, block, layout, view, handle, role, source, tag and text filters. Strings are case insensitive. text matches a substring of text or an attribute, other filters use exact matches. Try entities(text="Office") for room-en.ap, entities(text="Кабинет") for room.ap, entities(tag="NUMBER",layout="s02") or entities(limit=10,offset=10). Pass next as offset for the next page. To apply reference rules, use classify(profile="input/rules.json") with drawing. Use drawing="input/plan.dxf" or a DWG path with --dwg to inspect an external file in read-only mode. Edit the model using IDs from sources. CAD handles can change. For room-en.ap, preview edit("room1",name="Studio") or replace_text("Office","Studio",field="name",type="room",expect=1) with eval, dry_run=true and the current expect_rev."#,
        ),
        "edits" => crate::tr(
            "Используйте eval(code=\"set W=7200\", dry_run=true, expect_rev=1). Проверьте measures. Повторите без dry_run. tx(action=\"checkpoint\",tag=\"v1\") сохраняет состояние. del(\"id\") проверяет связи.",
            r#"Preview with eval(code="set W=7200",dry_run=true,expect_rev=1). Check measures and repeat without dry_run. Save a checkpoint with tx(action="checkpoint",tag="v1"). del("id") checks dependencies."#,
        ),
        "plans" => crate::tr(
            "p=plan(level=L,cut=1200) | dimensions(\"overall\",\"inside\",\"openings\") | labels(\"rooms\",\"openings\"). Сечение на z уровня плюс cut. Интервалы [низ,верх).",
            r#"p=plan(level=L,cut=1200) | dimensions("overall","inside","openings") | labels("rooms","openings"). Cut height equals the level elevation plus cut. Vertical intervals include the lower bound and exclude the upper bound."#,
        ),
        "sections" => crate::tr(
            "a=section(x=2500,look=\"west\",mark=\"А-А\",depth=8000) | elevations(\"all\"). Для x допустим west/east, для y north/south. depth=0 включает cut_only. Запросите view и query=\"cut_intervals\".",
            r#"a=section(x=2500,look="west",mark="А-А",depth=8000) | elevations("all"). Use west or east with x and north or south with y. Set depth=0 for cut_only. Call inspect(view="a",query="cut_intervals")."#,
        ),
        "export" => crate::tr(
            "paths=[\"out/room.dxf\",\"out/room.pdf\",\"out/room.png\",\"out/room.aproj\"]. Поддерживаются также ap, svg, json и dwg при запуске с --dwg и локальным адаптером. Для комплекта передайте только bundle и expect_rev. view выбирает вид или лист. crop=[x0,y0,x1,y1] задаётся в мм вида или бумаги. Только относительные пути.",
            r#"Use paths=["out/room.dxf","out/room.pdf","out/room.png","out/room.aproj"]. Other formats include ap, svg, json and dwg when --dwg and a local adapter are enabled. To export a complete set, pass bundle and expect_rev. Select a view or sheet with view. Specify crop=[x0,y0,x1,y1] in view or paper millimetres. Use relative paths."#,
        ),
        "inspect" => crate::tr(
            "id=\"room1\",query=\"area\". Для вида query=\"geometry\", \"entities\", \"dimensions\" , \"cut_intervals\", \"components\" или \"schedule\". Без вида доступны checks, networks, clashes, crossings, wall_area(z=450), parameters, rooms, openings, levels. query=\"select(type=\\\"window\\\",level=L0)\". lint=true проверяет оформление.",
            r#"Call inspect(id="room1",query="area"). For a view, use query="geometry", "entities", "dimensions", "cut_intervals", "components" or "schedule". Without a view, use checks, networks, clashes, crossings, wall_area(z=450), parameters, rooms, openings or levels. Filter with query="select(type=\"window\",level=L0)". Run inspect(lint=true) to check drawing layout."#,
        ),
        "limits" => crate::tr(
            "До 1 МиБ на JSON, 256 КиБ на код, 512 имён, 40 вложенных скобок, 32 вида, 16 листов, 16 явных путей или комплект до 23 файлов, 16 Мп на растр. История 16 шагов и 16 снимков.",
            r#"Limits per request include 1 MiB of JSON, 256 KiB of code, 512 names, 40 levels of parentheses, 32 views, 16 sheets, 16 explicit output paths or a set of up to 23 files, and 16 megapixels per raster. History holds 16 steps and 16 snapshots."#,
        ),
        "workflow" => crate::tr(
            r#"Агент читает методичку, выписывает требования с номерами страниц и отмечает допущения. Подготовьте .ap или передайте code, посмотрите inspect(query="checks"), inspect(lint=true) и отдельные PNG по view. Для выпуска export(bundle="issue/v01",expect_rev=1). Учебное задание в examples/workshop-brief.md, модель в examples/workshop.ap."#,
            r#"Read the entire brief, record each requirement with its page number and identify assumptions. Prepare an .ap file or pass code. Run inspect(query="checks") and inspect(lint=true). Review a PNG of every sheet using its view ID. Export with export(bundle="issue/v01",expect_rev=1) using the current revision. See examples/workshop-brief.md and examples/workshop.ap."#,
        ),
        "building" => crate::tr(
            r#"g=axis(x=4500,label="2"). P=wall((g.x,0),(g.x,7500),base=L,thickness=150,height=3000). Окна и двери с offset по стене. auto_room(at=(x,y),level=L,name="Холл"). slab(outer(w),z0=3000,z1=3200,holes=[hole]). stair((5500,950),(5500,6650),width=1220,base=L,top=L1,max_riser=180). facade(look="north"). schedule("rooms") или schedule("openings"). См. examples/two_storey.ap."#,
            r#"Define g=axis(x=4500,label="2") and P=wall((g.x,0),(g.x,7500),base=L,thickness=150,height=3000). Locate doors and windows with offset along a wall. Use auto_room(at=(x,y),level=L,name="Hall"), slab(outer(w),z0=3000,z1=3200,holes=[hole]), stair((5500,950),(5500,6650),width=1220,base=L,top=L1,max_riser=180) and facade(look="north"). Generate schedule("rooms") or schedule("openings"). See examples/two_storey.ap."#,
        ),
        "detail" => crate::tr(
            r#"d=detail(title="Узел",scale=20,items=[place(b,at=(0,0)),note("Опора",at=(0,450))]) | leader("Поз. 1",from=(0,0),at=(420,-200)) | measure("x",(0,0),(500,0),at=-500). В узле до 512 операций, сначала список items, затем цепочка. На плане, разрезе или узле доступны line, arc, circle, polyline, hatch и layer. place служит для иллюстраций. В schedule("blocks",system="АИ") учитываются только insert. См. examples/studio.ap."#,
            r#"d=detail(title="Detail",scale=20,items=[place(b,at=(0,0)),note("Support",at=(0,450))]) | leader("Item 1",from=(0,0),at=(420,-200)) | measure("x",(0,0),(500,0),at=-500). A detail allows up to 512 operations, starting with items and then the pipeline. Plans, sections and details support line, arc, circle, polyline, hatch and layer. Use place for illustrations. Only insert instances count in schedule("blocks",system="АИ"). See examples/studio.ap."#,
        ),
        "measure" => crate::tr(
            r#"Размеры по точкам вида в исходных единицах. К плану добавьте | measure("x", a1.at, a2.at, at=8050) или | measure("y", (0,0), (0,D), at=-700). Укажите координату размерной линии по второй оси. На плане допустимы центр проёма и порты. На разрезе используйте местные координаты. inspect(view="p",query="dimensions") вернёт измеренные значения в мм."#,
            r#"Dimension between view points in their original units. Add | measure("x", a1.at, a2.at, at=8050) or | measure("y", (0,0), (0,D), at=-700). Set at to the dimension line coordinate on the other axis. In plans use opening centres or ports. In sections use local coordinates. Call inspect(view="p",query="dimensions") to read measured values in mm."#,
        ),
        "library" => crate::tr(
            r#"inspect(library="builtin",query="шахта") или inspect(library="проект/узлы.dwg",offset=0). Получите размер, базовую точку и до 12 изображений на странице. next задаёт следующее смещение. Для внешнего блока b=cadblock("проект/узлы.dwg",name="FAN",units="mm"). DWG доступен только с --dwg. Проверьте потери, единицы и опорную точку перед вставкой."#,
            r#"Use inspect(library="builtin",query="шахта") or inspect(library="проект/узлы.dwg",offset=0). Each page gives dimensions, base points and up to 12 images. Pass next as the new offset. Load a block with b=cadblock("проект/узлы.dwg",name="FAN",units="mm"). DWG requires --dwg. Check losses, units and the base point before inserting."#,
        ),
        "blocks" => crate::tr(
            r#"inspect(library="builtin") показывает блоки. b=catalog("имя из перечня") или b=cadblock("file.dxf",name="FAN",units="mm") для плана. b=block("diffuser",size=(600,600,200),port=(0,-300,0)) работает и в аксонометрии. Другие символы ahu, fan, silencer, damper, drain, riser, valve, custom. f=insert(b,at=(1200,2400,2650),rotation=90,system="П1",mark="Р-01"). К плану добавьте | systems("П1")."#,
            r#"List blocks with inspect(library="builtin"). Use b=catalog("name from the catalog") or b=cadblock("file.dxf",name="FAN",units="mm") for plans. b=block("diffuser",size=(600,600,200),port=(0,-300,0)) also works in axonometric views. Other symbols include ahu, fan, silencer, damper, drain, riser, valve and custom. Add f=insert(b,at=(1200,2400,2650),rotation=90,system="П1",mark="Р-01"). Append | systems("П1") to the plan."#,
        ),
        "networks" => crate::tr(
            r#"duct([a.port,(3200,1400,2650),b.inlet],size=(400,200),system="П1"). pipe([trap.port,(300,0),(3000,0)],diameter=110,slope=0.02,system="К1"). У тройника нужна общая вершина XYZ. axonometry(system="П1"). Для duct укажите flow_m3h=900 по заданию. schedule("airflow",system="П1") выводит сечения, расходы и скорости. См. examples/airflow.ap. Доступны также ведомости ducts, equipment, pipes. inspect(query="network:П1") показывает связные части, открытые концы и connection_hints (gap, height). Для вида запросите components либо schedule."#,
            r#"Use duct([a.port,(3200,1400,2650),b.inlet],size=(400,200),system="П1") or pipe([trap.port,(300,0),(3000,0)],diameter=110,slope=0.02,system="К1"). A tee requires a common XYZ vertex. Create axonometry(system="П1"). Supply the specified duct flow, for example flow_m3h=900. Use schedule("airflow",system="П1") for sizes, flows and velocities. See examples/airflow.ap. Other schedules include ducts, equipment and pipes. Call inspect(query="network:П1") for connected components, open ends and connection_hints (gap, height). For a view, request components or schedule."#,
        ),
        "review" => crate::tr(
            r#"r=review("Направление двери",source="Методичка, с. 5",target=s01). Запросите inspect(query="checks") и PNG листа. После визуальной сверки повторите определение с status="checked", note="Результат осмотра", stamp="значение из проверки". Изменение листа делает запись stale. pending и stale блокируют выпуск комплекта. Допущения укажите со status="assumption", исключения с excluded и обязательно с note. Отчёт доступен как .md."#,
            r#"Define r=review("Door swing",source="Brief, p. 5",target=s01). Request inspect(query="checks") and a PNG of the sheet. After inspecting it, update the definition with status="checked", note="Specific observation" and stamp="value from checks". Editing the sheet makes the review stale. Both pending and stale checks block release. Use status="assumption" for assumptions and status="excluded" for exclusions. Include a note in both cases. Export the report as .md."#,
        ),
        "checks" => crate::tr(
            r#"Добавьте проверяемое условие как объект. req=verify(wash.area,min=9,unit="m2",source="Задание, п. 2"). Вместо min доступны max, equals и допуск tolerance. Проверяйте размеры, отметки, уклоны, count(type="window",host=w.north), count(block=b,system="П1"), components(system="П1") и open_ends(system="П1"). Для количества unit="pcs". strict=false допускает черновик. Проверьте count(name="vp",sheet=s02) для состава листа, clashes() для оборудования. До выпуска исправьте нарушения из inspect(query="checks")."#,
            r#"Define a requirement with req=verify(wash.area,min=9,unit="m2",source="Brief, section 2"). Use min, max or equals with optional tolerance. Check dimensions, elevations, slopes, count(type="window",host=w.north), count(block=b,system="П1"), components(system="П1") and open_ends(system="П1"). Use unit="pcs" for counts. Set strict=false to allow a draft. Check sheet contents with count(name="vp",sheet=s02) and equipment clearances with clashes(). Resolve violations in inspect(query="checks") before release."#,
        ),
        "import" => crate::tr(
            r#"ref=underlay("plans/source.dxf",layers=["TRACE"],units="mm",offset=(0,0),rotation=0). Для неизвестных единиц задайте units или scale. Путь относительно --root. Выберите id="ref", query="losses" или "candidates". Поиск в координатах модели в мм через find(layer="TRACE",type="LINE",box=(0,0,5000,3500)). Поддерживается подмножество текстового DXF. Сверьте потери и размеры."#,
            r#"Use ref=underlay("plans/source.dxf",layers=["TRACE"],units="mm",offset=(0,0),rotation=0). For unknown units specify units or scale. Resolve paths relative to --root. Call inspect with id="ref" and query="losses" or "candidates". Search model coordinates in mm with find(layer="TRACE",type="LINE",box=(0,0,5000,3500)). Import supports a subset of text DXF. Check losses and measurements."#,
        ),
        _ => return err("TOPIC", topic),
    })
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Args {
    #[serde(skip)]
    pub quality: bool,
    pub strict_layout: bool,
    pub proof: bool,
    pub plot_frame: Option<[f64; 3]>,
    pub issue: Option<usize>,
    pub style: Option<String>,
    pub code: Option<String>,
    pub source: Option<String>,
    pub strict: Option<bool>,
    pub dry_run: bool,
    pub expect_rev: Option<u64>,
    pub bundle: Option<String>,
    pub out: Vec<String>,
    pub paths: Vec<String>,
    pub view: Option<String>,
    pub crop: Option<[f64; 4]>,
    pub pixels: Option<u32>,
    pub action: String,
    pub tag: Option<String>,
    pub id: Option<String>,
    pub query: Option<String>,
    pub topic: Option<String>,
    pub lint: bool,
    pub library: Option<String>,
    pub drawing: Option<String>,
    pub offset: Option<usize>,
}
impl Args {
    fn opts(&self) -> Result<Options<'_>> {
        let crop = self.crop.map(|[a, b, c, d]| Bounds {
            lo: P(a, b),
            hi: P(c, d),
        });
        if self.pixels.is_some_and(|p| !(64..=6000).contains(&p))
            || crop.is_some_and(|b| {
                b.size().0 <= 0.
                    || b.size().1 <= 0.
                    || [b.lo.0, b.lo.1, b.hi.0, b.hi.1]
                        .iter()
                        .any(|x| x.abs() > 1e8)
            })
        {
            return err(
                "INVALID_ARGUMENT",
                crate::tr(
                    "Проверьте crop и pixels",
                    "Check the crop bounds and pixel count",
                ),
            );
        }
        Ok(Options {
            view: self.view.as_deref(),
            pixels: self.pixels,
            crop,
        })
    }
}
pub struct Session {
    pub root: Root,
    pub dwg: Option<crate::dwg::Adapter>,
    pub current: Arc<Project>,
    pub rev: u64,
    history: VecDeque<Arc<Project>>,
    marks: Map<String, Arc<Project>>,
    exports: Map<String, u64>,
}
pub type Reply = (V, Option<String>);
impl Session {
    pub fn new(root: &str) -> Result<Self> {
        Ok(Self {
            root: Root::open(root)?,
            dwg: None,
            current: Arc::new(Project::empty()),
            rev: 0,
            history: VecDeque::new(),
            marks: Map::new(),
            exports: Map::new(),
        })
    }
    pub fn fresh(&self) -> Result<Self> {
        Ok(Self {
            root: self.root.fresh()?,
            dwg: self.dwg.clone(),
            current: Arc::new(Project::empty()),
            rev: 0,
            history: VecDeque::new(),
            marks: Map::new(),
            exports: Map::new(),
        })
    }
    fn drawing(&self, path: &str, max: usize) -> Result<String> {
        match extension(path).as_str() {
            "dxf" => self.root.read(path, max),
            "dwg" => {
                let adapter = self.dwg.as_ref().ok_or_else(|| {
                    Error::new(
                        "DWG_BACKEND_UNAVAILABLE",
                        crate::tr(
                            "Для DWG запустите с --dwg или укажите DXF",
                            "Enable --dwg to read a DWG file, or supply a DXF file",
                        ),
                    )
                })?;
                let data = adapter.decode(&self.root.read_bytes(path, 8 * 1024 * 1024)?)?;
                if data.len() > max {
                    return err(
                        "LIMIT",
                        crate::tr(
                            "Превышен размер подложек",
                            "The underlay exceeds the size limit",
                        ),
                    );
                }
                Ok(data)
            }
            _ => err(
                "SOURCE_FORMAT",
                crate::tr(
                    "Для подложки нужен текстовый DXF или DWG с адаптером",
                    "Use a text DXF or a DWG with the adapter enabled for the underlay",
                ),
            ),
        }
    }
    pub(crate) fn read_inspection(
        &self,
        path: &str,
        hashes: &mut Map<String, String>,
    ) -> Result<String> {
        if extension(path) != "dwg" {
            let raw = self.drawing(path, 16 * 1024 * 1024)?;
            hashes.insert(path.into(), crate::revision::sha(raw.as_bytes()));
            return Ok(raw);
        }
        let adapter = self.dwg.as_ref().ok_or_else(|| {
            Error::new(
                "DWG_BACKEND_UNAVAILABLE",
                crate::tr(
                    "Включите --dwg для чтения DWG",
                    "Enable --dwg to inspect DWG files",
                ),
            )
        })?;
        let (raw, digest) = adapter.inspect(&self.root.read_bytes(path, 8 * 1024 * 1024)?)?;
        hashes.insert(path.into(), digest);
        Ok(raw)
    }
    fn library(&mut self, path: &str, a: &Args, inline: bool) -> Result<Reply> {
        use cadbereit_engine::{render, underlay};
        if a.lint || a.id.is_some() || a.view.is_some() || a.topic.is_some() || a.crop.is_some() {
            return err(
                "ARGUMENT",
                crate::tr(
                    "Для библиотеки укажите только query и offset",
                    "Only query and offset are available with library",
                ),
            );
        }
        let external = if path.eq_ignore_ascii_case("builtin")
            || path.eq_ignore_ascii_case(cadbereit_engine::catalog::LABEL)
        {
            None
        } else {
            Some(self.drawing(path, 4 * 1024 * 1024)?)
        };
        let (mut v, canvas) = underlay::library(
            external.as_deref(),
            a.query.as_deref().unwrap_or(""),
            a.offset.unwrap_or_default(),
        )?;
        v["library"] = json!(path);
        v["rev"] = json!(self.rev);
        v["committed"] = json!(false);
        if extension(path) == "dwg" {
            v["conversion"] = json!(crate::tr(
                "ACadSharp: DWG -> DXF. Состав потерь учитывает объекты, доступные после преобразования.",
                "ACadSharp converted DWG to DXF. The loss report covers objects available after conversion."
            ));
        }
        let style = Style::default();
        if inline {
            let png = render::png(&canvas, &style, 1450)?;
            return Ok((v, Some(STANDARD.encode(png))));
        }
        let options = a.opts()?;
        self.root.preflight(&a.out, false)?;
        let mut files = vec![];
        let mut pending = Vec::new();
        let mut total = 0;
        for out in &a.out {
            let bytes = match extension(out).as_str() {
                "png" => render::png(&canvas, &style, options.pixels.unwrap_or(2000))?,
                "svg" => render::svg(&canvas, &style)?,
                "pdf" => render::pdf(&canvas, &style)?,
                "json" => serde_json::to_vec_pretty(&v).unwrap(),
                _ => {
                    return err(
                        "FORMAT_UNAVAILABLE",
                        crate::tr(
                            "Для каталога укажите png, svg, pdf или json",
                            "Choose png, svg, pdf or json for catalog output",
                        ),
                    );
                }
            };
            total += bytes.len();
            if total > 32 * 1024 * 1024 {
                return err(
                    "LIMIT",
                    crate::tr("Пакет больше 32 МиБ", "The output set exceeds 32 MiB"),
                );
            }
            pending.push((out, bytes))
        }
        if a.dry_run {
            v["status"] = json!("dry_run");
            v["files"] = json!([]);
            return Ok((v, None));
        }
        for (out, bytes) in pending {
            self.root.publish(out, &bytes)?;
            files.push(json!({"path":out,"bytes":bytes.len()}))
        }
        v["files"] = json!(files);
        Ok((v, None))
    }
    fn compile(
        &self,
        p: Program,
        style: Style,
        cache: Option<&Project>,
        strict: bool,
    ) -> Result<Project> {
        let mut assets = Map::new();
        let mut size = 0;
        for d in p
            .defs
            .values()
            .filter(|d| matches!(d.kind(), "cadblock" | "underlay" | "album"))
        {
            let call = d.expr.call().unwrap();
            let template = d.kind() == "album";
            if template && call.args.is_empty() {
                continue;
            }
            let path = call.arg(0)?.string()?;
            if template && path == "builtin" {
                continue;
            }
            if template && extension(path) != "json" {
                return err(
                    "TEMPLATE_FORMAT",
                    crate::tr("Используйте профиль .json", "Use a .json profile"),
                );
            }
            if !assets.contains_key(path) {
                let data = if let Some(data) = cache.and_then(|m| m.assets.get(path)) {
                    data.clone()
                } else {
                    cadbereit_engine::budget::spend(1)?;
                    if template {
                        self.root.read(path, 524288.min(4 * 1024 * 1024 - size))?
                    } else {
                        self.drawing(path, 4 * 1024 * 1024 - size)?
                    }
                };
                size += data.len();
                if size > 4 * 1024 * 1024 {
                    return err(
                        "LIMIT",
                        crate::tr(
                            "Сумма подложек больше 4 МиБ",
                            "The combined underlay size exceeds 4 MiB",
                        ),
                    );
                }
                assets.insert(path.to_string(), data);
            }
        }
        let key = cadbereit_engine::templates::KEY;
        if let Some(raw) = cache.and_then(|m| m.assets.get(key)) {
            assets.insert(key.into(), raw.clone());
        }
        Project::compile(p, style, assets, strict)
    }
    pub fn patch(&self, code: &str, profile: Option<Style>, strict: bool) -> Result<Project> {
        let old = &self.current;
        self.compile(
            old.program.apply(code)?,
            profile.unwrap_or_else(|| old.style.clone()),
            Some(old),
            strict,
        )
    }
    pub fn load(
        &self,
        src: &str,
        style: Option<Style>,
        strict: Option<bool>,
    ) -> Result<(Project, u64)> {
        match extension(src).as_str() {
            "ap" => Ok((
                self.compile(
                    Program::default().apply(&self.root.read(src, 262144)?)?,
                    style.unwrap_or_default(),
                    None,
                    strict.unwrap_or(true),
                )?,
                1,
            )),
            "aproj" => {
                Project::restore_style(&self.root.read(src, 16 * 1024 * 1024)?, strict, style)
            }
            _ => err(
                "SOURCE_FORMAT",
                crate::tr("Нужен .ap или .aproj", "Use an .ap or .aproj file"),
            ),
        }
    }
    fn replace(&mut self, new: Arc<Project>, rev: u64, remember: bool) {
        if remember {
            if self.history.len() == 16 {
                self.history.pop_front();
            }
            self.history.push_back(self.current.clone())
        }
        self.current = new;
        self.rev = rev;
    }
    fn stale(&self) -> Vec<V> {
        self.exports
            .iter()
            .filter(|(_, r)| **r != self.rev)
            .map(|(p, r)| json!({"path":p,"rev":r,"stale":true}))
            .collect()
    }
    pub fn run(&mut self, tool: &str, a: Args, inline: bool) -> Reply {
        self.handle(tool, a, inline).unwrap_or_else(|e| {
            (
                json!({"rev":self.rev,"committed":false,"error":e,"files":[],"warnings":[]}),
                None,
            )
        })
    }
    fn handle(&mut self, tool: &str, a: Args, inline: bool) -> Result<Reply> {
        let _budget = cadbereit_engine::budget::Guard::request();
        let started = Instant::now();
        if let Some(expected) = a.expect_rev
            && expected != self.rev
        {
            return Err(Error::new(
                "REVISION_CONFLICT",
                crate::tr("Устаревшая ревизия", "The project revision is out of date"),
            )
            .detail(
                json!(expected),
                json!(self.rev),
                crate::tr(
                    "Проверьте текущее состояние через inspect",
                    "Call inspect to read the current state",
                ),
            ));
        }
        if tool == "inspect" {
            if let Some(path) = &a.drawing {
                if a.topic.is_some() || a.library.is_some() || a.offset.is_some() || a.lint {
                    return err(
                        "ARGUMENT",
                        crate::tr(
                            "Для drawing используйте только query, id и view",
                            "Only query, id and view are available with drawing",
                        ),
                    );
                }
                let query = a.query.as_deref().unwrap_or("layers");
                use cadbereit_engine::selection::reference::{self, Source};
                let mut hashes = Map::new();
                let mut value = if reference::accepts(query) {
                    if a.id.is_some() || a.view.is_some() {
                        return err("ARGUMENT", "Reference queries do not accept id or view");
                    }
                    reference::run(path, query, |file, source| match source {
                        Source::Drawing => self.read_inspection(file, &mut hashes),
                        Source::Register => {
                            if extension(file) != "csv" {
                                return err("ARGUMENT", "Expected a .csv file");
                            }
                            self.root.read(file, 256 * 1024)
                        }
                        Source::Manifest | Source::Profile => {
                            if extension(file) != "json" {
                                return err("ARGUMENT", "Expected a .json file");
                            }
                            self.root.read(file, 64 * 1024)
                        }
                    })?
                } else {
                    if !cadbereit_engine::selection::is_query(query) {
                        return err(
                            "QUERY",
                            crate::tr(
                                "Для drawing используйте layers, entities(...), geometry(...), classify(...) и запросы из topic=reference",
                                "Use layers, entities(...), geometry(...), classify(...) or the queries in topic=reference",
                            ),
                        );
                    }
                    let raw = self.read_inspection(path, &mut hashes)?;
                    let profile_path = cadbereit_engine::selection::profile_path(query)?;
                    if let Some(profile_path) = profile_path {
                        if extension(&profile_path) != "json" {
                            return err("ARGUMENT", "A reference profile must be a .json file");
                        }
                        let data = self.root.read(&profile_path, 64 * 1024)?;
                        cadbereit_engine::selection::inspect_classified(
                            &raw,
                            query,
                            a.id.as_deref(),
                            a.view.as_deref(),
                            &data,
                        )?
                    } else {
                        cadbereit_engine::selection::inspect(
                            &raw,
                            query,
                            a.id.as_deref(),
                            a.view.as_deref(),
                        )?
                    }
                };
                if let Some(digest) = hashes.get(path) {
                    value["source_sha256"] = json!(digest);
                }
                if extension(path) == "dwg" && value["entities"].is_array() {
                    crate::revision::native_layers(&mut value);
                }
                hashes.retain(|name, _| extension(name) == "dwg");
                if !hashes.is_empty() {
                    value["dwg_sha256"] = json!(hashes);
                }
                value["drawing"] = json!(path);
                value["rev"] = json!(self.rev);
                value["committed"] = json!(false);
                return Ok((value, None));
            }
            if let Some(path) = &a.library {
                return self.library(path, &a, inline);
            }
            if a.offset.is_some() {
                return err(
                    "ARGUMENT",
                    crate::tr("offset применяется с library", "Use offset with library"),
                );
            }
            let mut v = if let Some(t) = a.topic {
                match t.as_str() {
                    "environment" => crate::setup::environment(self.dwg.is_some()),
                    "sample" => json!({"code":spec("sample")?}),
                    "album" => json!({"code":crate::setup::ALBUM}),
                    "continuation" => json!({"code":crate::setup::CONTINUATION}),
                    "paper" => crate::setup::paper_sources(),
                    _ => json!({"help":spec(&t)?}),
                }
            } else {
                self.current.inspect(
                    a.id.as_deref(),
                    a.view.as_deref(),
                    a.query.as_deref(),
                    a.lint,
                )?
            };
            if a.quality && a.query.as_deref() == Some("checks") && v.get("ready").is_some() {
                let mut book = self.current.book.clone();
                let report =
                    cadbereit_engine::preflight::run(&mut book, &self.current.style, false);
                v["requirements_ready"] = v["ready"].clone();
                v["ready"] =
                    json!(v["ready"] == true && report["ok"] == true && report["complete"] == true);
                v["scope"] = json!("requirements_and_layout");
                v["layout"] = report;
            }
            v["rev"] = json!(self.rev);
            v["committed"] = json!(false);
            return Ok((v, None));
        }
        if a.quality && matches!(tool, "check" | "autofix" | "preview") {
            if self.current.book.drawings.is_empty() && self.current.book.pages.is_empty() {
                return err("EMPTY_PROJECT", "Call draw or eval first");
            }
            let mut copy = (*self.current).clone();
            let mut report = cadbereit_engine::preflight::run(
                &mut copy.book,
                &copy.style,
                tool != "check" && a.issue.is_none(),
            );
            report["rev"] = json!(self.rev);
            report["committed"] = json!(false);
            report["scope"] = json!("layout");
            let image = if tool == "preview" {
                let mut opts = a.opts()?;
                let focus;
                if let Some(index) = a.issue {
                    if opts.view.is_some() || opts.crop.is_some() || index > 63 {
                        return err("ARGUMENT", "Use issue without view or crop");
                    }
                    let item = &report["issues"][index];
                    let (Some(sheet), Some(x), Some(y)) = (
                        item["sheet"].as_str(),
                        item["x"].as_f64(),
                        item["y"].as_f64(),
                    ) else {
                        return err(
                            "UNKNOWN_ISSUE",
                            "Run check and select a reported issue with coordinates",
                        );
                    };
                    focus = sheet.to_owned();
                    let (scale, origin) = if let Some(d) = copy.book.drawings.get(&focus) {
                        (d.scale, d.bounds.pad(7. * d.scale).lo)
                    } else {
                        (1., P(0., 0.))
                    };
                    let center = origin + P(x, y) * scale;
                    let radius = P(32., 18.) * scale;
                    opts.view = Some(&focus);
                    opts.crop = Some(Bounds {
                        lo: center - radius,
                        hi: center + radius,
                    });
                    report["focus"] = json!({"index":index,"sheet":focus,"center_mm":[x,y]});
                }
                opts.pixels = Some(opts.pixels.unwrap_or(1200).min(2400));
                Some(STANDARD.encode(copy.bytes(self.rev, "png", opts)?))
            } else {
                None
            };
            return Ok((report, image));
        }
        let old = self.current.clone();
        let mut next = old.clone();
        let mut next_rev = self.rev + 1;
        let mut status = "ok";
        let mut bundle_views = Map::new();
        let mut paths = if tool == "export" {
            a.paths.clone()
        } else {
            a.out.clone()
        };
        if let Some(ref dir) = a.bundle {
            if old.reviews.iter().any(|r| r.needs_review()) {
                return err(
                    "REVIEW_REQUIRED",
                    crate::tr(
                        "Проверьте изменённые или незакрытые пункты через inspect с query=checks",
                        "Call inspect with query=checks and review all pending or stale items",
                    ),
                );
            }
            if old.model.checks.iter().any(|c| !c.passed) {
                return err(
                    "REQUIREMENT_FAILED",
                    crate::tr(
                        "В черновике не пройдены проверки. Запросите inspect с query=checks перед выпуском",
                        "The draft has failed checks. Call inspect with query=checks before release",
                    ),
                );
            }
            if tool != "export" || !paths.is_empty() || a.view.is_some() || a.crop.is_some() {
                return err(
                    "ARGUMENT",
                    crate::tr(
                        "bundle задаётся отдельно в export",
                        "Use bundle in export without paths, view or crop",
                    ),
                );
            }
            for name in [
                "model.ap",
                "model.aproj",
                "model.dxf",
                "sheets.pdf",
                "report.json",
            ] {
                paths.push(format!("{dir}/{name}"))
            }
            if !old.reviews.is_empty() || !old.model.checks.is_empty() {
                paths.push(format!("{dir}/requirements.md"))
            }
            if self.dwg.is_some() {
                paths.push(format!("{dir}/model.dwg"))
            }
            for key in &old.book.page_order {
                let file = format!("{dir}/{key}.png");
                bundle_views.insert(file.clone(), key.as_str());
                paths.push(file);
            }
            if bundle_views.is_empty() {
                paths.push(format!("{dir}/preview.png"))
            }
        }
        if tool == "export" && paths.is_empty() {
            return err("ARGUMENT", crate::tr("Требуется paths", "Specify paths"));
        }
        if a.bundle.is_none() && paths.len() > 16 {
            return err(
                "LIMIT",
                crate::tr(
                    "Не больше 16 путей за вызов",
                    "Specify up to 16 paths per call",
                ),
            );
        }
        self.root.preflight(&paths, self.dwg.is_some() || a.proof)?;
        let opts = a.opts()?;
        match tool {
            "eval" => {
                let profile = a
                    .style
                    .as_ref()
                    .map(|p| -> Result<Style> {
                        serde_json::from_str(&self.root.read(p, 65536)?)
                            .map_err(|e| Error::new("STYLE", e.to_string()))
                    })
                    .transpose()?;
                let p = match (&a.code, &a.source) {
                    (Some(code), None) if !code.trim().is_empty() => {
                        self.patch(code, profile, a.strict.unwrap_or(true))?
                    }
                    (None, Some(src)) => {
                        let (p, rev) = self.load(src, profile, a.strict)?;
                        if self.rev == 0 {
                            next_rev = rev.max(1)
                        }
                        p
                    }
                    _ => {
                        return err(
                            "ARGUMENT",
                            crate::tr("Укажите code или source", "Specify code or source"),
                        );
                    }
                };
                next = Arc::new(p);
                if next.program.equivalent(&old.program)
                    && next.style == old.style
                    && next.assets == old.assets
                {
                    status = "noop"
                }
                if a.dry_run {
                    status = "dry_run"
                }
            }
            "tx" => {
                let tag = a.tag.as_deref().unwrap_or("default");
                if tag.len() > 128 {
                    return err(
                        "LIMIT",
                        crate::tr("Слишком длинная метка", "The checkpoint tag is too long"),
                    );
                }
                match a.action.as_str() {
                    "checkpoint" => {
                        if self.marks.len() >= 16 && !self.marks.contains_key(tag) {
                            return err(
                                "LIMIT",
                                crate::tr("Слишком много снимков", "Too many checkpoints"),
                            );
                        }
                        self.marks.insert(tag.into(), old.clone());
                        status = "checkpoint"
                    }
                    "rollback" => {
                        next = self
                            .marks
                            .get(tag)
                            .ok_or_else(|| Error::new("NO_CHECKPOINT", tag))?
                            .clone()
                    }
                    "undo" => {
                        next = self
                            .history
                            .back()
                            .ok_or_else(|| {
                                Error::new(
                                    "NO_UNDO",
                                    crate::tr("История пуста", "Undo history is empty"),
                                )
                            })?
                            .clone()
                    }
                    "reset" => next = Arc::new(Project::empty()),
                    _ => {
                        return err(
                            "ARGUMENT",
                            crate::tr("Неизвестный тип транзакции", "Unknown transaction type"),
                        );
                    }
                }
            }
            "export" => status = "export",
            _ => return err("NO_TOOL", tool),
        }
        let committed = status == "ok";
        if let Some(id) = opts.view
            && !next.book.drawings.contains_key(id)
            && !next.book.pages.contains_key(id)
        {
            return err("UNKNOWN_VIEW", id);
        }
        let rev = if committed { next_rev } else { self.rev };
        let mut layout = None;
        let mut output = next.clone();
        if a.quality && (tool == "export" || tool == "eval") {
            let mut copy = (*next).clone();
            let report =
                cadbereit_engine::preflight::run(&mut copy.book, &copy.style, !paths.is_empty());
            if (a.strict_layout || a.proof || a.bundle.is_some())
                && (report["ok"] != true || report["complete"] != true)
            {
                return Ok((
                    json!({"error":{"code":"LAYOUT_REVIEW","message":"Resolve layout issues before release"},"layout":report,"status":"draft","committed":false,"rev":self.rev,"files":[]}),
                    None,
                ));
            }
            if report["fixed"].as_u64().unwrap_or(0) > 0 {
                output = Arc::new(copy);
            }
            layout = Some(report);
        }
        let plot = if a.proof {
            if tool != "export"
                || a.bundle.is_some()
                || a.crop.is_some()
                || a.dry_run
                || !output.ready()
                || (opts.view.is_none() && output.book.drawings.len() != 1)
                || opts
                    .view
                    .is_some_and(|id| !output.book.drawings.contains_key(id))
                || !paths
                    .iter()
                    .any(|p| matches!(extension(p).as_str(), "dwg" | "pdf"))
            {
                return err(
                    "PROOF_SCOPE",
                    "Use a single model view and DWG or PDF paths with no pending review",
                );
            }
            Some(crate::quality::plot(
                &output.bytes(rev, "dxf", opts)?,
                a.plot_frame,
            )?)
        } else {
            None
        };
        let mut streams = Map::new();
        let mut image = None;
        {
            let mut total = 0;
            for path in &paths {
                let ext = extension(path);
                let opts = Options {
                    view: bundle_views.get(path).copied().or(opts.view),
                    ..opts
                };
                let key = (ext.clone(), opts.view);
                if streams.contains_key(&key) {
                    continue;
                }
                let data = if let Some(q) = &plot
                    && matches!(ext.as_str(), "dwg" | "pdf")
                {
                    if ext == "dwg" {
                        q.dwg.clone()
                    } else {
                        q.pdf.clone()
                    }
                } else if ext == "dwg" {
                    output.dwg_view(self.dwg.as_ref().map(|b| b as &dyn DwgAdapter), opts.view)?
                } else {
                    output.bytes(rev, &ext, opts)?
                };
                if !a.dry_run && image.is_none() && inline && ext == "png" {
                    image = Some(STANDARD.encode(output.bytes(
                        rev,
                        &ext,
                        Options {
                            pixels: Some(840),
                            ..opts
                        },
                    )?))
                }
                total += data.len();
                if total > 32 * 1024 * 1024 {
                    return err(
                        "LIMIT",
                        crate::tr("Пакет больше 32 МиБ", "The output set exceeds 32 MiB"),
                    );
                }
                streams.insert(key, data);
            }
        }
        if plot.is_none() && started.elapsed().as_secs() > 30 {
            return err(
                "TIMEOUT",
                crate::tr(
                    "Вычисление заняло более 30 с",
                    "Computation took more than 30 seconds",
                ),
            );
        }
        let mut v = changes(&old, &next);
        if committed {
            if a.action == "undo" {
                self.history.pop_back();
            }
            self.replace(next.clone(), rev, a.action != "undo");
        }
        let mut files = vec![];
        let mut failed = false;
        if !a.dry_run {
            for path in &paths {
                let bytes = &streams[&(
                    extension(path),
                    bundle_views.get(path).copied().or(opts.view),
                )];
                match self.root.publish(path, bytes) {
                    Ok(()) => {
                        self.exports.insert(path.clone(), rev);
                        files.push(json!({"path":path,"rev":rev,"bytes":bytes.len(),"status":"ok"}))
                    }
                    Err(e) => {
                        failed = true;
                        files.push(json!({"path":path,"rev":rev,"status":"failed","error":e}))
                    }
                }
            }
        }
        if failed {
            v["error"] = json!(Error::new(
                "EXPORT_FAILED",
                crate::tr(
                    "Повторите export для незаписанных файлов",
                    "Retry export for the files that could not be written"
                )
            ))
        }
        v["summary"] = next.summary();
        if let Some(report) = layout {
            v["quality_status"] = json!(if failed
                || !output.ready()
                || report["ok"] != true
                || report["complete"] != true
            {
                "draft"
            } else if plot.is_some() {
                "model_plot_checked"
            } else {
                "layout_only"
            });
            v["layout"] = report;
        }
        if let Some(plot) = plot {
            v["plot"] = plot.report;
        }
        v["rev"] = json!(self.rev);
        v["committed"] = json!(committed);
        v["status"] = json!(status);
        v["files"] = json!(files);
        v["warnings"] = json!(next.book.warnings);
        v["stale"] = json!(self.stale());
        Ok((v, image))
    }
}
