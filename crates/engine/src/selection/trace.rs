//! Non-destructive 2.5D survey of external route centerlines. No application
//! tags required. A crossing of interiors never implies a hydraulic junction.
use super::{Document, Map, Row, Set, Tags, budget, err, get, number, scene};
use crate::{Error, Result, geom::P};
use serde::Deserialize;
use serde_json::{Value, json};
use std::f64::consts::TAU;

const TOL: f64 = 0.001; // millimetres
const CAP: usize = 16000;
const PER_PAGE: usize = 25;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Options {
    pub layers: Vec<String>,
    pub window: Option<[f64; 4]>,
    pub mm_per_unit: Option<f64>,
    pub gap_mm: Option<f64>,
    pub min_pitch_mm: Option<f64>,
    pub section: String,
    pub offset: usize,
}
fn arg() -> Box<Error> {
    Error::new(
        "ARGUMENT",
        "Check layers, window, thresholds, units and page",
    )
}
fn check(o: &Options, units: i32) -> Result<f64> {
    if o.layers.len() > 32
        || o.layers
            .iter()
            .any(|a| a.trim().is_empty() || a.len() > 1024)
        || o.window.is_some_and(|[x, y, u, v]| {
            x >= u
                || y >= v
                || [x, y, u, v]
                    .iter()
                    .any(|n| !n.is_finite() || n.abs() > 1e12)
        })
        || !matches!(
            o.section.as_str(),
            "" | "summary" | "layers" | "issues" | "routes" | "ends" | "crossings"
        )
        || o.offset > 100000
        || o.gap_mm.is_some_and(|n| !(0.0..=500.).contains(&n))
        || o.min_pitch_mm.is_some_and(|n| !(0.0..=10000.).contains(&n))
    {
        return Err(arg());
    }
    let factor = match units {
        1 => 25.4,
        2 => 304.8,
        4 => 1.,
        5 => 10.,
        6 => 1000.,
        10 => 914.4,
        14 => 100.,
        21 => 1200000. / 3937.,
        _ => 0.,
    };
    if let Some(mm) = o.mm_per_unit {
        if !(0.000001..=1000000.).contains(&mm) || (factor != 0. && (mm - factor).abs() > 1e-8) {
            return Err(arg());
        }
        return Ok(mm);
    }
    if factor == 0. {
        return err(
            "UNITS_REQUIRED",
            "Unknown INSUNITS. Specify mm_per_unit from a known dimension",
        );
    }
    Ok(factor)
}

fn role(name: &str) -> Option<&'static str> {
    let s = name.to_lowercase().replace(['_', '-', '.', '/', '\\'], " ");
    let w = |words: &[&str]| s.split_whitespace().any(|x| words.contains(&x));
    if [
        "схем",
        "аксоном",
        "сечен",
        "штрих",
        "прибор",
        "контур",
        "фитинг",
        "позиц",
        "штамп",
        "обознач",
        "рамк",
        "аннот",
        "надпис",
        "подпис",
        "оформл",
        "таблиц",
        "легенд",
        "размер",
        "выноск",
        "утепл",
        "изоляц",
        "встав",
        "коллектор",
        "радиатор",
        "детал",
        "текст",
        "стрел",
        "чертеж",
        "арматур",
        "тройник",
        "ниши",
        "узл",
    ]
    .iter()
    .any(|p| s.contains(p))
        || w(&[
            "detail",
            "legend",
            "dims",
            "dim",
            "hatch",
            "anno",
            "annotation",
            "text",
            "labels",
            "label",
            "equipment",
            "schematic",
            "diagram",
            "fittings",
            "symbol",
            "notes",
            "note",
            "insulation",
            "id",
            "tags",
            "valve",
            "mark",
            "arrows",
            "block",
        ])
    {
        return None;
    }
    let token = w;
    if token(&["тс", "dh"]) && (token(&["т1", "t1", "heat"]) || s.contains("тепл"))
        || s.contains("теплосет")
        || s == "ts heat"
    {
        return Some("heat_network");
    }
    if s.contains("обрат") || token(&["return", "hwr", "т2", "t2"]) {
        return Some("return");
    }
    if s.contains("подач") || token(&["supply", "hws", "т1", "t1"]) {
        return Some("supply");
    }
    if s.contains("канализ") || token(&["к1", "к2", "sewer", "sanitary", "drain", "waste"])
    {
        return Some("sewer");
    }
    if token(&["в1", "в2", "хвс", "cw", "dcw"]) || s.contains("холодн") && s.contains("вод")
    {
        return Some("cold_water");
    }
    if token(&["гвс", "т3", "т4", "dhw"]) || s.contains("горяч") && s.contains("вод") {
        return Some("hot_water");
    }
    if s.contains("газопровод") || token(&["газ", "г1", "г2", "г3", "г4", "gas"]) {
        return Some("gas");
    }
    if (s.contains("вент") || token(&["duct", "vent", "hvac", "вe", "ве", "ов"]))
        && token(&["оси", "ось", "center", "axis", "centerline", "трасса"])
    {
        return Some("duct_axis");
    }
    if token(&[
        "отопление",
        "со",
        "pipe",
        "pipes",
        "heating",
        "htg",
        "трубы",
        "трубопровод",
        "трасса",
        "трассы",
    ]) {
        return Some("pipe");
    }
    None
}

