//! Elements are 2.5D solids. Cut a host only after its uncut outline has
//! been made available to dependent objects such as slabs.
use crate::{Error, Result, err, geom::*, lang::*, positive};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap as Map;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Solid {
    pub id: String,
    pub kind: String,
    pub material: String,
    pub region: Region,
    pub z0: f64,
    pub z1: f64,
}
impl Solid {
    pub fn active(&self, z: f64) -> bool {
        z >= self.z0 && z < self.z1
    }
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Host {
    pub id: String,
    pub level: String,
    pub a: P,
    pub b: P,
    pub n: P,
    pub thickness: f64,
    pub base: f64,
    pub top: f64,
    pub footprint: Region,
    pub material: String,
}
impl Host {
    pub fn u(&self) -> P {
        (self.b - self.a).unit()
    }
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Opening {
    pub id: String,
    pub kind: String,
    pub host: String,
    pub level: String,
    pub mark: String,
    pub a: P,
    pub b: P,
    pub n: P,
    pub width: f64,
    pub height: f64,
    pub sill: f64,
    pub z0: f64,
    pub z1: f64,
    pub hinge: String,
    pub swing: String,
    pub anchor: String,
    pub offset: f64,
}
impl Opening {
    pub fn center(&self) -> P {
        (self.a + self.b + self.n) * 0.5
    }
    pub fn region(&self) -> Region {
        band(self.a, self.b, self.n)
    }
    pub fn active(&self, z: f64) -> bool {
        z >= self.z0 && z < self.z1
    }
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub number: String,
    pub level: String,
    pub source: String,
    pub region: Region,
    pub area_m2: f64,
    pub label: P,
}
#[derive(Clone, Debug, Serialize, PartialEq, Default)]
pub struct Measurement {
    pub a: P,
    pub b: P,
    pub base: P,
    pub vertical: bool,
    pub refs: Vec<String>,
}
#[derive(Clone, Debug, Serialize, PartialEq, Default)]
pub struct View {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub level: String,
    pub z: f64,
    pub origin: P,
    pub u: P,
    pub mark: String,
    pub look: String,
    pub depth: f64,
    pub options: Map<String, Vec<String>>,
    pub measures: Vec<Measurement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail_scale: Option<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub graphics: Vec<crate::detail::Graphic>,
}
impl View {
    pub fn has(&self, k: &str, v: &str) -> bool {
        self.options
            .get(k)
            .is_some_and(|l| l.iter().any(|a| a == v || a == "all"))
    }
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Sheet {
    pub id: String,
    pub title: String,
    pub size: P,
    pub scale: f64,
    pub views: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stamp: Option<crate::templates::Stamp>,
}
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Model {
    // Data reports and rendered schedules must use the same drawing locale.
    // It is persisted in the project's Style, not in the geometry payload.
    #[serde(skip)]
    pub language: crate::drawing::Language,
    pub numbers: Map<String, f64>,
    pub levels: Map<String, f64>,
    pub contours: Map<String, Region>,
    pub hosts: Map<String, Host>,
    pub clashes: Vec<crate::coordination::Clash>,
    pub crossings: Vec<crate::coordination::Crossing>,
    pub view_order: Vec<String>,
    pub sheet_order: Vec<String>,
    pub solids: Vec<Solid>,
    pub openings: Map<String, Opening>,
    pub rooms: Map<String, Room>,
    pub views: Map<String, View>,
    pub sheets: Map<String, Sheet>,
    pub axes: Map<String, crate::building::Axis>,
    pub flights: Map<String, crate::building::Flight>,
    pub import_losses: Map<String, Map<String, usize>>,
    pub checks: Vec<crate::checks::Check>,
    pub underlays: Map<String, crate::underlay::Underlay>,
    pub services: crate::services::Services,
    pub unit: f64,
}
impl Model {
    pub fn build(p: &Program) -> Result<Self> {
        Self::build_with(p, &Default::default())
    }
    pub fn build_with(p: &Program, assets: &crate::underlay::Assets) -> Result<Self> {
        Self::build_with_language(p, assets, Default::default())
    }
    pub fn build_with_language(
        p: &Program,
        assets: &crate::underlay::Assets,
        language: crate::drawing::Language,
    ) -> Result<Self> {
        let mut m = Model {
            unit: p.factor(),
            language,
            ..Default::default()
        };
        let mut libraries = Map::new();
        for d in p.sorted()? {
            crate::budget::spend(1)?;
            if matches!(d.kind(), "verify" | "review" | "album") {
                continue;
            }
            let result = if matches!(d.kind(), "underlay" | "cadblock") {
                crate::underlay::read(&mut m, d, d.expr.call().unwrap(), assets, &mut libraries)
            } else {
                m.define(d)
            };
            result.map_err(|e| d.error(e))?
        }
        m.view_order = p
            .order
            .iter()
            .filter(|id| m.views.contains_key(*id))
            .cloned()
            .collect();
        m.sheet_order = p
            .order
            .iter()
            .filter(|id| m.sheets.contains_key(*id))
            .cloned()
            .collect();
        crate::templates::resolve_localized(p, &mut m, assets, language)?;
        m.build_walls()?;
        m.coordinate()?;
        for d in p.defs.values().filter(|d| d.kind() == "verify") {
            m.verify(p, d, d.expr.call().unwrap())
                .map_err(|e| d.error(e))?;
        }
        if m.solids.len() > 2048
            || m.solids
                .iter()
                .map(|s| s.region.iter().flatten().map(|r| r.len()).sum::<usize>())
                .sum::<usize>()
                > 50000
        {
            return err("LIMIT", "Слишком много тел или вершин");
        }
        if m.underlays.values().map(|u| u.items.len()).sum::<usize>() > 12000 {
            return err("LIMIT", "Слишком много объектов на подложках");
        }
        for d in p.defs.values().filter(|d| d.kind() == "facade") {
            let mut view = m.views[&d.id].clone();
            m.facade(&mut view, d.expr.call().unwrap())
                .map_err(|e| d.error(e))?;
            m.views.insert(d.id.clone(), view);
        }
        Ok(m)
    }
    pub fn at(&self, z: f64, kind: &str) -> Region {
        union(
            &self
                .solids
                .iter()
                .filter(|s| s.active(z) && (kind.is_empty() || kind == s.kind))
                .flat_map(|s| s.region.clone())
                .collect(),
        )
    }
    pub fn volume(&self, kind: &str) -> f64 {
        let heights = sorted(
            self.solids
                .iter()
                .filter(|s| s.kind == kind)
                .flat_map(|s| [s.z0, s.z1])
                .collect(),
        );
        heights
            .windows(2)
            .map(|p| area(&self.at((p[0] + p[1]) * 0.5, kind)) * (p[1] - p[0]))
            .sum::<f64>()
            .abs()
            / 1e9
    }
    fn build_walls(&mut self) -> Result<()> {
        for host in self.hosts.values() {
            let cuts: Vec<_> = self
                .openings
                .values()
                .filter(|o| o.host == host.id)
                .collect();
            let zs = sorted(
                [host.base, host.top]
                    .into_iter()
                    .chain(cuts.iter().flat_map(|o| [o.z0, o.z1]))
                    .collect(),
            );
            for z in zs.windows(2) {
                let holes = cuts
                    .iter()
                    .filter(|o| o.active(z[0]))
                    .flat_map(|o| o.region())
                    .collect();
                let region = minus(&host.footprint, &holes);
                if !region.is_empty() {
                    self.solids.push(Solid {
                        id: host.id.clone(),
                        kind: "wall".into(),
                        material: host.material.clone(),
                        region,
                        z0: z[0],
                        z1: z[1],
                    })
                }
            }
        }
        Ok(())
    }
    pub(crate) fn num(&self, e: &Expr) -> Result<f64> {
        e.number(&|name| {
            if let Some((parent, axis)) = name.rsplit_once('.')
                && let Some(p) = self.services.anchor(parent)
            {
                return match axis {
                    "x" => Ok(p.0 / self.unit),
                    "y" => Ok(p.1 / self.unit),
                    "z" => Ok(p.2 / self.unit),
                    _ => err("ANCHOR", name),
                };
            }
            if let Some((id, k)) = name.rsplit_once('.')
                && let Some(v) = self.measured(id, k)
            {
                return Ok(v);
            }
            if let Some(v) = self.numbers.get(name) {
                return Ok(*v);
            }
            if let Some((id, part)) = name.split_once('.') {
                if let Some(ax) = self.axes.get(id)
                    && part == ax.axis
                {
                    return Ok(ax.offset / self.unit);
                }
                if let Some(o) = self.openings.get(id) {
                    match part {
                        "center" | "center_x" => return Ok(o.center().0 / self.unit),
                        "center_y" => return Ok(o.center().1 / self.unit),
                        "head" => return Ok(o.z1 / self.unit),
                        "sill" => return Ok(o.sill / self.unit),
                        _ => (),
                    }
                }
                if part == "area"
                    && let Some(r) = self.rooms.get(id)
                {
                    return Ok(r.area_m2);
                }
            }
            self.levels
                .get(name.trim_end_matches(".z"))
                .map(|v| v / self.unit)
                .ok_or_else(|| Error::new("TYPE", format!("{name} не задаёт число")))
        })
    }
    pub(crate) fn mm(&self, e: &Expr) -> Result<f64> {
        let x = self.num(e)? * self.unit;
        if x.abs() > 1e8 {
            return err("COORDINATE_RANGE", "Координата больше 100 км");
        }
        Ok(x)
    }
    pub(crate) fn point(&self, e: &Expr) -> Result<P> {
        if let Expr::Ref(s) = e
            && let Some(id) = s.strip_suffix(".center")
            && let Some(o) = self.openings.get(id)
        {
            return Ok(o.center());
        }
        let [a, b] = e.list()? else {
            return err("TYPE", "Нужны две координаты");
        };
        Ok(P(self.mm(a)?, self.mm(b)?))
    }
    pub(crate) fn contour(&self, e: &Expr) -> Result<Region> {
        match e {
            Expr::Call(c) if c.op == "outer" => {
                c.check(1, 1, "")?;
                let id = c.arg(0)?.reference()?;
                if !self.hosts.contains_key(&format!("{id}.south")) {
                    return err("TYPE", "outer требует кольцо стен");
                }
                Ok(self.contours[id].clone())
            }
            Expr::Call(c) if c.op == "rect" => {
                c.check(2, 2, "")?;
                let (a, b) = (self.point(c.arg(0)?)?, self.point(c.arg(1)?)?);
                positive(b.0 - a.0, "width")?;
                positive(b.1 - a.1, "depth")?;
                Ok(rect(a, b))
            }
            Expr::Call(c) if c.op == "polygon" => {
                c.check(1, 1, "")?;
                polygon(
                    c.arg(0)?
                        .list()?
                        .iter()
                        .map(|e| self.point(e))
                        .collect::<Result<_>>()?,
                )
            }
            Expr::Ref(id) => self
                .contours
                .get(id)
                .cloned()
                .ok_or_else(|| Error::new("TYPE", format!("{id} не контур"))),
            _ => err("TYPE", "Нужен контур"),
        }
    }
    pub(crate) fn holes(&self, c: &Call, r: Region) -> Result<Region> {
        let Some(list) = c.kw.get("holes") else {
            return Ok(r);
        };
        let mut cuts = vec![];
        for e in list.list()? {
            let h = self.contour(e)?;
            if (area(&intersect(&r, &h)) - area(&h)).abs() > 0.01 {
                return err("HOLE_OUTSIDE", "Отверстие вне контура");
            }
            cuts.extend(h)
        }
        let result = minus(&r, &cuts);
        if result.is_empty() {
            return err("CONTOUR", "Утрачен весь контур");
        }
        Ok(result)
    }
    pub(crate) fn level(&self, c: &Call, key: &str) -> Result<(String, f64)> {
        let id = c.get(key)?.reference()?;
        self.levels
            .get(id)
            .map(|v| (id.into(), *v))
            .ok_or_else(|| Error::new("LEVEL_REQUIRED", format!("Нет уровня {id}")))
    }
    fn define(&mut self, d: &Definition) -> Result<()> {
        let id = &d.id;
        let Some(c) = d.expr.call() else {
            let v = self.num(&d.expr)?;
            self.numbers.insert(id.clone(), v);
            return Ok(());
        };
        if d.param {
            return err("TYPE", "Параметр должен быть числом");
        }
        if matches!(d.expr, Expr::Pipe(..))
            && !matches!(
                c.op.as_str(),
                "section" | "plan" | "facade" | "axonometry" | "detail"
            )
        {
            return err("TYPE", "Оформление требует вид");
        }
        let mm = |k: &str| self.mm(c.get(k)?);
        let text = |k: &str, v: &str| c.text(k, v);
        match c.op.as_str() {
            "level" => {
                c.check(0, 0, "z label")?;
                let z = mm("z")?;
                self.levels.insert(id.clone(), z);
            }
            "rect" | "polygon" | "outer" => {
                let r = self.contour(&d.expr)?;
                self.contours.insert(id.clone(), r);
            }
            "wall_ring" => {
                c.check(1, 1, "base thickness height side material")?;
                if text("side", "outside")? != "outside" {
                    return err("ARGUMENT", "Допустимо side=\"outside\"");
                }
                let inside = self.contour(c.arg(0)?)?;
                let b = bounds(&inside);
                if (b.size().0 * b.size().1 - area(&inside)).abs() > EPS {
                    return err("CONTOUR", "Для wall_ring нужен прямоугольник");
                }
                let outer = b.pad(positive(mm("thickness")?, "thickness")?);
                let (level, base) = self.level(c, "base")?;
                let top = base + positive(mm("height")?, "height")?;
                let t = mm("thickness")?;
                let [sw, se, ne, nw]: [P; 4] = b.ring().try_into().unwrap();
                for (side, a, b, n, cap) in [
                    ("south", sw, se, -Y, t),
                    ("north", nw, ne, Y, t),
                    ("west", sw, nw, -X, 0.),
                    ("east", se, ne, X, 0.),
                ] {
                    let key = format!("{id}.{side}");
                    let ext = (b - a).unit() * cap;
                    self.hosts.insert(
                        key.clone(),
                        Host {
                            id: key,
                            level: level.clone(),
                            a,
                            b,
                            n: n * t,
                            base,
                            top,
                            thickness: t,
                            footprint: band(a - ext, b + ext, n * t),
                            material: text("material", "masonry")?,
                        },
                    );
                }
                self.contours.insert(id.clone(), vec![vec![outer.ring()]]);
            }
            "slab" => {
                c.check(1, 1, "z0 z1 holes material")?;
                let (z0, z1) = (mm("z0")?, mm("z1")?);
                positive(z1 - z0, "slab.height")?;
                let region = self.holes(c, self.contour(c.arg(0)?)?)?;
                self.solids.push(Solid {
                    id: id.clone(),
                    kind: c.op.clone(),
                    region,
                    z0,
                    z1,
                    material: text("material", "concrete")?,
                });
            }
            "window" | "door" => {
                let o = self.opening(d, c)?;
                self.openings.insert(id.clone(), o);
            }
            "room" => {
                c.check(1, 1, "level name number holes label")?;
                let region = self.holes(c, self.contour(c.arg(0)?)?)?;
                let (level, _) = self.level(c, "level")?;
                let label =
                    c.kw.get("label")
                        .map(|e| self.point(e))
                        .transpose()?
                        .unwrap_or(bounds(&region).center());
                self.rooms.insert(
                    id.clone(),
                    Room {
                        id: id.clone(),
                        level,
                        name: text("name", id)?,
                        number: text("number", "")?,
                        source: "contour".into(),
                        label,
                        area_m2: area(&region) / 1e6,
                        region,
                    },
                );
            }

            "axis" | "wall" | "column" | "stair" => self.building(d, c)?,
            "auto_room" => self.auto_room(d, c)?,
            "catalog" | "block" | "insert" | "pipe" | "duct" => self.service(d, c)?,
            "plan" | "section" | "axonometry" | "schedule" | "facade" | "detail" => {
                let v = self.view(d, c)?;
                self.views.insert(id.clone(), v);
            }
            "sheet" => {
                crate::templates::check_sheet(c)?;
                if id.eq_ignore_ascii_case("model")
                    || self
                        .sheets
                        .keys()
                        .any(|k| k.to_lowercase() == id.to_lowercase())
                {
                    return err("SHEET_NAME", "Имя листа занято");
                }
                let scale = self.num(c.get("scale")?)?;
                if !(1.0..=2000.).contains(&scale) {
                    return err("SCALE", "Масштаб от 1 до 2000");
                }
                let mut views = vec![];
                for item in c.get("views")?.list()? {
                    let key = item.reference()?.to_owned();
                    if key.starts_with('_')
                        || !self.views.contains_key(&key)
                        || views.contains(&key)
                    {
                        return err("VIEW_REQUIRED", format!("Проверьте вид {key}"));
                    }
                    if self.views[&key].detail_scale.is_none()
                        && self
                            .sheets
                            .values()
                            .any(|other| other.views.contains(&key) && other.scale != scale)
                    {
                        return err(
                            "VIEW_SCALE",
                            format!(
                                "Вид {key} уже на листе с другим масштабом. Создайте отдельный вид для этого масштаба"
                            ),
                        );
                    }
                    views.push(key);
                }
                self.sheets.insert(
                    id.clone(),
                    Sheet {
                        id: id.clone(),
                        title: text("title", id)?,
                        scale,
                        views,
                        size: P(420., 297.),
                        stamp: None,
                    },
                );
            }
            _ => return err("UNKNOWN_FUNCTION", format!("Нет команды {}", c.op)),
        }
        Ok(())
    }

