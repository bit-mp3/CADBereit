//! The document is immutable between successful transactions. Snapshots contain
//! canonical source and a versioned style, never executable code or host paths.
use crate::underlay::Assets;
use crate::{
    Error, Result, drawing::*, dxf, err, geom::*, lang::*, layout::Book, model::*, render,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value as V, json};
use std::collections::{BTreeMap as Map, BTreeSet};
#[derive(Clone, Debug)]
pub struct Project {
    pub program: Program,
    pub model: Model,
    pub style: Style,
    pub book: Book,
    pub assets: Assets,
    pub networks: Vec<crate::services::Network>,
    pub volume: f64,
    pub objects: Map<String, V>,
    pub reviews: Vec<crate::review::Review>,
}
#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    pub format: String,
    pub version: u32,
    pub rev: u64,
    pub source: String,
    pub style: Style,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub assets: Assets,
    pub ids: Vec<String>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Options<'a> {
    pub view: Option<&'a str>,
    pub crop: Option<Bounds>,
    pub pixels: Option<u32>,
}
pub fn check_format(ext: &str) -> Result<()> {
    match ext {
        "dxf" | "pdf" | "png" | "svg" | "json" | "md" | "aproj" | "ap" => Ok(()),
        "dwg" => err(
            "DWG_BACKEND_UNAVAILABLE",
            "Запустите CLI с --dwg и установленным адаптером или запросите DXF.",
        ),
        _ => err("FORMAT_UNAVAILABLE", format!("Неизвестный формат {ext}")),
    }
}
pub trait DwgAdapter {
    fn convert(&self, dxf: &[u8]) -> Result<Vec<u8>>;
    fn verify(&self, dwg: &[u8], source: &Model) -> Result<()>;
}
impl Project {
    pub fn empty() -> Self {
        Self::build(Program::default(), Style::default()).unwrap()
    }
    pub fn eval(&self, code: &str) -> Result<Self> {
        Self::build_with(
            self.program.apply(code)?,
            self.style.clone(),
            self.assets.clone(),
        )
    }
    pub fn load(data: &str) -> Result<(Self, u64)> {
        Self::restore(data, None)
    }
    pub fn restore(data: &str, strict: Option<bool>) -> Result<(Self, u64)> {
        Self::restore_style(data, strict, None)
    }
    pub fn restore_style(
        data: &str,
        strict: Option<bool>,
        style: Option<Style>,
    ) -> Result<(Self, u64)> {
        let snap: Snapshot =
            serde_json::from_str(data).map_err(|e| Error::new("SNAPSHOT", e.to_string()))?;
        if !matches!(snap.format.as_str(), "CADBereit" | "ArchiPipe")
            || snap.version != 1
            || snap.rev > 9_007_199_254_000_000
        {
            return err("SNAPSHOT_VERSION", "Нужен снимок CADBereit v1");
        }
        let p = Program::default().apply(&snap.source)?;
        if p.order != snap.ids {
            return err("SNAPSHOT_IDS", "Идентификаторы не совпадают с исходником");
        }
        Ok((
            Self::compile(
                p,
                style.unwrap_or(snap.style),
                snap.assets,
                strict.unwrap_or(!snap.draft),
            )?,
            snap.rev,
        ))
    }
    pub fn build(program: Program, style: Style) -> Result<Self> {
        Self::build_with(program, style, Assets::new())
    }
    pub fn build_with(program: Program, style: Style, assets: Assets) -> Result<Self> {
        Self::compile(program, style, assets, true)
    }
    pub fn compile(
        program: Program,
        mut style: Style,
        mut assets: Assets,
        strict: bool,
    ) -> Result<Self> {
        // Version 1 snapshots written before external equipment had its own layer.
        if !style.layers.contains_key("object") {
            style
                .layers
                .insert("object".into(), Style::default().layers["object"].clone());
        }
        if assets.values().map(|t| t.len()).sum::<usize>() > 4 * 1024 * 1024 {
            return err("LIMIT", "Превышен размер подложек");
        }
        let model = Model::build_with_language(&program, &assets, style.language)?;
        if model.sheets.values().any(|s| s.stamp.is_some())
            && !program.defs.values().any(|d| {
                d.kind() == "album"
                    && d.expr
                        .call()
                        .unwrap()
                        .args
                        .first()
                        .is_some_and(|e| e.string().is_ok_and(|p| p != "builtin"))
            })
        {
            assets
                .entry(crate::templates::KEY.into())
                .or_insert_with(|| crate::templates::BUILTIN.to_owned());
        } else {
            assets.remove(crate::templates::KEY);
        }
        if assets.values().map(|v| v.len()).sum::<usize>() > 4 * 1024 * 1024 {
            return err("LIMIT", "Превышен размер подложек и шаблонов");
        }
        for stamp in model.sheets.values().filter_map(|s| s.stamp.as_ref()) {
            crate::templates::install_layers(&mut style, stamp);
            // Give the single-line drainage network its own contrast on SPDS
            // sheets, retaining any explicit layer overrides from a custom style.
            if stamp.is_spds() {
                let base = Style::default();
                for (key, width) in [("pipe", 0.30), ("pipe_note", 0.18)] {
                    if let Some(layer) = style.layers.get_mut(key)
                        && layer == &base.layers[key]
                    {
                        layer.width = width;
                        layer.ink = "BA3631".into();
                    }
                }
            }
        }
        if strict {
            model.enforce(&program)?
        }
        let mut book = Book::new(&model, &style).map_err(|mut e| {
            if let Some(d) = program.defs.get(&e.object) {
                e.line = d.line;
                e.column = d.column
            }
            e
        })?;
        for c in &model.clashes {
            book.warnings
                .push(format!("DEVICE_CLASH {} / {}", c.device, c.obstacle))
        }
        for c in model.checks.iter().filter(|x| !x.passed) {
            book.warnings
                .push(format!("REQUIREMENT_FAILED {} {}", c.id, c.source))
        }
        for (id, loss) in &model.import_losses {
            book.warnings.push(format!("IMPORT_LOSS {id} {loss:?}"))
        }
        for u in model.underlays.values().filter(|x| !x.losses.is_empty()) {
            book.warnings
                .push(format!("IMPORT_LOSS {} {:?}", u.id, u.losses))
        }
        let reviews = crate::review::collect(&program, &book, &style)?;
        for r in reviews.iter().filter(|r| r.needs_review()) {
            book.warnings.push(format!(
                "REVIEW_REQUIRED {} {} {}",
                r.id, r.target, r.status
            ))
        }
        let volume = model.volume("wall");
        let networks = model.services.network_reports()?;
        let mut p = Self {
            assets,
            program,
            model,
            style,
            book,
            volume,
            networks,
            reviews,
            objects: Map::new(),
        };
        for id in &p.program.order {
            p.objects.insert(id.clone(), p.object_value(id));
        }
        Ok(p)
    }
    fn object_value(&self, id: &str) -> V {
        let m = &self.model;
        if let Some(r) = self.reviews.iter().find(|r| r.id == id) {
            return json!(r);
        }
        if let Some(c) = m.checks.iter().find(|c| c.id == id) {
            return json!(c);
        }
        if let Some(u) = m.underlays.get(id) {
            return u.summary();
        }
        if let Some(f) = m.flights.get(id) {
            return json!(f);
        }
        if let Some(ax) = m.axes.get(id) {
            return json!(ax);
        }
        if let Some(o) = m.services.value(id) {
            return o;
        }
        if let Some(v) = m.numbers.get(id) {
            return json!(v);
        }
        if let Some(v) = m.levels.get(id) {
            return json!({"z_mm":v});
        }
        if let Some(o) = m.openings.get(id) {
            return json!(o);
        }
        if let Some(r) = m.rooms.get(id) {
            return json!(r);
        }
        if let Some(v) = m.views.get(id) {
            return json!({"view":v,"geometry":self.book.geometry.get(id)});
        }
        if self
            .program
            .defs
            .get(id)
            .is_some_and(|d| d.kind() == "album")
        {
            return json!({"album":id,"source":self.program.defs[id].source,"sheets":m.sheet_order});
        }
        if let Some(s) = m.sheets.get(id) {
            return json!({"sheet":s,"layout":self.book.pages.get(id).map(|p|&p.ports)});
        }
        if let Some(r) = m.contours.get(id) {
            return json!({"contour":r,"walls":m.hosts.values().filter(|h|h.id.starts_with(&format!("{id}."))).collect::<Vec<_>>()});
        }
        json!(m.solids.iter().filter(|s| s.id == id).collect::<Vec<_>>())
    }
    pub fn summary(&self) -> V {
        json!({"objects":self.program.defs.len(),"units":"mm","levels":self.model.levels.len(),"rooms":self.model.rooms.len(),"openings":self.model.openings.len(),"views":self.book.drawings.keys().collect::<Vec<_>>(),"sheets":self.book.page_order,"wall_volume_m3":self.volume,"room_area_m2":(self.model.rooms.values().map(|r|r.area_m2).sum::<f64>()*1e9).round()/1e9,"reviews":self.reviews.len(),"unresolved_reviews":self.reviews.iter().filter(|r|r.needs_review()).count(),"checks":self.model.checks.len(),"failed_checks":self.model.checks.iter().filter(|c|!c.passed).count()})
    }
    pub fn report(&self, rev: u64) -> V {
        let m = &self.model;
        let mut views = Map::new();
        for (id, d) in &self.book.drawings {
            let g = &self.book.geometry[id];
            let dimensions:Vec<_>=d.items.iter().filter_map(|i|if let Entity::Dimension{a,b,vertical,..}=i.entity{Some(json!({"source":i.id,"axis":if vertical{"y"}else{"x"},"mm":(b-a).dot(if vertical{Y}else{X}).abs(),"a":a,"b":b}))}else{None}).collect();
            views.insert(id,json!({"view":m.views[id],"scale":d.scale,"model_offset":d.offset,"inverse_translation":-d.offset,"bounds":d.bounds,"dimensions":dimensions,"mode":g.mode,"cut_intervals":g.cut_intervals,"openings":g.openings,"areas_m2":g.cut.iter().map(|(k,r)|(k,area(r)/1e6)).collect::<Map<_,_>>() }));
        }
        let slabs:Vec<_>=m.solids.iter().filter(|s|s.kind=="slab").map(|s|json!({"id":s.id,"z":[s.z0,s.z1],"area_m2":area(&s.region)/1e6,"volume_m3":area(&s.region)*(s.z1-s.z0)/1e9})).collect();
        let openings: Map<_, _> = m
            .openings
            .iter()
            .map(|(id, o)| {
                let mut val = json!(o);
                val["center"] = json!(o.center());
                (id, val)
            })
            .collect();
        let heights = sorted(
            m.solids
                .iter()
                .filter(|s| s.kind == "wall")
                .flat_map(|s| [s.z0, s.z1])
                .collect(),
        );
        let zones: Vec<_> = heights
            .windows(2)
            .map(|p| json!({"z":p,"wall_area_m2":area(&m.at((p[0]+p[1])*0.5,"wall"))/1e6}))
            .collect();
        json!({"rev":rev,"summary":self.summary(),"import_losses":m.import_losses,"clashes":m.clashes,"crossings":m.crossings,"reviews":self.reviews,"checks":m.checks,"schedules":m.views.values().filter(|v|v.kind=="schedule").filter_map(|v|crate::schedule::table(m,v).ok().map(|t|(&v.id,t))).collect::<Map<_,_>>(),"underlays":m.underlays.values().map(|u|u.summary()).collect::<Vec<_>>(),"axes":m.axes,"stairs":m.flights,"services":m.services,"networks":self.networks,"parameters":m.numbers,"levels":m.levels,"rooms":m.rooms,"slabs":slabs,"openings":openings,"wall_zones":zones,"wall_volume_m3":self.volume,"views":views,"sheets":m.sheets,"warnings":self.book.warnings})
    }
    pub fn snapshot(&self, rev: u64) -> Snapshot {
        Snapshot {
            draft: self.model.checks.iter().any(|c| !c.passed),
            assets: self.assets.clone(),
            format: "CADBereit".into(),
            version: 1,
            rev,
            source: self.program.source(),
            style: self.style.clone(),
            ids: self.program.order.clone(),
        }
    }
    pub fn bytes(&self, rev: u64, ext: &str, opt: Options) -> Result<Vec<u8>> {
        check_format(ext)?;
        let canvas = || self.book.canvas(opt.view, opt.crop);
        match ext {
            "ap" => Ok(self.program.source().into_bytes()),
            "aproj" => Ok(serde_json::to_vec_pretty(&self.snapshot(rev)).unwrap()),
            "json" => Ok(serde_json::to_vec_pretty(&self.report(rev)).unwrap()),
            "md" => Ok(self.checklist(rev).into_bytes()),
            "dxf" => dxf::export(&self.book, &self.style, opt.view),
            "pdf" if opt.view.is_none() && opt.crop.is_none() && self.book.pages.len() > 1 => {
                let pages = self
                    .book
                    .page_order
                    .iter()
                    .map(|k| self.book.canvas(Some(k), None))
                    .collect::<Result<Vec<_>>>()?;
                render::pdf_book(&pages, &self.style)
            }
            "pdf" => render::pdf(&canvas()?, &self.style),
            "png" => render::png(&canvas()?, &self.style, opt.pixels.unwrap_or(2520)),
            "svg" => render::svg(&canvas()?, &self.style),
            _ => unreachable!(),
        }
    }
    pub fn dwg(&self, backend: Option<&dyn DwgAdapter>) -> Result<Vec<u8>> {
        self.dwg_view(backend, None)
    }
    pub fn dwg_view(
        &self,
        backend: Option<&dyn DwgAdapter>,
        view: Option<&str>,
    ) -> Result<Vec<u8>> {
        let Some(b) = backend else {
            return err("DWG_BACKEND_UNAVAILABLE", "Запросите DXF");
        };
        let bytes = b.convert(&dxf::export(&self.book, &self.style, view)?)?;
        b.verify(&bytes, &self.model)?;
        Ok(bytes)
    }
    pub fn select(&self, expr: &str) -> Result<Vec<String>> {
        let Expr::Call(c) = expression(expr)? else {
            return err("SELECTOR", "Нужен select(...)");
        };
        if c.op != "select" {
            return err("SELECTOR", "Нужен select(...)");
        }
        self.model.matching(&self.program, &c)
    }
    pub fn inspect(
        &self,
        id: Option<&str>,
        view: Option<&str>,
        query: Option<&str>,
        lint: bool,
    ) -> Result<V> {
        let q = query.unwrap_or("");
        if lint {
            return Ok(
                json!({"valid":self.ready(),"unresolved_reviews":self.reviews.iter().filter(|r|r.needs_review()).collect::<Vec<_>>(),"failed_checks":self.model.checks.iter().filter(|c|!c.passed).collect::<Vec<_>>(),"geometry_errors":[],"warnings":self.book.warnings}),
            );
        }
        if crate::selection::is_query(q) {
            if let Some(v) = view
                && !self.book.drawings.contains_key(v)
                && !self.book.pages.contains_key(v)
            {
                return err("UNKNOWN_VIEW", v);
            }
            // Index the same records we actually serialize. This keeps handles,
            // paper-space inserts and nested attributes consistent with DXF.
            let bytes = dxf::export(&self.book, &self.style, None)?;
            let raw = std::str::from_utf8(&bytes).map_err(|_| Error::new("DXF_FORMAT", "UTF-8"))?;
            return crate::selection::inspect(raw, q, id, view);
        }
        if q == "templates" {
            if let Some(raw) = self.assets.get(crate::templates::KEY) {
                return crate::templates::list(raw);
            }
            if let Some(album) = self.program.defs.values().find(|d| d.kind() == "album")
                && let Some(file) = album.expr.call().unwrap().args.first()
                && let Some(raw) = self.assets.get(file.string()?)
            {
                return crate::templates::list(raw);
            }
            return Ok(crate::templates::built_in());
        }
        if let Some(key) = q.strip_prefix("template:") {
            let n = key
                .parse::<u8>()
                .map_err(|_| Error::new("STAMP_FORM", "Нужен номер формы"))?;
            let active = self
                .program
                .defs
                .values()
                .find(|d| d.kind() == "album")
                .and_then(|d| d.expr.call()?.args.first()?.string().ok())
                .filter(|s| *s != "builtin")
                .unwrap_or(crate::templates::KEY);
            let raw = self
                .assets
                .get(active)
                .map(String::as_str)
                .unwrap_or(crate::templates::BUILTIN);
            return crate::templates::form(raw, n);
        }
        if q == "sheets" {
            return Ok(
                json!({"sheets":self.book.page_order.iter().map(|id|&self.model.sheets[id]).collect::<Vec<_>>() }),
            );
        }
        if q == "clashes" {
            return Ok(json!({"clashes":self.model.clashes}));
        }
        if q == "crossings" {
            return Ok(json!({"crossings":self.model.crossings}));
        }
        if q == "networks" {
            return Ok(json!({"networks":self.networks}));
        }
        if let Some(s) = q.strip_prefix("network:") {
            return self
                .networks
                .iter()
                .find(|n| n.system == s)
                .map(|n| json!(n))
                .ok_or_else(|| Error::new("UNKNOWN_SYSTEM", s));
        }
        if q.starts_with("wall_area(") {
            let Expr::Call(c) = expression(q)? else {
                return err("QUERY", q);
            };
            c.check(0, 0, "z")?;
            let z = self.model.mm(c.get("z")?)?;
            return Ok(json!({"z_mm":z,"area_m2":area(&self.model.at(z,"wall"))/1e6}));
        }
        if q == "checks" {
            return Ok(
                json!({"checks":self.model.checks,"reviews":self.reviews,"ready":self.ready()}),
            );
        }
        if q == "blocks" || q.starts_with("blocks:") {
            return Ok(crate::catalog::search(
                q.strip_prefix("blocks:").unwrap_or(""),
            ));
        }
        if q.starts_with("select(") {
            return Ok(json!({"ids":self.select(q)?}));
        }
        if let Some(v) = view {
            if let Some(page) = self.book.pages.get(v) {
                if q == "stamp" {
                    return Ok(
                        json!({"sheet":v,"size_mm":page.size,"stamp":self.model.sheets[v].stamp}),
                    );
                }
                if q == "paper" {
                    return Ok(json!({"sheet":v,"size_mm":page.size,"paper":page.paper}));
                }
                if q == "" || q == "ports" {
                    return Ok(json!({"sheet":v,"size_mm":page.size,"ports":page.ports}));
                }
            }
            let Some(g) = self.book.geometry.get(v) else {
                return err("UNKNOWN_VIEW", v);
            };
            return match q {
                "cut_intervals" => Ok(
                    json!({"view":v,"mode":g.mode,"cut_intervals":g.cut_intervals,"openings":g.openings}),
                ),
                "geometry" => Ok(json!(g)),
                "schedule" if self.model.views[v].kind == "schedule" => Ok(json!(
                    crate::schedule::table(&self.model, &self.model.views[v])?
                )),
                "components" => Ok(
                    json!({"components":self.book.drawings[v].items.iter().filter_map(|i|match &i.entity{
                Entity::Symbol{name,p,angle,attrs,mark,..}=>Some(json!({"source":i.id,"role":i.role,"family":name,"at":p,"angle":angle,"mark":mark,"attributes":attrs.iter().cloned().collect::<Map<_,_>>()})),
                Entity::Library(name,p,angle)=>Some(json!({"source":i.id,"role":i.role,"family":name,"at":p,"angle":angle})),_=>None
            }).collect::<Vec<_>>()}),
                ),
                "entities" => Ok(json!(self.book.drawings[v])),
                "" | "dimensions" => Ok(self.report(0)["views"][v].take()),
                _ => err("QUERY", q),
            };
        }
        if let Some(r) = id {
            let key;
            let id = if r.starts_with("select(") {
                let candidates = self.select(r)?;
                if candidates.len() != 1 {
                    return Err(Error::new("AMBIGUOUS", "Нужна одна цель").detail(
                        json!(candidates),
                        json!(1),
                        "Уточните марку или уровень",
                    ));
                }
                key = candidates[0].clone();
                &key
            } else {
                r
            };
            if let Some(u) = self.model.underlays.get(id) {
                return u.inspect(q);
            }
            if let Some(host) = self.model.hosts.get(id) {
                return Ok(json!(host));
            }
            if id.contains('.') {
                return Ok(json!({"id":id,"value":self.model.property(id)?}));
            }
            let Some(d) = self.program.defs.get(id) else {
                return err("UNKNOWN_REF", id);
            };
            if q == "area" {
                if matches!(d.kind(), "wall" | "wall_ring") {
                    return err(
                        "CUT_REQUIRED",
                        "Для площади стен укажите view и запросите площади сечения",
                    );
                }
                let area = if let Some(r) = self.model.rooms.get(id) {
                    r.area_m2
                } else if let Some(s) = self.model.solids.iter().find(|s| s.id == id) {
                    area(&s.region) / 1e6
                } else if let Some(r) = self.model.contours.get(id) {
                    area(r) / 1e6
                } else {
                    return err("TYPE", "Нет площади");
                };
                return Ok(json!({"id":id,"area":area,"unit":"m2","area_m2":area}));
            }
            let mut data = json!({"id":id,"type":d.kind(),"source":d.source,"line":d.line,"dependencies":d.deps,"dependents":self.program.dependents(id)});
            match q {
                "" | "value" => data["value"] = self.objects[id].clone(),
                "dependencies" => (),
                _ => data["value"] = self.model.property(&format!("{id}.{q}"))?,
            }
            return Ok(data);
        }
        if q.contains('.') {
            return self.inspect(Some(q), None, None, false);
        }
        match q {
            "" => Ok(self.summary()),
            "parameters" => Ok(json!(self.model.numbers)),
            "systems" => Ok(json!(self.model.services)),
            "rooms" => Ok(json!(self.model.rooms)),
            "openings" => Ok(json!(self.model.openings)),
            "levels" => Ok(json!(self.model.levels)),
            _ => err("QUERY", q),
        }
    }
}