#[derive(Clone, Copy, Debug)]
struct Arc {
    c: P,
    r: f64,
    start: f64,
    angle: f64,
}
impl Arc {
    fn contains(self, q: P) -> bool {
        let d = ((q - self.c).angle().to_radians() - self.start) * self.angle.signum();
        let k = d.rem_euclid(TAU);
        k <= self.angle.abs() + TOL / self.r || TAU - k <= TOL / self.r
    }
    fn at(self, n: f64) -> P {
        self.c + P::polar((self.start + self.angle * n).to_degrees()) * self.r
    }
}
#[derive(Clone, Copy, Debug)]
struct Piece {
    a: P,
    b: P,
    arc: Option<Arc>,
    lo: P,
    hi: P,
    length: f64,
}
impl Piece {
    fn new(a: P, b: P, arc: Option<Arc>) -> Option<Self> {
        let mut lo = P(a.0.min(b.0), a.1.min(b.1));
        let mut hi = P(a.0.max(b.0), a.1.max(b.1));
        let mut length = (b - a).len();
        if let Some(r) = arc {
            if !(TOL..=1e13).contains(&r.r) || r.angle.abs() > TAU + 1e-9 {
                return None;
            }
            length = r.r * r.angle.abs();
            for d in [P(r.r, 0.), P(0., r.r), P(-r.r, 0.), P(0., -r.r)] {
                let q = r.c + d;
                if r.contains(q) {
                    lo.0 = lo.0.min(q.0);
                    lo.1 = lo.1.min(q.1);
                    hi.0 = hi.0.max(q.0);
                    hi.1 = hi.1.max(q.1);
                }
            }
        }
        if [lo.0, lo.1, hi.0, hi.1, length]
            .iter()
            .any(|x| !x.is_finite() || x.abs() > 1e13)
            || length < TOL
        {
            return None;
        }
        Some(Self {
            a,
            b,
            arc,
            lo,
            hi,
            length,
        })
    }
    fn bulge(a: P, b: P, v: f64) -> Option<Self> {
        let arc = if v.abs() > 1e-12 {
            let u = b - a;
            let c = (a + b) * 0.5 + u.left() * ((1. - v * v) / (4. * v));
            Some(Arc {
                c,
                r: (a - c).len(),
                start: (a - c).angle().to_radians(),
                angle: 4. * libm::atan(v),
            })
        } else {
            None
        };
        Self::new(a, b, arc)
    }
    fn closest(&self, p: P) -> P {
        if let Some(arc) = self.arc {
            if (p - arc.c).len() > TOL && arc.contains(p) {
                return arc.c + (p - arc.c).unit() * arc.r;
            }
            if (p - self.a).len() < (p - self.b).len() {
                self.a
            } else {
                self.b
            }
        } else {
            let dir = (self.b - self.a).unit();
            self.a + dir * ((p - self.a).dot(dir)).clamp(0., self.length)
        }
    }
    fn direction(&self, p: P) -> P {
        self.arc
            .map(|a| (p - a.c).unit().left() * a.angle.signum())
            .unwrap_or_else(|| (self.b - self.a).unit())
    }
}
struct Path {
    id: String,
    layer: String,
    role: &'static str,
    z: f64,
    pieces: Vec<Piece>,
    ends: [P; 2],
    poly: bool,
    tagged: bool,
    original: Option<Vec<P>>,
    length: f64,
}
impl Path {
    fn end(&self, q: P) -> Option<usize> {
        self.ends.iter().position(|p| (q - *p).len() <= TOL)
    }
    fn details(&self) -> Value {
        json!({"handle":self.id,"layer":self.layer,"role":self.role,"z_mm":self.z,"length_m":self.length/1000.,
          "start_mm":self.ends[0],"end_mm":self.ends[1],"pieces":self.pieces.len(),
          "arcs":self.pieces.iter().filter(|s|s.arc.is_some()).count()})
    }
}
fn opt(g: Tags<'_>, k: i32, default: f64) -> Option<f64> {
    if get(g, k).is_some() {
        number(g, k)
    } else {
        Some(default)
    }
}
fn parse(row: &Row<'_>, mm: f64, kind: &'static str) -> Option<Path> {
    let g = row.tags;
    let handle = get(g, 5).unwrap_or("");
    if handle.len() > 64 || !scene::planar(g) {
        return None;
    }
    let sign = opt(g, 230, 1.)?.signum();
    let mut pieces = Vec::new();
    let p = |k| Some(P(number(g, k)? * mm, number(g, k + 10)? * mm));
    let z = match row.kind {
        "LINE" => {
            let z = opt(g, 30, 0.)? * mm;
            if (opt(g, 31, 0.)? * mm - z).abs() > TOL {
                return None;
            }
            pieces.push(Piece::new(p(10)?, p(11)?, None)?);
            z
        }
        "ARC" => {
            let (start, sweep) = scene::arc_angles(g)?;
            let P(x, y) = p(10)?;
            let arc = Arc {
                c: P(sign * x, y),
                r: number(g, 40)? * mm,
                start: if sign < 0. {
                    (180. - start).to_radians()
                } else {
                    start.to_radians()
                },
                angle: sweep.to_radians() * sign,
            };
            pieces.push(Piece::new(arc.at(0.), arc.at(1.), Some(arc))?);
            sign * opt(g, 30, 0.)? * mm
        }
        "LWPOLYLINE" | "POLYLINE" => {
            if scene::closed(g) {
                return None;
            }
            let pts = scene::vertices(row)?;
            if pts.len() > 4097 {
                return None;
            }
            for pts in pts.windows(2) {
                let [x, y, t] = pts[0];
                let [u, v, _] = pts[1];
                pieces.push(Piece::bulge(
                    P(sign * x * mm, y * mm),
                    P(sign * u * mm, v * mm),
                    sign * t,
                )?)
            }
            sign * opt(g, if row.kind == "POLYLINE" { 30 } else { 38 }, 0.)? * mm
        }
        _ => return None,
    };
    if !z.is_finite() || z.abs() > 1e12 {
        return None;
    }
    let ends = [pieces.first()?.a, pieces.last()?.b];
    if (ends[0] - ends[1]).len() <= TOL {
        return None;
    }
    Some(Path {
        id: handle.into(),
        layer: row.layer.into(),
        role: kind,
        z,
        ends,
        poly: row.kind == "LWPOLYLINE",
        tagged: row.full.iter().any(|a| a.0 == 1001),
        original: if row.kind == "LWPOLYLINE"
            && pieces.len() < 32
            && pieces.iter().all(|p| p.arc.is_none())
            && super::super::revise::move_anchor(row).is_some()
            && sign > 0.
            && [10, 20]
                .iter()
                .all(|&k| g.iter().filter(|a| a.0 == k).count() == pieces.len() + 1)
        {
            Some(
                scene::vertices(row)?
                    .into_iter()
                    .map(|p| P(p[0], p[1]))
                    .collect(),
            )
        } else if row.kind == "LINE"
            && super::super::revise::move_anchor(row).is_some()
            && sign > 0.
            && [10, 11, 20, 21]
                .iter()
                .all(|&k| g.iter().filter(|a| a.0 == k).count() == 1)
        {
            Some(vec![
                P(number(g, 10)?, number(g, 20)?),
                P(number(g, 11)?, number(g, 21)?),
            ])
        } else {
            None
        },
        length: pieces.iter().map(|s| s.length).sum(),
        pieces,
    })
}