    fn opening(&self, d: &Definition, c: &Call) -> Result<Opening> {
        c.check(
            1,
            1,
            "left_x center_x left_y center_y offset center width height sill hinge swing mark",
        )?;
        let key = c.arg(0)?.reference()?;
        let h = self
            .hosts
            .get(key)
            .ok_or_else(|| Error::new("HOST_MISSING", format!("Нет стены {key}")))?;
        let mm = |k: &str| self.mm(c.get(k)?);
        let width = positive(mm("width")?, "width")?;
        let height = positive(mm("height")?, "height")?;
        let sill =
            c.kw.get("sill")
                .map(|e| self.mm(e))
                .transpose()?
                .unwrap_or(0.);
        let max = h.top - h.base - height;
        if sill < 0. || sill > max + EPS {
            let field = match c.kw.get("sill") {
                Some(Expr::Ref(s)) => s.as_str(),
                _ => "sill",
            };
            return Err(Error::new(
                "OPENING_HEIGHT",
                format!(
                    "{} выходит за высоту стены, максимум {field} = {}",
                    d.id,
                    max / self.unit
                ),
            )
            .detail(
                json!({"sill_mm":sill,"head_mm":sill+height}),
                json!({"min":0,"max":max/self.unit,"parameter":field}),
                format!("Уменьшите {field} до {} или высоту проёма", max / self.unit),
            ));
        }
        let keys: Vec<_> = [
            "left_x", "center_x", "left_y", "center_y", "offset", "center",
        ]
        .into_iter()
        .filter(|k| c.kw.contains_key(*k))
        .collect();
        let [key] = keys.as_slice() else {
            return err("ANCHOR", "Задайте одну привязку проёма");
        };
        let u = h.u();
        let start = match *key {
            "offset" | "center" => 0.,
            "left_x" | "center_x" if (u - X).len() < 1e-10 => h.a.0,
            "left_y" | "center_y" if (u - Y).len() < 1e-10 => h.a.1,
            _ => return err("ANCHOR", "Проверьте ось стены или задайте offset"),
        };
        let offset = mm(key)?
            - start
            - if key.starts_with("center") {
                width * 0.5
            } else {
                0.
            };
        let length = (h.b - h.a).len();
        if offset < -EPS || offset + width > length + EPS {
            return Err(Error::new("OPENING_OUTSIDE", "Проём вне стены").detail(
                json!([offset, offset + width]),
                json!([0, length]),
                "Измените ширину или привязку",
            ));
        }
        let z0 = h.base + sill;
        let z1 = z0 + height;
        for o in self.openings.values() {
            if o.host == h.id
                && o.offset < offset + width - EPS
                && offset < o.offset + o.width - EPS
                && o.z0 < z1 - EPS
                && z0 < o.z1 - EPS
            {
                return err("OPENING_OVERLAP", format!("Пересечение с {}", o.id));
            }
        }
        let hinge = c.text("hinge", "min_x")?;
        let swing = c.text("swing", "in")?;
        if !matches!(
            hinge.as_str(),
            "min_x" | "max_x" | "min_y" | "max_y" | "start" | "end"
        ) || !matches!(swing.as_str(), "in" | "out")
        {
            return err("SWING", "Проверьте петлю и направление");
        }
        Ok(Opening {
            id: d.id.clone(),
            kind: c.op.clone(),
            host: h.id.clone(),
            level: h.level.clone(),
            mark: c.text("mark", &d.id)?,
            width,
            height,
            sill,
            z0,
            z1,
            offset,
            anchor: key.to_string(),
            hinge,
            swing,
            a: h.a + u * offset,
            b: h.a + u * (offset + width),
            n: h.n,
        })
    }
    fn view(&self, d: &Definition, c: &Call) -> Result<View> {
        let mut v = View {
            id: d.id.clone(),
            kind: c.op.clone(),
            mark: c.text("mark", &d.id)?,
            ..Default::default()
        };
        let en = self.language == crate::drawing::Language::En;
        if c.op == "facade" { /* Coordinates depend on the complete building. */
        } else if c.op == "detail" {
            c.check(0, 0, "title scale items")?;
            v.title = c.text("title", if en { "Detail" } else { "Узел" })?;
            if let Some(value) = c.kw.get("scale") {
                let k = self.num(value)?;
                if !(1.0..=2000.).contains(&k) {
                    return err("SCALE", "Масштаб от 1 до 2000");
                }
                v.detail_scale = Some(k);
                v.title = format!(
                    "{}   {} 1:{}",
                    v.title,
                    if en { "Scale" } else { "М" },
                    self.language.dimension(k)
                );
            }
        } else if c.op == "schedule" {
            c.check(1, 1, "system title")?;
            v.mark = c.arg(0)?.string()?.into();
            let title = match v.mark.as_str() {
                "equipment" => {
                    if en {
                        "Equipment"
                    } else {
                        "Оборудование"
                    }
                }
                "blocks" => {
                    if en {
                        "Block schedule"
                    } else {
                        "Ведомость блоков"
                    }
                }
                "ducts" => {
                    if en {
                        "Duct schedule"
                    } else {
                        "Состав сети"
                    }
                }
                "airflow" => {
                    if en {
                        "Airflow and velocity"
                    } else {
                        "Расход и скорость воздуха"
                    }
                }
                "rooms" => {
                    if en {
                        "Room schedule"
                    } else {
                        "Экспликация помещений"
                    }
                }
                "openings" => {
                    if en {
                        "Opening schedule"
                    } else {
                        "Ведомость проёмов"
                    }
                }
                "pipes" => {
                    if en {
                        "Pipe schedule"
                    } else {
                        "Трубопроводы"
                    }
                }
                _ => return err("SCHEDULE", "Неизвестный вид ведомости"),
            };
            v.options
                .insert("systems".into(), vec![c.text("system", "all")?]);
            v.title = c.text("title", title)?;
        } else if c.op == "axonometry" {
            c.check(0, 0, "system title")?;
            let sys = c.text("system", "all")?;
            v.options.insert("systems".into(), vec![sys.clone()]);
            v.title = c.text(
                "title",
                &format!(
                    "{} {sys}",
                    if en {
                        "Axonometric view"
                    } else {
                        "Аксонометрия"
                    }
                ),
            )?;
        } else if c.op == "plan" {
            c.check(0, 0, "cut level title above traces")?;
            let (level, z) = self.level(c, "level")?;
            v.level = level;
            v.z = z + self.mm(c.get("cut")?)?;
            v.title = c.text(
                "title",
                if en {
                    "Floor plan"
                } else {
                    "План этажа"
                },
            )?;
            if c.text("traces", "yes")? == "no" {
                v.options.insert("no_traces".into(), vec!["all".into()]);
            }
            if c.text("above", "no")? == "yes" {
                v.options.insert("above".into(), vec!["all".into()]);
            }
        } else {
            c.check(0, 0, "x y look mark depth title from to")?;
            v.depth =
                c.kw.get("depth")
                    .map(|e| self.mm(e))
                    .transpose()?
                    .unwrap_or(100000.);
            if v.depth < 0. {
                return err("DEPTH", "Глубина не может быть отрицательной");
            }
            if c.kw.contains_key("from") || c.kw.contains_key("to") {
                if c.kw.contains_key("x") || c.kw.contains_key("y") {
                    return err("SECTION_DIRECTION", "Выберите один способ задания сечения");
                }
                let a = self.point(c.get("from")?)?;
                let b = self.point(c.get("to")?)?;
                positive((b - a).len(), "line")?;
                v.look = c.text("look", "left")?;
                v.origin = a;
                v.u = (b - a).unit()
                    * match v.look.as_str() {
                        "left" => 1.,
                        "right" => -1.,
                        _ => return err("SECTION_DIRECTION", "left или right"),
                    };
            } else {
                v.look = c.text(
                    "look",
                    if c.kw.contains_key("x") {
                        "west"
                    } else {
                        "north"
                    },
                )?;
                (v.origin, v.u) = match (c.kw.get("x"), c.kw.get("y"), v.look.as_str()) {
                    (Some(e), None, "west" | "east") => {
                        (X * self.mm(e)?, if v.look == "west" { Y } else { -Y })
                    }
                    (None, Some(e), "north" | "south") => {
                        (Y * self.mm(e)?, if v.look == "north" { X } else { -X })
                    }
                    _ => {
                        return err(
                            "SECTION_DIRECTION",
                            "Для x задайте west/east, для y north/south",
                        );
                    }
                };
            }
            v.title = c.text(
                "title",
                &format!("{} {}", if en { "Section" } else { "Разрез" }, v.mark),
            )?
        }
        // A flat detail list can carry hundreds of drawing operations
        // without deepening the expression tree. Keep the existing reverse
        // order for rendering and for chained view modifiers.
        let mut operations = Vec::new();
        let mut e = &d.expr;
        while let Expr::Pipe(a, op) = e {
            operations.push(op);
            e = a;
        }
        if c.op == "detail"
            && let Some(items) = c.kw.get("items")
        {
            let items = items.list()?;
            if items.len() + operations.len() > 512 {
                return err("LIMIT", "На одном виде detail допускается до 512 операций");
            }
            for item in items.iter().rev() {
                let Expr::Call(command) = item else {
                    return err("TYPE", "В items ожидается список команд черчения");
                };
                operations.push(command);
            }
        }
        for op in operations {
            if let Some(addition) = self.annotation(&v, op)? {
                v.graphics.push(addition);
                continue;
            }
            if op.op == "measure"
                && matches!(v.kind.as_str(), "plan" | "section" | "facade" | "detail")
            {
                op.check(3, 3, "at")?;
                let vertical = match op.arg(0)?.string()? {
                    "x" => false,
                    "y" => true,
                    _ => return err("DIMENSION_AXIS", "Задайте x или y"),
                };
                let point = |e: &Expr| -> Result<P> {
                    if v.kind == "plan"
                        && let Expr::Ref(name) = e
                        && let Some(p) = self.services.anchor(name)
                    {
                        return Ok(p.xy());
                    }
                    self.point(e)
                };
                let (mut p, mut q) = (point(op.arg(1)?)?, point(op.arg(2)?)?);
                let u = if vertical { Y } else { X };
                if checked_span(P(p.dot(u), 0.), P(q.dot(u), 0.)) < 0.001 {
                    return err(
                        "DIMENSION_ZERO",
                        "Начало и конец размера совпадают по выбранной оси",
                    );
                }
                if q.dot(u) < p.dot(u) {
                    std::mem::swap(&mut p, &mut q)
                }
                let at = self.mm(op.get("at")?)?;
                let mut refs = std::collections::BTreeSet::new();
                for e in &op.args[1..] {
                    e.refs(&mut refs)
                }
                refs.insert(d.id.clone());
                v.measures.push(Measurement {
                    a: p,
                    b: q,
                    base: if vertical { P(at, p.1) } else { P(p.0, at) },
                    vertical,
                    refs: refs.into_iter().collect(),
                });
                continue;
            }
            op.check(1, 12, "")?;
            let allowed = match op.op.as_str() {
                "grid" if matches!(v.kind.as_str(), "plan" | "section") => "all none",
                "systems" => "*",
                "elevations" if v.kind != "plan" => "all floor openings slabs ceiling",
                "dimensions" if v.kind == "plan" => "all overall inside openings grid",
                "labels" if v.kind == "plan" => "all rooms room_numbers openings",
                _ => {
                    return err(
                        "UNKNOWN_PIPE",
                        format!("{} неприменимо к {}", op.op, v.kind),
                    );
                }
            };
            for a in &op.args {
                let arg = a.string()?;
                if allowed != "*" && !allowed.split_whitespace().any(|k| k == arg) {
                    return err("ARGUMENT", format!("Нет опции {arg}"));
                }
                v.options.entry(op.op.clone()).or_default().push(arg.into())
            }
        }
        Ok(v)
    }
    pub fn property(&self, name: &str) -> Result<Value> {
        if let Some(val) = self.services.value(name) {
            return Ok(val);
        }
        if let Some((id, k)) = name.rsplit_once('.') {
            if let Some(h) = self.hosts.get(id)
                && k == "inner"
            {
                return Ok(json!([h.a, h.b]));
            }
            if let Some(o) = self.openings.get(id)
                && k == "center"
            {
                return Ok(json!(o.center()));
            }
        }
        Ok(json!(self.num(&Expr::Ref(name.into()))?))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const ROOM: &str = include_str!("../../../examples/room.ap");
    #[test]
    fn model_acceptance() {
        let p = Program::default().apply(ROOM).unwrap();
        for (w, ra, slab, vol, areas) in [
            (6000, 24., 28.16, 11.652, [3.98, 3.68, 3.86, 4.16]),
            (7200, 28.8, 33.44, 13.092, [4.46, 4.16, 4.34, 4.64]),
        ] {
            let m = Model::build(&p.apply(&format!("set W={w}")).unwrap()).unwrap();
            assert_eq!(m.rooms["room1"].area_m2, ra);
            assert_eq!(area(&m.at(-100., "slab")) / 1e6, slab);
            assert_eq!(m.volume("wall"), vol);
            assert_eq!(m.openings["win1"].center().0, w as f64 / 2.);
            assert_eq!(m.openings["door1"].a.0, 1000.);
            for (z, i) in [
                (450., 0),
                (900., 1),
                (1200., 1),
                (2100., 2),
                (2250., 2),
                (2400., 3),
                (2700., 3),
            ] {
                assert_eq!(area(&m.at(z, "wall")) / 1e6, areas[i])
            }
            assert_eq!(m.property("walls.south.inner").unwrap()[1][0], w as f64);
        }
    }
    #[test]
    fn bad_edit() {
        let p = Program::default().apply(ROOM).unwrap();
        let e = Model::build(&p.apply("set W=7200\nset B=1100\nset S=1700").unwrap()).unwrap_err();
        assert_eq!(e.object, "win1");
        assert_eq!(e.range["max"], 1500.);
        for (s, kind) in [
            ("set B=5100", "OPENING_OUTSIDE"),
            ("set T=0", "OUT_OF_RANGE"),
            (
                "bad=door(walls.south,offset=1200,width=800,height=2100)",
                "OPENING_OVERLAP",
            ),
        ] {
            assert_eq!(Model::build(&p.apply(s).unwrap()).unwrap_err().code, kind)
        }
    }
}