pub fn changes(old: &Project, new: &Project) -> V {
    let keys = |p: &Project| p.objects.keys().cloned().collect::<BTreeSet<_>>();
    let (a, b) = (keys(old), keys(new));
    let mut changed = vec![];
    let mut stable = vec![];
    let mut measures = vec![];
    let mut views = vec![];
    let mut add = |id: &str, field: &str, unit: &str, a: f64, b: f64| {
        if (a - b).abs() > 1e-8 {
            measures.push(json!({"id":id,"field":field,"unit":unit,"from":a,"to":b,"delta":((b-a)*1e8).round()/1e8}))
        }
    };
    add("$model", "wall_volume", "m3", old.volume, new.volume);
    for id in a.intersection(&b) {
        let differs = old.objects[id] != new.objects[id]
            || old.program.defs[id].expr != new.program.defs[id].expr
            || old.book.drawings.get(id).map(|d| &d.items)
                != new.book.drawings.get(id).map(|d| &d.items);
        if differs {
            changed.push(id);
            if new.model.views.contains_key(id) {
                views.push(id)
            }
            if let (Some(a), Some(b)) = (old.model.rooms.get(id), new.model.rooms.get(id)) {
                add(id, "area", "m2", a.area_m2, b.area_m2)
            }
            if let (Some(a), Some(b)) = (old.model.openings.get(id), new.model.openings.get(id)) {
                add(id, "center_x", "mm", a.center().0, b.center().0);
                add(id, "center_y", "mm", a.center().1, b.center().1);
                add(id, "width", "mm", a.width, b.width);
                add(id, "head", "mm", a.z1, b.z1)
            }
            if let (Some(a), Some(b)) = (old.model.levels.get(id), new.model.levels.get(id)) {
                add(id, "z", "mm", *a, *b)
            }
        } else if new.model.openings.contains_key(id) {
            stable.push(id)
        }
    }
    json!({"added":b.difference(&a).collect::<Vec<_>>(),"removed":a.difference(&b).collect::<Vec<_>>(),"changed":changed,
        "unchanged":a.intersection(&b).count()-changed.len(),"unchanged_openings":stable,"changed_views":views,"measures":measures})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshots() {
        let a = Project::empty()
            .eval(include_str!("../../../examples/room.ap"))
            .unwrap();
        let v = a.bytes(1, "aproj", Options::default()).unwrap();
        let (restored, rev) = Project::load(std::str::from_utf8(&v).unwrap()).unwrap();
        assert_eq!(rev, 1);
        assert_eq!(restored.model, a.model);
        let b = restored.eval("set W=7200").unwrap();
        assert_eq!(
            b.select("select(type=\"window\", level=L0)").unwrap(),
            vec!["win1"]
        );
        let diff = changes(&a, &b);
        assert_eq!(diff["changed_views"], json!(["a1", "b1", "p1"]));
        assert_eq!(diff["unchanged_openings"], json!(["door1"]));
        assert!(
            diff["measures"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["delta"] == 600.)
        );
        assert_eq!(b.dwg(None).unwrap_err().code, "DWG_BACKEND_UNAVAILABLE")
    }
}