// Return all point contacts and the length of any common interval.
// Arc geometry remains circular when reflected or when |bulge| > 1.
#[derive(Default)]
struct Hits {
    points: Vec<P>,
    shared: f64,
}
fn hits(a: Piece, b: Piece) -> Hits {
    let mut res = Hits::default();
    let mut add = |q: P| {
        if (q - a.closest(q)).len() <= TOL
            && (q - b.closest(q)).len() <= TOL
            && !res.points.iter().any(|&p| (p - q).len() <= TOL)
        {
            res.points.push(q)
        }
    };
    match (a.arc, b.arc) {
        (None, None) => {
            let u = (a.b - a.a).unit();
            let v = (b.b - b.a).unit();
            let den = u.cross(v);
            if den.abs() > 1e-10 {
                add(a.a + u * ((b.a - a.a).cross(v) / den));
            } else if (b.a - a.a).cross(u).abs() <= TOL {
                let x = (b.a - a.a).dot(u);
                let y = (b.b - a.a).dot(u);
                let lo = x.min(y).max(0.);
                let hi = x.max(y).min(a.length);
                if hi >= lo - TOL {
                    add(a.a + u * lo);
                    res.shared = (hi - lo).max(0.);
                }
            }
        }
        (Some(c), None) | (None, Some(c)) => {
            let line = if a.arc.is_none() { a } else { b };
            let u = (line.b - line.a).unit();
            let p = line.a + u * (c.c - line.a).dot(u);
            let d = (p - c.c).len();
            if d <= c.r + TOL {
                let t = libm::sqrt(((c.r - d) * (c.r + d)).max(0.));
                add(p - u * t);
                add(p + u * t)
            }
        }
        (Some(c), Some(d)) => {
            let dist = (c.c - d.c).len();
            if dist <= TOL && (c.r - d.r).abs() <= TOL {
                for q in [a.a, a.b, b.a, b.b] {
                    add(q)
                }
                let start = |u: Arc| (u.start + u.angle.min(0.)).rem_euclid(TAU);
                let lo = start(c);
                let hi = lo + c.angle.abs();
                for shift in [-TAU, 0., TAU] {
                    let left = start(d) + shift;
                    res.shared += ((left + d.angle.abs()).min(hi) - lo.max(left)).max(0.) * c.r;
                }
            } else if dist > TOL && dist <= c.r + d.r + TOL && dist + TOL >= (c.r - d.r).abs() {
                let u = (d.c - c.c).unit();
                let t = ((c.r - d.r) * (c.r + d.r) + dist * dist) / (2. * dist);
                let p = c.c + u * t;
                let off = u.left() * libm::sqrt(((c.r - t) * (c.r + t)).max(0.));
                add(p + off);
                add(p - off)
            }
        }
    }
    res
}
struct Page {
    offset: usize,
    count: usize,
    rows: Vec<Value>,
}
impl Page {
    fn new(offset: usize) -> Self {
        Self {
            offset,
            count: 0,
            rows: Vec::new(),
        }
    }
    fn emit(&mut self, make: impl FnOnce() -> Value) {
        if self.count >= self.offset && self.rows.len() < PER_PAGE {
            self.rows.push(make())
        }
        self.count += 1
    }
    fn finish(self) -> Value {
        let after = self.offset + self.rows.len();
        json!({"total":self.count,"items":self.rows,"next":(after<self.count).then_some(after)})
    }
}
#[derive(Default)]
struct Group {
    count: usize,
    total: f64,
    arcs: usize,
    ignored: usize,
    closed: usize,
    outside: usize,
    hidden: usize,
    blocks: usize,
}
struct Gap {
    q: P,
    d: f64,
    other: usize,
    ambiguous: bool,
}
fn suggest(path: &Path, k: usize, g: &Gap, mm: f64, locked: &Set<String>) -> Value {
    // Only unprotected straight geometry is eligible. Keep the original
    // floating-point coordinates for the exact stale-source check in revise.
    let Some(old) = &path.original else {
        return Value::Null;
    };
    if path.id.chars().all(|c| c == '0')
        || path.z.abs() > TOL
        || path.id.is_empty()
        || g.ambiguous
        || locked.contains(&path.layer.to_lowercase())
        || path.layer.contains('|')
        || path.id.len() > 16
        || !path.id.chars().all(|c| c.is_ascii_hexdigit())
    {
        return Value::Null;
    }

    let mut changed = old.clone();
    let ix = if k == 0 { 0 } else { old.len() - 1 };
    changed[ix] = P(g.q.0 / mm, g.q.1 / mm);
    if changed.windows(2).any(|s| (s[1] - s[0]).len() <= 1e-7) {
        return Value::Null;
    }
    if changed.iter().any(|p| p.0.abs() > 1e9 || p.1.abs() > 1e9) {
        return Value::Null;
    }
    if path.poly {
        json!({"op":"set_polyline","handle":path.id,"closed":false,"old":old,"value":changed})
    } else {
        json!({"op":"set_line","handle":path.id,"old":old,"value":changed})
    }
}

