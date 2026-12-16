//! Schematic services. A route is defined in XYZ. The plan, section marks
//! and axonometric view all reference the same ports and measured runs.
use crate::{Error, Result, drawing::*, err, geom::*, lang::*, model::*, positive};
use Entity::*;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap as Map;
pub(crate) mod drain;
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct Point3(pub f64, pub f64, pub f64);
impl Point3 {
    pub fn xy(self) -> P {
        P(self.0, self.1)
    }
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct BlockDef {
    pub id: String,
    pub symbol: String,
    pub size: Point3,
    pub parts: Vec<Entity>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imported: Option<String>,
    pub port: Point3,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Device {
    pub id: String,
    pub block: String,
    pub at: Point3,
    pub inlet: Point3,
    pub port: Point3,
    pub rotation: f64,
    pub system: String,
    pub mark: String,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Airflow {
    pub flow_m3h: f64,
    pub velocity_ms: f64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Route {
    #[serde(flatten)]
    pub air: Option<Airflow>,
    pub id: String,
    pub kind: String,
    pub system: String,
    pub mark: String,
    pub points: Vec<Point3>,
    pub width: f64,
    pub height: f64,
    pub round: bool,
    pub slope: Option<f64>,
    pub length_mm: f64,
    pub horizontal_mm: f64,
    pub drop_mm: f64,
}
impl Route {
    pub fn size_label(&self) -> String {
        let mut s = if self.round {
            format!("Ø{}", dim_text(self.width))
        } else {
            format!("{}×{}", dim_text(self.width), dim_text(self.height))
        };
        if let Some(i) = self.slope {
            s.push_str(&format!(
                "   i={}",
                format!("{i:.4}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .replace('.', ",")
            ))
        }
        s
    }
}
#[derive(Clone, Debug, Serialize, PartialEq, Default)]
pub struct Services {
    pub blocks: Map<String, BlockDef>,
    pub devices: Map<String, Device>,
    pub routes: Map<String, Route>,
}
fn rotate(p: P, a: f64) -> P {
    let u = P::polar(a);
    u * p.0 + u.left() * p.1
}
impl Services {
    // Use one stable label per duct across the plan, axonometry and table.
    pub(crate) fn airflow_names(&self) -> Map<&str, String> {
        let ducts = self
            .routes
            .values()
            .filter(|r| r.kind == "duct" && !r.id.starts_with('_'));
        let mut counts = Map::new();
        for r in ducts.clone() {
            *counts.entry(&r.mark).or_insert(0usize) += 1;
        }
        ducts
            .map(|r| {
                let name = if r.mark.is_empty() {
                    r.id.clone()
                } else if counts[&r.mark] > 1 {
                    format!("{} ({})", r.mark, r.id)
                } else {
                    r.mark.clone()
                };
                (r.id.as_str(), name)
            })
            .collect()
    }
    pub fn anchor(&self, s: &str) -> Option<Point3> {
        let (id, k) = s.split_once('.')?;
        match k {
            "port" => self.devices.get(id).map(|d| d.port),
            "at" => self.devices.get(id).map(|d| d.at),
            "inlet" => self.devices.get(id).map(|d| d.inlet),
            "start" => self.routes.get(id)?.points.first().copied(),
            "end" => self.routes.get(id)?.points.last().copied(),
            _ => None,
        }
    }
    pub fn value(&self, s: &str) -> Option<Value> {
        if let Some(p) = self.anchor(s) {
            return Some(json!(p));
        }
        if let Some(b) = self.blocks.get(s) {
            return Some(json!(b));
        }
        if let Some(d) = self.devices.get(s) {
            return Some(json!(d));
        }
        self.routes.get(s).map(|r| json!(r))
    }
}
impl Model {
    pub(crate) fn triple(&self, e: &Expr) -> Result<Point3> {
        if let Expr::Ref(s) = e {
            return self
                .services
                .anchor(s)
                .ok_or_else(|| Error::new("PORT", format!("Нет точки {s}")));
        }
        let [x, y, z] = e.list()? else {
            return err("POINT3", "Нужны координаты (x,y,z) или .port, .start, .end");
        };
        Ok(Point3(self.mm(x)?, self.mm(y)?, self.mm(z)?))
    }
    pub(crate) fn service(&mut self, d: &Definition, c: &Call) -> Result<()> {
        let id = d.id.clone();
        if c.op == "catalog" {
            c.check(1, 1, "")?;
            self.services.blocks.insert(
                id.clone(),
                crate::catalog::definition(&id, c.arg(0)?.string()?)?,
            );
            return Ok(());
        }
        if c.op == "block" {
            c.check(1, 1, "size port lines circles geometry")?;
            let symbol = c.arg(0)?.string()?.to_string();
            let size = self.triple(c.get("size")?)?;
            let w = positive(size.0, "width")?;
            let depth = positive(size.1, "depth")?;
            positive(size.2, "height")?;
            let r = w.min(depth) * 0.5;
            let port =
                c.kw.get("port")
                    .map(|e| self.triple(e))
                    .transpose()?
                    .unwrap_or(Point3(0., 0., 0.));
            let b = Bounds {
                lo: size.xy() * -0.5,
                hi: size.xy() * 0.5,
            };
            let [a, e, f, g]: [P; 4] = b.ring().try_into().unwrap();
            let mut parts = match symbol.as_str() {
                "ahu" | "damper" | "silencer" | "diffuser" | "fan" => {
                    crate::hvac::details(&symbol, size)
                }

                "drain" => vec![
                    Poly(b.ring(), true),
                    Line(a, f),
                    Line(e, g),
                    Circle(O, r * 0.5),
                ],
                "riser" => vec![Circle(O, r), Circle(O, r * 0.54)],
                "valve" => vec![Line(a, g), Line(g, e), Line(e, f), Line(f, a)],
                "custom" => vec![],
                _ => {
                    return err(
                        "SYMBOL",
                        "Допустимы ahu, silencer, damper, diffuser, fan, drain, riser, valve, custom",
                    );
                }
            };
            if let Some(v) = c.kw.get("lines") {
                for pair in v.list()? {
                    let [a, b] = pair.list()? else {
                        return err("ARGUMENT", "lines=[((x,y),(x,y))]");
                    };
                    let (a, b) = (self.point(a)?, self.point(b)?);
                    positive((b - a).len(), "line")?;
                    parts.push(Line(a, b));
                }
            }
            if let Some(v) = c.kw.get("circles") {
                for pair in v.list()? {
                    let [p, r] = pair.list()? else {
                        return err("ARGUMENT", "circles=[((x,y),r)]");
                    };
                    parts.push(Circle(self.point(p)?, positive(self.mm(r)?, "radius")?))
                }
            }
            if let Some(v) = c.kw.get("geometry") {
                for e in v.list()? {
                    let Expr::Call(q) = e else {
                        return err("PRIMITIVE", "Укажите функцию примитива блока");
                    };
                    parts.push(self.primitive(q, false, true)?);
                }
            }
            if parts.is_empty() || parts.len() > 128 {
                return err("SYMBOL", "Нужно от 1 до 128 примитивов блока");
            }
            self.services.blocks.insert(
                id.clone(),
                BlockDef {
                    colors: vec![],
                    imported: None,
                    id,
                    symbol,
                    size,
                    parts,
                    port,
                },
            );
            return Ok(());
        }
        let system = c.get("system")?.string()?.to_owned();
        if system.is_empty() {
            return err("SYSTEM", "Нет кода системы");
        }
        if c.op == "insert" {
            c.check(1, 1, "at rotation system mark")?;
            let key = c.arg(0)?.reference()?;
            let b = self
                .services
                .blocks
                .get(key)
                .ok_or_else(|| Error::new("BLOCK_REQUIRED", key))?;
            let at = self.triple(c.get("at")?)?;
            let rotation =
                c.kw.get("rotation")
                    .map(|v| self.num(v))
                    .transpose()?
                    .unwrap_or(0.)
                    .rem_euclid(360.);
            let xy = at.xy() + rotate(b.port.xy(), rotation);
            let port = Point3(xy.0, xy.1, at.2 + b.port.2);
            let back = at.xy() - rotate(b.port.xy(), rotation);
            let inlet = Point3(back.0, back.1, at.2 - b.port.2);
            self.services.devices.insert(
                id.clone(),
                Device {
                    mark: c.text("mark", if b.size.2 == 0. { "" } else { &id })?,
                    id,
                    block: key.into(),
                    at,
                    inlet,
                    port,
                    rotation,
                    system,
                },
            );
        } else {
            if c.op == "duct" {
                c.check(1, 1, "system diameter size mark slope z flow_m3h")?;
            } else {
                c.check(1, 1, "system diameter size mark slope z")?;
            }
            let slope = c.kw.get("slope").map(|v| self.num(v)).transpose()?;
            if slope.is_some_and(|s| !(0.0..=1.).contains(&s)) {
                return err("SLOPE_RANGE", "Уклон задаётся долей от 0 до 1");
            }
            let (width, height, round) = match (c.kw.get("diameter"), c.kw.get("size")) {
                (Some(d), None) => {
                    let r = positive(self.mm(d)?, "diameter")?;
                    (r, r, true)
                }
                (None, Some(e)) if c.op == "duct" => {
                    let P(w, h) = self.point(e)?;
                    (positive(w, "width")?, positive(h, "height")?, false)
                }
                _ => return err("PROFILE", "Нужен diameter или size=(width,height) для duct"),
            };
            // The input is per run. Do not assign a downstream branch's flow
            // from the diameter or from an upstream junction.
            let air = if let Some(expr) = c.kw.get("flow_m3h") {
                let flow_m3h = positive(self.num(expr)?, "flow_m3h")?;
                let area_m2 = if round {
                    std::f64::consts::PI * (width / 2000.).powi(2)
                } else {
                    width * height / 1e6
                };
                Some(Airflow {
                    flow_m3h,
                    velocity_ms: flow_m3h / (3600. * area_m2),
                })
            } else {
                None
            };
            let mut points = Vec::<Point3>::new();
            let mut len = 0.;
            let mut plan = 0.;
            let vertices = c.arg(0)?.list()?;
            if !(2..=128).contains(&vertices.len()) {
                return err("ROUTE", "От 2 до 128 точек");
            }
            for e in vertices {
                let implicit = matches!(e,Expr::List(l)if l.len()==2);
                let p = if implicit {
                    let xy = self.point(e)?;
                    let z = if let Some(prev) = points.last() {
                        prev.2 - (xy - prev.xy()).len() * slope.unwrap_or(0.)
                    } else {
                        self.mm(c.get("z")?)?
                    };
                    Point3(xy.0, xy.1, z)
                } else {
                    self.triple(e)?
                };
                if let Some(prev) = points.last() {
                    let run = (p.xy() - prev.xy()).len();
                    let drop = prev.2 - p.2;
                    if !implicit
                        && let Some(i) = slope
                        && run > EPS
                        && (run * i - drop).abs() > 0.01
                    {
                        return err(
                            "SLOPE_CONFLICT",
                            "Высота конечной точки не соответствует уклону",
                        );
                    }
                    len += positive(libm::hypot(run, drop), "segment")?;
                    plan += run;
                }
                points.push(p)
            }
            let drop_mm = points[0].2 - points.last().unwrap().2;
            self.services.routes.insert(
                id.clone(),
                Route {
                    air,
                    id,
                    kind: c.op.clone(),
                    mark: c.text("mark", "")?,
                    system,
                    width,
                    height,
                    round,
                    slope,
                    length_mm: len,
                    horizontal_mm: plan,
                    drop_mm,
                    points,
                },
            );
        }
        Ok(())
    }
}

pub fn transformed(e: &Entity, at: P, rotation: f64) -> Entity {
    let tr = |p: P| at + rotate(p, rotation);
    match e {
        Fill(r, c) => Fill(r.iter().map(|p| tr(*p)).collect(), *c),
        Line(a, b) => Line(tr(*a), tr(*b)),
        Circle(p, r) => Circle(tr(*p), *r),
        Poly(r, c) => Poly(r.iter().map(|p| tr(*p)).collect(), *c),
        Arc(p, r, a, b) => Arc(tr(*p), *r, a + rotation, b + rotation),
        Text(p, t, h, a) => Text(tr(*p), t.clone(), *h, a + rotation),
        _ => unreachable!(),
    }
}
pub(crate) fn projected(e: &Entity, iso: impl Fn(P) -> P) -> Entity {
    match e {
        Fill(r, c) => Fill(r.iter().copied().map(iso).collect(), *c),
        Line(a, b) => Line(iso(*a), iso(*b)),
        Poly(r, c) => Poly(r.iter().copied().map(iso).collect(), *c),
        Arc(p, r, a, b) => Poly(
            arc_steps(*a, *b)
                .map(|aa| iso(*p + P::polar(aa) * *r))
                .collect(),
            false,
        ),
        Circle(p, r) => Poly(
            (0..32)
                .map(|k| iso(*p + P::polar(k as f64 * 11.25) * *r))
                .collect(),
            true,
        ),
        _ => unreachable!(),
    }
}
fn crosses(a: P, b: P, bb: Bounds) -> bool {
    if bb.contains(a) || bb.contains(b) {
        return true;
    }
    let delta = b - a;
    let mut min: f64 = 0.;
    let mut max: f64 = 1.;
    for (x, k, lo, hi) in [
        (a.0, delta.0, bb.lo.0, bb.hi.0),
        (a.1, delta.1, bb.lo.1, bb.hi.1),
    ] {
        if k.abs() < EPS {
            if x < lo || x > hi {
                return false;
            }
        } else {
            let (t, u) = ((lo - x) / k, (hi - x) / k);
            min = min.max(t.min(u));
            max = max.min(t.max(u))
        }
    }
    min <= max
}
fn hits(e: &Entity, bb: Bounds) -> bool {
    match e {
        Line(a, b) => crosses(*a, *b, bb),
        Poly(r, c) => edges(r)
            .take(if *c { r.len() } else { r.len() - 1 })
            .any(|(a, b)| crosses(a, b, bb)),
        Hatch(..) => false,
        Symbol { .. } | Dimension { .. } => e.expand().iter().any(|e| hits(e, bb)),
        _ => e.bounds().intersects(bb),
    }
}
fn intersects_line(a: P, b: P, c: P, d: P) -> bool {
    let u = b - a;
    let v = d - c;
    u.cross(c - a) * u.cross(d - a) < 0. && v.cross(a - c) * v.cross(b - c) < 0.
}
fn tag(
    d: &mut Drawing,
    id: &str,
    layer: &str,
    p: P,
    s: String,
    h: f64,
    above: bool,
    avoid: Option<Bounds>,
    rims: Option<&drain::Rims>,
) -> P {
    let rim = rims.and_then(|items| items.get(&p.key()));
    let avoid = avoid.or_else(|| rim.map(|r| r.bounds));
    let layer = match layer {
        "pipe" => "pipe_note",
        "duct" => "duct_note",
        x => x,
    };
    let sign = if above { 1. } else { -1. };
    let w = width(&s, h);
    let mut q = p;
    let mut best = f64::MAX;
    for i in 0..48 {
        let side = if i % 2 == 0 { 1. } else { -1. };
        let up = if i % 4 < 2 { sign } else { -sign };
        let mut candidate = p + P(
            side * (w * 0.5 + h * (2.2 + (i / 16) as f64 * 2.7)),
            up * (3.7 + ((i % 16) / 4) as f64 * 1.75) * h,
        );
        if let Some(bb) = avoid {
            candidate.1 = if up > 0. {
                candidate.1.max(bb.hi.1 + h * 2.35)
            } else {
                candidate.1.min(bb.lo.1 - h * 2.35)
            }
        }
        let b = Text(candidate, s.clone(), h, 0.).bounds().pad(h * 0.55);
        let shelf = P(
            candidate.0 - side * (w * 0.5 + h * 0.4),
            candidate.1 - h * 0.98,
        );
        let tip = P(candidate.0 + side * (w * 0.5 + h * 0.4), shelf.1);
        let mut cost = (candidate - p).len() / h + if up == sign { 0. } else { 0.5 };
        if let Some(bb) = avoid
            && bb.pad(0.7 * h).intersects(b)
        {
            cost += 2000.
        }
        if let Some(rims) = rims {
            // Fixtures which have not yet been labelled are still obstacles.
            for (key, other) in rims {
                if *key != p.key()
                    && (b.intersects(other.bounds)
                        || crosses(p, shelf, other.bounds)
                        || crosses(shelf, tip, other.bounds))
                {
                    cost += 5000.;
                }
            }
        }
        for item in &d.items {
            if item.role == "cut"
                && let Poly(ref ring, _) = item.entity
                && edges(ring).any(|(a, z)| intersects_line(p, shelf, a, z))
            {
                cost += 35.
            }
            if item.role == "leader"
                && let Line(a, z) = item.entity
                && (intersects_line(p, shelf, a, z) || intersects_line(shelf, tip, a, z))
            {
                cost += 3000.
            }
            if hits(&item.entity, b) {
                cost += match item.entity {
                    // A leader crossing is preferable to obscuring an existing label.
                    Mark(..) | Text(..) => 100_000.,
                    Symbol { .. } => 500.,
                    _ => 50.,
                }
            }
            if matches!(item.entity, Text(..) | Mark(..) | Symbol { .. })
                && crosses(p, shelf, item.entity.bounds().pad(h * 0.25))
            {
                cost += 70.
            }
        }
        if cost < best {
            best = cost;
            q = candidate
        }
    }
    let side = (q.0 - p.0).signum();
    let y = q.1 - h * 0.98;
    let a = P(q.0 - side * (w * 0.5 + h * 0.4), y);
    let b = P(q.0 + side * (w * 0.5 + h * 0.4), y);
    let start = if let Some(rim) = rim {
        let u = (a - p).unit();
        p + u * rim.offset(u)
    } else if let Some(bb) = avoid {
        let mut t: f64 = 1.;
        for (c, v, left, right) in [
            (p.0, a.0 - p.0, bb.lo.0, bb.hi.0),
            (p.1, a.1 - p.1, bb.lo.1, bb.hi.1),
        ] {
            if v.abs() > EPS {
                t = t.min(((right - c) / v).max((left - c) / v))
            }
        }
        p + (a - p) * (t * 0.68)
    } else {
        p
    };
    d.line(id, layer, "leader", start, a);
    d.line(id, layer, "leader", a, b);
    q
}
pub fn draw(d: &mut Drawing, m: &Model, v: &View, style: &Style) -> Result<()> {
    let iso = v.kind == "axonometry";
    let filter = |sys: &str| v.has("systems", sys);
    if !v.options.contains_key("systems") {
        return Ok(());
    }
    let u = P::polar(30.);
    let n = P::polar(150.);
    let flat = |p: P| if iso { u * p.0 + n * p.1 } else { p };
    let proj = |p: Point3| flat(p.xy()) + if iso { Y * p.2 } else { O };
    let h = style.text * d.scale;
    let section = matches!(v.kind.as_str(), "section" | "facade");
    let schematic = !section && (cfg!(feature = "share") || spds_view(m, v));
    let fixtures = if schematic {
        drain::fixtures(&m.services, filter, iso)
    } else {
        Map::new()
    };
    let mut notes = vec![];
    let routes: Vec<_> = m
        .services
        .routes
        .values()
        .filter(|r| filter(&r.system) && !r.id.starts_with('_'))
        .collect();
    if !section {
        crate::hvac::assemble(d, &routes, iso)?
    }
    let airflow = m
        .views
        .values()
        .any(|v| v.kind == "schedule" && v.mark == "airflow");
    let names = if airflow || routes.iter().any(|r| r.air.is_some()) {
        m.services.airflow_names()
    } else {
        Map::new()
    };
    for r in &routes {
        let anchor = if !section && r.kind == "pipe" {
            crate::plumbing::draw_with_fixtures(
                d,
                r,
                iso,
                schematic,
                fixtures.get(r.system.as_str()),
            )
        } else {
            None
        };
        let layer = if r.kind == "pipe" { "pipe" } else { "duct" };
        let mut longest = 0.;
        let mut mid = O;
        for pair in r.points.windows(2) {
            if section {
                let [a, b] = [pair[0], pair[1]];
                let (fa, fb) = (v.u.cross(a.xy() - v.origin), v.u.cross(b.xy() - v.origin));
                if (fa >= 0.) != (fb >= 0.) {
                    let t = fa / (fa - fb);
                    let x = (a.xy() + (b.xy() - a.xy()) * t - v.origin).dot(v.u);
                    let p = P(x, a.2 + (b.2 - a.2) * t);
                    let box2 = P(r.width, r.height) * 0.5;
                    d.put(
                        &r.id,
                        layer,
                        "service_cut",
                        if r.round {
                            Circle(p, r.width * 0.5)
                        } else {
                            Poly(
                                Bounds {
                                    lo: p - box2,
                                    hi: p + box2,
                                }
                                .ring(),
                                true,
                            )
                        },
                    )
                }
                continue;
            }
            let a = proj(pair[0]);
            let b = proj(pair[1]);
            let len = (b - a).len();
            if len > longest {
                longest = len;
                mid = a + (b - a) * 0.36
            }
        }
        if section {
            continue;
        }
        let label = if r.air.is_some() || airflow {
            names.get(r.id.as_str()).unwrap_or(&r.mark)
        } else {
            &r.mark
        };
        if ((iso && r.kind == "pipe") || !label.is_empty()) && longest > EPS {
            notes.push((
                &r.id,
                layer,
                anchor.unwrap_or(mid),
                format!("{}  {}", label, r.size_label()).trim().to_owned(),
                r.kind == "duct",
            ));
        }
    }
    if section {
        return Ok(());
    }
    let devices: Vec<_> = m
        .services
        .devices
        .values()
        .filter(|a| filter(&a.system) && !a.id.starts_with('_'))
        .collect();
    for a in devices {
        crate::budget::spend((d.items.len() + 1) * 48)?;
        let block = &m.services.blocks[&a.block];
        if iso && block.symbol == "external" {
            return err("PLAN_SYMBOL_ONLY", "Внешний блок DXF рассчитан на план");
        }
        if block.size.2 == 0. {
            if iso {
                return err(
                    "PLAN_SYMBOL_ONLY",
                    "Плоский блок библиотеки можно использовать на плане. Для аксонометрии задайте трассу XYZ",
                );
            }
            let pos = a.at.xy();
            let e = Library(block.symbol.clone(), pos, a.rotation);
            let bb = e.bounds();
            d.put(
                &a.id,
                if block.symbol.starts_with("ОВ_") {
                    "cs_vent"
                } else {
                    "cs_heat"
                },
                "library",
                e,
            );
            if !a.mark.is_empty() {
                let q = tag(
                    d,
                    &a.id,
                    "duct_note",
                    pos,
                    a.mark.clone(),
                    h,
                    true,
                    Some(bb),
                    None,
                );
                d.put(
                    &a.id,
                    "duct_note",
                    "mark",
                    Mark(q, a.mark.clone(), h, "label".into()),
                );
            }
            continue;
        }
        let layer = if matches!(block.symbol.as_str(), "external" | "custom") {
            "object"
        } else if routes
            .iter()
            .any(|r| r.kind == "pipe" && r.system == a.system)
        {
            "pipe"
        } else {
            "duct"
        };
        let p = proj(a.at);
        let parts: Vec<_> = if layer == "duct"
            && matches!(
                block.symbol.as_str(),
                "diffuser" | "ahu" | "silencer" | "fan" | "damper"
            ) {
            let neck = routes
                .iter()
                .find(|r| {
                    r.system == a.system
                        && r.points.iter().any(|p| {
                            (p.xy() - a.port.xy()).len() < EPS && (p.2 - a.port.2).abs() < EPS
                        })
                })
                .map_or(0., |r| r.width);
            crate::hvac::device(block, a.rotation, iso, neck)
        } else {
            let fixture;
            let parts = if schematic
                && layer == "pipe"
                && drain::sanitary(&a.system)
                && matches!(block.symbol.as_str(), "drain" | "riser")
            {
                fixture = drain::fixture_parts(block);
                &fixture
            } else {
                &block.parts
            };
            parts
                .iter()
                .map(|e| {
                    if iso {
                        projected(&transformed(e, O, a.rotation), flat)
                    } else {
                        e.clone()
                    }
                })
                .collect()
        };
        let angle = if iso { 0. } else { a.rotation };
        let name = format!(
            "{}_{}_{}",
            if iso { "ISO" } else { "PLAN" },
            block.symbol.to_uppercase(),
            block.id
        );
        let mut attrs = vec![
            ("SYSTEM".into(), a.system.clone()),
            ("BLOCK".into(), block.id.clone()),
        ];
        let name = if let Some(source) = &block.imported {
            attrs.push(("SOURCE".into(), source.clone()));
            let label: String = source
                .chars()
                .take(90)
                .map(|c| if c.is_alphanumeric() { c } else { '_' })
                .collect();
            format!("EXT_{}", label)
        } else {
            name
        };
        let mut body = Bounds::default();
        for part in &parts {
            let b = transformed(part, p, angle).bounds();
            body.add(b.lo);
            body.add(b.hi)
        }
        let text = if !a.mark.is_empty() {
            tag(
                d,
                &a.id,
                layer,
                p,
                a.mark.clone(),
                h,
                layer == "duct",
                Some(body),
                fixtures.get(a.system.as_str()),
            )
        } else {
            p
        };
        d.put(
            &a.id,
            layer,
            "device",
            Symbol {
                name,
                p,
                angle,
                parts,
                colors: block.colors.clone(),
                attrs,
                mark: a.mark.clone(),
                text,
                height: h,
            },
        );
    }
    for (id, layer, p, s, above) in notes {
        crate::budget::spend((d.items.len() + 1) * 48)?;
        let rims = fixtures.get(m.services.routes[id].system.as_str());
        let q = tag(d, id, layer, p, s.clone(), h, above, None, rims);
        d.put(
            id,
            if layer == "pipe" {
                "pipe_note"
            } else {
                "duct_note"
            },
            "mark",
            Mark(q, s, h, "route".into()),
        )
    }
    if iso {
        let mut used = vec![];
        for r in routes {
            if r.mark.is_empty() {
                continue;
            }
            for p in [r.points[0], *r.points.last().unwrap()] {
                if used.contains(&p.2) {
                    continue;
                }
                used.push(p.2);
                let label = elevation(p.2);
                let q = tag(
                    d,
                    &r.id,
                    "level",
                    proj(p),
                    label.clone(),
                    h,
                    false,
                    None,
                    fixtures.get(r.system.as_str()),
                );
                d.text(&r.id, "level", q, label, h)
            }
        }
    }
    Ok(())
}

mod connection_hints;
pub use connection_hints::ConnectionHint;

type Node = (i64, i64, i64);
fn node_key(p: Point3) -> Node {
    let (x, y) = p.xy().key();
    (x, y, (p.2 * 10000.).round() as i64)
}

/// A route joint is explicit. Two crossing lines that have no common
/// vertex do not imply a tee, even when both lie at the same elevation.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Network {
    pub system: String,
    pub components: Vec<Vec<String>>,
    pub open_ends: Vec<Endpoint>,
    pub connection_hints: Vec<ConnectionHint>,
    pub connection_hints_truncated: bool,
    pub isolated_devices: Vec<String>,
    pub routes: usize,
    pub devices: usize,
    pub total_axis_mm: f64,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Endpoint {
    pub route: String,
    pub xyz_mm: Point3,
}
impl Services {
    pub fn network(&self, system: &str) -> Result<Network> {
        use std::collections::{BTreeMap, BTreeSet};
        let mut joints = BTreeMap::<Node, Vec<&str>>::new();
        let mut ports = BTreeMap::<Node, Vec<&str>>::new();
        let mut graph = BTreeMap::<&str, BTreeSet<&str>>::new();
        let mut report = Network {
            system: system.into(),
            components: vec![],
            open_ends: vec![],
            connection_hints: vec![],
            connection_hints_truncated: false,
            isolated_devices: vec![],
            routes: 0,
            devices: 0,
            total_axis_mm: 0.,
        };
        for r in self
            .routes
            .values()
            .filter(|r| r.system == system && !r.id.starts_with('_'))
        {
            crate::budget::spend(r.points.len())?;
            report.routes += 1;
            report.total_axis_mm += r.length_mm;
            graph.entry(&r.id).or_default();
            for pair in r.points.windows(2) {
                for &p in pair {
                    joints.entry(node_key(p)).or_default().push(&r.id)
                }
            }
        }
        for a in self
            .devices
            .values()
            .filter(|a| a.system == system && !a.id.starts_with('_'))
        {
            report.devices += 1;
            graph.entry(&a.id).or_default();
            for p in [a.port, a.inlet] {
                let ids = ports.entry(node_key(p)).or_default();
                if ids.last() != Some(&a.id.as_str()) {
                    ids.push(&a.id)
                }
            }
        }
        if graph.is_empty() {
            return err("UNKNOWN_SYSTEM", system);
        }
        for (&(x, y, z), routes) in &joints {
            let at = (x, y, z);
            let first = routes[0];
            let devices = ports.get(&at).into_iter().flatten();
            if routes.len() == 1 && !ports.contains_key(&at) {
                report.open_ends.push(Endpoint {
                    route: first.to_owned(),
                    xyz_mm: Point3(x as f64 / 10000., y as f64 / 10000., z as f64 / 10000.),
                });
            }
            for &peer in routes.iter().skip(1).chain(devices) {
                if first != peer {
                    graph.get_mut(first).unwrap().insert(peer);
                    graph.get_mut(peer).unwrap().insert(first);
                }
            }
        }
        for (&id, edges) in &graph {
            if edges.is_empty() && self.devices.contains_key(id) {
                report.isolated_devices.push(id.to_owned())
            }
        }
        // Use a stack to avoid recursion on long branches.
        while let Some(&id) = graph.keys().next() {
            let mut group = vec![];
            let mut stack = vec![id];
            while let Some(now) = stack.pop() {
                if let Some(other) = graph.remove(now) {
                    group.push(now.to_owned());
                    stack.extend(other);
                }
            }
            group.sort();
            report.components.push(group)
        }
        report.find_connection_hints(self)?;
        Ok(report)
    }
    pub fn network_reports(&self) -> Result<Vec<Network>> {
        let names = self
            .routes
            .values()
            .filter(|r| !r.id.starts_with('_'))
            .map(|r| &r.system)
            .chain(
                self.devices
                    .values()
                    .filter(|a| !a.id.starts_with('_'))
                    .map(|d| &d.system),
            )
            .collect::<std::collections::BTreeSet<_>>();
        names.into_iter().map(|s| self.network(s)).collect()
    }
}