fn analyse(
    paths: &mut [Path],
    o: &Options,
    mm: f64,
    locked: &Set<String>,
    anchors: &[P],
    mut page: Page,
) -> Result<Value> {
    let gap = o.gap_mm.unwrap_or(5.);
    let pitch = o.min_pitch_mm.unwrap_or(0.);
    let mut pieces: Vec<_> = paths
        .iter()
        .enumerate()
        .flat_map(|(i, p)| {
            p.pieces
                .iter()
                .copied()
                .enumerate()
                .map(move |(j, e)| (i, j, e))
        })
        .collect();
    pieces.sort_by(|a, b| a.2.lo.0.total_cmp(&b.2.lo.0));
    let mut seen = Set::new();
    let mut counts: Map<&str, usize> = Map::new();
    let mut cross = 0;
    let mut same = 0;
    let mut elevated = 0;
    let mut overlap = 0.;
    let mut taps = Map::<usize, Vec<(P, usize)>>::new();
    let mut possible = Map::<(usize, usize), Gap>::new();
    let mut links = Set::new();
    let mut issue = |code: &'static str, i: usize, j: usize, p: P, detail: Value| {
        *counts.entry(code).or_default() += 1;
        if o.section == "issues" || o.section == "summary" || o.section.is_empty() {
            page.emit(||json!({"code":code,"handles":[&paths[i].id,&paths[j].id],"at_mm":p,"detail":detail}))
        }
    };
    let mut crossing_page = Page::new(o.offset);
    let mut cost = 0usize;
    for (n, &(i, a0, a)) in pieces.iter().enumerate() {
        for &(j, b0, b) in &pieces[n + 1..] {
            if b.lo.0 > a.hi.0 + gap + TOL {
                break;
            }
            cost += 1;
            if cost > 2000000 {
                return err(
                    "LIMIT",
                    "Too many candidate pairs. Restrict layers or window",
                );
            }
            if b.lo.1 > a.hi.1 + gap + TOL || a.lo.1 > b.hi.1 + gap + TOL {
                continue;
            }
            let adjacent = i == j && a0.abs_diff(b0) == 1;
            let x = &paths[i];
            let y = &paths[j];
            let dz = (x.z - y.z).abs();
            let same_layer = x.layer.eq_ignore_ascii_case(&y.layer)
                || x.layer.to_lowercase() == y.layer.to_lowercase();
            let h = hits(a, b);
            if h.shared > TOL {
                overlap += h.shared;
                issue(
                    "AXIS_OVERLAP",
                    i,
                    j,
                    h.points.first().copied().unwrap_or(a.a),
                    json!({"length_mm":h.shared,"dz_mm":dz}),
                );
                continue;
            }
            if h.points.is_empty() && i != j && same_layer && dz < TOL && gap > TOL {
                for (u, v, s, t) in [(i, j, a, b), (j, i, b, a)] {
                    for (k, p) in paths[u].ends.iter().copied().enumerate() {
                        if (p - if k == 0 { s.a } else { s.b }).len() > TOL {
                            continue;
                        }
                        let q = t.closest(p);
                        let d = (q - p).len();
                        if d <= TOL || d > gap {
                            continue;
                        }
                        let f = s.direction(p) * if k == 0 { -1. } else { 1. };
                        if f.dot(q - p) < 0.99999 * d || f.cross(q - p).abs() > TOL {
                            continue;
                        }
                        possible
                            .entry((u, k))
                            .and_modify(|g| {
                                if (g.q - q).len() > TOL {
                                    g.ambiguous = true
                                }
                                if d < g.d {
                                    g.d = d;
                                    g.q = q;
                                    g.other = v;
                                }
                            })
                            .or_insert(Gap {
                                q,
                                d,
                                other: v,
                                ambiguous: false,
                            });
                    }
                }
            }
            for p in h.points {
                if adjacent && (p - if a0 < b0 { a.b } else { b.b }).len() <= TOL {
                    continue;
                }
                let pair = (i.min(j), i.max(j), p.key());
                if !seen.insert(pair) {
                    continue;
                }
                if seen.len() > 60000 {
                    return err("LIMIT", "Too many intersections. Restrict layers or window");
                }
                let left = x.end(p);
                let right = y.end(p);
                if i == j {
                    issue("SELF_CONTACT", i, j, p, Value::Null);
                    continue;
                }
                if left.is_none() && right.is_none() {
                    if a.direction(p).cross(b.direction(p)).abs() < 1e-7 {
                        issue("TANGENT", i, j, p, json!({"dz_mm":dz}));
                        continue;
                    }
                    cross += 1;
                    if same_layer {
                        same += 1
                    }
                    if dz > TOL {
                        elevated += 1
                    }
                    if o.section == "crossings" {
                        crossing_page.emit(||json!({"handles":[&x.id,&y.id],"at_mm":p,"layers":[&x.layer,&y.layer],"dz_mm":dz}))
                    }
                    if dz <= TOL && same_layer {
                        issue("SAME_LAYER_CROSSING", i, j, p, json!({"dz_mm":dz}))
                    }
                    continue;
                }
                if dz > TOL || !same_layer {
                    continue;
                }
                for (u, v, k, other) in [(i, j, left, right), (j, i, right, left)] {
                    if let Some(k) = k {
                        links.insert((u, k));
                        if pitch > TOL
                            && (other.is_none()
                                || a.direction(p).cross(b.direction(p)).abs() > 0.001)
                        {
                            taps.entry(v).or_default().push((p, u));
                        }
                    }
                }
            }
        }
    }
    budget::spend(cost * 4)?;
    for (main, mut points) in taps {
        points.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
        for (n, &(a, i)) in points.iter().enumerate() {
            for &(b, j) in &points[n + 1..] {
                if b.0 - a.0 >= pitch {
                    break;
                }
                budget::spend(4)?;
                let distance = (b - a).len();
                if i != j && distance > TOL && distance < pitch - TOL {
                    issue(
                        "CLOSE_TAPS",
                        i,
                        j,
                        a,
                        json!({"main":paths[main].id,"distance_mm":distance,"other_mm":b}),
                    );
                }
            }
        }
    }
    let mut emitted = Set::new();
    let ambiguous = possible
        .iter()
        .filter_map(|(end, g)| g.ambiguous.then_some(*end))
        .collect::<Set<_>>();
    for ((i, k), mut g) in possible {
        if links.contains(&(i, k)) {
            continue;
        }
        let joint = paths[g.other]
            .end(g.q)
            .is_some_and(|j| links.contains(&(g.other, j)));
        let a = paths[i].ends[k];
        let mut key = [a.key(), g.q.key()];
        key.sort();
        if !emitted.insert(key) {
            continue;
        }
        budget::spend(anchors.len() + 1)?;
        let near_block = anchors
            .iter()
            .any(|&p| (p - a).len().min((p - g.q).len()) <= gap.max(1.));
        if let Some(other) = paths[g.other].end(g.q) {
            if ambiguous.contains(&(g.other, other)) {
                g.ambiguous = true
            }
        }
        let tagged = paths[i].tagged || paths[g.other].tagged;
        let op = if near_block
            || !paths[g.other].id.chars().all(|ch| ch.is_ascii_hexdigit())
            || paths[g.other].id.is_empty()
            || paths[g.other].id == paths[i].id
        {
            Value::Null
        } else {
            suggest(&paths[i], k, &g, mm, locked)
        };
        issue(
            "POSSIBLE_GAP",
            i,
            g.other,
            a,
            json!({"gap_mm":g.d,"to_mm":g.q,"ambiguous":g.ambiguous,"near_insert":near_block,"target_is_junction":joint,"has_xdata":tagged,"candidate_operation":op}),
        )
    }
    let mut ends = 0;
    for (i, p) in paths.iter().enumerate() {
        if o.section == "routes" {
            page.emit(|| p.details())
        }
        for (k, q) in p.ends.iter().enumerate() {
            if links.contains(&(i, k)) {
                continue;
            }
            ends += 1;
            if o.section == "ends" {
                page.emit(|| json!({"handle":p.id,"end":k,"layer":p.layer,"at_mm":q,"z_mm":p.z}))
            }
        }
    }
    let page = if o.section == "crossings" {
        crossing_page
    } else {
        page
    };
    let mut result = page.finish();
    result["metrics"] = json!({"routes":paths.len(),"pieces":pieces.len(),"arcs":pieces.iter().filter(|s|s.2.arc.is_some()).count(),
       "length_m":paths.iter().map(|p|p.length).sum::<f64>()/1000., "crossings_xy":cross,"same_layer_crossings":same,
       "different_z_crossings":elevated,"unmatched_ends":ends,"overlap_mm":overlap});
    result["findings"] = json!(counts);
    Ok(result)
}

// A tagged object may belong to another application. Never infer an edit
// from proximity alone. Only an explicit pair of pinned inputs can enable
// an exact restoration. Check every exposed entity, including XDATA, after
// exercising the same in-memory writer as revise. No files are modified.
fn restores(raw: &str, baseline: &str, op: &Value) -> Result<bool> {
    let (trial, _) = super::super::revise(raw, &json!([op]).to_string())?;
    let actual = Document::parse(&trial)?;
    let target = Document::parse(baseline)?;
    if actual.units != target.units || actual.layouts != target.layouts {
        return Ok(false);
    }
    fn rows<'a>(doc: &'a Document<'a>) -> Result<Vec<(&'a str, Tags<'a>)>> {
        let mut rows = Vec::new();
        doc.walk(|row| {
            rows.push((row.layout, row.full));
            Ok(())
        })?;
        Ok(rows)
    }
    let a = rows(&actual)?;
    let b = rows(&target)?;
    Ok(!a.is_empty() && a == b)
}

pub fn run(raw: &str, o: &Options, pinned_reference: Option<&str>) -> Result<Value> {
    let doc = Document::parse(raw)?;
    let mm = check(o, doc.units)?;
    let names = o
        .layers
        .iter()
        .map(|n| n.to_lowercase())
        .collect::<Set<_>>();
    if names.len() != o.layers.len() {
        return Err(arg());
    }
    let mut hidden = Set::new();
    let mut locked = Set::new();
    for g in doc
        .pairs
        .chunk_by(|_, b| b.0 != 0)
        .filter(|a| a[0] == (0, "LAYER"))
    {
        let Some(label) = get(g, 2) else { continue };
        let flags = number(g, 70).unwrap_or(0.) as u32;
        if flags & 1 != 0 || number(g, 62).is_some_and(|n| n < 0.) || get(g, 290) == Some("0") {
            hidden.insert(label.to_lowercase());
        }
        if flags & 4 != 0 {
            locked.insert(label.to_lowercase());
        }
    }
    let mut paths = Vec::new();
    let mut num_pieces = 0;
    let mut groups = Map::<String, Group>::new();
    let mut blocks = 0;
    let mut anchors = Vec::new();
    let mut excluded = 0;
    doc.walk(|row| {
        if row.layout != "Model" {
            return Ok(());
        }
        if row.kind == "INSERT" {
            blocks += 1;
            if let (Some(x), Some(y)) = (number(row.tags, 10), number(row.tags, 20)) {
                anchors.push(P(
                    x * mm * opt(row.tags, 230, 1.).unwrap_or(1.).signum(),
                    y * mm,
                ))
            }
        }
        if !matches!(
            row.kind,
            "LINE" | "ARC" | "LWPOLYLINE" | "POLYLINE" | "SPLINE" | "ELLIPSE" | "INSERT"
        ) {
            return Ok(());
        }
        let layer = row.layer.to_lowercase();
        let kind = role(&layer);
        if (!names.is_empty() && !names.contains(&layer))
            || (names.is_empty() && kind.is_none() && o.section != "layers")
        {
            return Ok(());
        }
        if groups.len() >= 4096 && !groups.contains_key(row.layer) {
            return err("LIMIT", "Too many layers");
        }
        let group = groups.entry(row.layer.to_string()).or_default();
        if get(row.tags, 60) == Some("1") || hidden.contains(&layer) {
            group.hidden += 1;
            return Ok(());
        }
        if row.kind == "INSERT" {
            group.blocks += 1;
            return Ok(());
        }
        // Closed perimeters (symbol boxes and filled ducts) are outside
        // the declared centerline scope. Count but never unfold them as pipe.
        if matches!(row.kind, "LWPOLYLINE" | "POLYLINE") && scene::closed(row.tags) {
            group.closed += 1;
            return Ok(());
        }
        let Some(p) = parse(&row, mm, kind.unwrap_or("unclassified")) else {
            group.ignored += 1;
            return Ok(());
        };
        if let Some([x, y, u, v]) = o.window
            && p.pieces.iter().any(|e| {
                e.lo.0 < x * mm - TOL
                    || e.lo.1 < y * mm - TOL
                    || e.hi.0 > u * mm + TOL
                    || e.hi.1 > v * mm + TOL
            })
        {
            group.outside += 1;
            excluded += 1;
            return Ok(());
        }
        group.count += 1;
        group.total += p.length;
        group.arcs += p.pieces.iter().filter(|s| s.arc.is_some()).count();
        if o.section != "layers" {
            num_pieces += p.pieces.len();
            if num_pieces > CAP {
                return err(
                    "LIMIT",
                    "More than 16000 segments. Restrict layers or window",
                );
            }
            paths.push(p)
        }
        Ok(())
    })?;
    let mut table = Page::new(if o.section == "layers" { o.offset } else { 0 });
    for (name, item) in &groups {
        table.emit(|| {
            json!({"layer":name,"role":role(name),"routes":item.count,"arcs":item.arcs,
            "length_m":item.total/1000.,"unsupported":item.ignored,"inserts":item.blocks,
            "closed_outlines":item.closed,"outside":item.outside,"hidden_or_nonplot":item.hidden})
        })
    }
    let mut result = if o.section == "layers" {
        table.finish()
    } else {
        let mut v = analyse(&mut paths, o, mm, &locked, &anchors, Page::new(o.offset))?;
        v["layers"] = table.finish();
        v
    };
    result["scope"] = json!(
        "Model top-level visible, plottable open centerlines. Whole objects inside window. Planar LINE, ARC, POLYLINE and LWPOLYLINE. Symbol geometry not expanded."
    );
    result["coordinates"] = json!(
        "Endpoints and issues in mm. Window and revise operations in drawing units. XY crossings are not connections. Zero Z alone does not establish a physical collision."
    );
    result["section"] = json!(if o.section.is_empty() {
        "summary"
    } else {
        &o.section
    });
    result["insunits"] = json!(doc.units);
    result["mm_per_unit"] = json!(mm);
    result["automatic_layers"] = json!(names.is_empty());
    result["missing_layers"] = json!(
        names
            .difference(&groups.keys().map(|x| x.to_lowercase()).collect())
            .collect::<Vec<_>>()
    );
    result["empty_layers"] = json!(
        groups
            .iter()
            .filter_map(|(k, v)| (v.count == 0 && names.contains(&k.to_lowercase())).then_some(k))
            .collect::<Vec<_>>()
    );
    result["window_excluded"] = json!(excluded);
    result["unexpanded_inserts_in_model"] = json!(blocks);
    result["unsupported_on_selected_layers"] =
        json!(groups.values().map(|i| i.ignored).sum::<usize>());
    // Do not batch interacting fixes. Keep protected candidates private
    // until the in-memory proposal has passed the reference test.
    let single = result["total"] == 1;
    let complete = result["missing_layers"] == json!([])
        && result["empty_layers"] == json!([])
        && result["unsupported_on_selected_layers"] == 0;
    drop(doc);
    drop(paths);
    if let Some(items) = result["items"].as_array_mut() {
        for item in items {
            if item["code"] != "POSSIBLE_GAP" {
                continue;
            }
            let d = &mut item["detail"];
            let op = &d["candidate_operation"];
            let reason = if d["near_insert"] == true {
                Some("near_insert")
            } else if d["ambiguous"] == true {
                Some("ambiguous_target")
            } else if op.is_null() {
                Some("unsupported_or_protected_geometry")
            } else if !complete {
                Some("incomplete_selection")
            } else if d["has_xdata"] == true {
                match pinned_reference {
                    None => Some("xdata_requires_pinned_baseline"),
                    Some(_) if !single => Some("multiple_findings"),
                    Some(reference) if restores(raw, reference, op).unwrap_or(false) => {
                        d["verified_against_baseline"] = json!(true);
                        None
                    }
                    Some(_) => Some("baseline_mismatch"),
                }
            } else {
                None
            };
            if let Some(reason) = reason {
                d["candidate_operation"] = Value::Null;
                d["blocked_reason"] = json!(reason);
            }
        }
    }
    if single
        && result["items"][0]["code"] == "POSSIBLE_GAP"
        && result["items"][0]["detail"]["candidate_operation"].is_object()
    {
        let d = &result["items"][0]["detail"];
        result["proposal"] = json!({"requires_review":true, "restores_baseline":d["verified_against_baseline"]==true,
             "operations":[d["candidate_operation"].clone()]});
    }
    result["requires_review"] = json!(true);
    Ok(result)
}
