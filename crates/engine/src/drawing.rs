//! Drawing primitives in a right-handed coordinate system. A dimension owns
//! its measured points and its picture, never a user-supplied measurement.
use crate::{Result, err, geom::*, model::*, views::*};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap as Map, BTreeSet};
use std::sync::OnceLock;
pub static FONT: &[u8] = include_bytes!("../../../assets/DejaVuSans.ttf");
pub fn font() -> &'static ttf_parser::Face<'static> {
    static FACE: OnceLock<ttf_parser::Face> = OnceLock::new();
    FACE.get_or_init(|| ttf_parser::Face::parse(FONT, 0).unwrap())
}
pub fn cap() -> f64 {
    let f = font();
    f.glyph_bounding_box(f.glyph_index('H').unwrap())
        .unwrap()
        .y_max as f64
}
pub fn width(s: &str, h: f64) -> f64 {
    let f = font();
    s.chars()
        .map(|c| {
            f.glyph_hor_advance(f.glyph_index(c).unwrap_or_default())
                .unwrap_or_default() as f64
        })
        .sum::<f64>()
        * h
        / cap()
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Layer {
    pub name: String,
    pub width: f64,
    pub ink: String,
    pub line: String,
}
impl Layer {
    pub fn rgb(&self) -> u32 {
        u32::from_str_radix(&self.ink, 16).unwrap_or_default()
    }
}
/// Language of generated drawing annotations, independent of the client locale.
#[derive(Default, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Ru,
    En,
}
impl Language {
    fn is_russian(&self) -> bool {
        *self == Self::Ru
    }

    pub(crate) fn decimal(self, value: &str) -> String {
        match self {
            Self::Ru => value.replace('.', ","),
            Self::En => value.to_owned(),
        }
    }

    pub(crate) fn dimension(self, n: f64) -> String {
        self.decimal(
            format!("{n:.2}")
                .trim_end_matches('0')
                .trim_end_matches('.'),
        )
    }

    fn elevation(self, z: f64) -> String {
        if z.abs() < 0.5 {
            self.decimal("±0.000")
        } else {
            self.decimal(&format!("{:+.3}", z / 1000.))
                .replace('-', "−")
        }
    }

    fn area(self, a: f64) -> String {
        match self {
            Self::Ru => format!("{a:.2} м²").replace('.', ","),
            Self::En => format!("{a:.2} m²"),
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Style {
    #[serde(default, skip_serializing_if = "Language::is_russian")]
    pub language: Language,
    pub text: f64,
    pub title: f64,
    pub margin: f64,
    pub stamp: String,
    pub layers: Map<String, Layer>,
}
impl Default for Style {
    fn default() -> Self {
        serde_json::from_str(include_str!("../../../styles/ru-arch.json")).unwrap()
    }
}
impl Style {
    pub(crate) fn monochrome(&self) -> bool {
        self.layers.values().all(|l| l.rgb() == 0)
    }

    pub fn validate(&self) -> Result<()> {
        let names: BTreeSet<_> = self
            .layers
            .values()
            .map(|l| l.name.to_uppercase())
            .collect();
        if !(1.5..=6.).contains(&self.text)
            || !(2.5..=12.).contains(&self.title)
            || !(4.0..=20.).contains(&self.margin)
            || self.stamp.len() > 128
            || self.stamp.chars().any(char::is_control)
            || names.contains("AP-VPORT")
            || names.len() != self.layers.len()
            || Self::default()
                .layers
                .keys()
                .any(|k| !self.layers.contains_key(k))
            || self.layers.values().any(|l| {
                l.ink.len() != 6
                    || u32::from_str_radix(&l.ink, 16).is_err()
                    || !matches!(l.line.as_str(), "Continuous" | "DASHED" | "CENTER")
                    || l.name.is_empty()
                    || l.name == "0"
                    || l.name.len() > 100
                    || l.name
                        .chars()
                        .any(|ch| !(ch.is_alphanumeric() || "-_".contains(ch)))
                    || !(0.05..=2.11).contains(&l.width)
            })
        {
            return err("STYLE", "Недопустимый профиль оформления");
        }
        Ok(())
    }
}
// Omit the pale surfaces of schematic fittings in monochrome output.
// Keep their contours, and print dark blades and flow arrows as solid ink.
pub(crate) fn solid_ink(rgb: u32) -> bool {
    let [_, r, g, b] = rgb.to_be_bytes();
    299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b) < 128_000
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Entity {
    Library(String, P, f64),
    Fill(Ring, u32),
    Line(P, P),
    Poly(Ring, bool),
    Arc(P, f64, f64, f64),
    Circle(P, f64),
    Hatch(Shape, f64),
    Text(P, String, f64, f64),
    Mark(P, String, f64, String),
    Symbol {
        name: String,
        p: P,
        angle: f64,
        parts: Vec<Entity>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        colors: Vec<i16>,
        attrs: Vec<(String, String)>,
        mark: String,
        text: P,
        height: f64,
    },
    Dimension {
        a: P,
        b: P,
        base: P,
        height: f64,
        vertical: bool,
    },
}
use Entity::*;
impl Entity {
    pub fn map(&self, s: f64, t: P) -> Self {
        let tr = |p: &P| *p * s + t;
        match self {
            Library(name, p, a) => Library(name.clone(), tr(p), *a),
            Fill(v, c) => Fill(v.iter().map(tr).collect(), *c),
            Line(a, b) => Line(tr(a), tr(b)),
            Poly(v, c) => Poly(v.iter().map(tr).collect(), *c),
            Arc(o, r, a, b) => Arc(tr(o), r * s, *a, *b),
            Circle(o, r) => Circle(tr(o), r * s),
            Hatch(v, d) => Hatch(
                v.iter().map(|v| v.iter().map(tr).collect()).collect(),
                d * s,
            ),
            Text(p, v, h, r) => Text(tr(p), v.clone(), h * s, *r),
            Mark(p, v, h, k) => Mark(tr(p), v.clone(), h * s, k.clone()),
            Symbol {
                name,
                p,
                angle,
                parts,
                colors,
                attrs,
                mark,
                text,
                height,
            } => Symbol {
                colors: colors.clone(),
                attrs: attrs.clone(),
                name: name.clone(),
                p: tr(p),
                angle: *angle,
                parts: parts.iter().map(|x| x.map(s, O)).collect(),
                mark: mark.clone(),
                text: tr(text),
                height: height * s,
            },
            Dimension {
                a,
                b,
                base,
                height,
                vertical,
            } => Dimension {
                a: tr(a),
                b: tr(b),
                base: tr(base),
                height: height * s,
                vertical: *vertical,
            },
        }
    }
    pub fn bounds(&self) -> Bounds {
        let mut bb = Bounds::default();
        match self {
            // A vertical pipe behind a riser can have only hidden attributes.
            Symbol { p, parts, mark, .. } if parts.is_empty() && mark.is_empty() => bb.add(*p),
            Line(a, b) => {
                bb.add(*a);
                bb.add(*b)
            }
            Fill(v, _) | Poly(v, _) => {
                for &p in v {
                    bb.add(p)
                }
            }
            Hatch(v, _) => {
                for &p in v.iter().flatten() {
                    bb.add(p)
                }
            }
            Circle(p, r) => {
                bb.add(*p - P(*r, *r));
                bb.add(*p + P(*r, *r))
            }
            Arc(p, r, a, b) => {
                for ang in arc_steps(*a, *b) {
                    bb.add(*p + P::polar(ang) * *r)
                }
            }
            Text(p, s, h, a) => {
                let u = P::polar(*a);
                let w = width(s, *h) * 0.5;
                for k in [-w, w] {
                    for y in [-0.82, 0.64] {
                        bb.add(*p + u * k + u.left() * (y * h))
                    }
                }
            }
            _ => {
                for e in self.expand() {
                    let b = e.bounds();
                    bb.add(b.lo);
                    bb.add(b.hi)
                }
            }
        }
        bb
    }
    pub fn expand(&self) -> Vec<Entity> {
        self.expand_localized(Language::Ru)
    }
    pub(crate) fn expand_localized(&self, language: Language) -> Vec<Entity> {
        match self {
            Library(name, p, angle) => crate::catalog::all()[name]
                .iter()
                .map(|(_, e)| crate::services::transformed(e, *p, *angle))
                .collect(),
            Symbol {
                p,
                angle,
                parts,
                mark,
                text,
                height,
                ..
            } => {
                let mut out: Vec<_> = parts
                    .iter()
                    .map(|e| crate::services::transformed(e, *p, *angle))
                    .collect();
                if !mark.is_empty() {
                    out.push(Text(*text, mark.clone(), *height, 0.))
                }
                out
            }
            Mark(p, s, h, kind) => {
                let mut out = vec![Text(*p, s.clone(), *h, 0.)];
                if matches!(kind.as_str(), "axis" | "section") {
                    out.push(Circle(*p, h * 1.65))
                }
                out
            }
            Dimension {
                a,
                b,
                base,
                height: h,
                vertical,
            } => {
                let u = if *vertical { Y } else { X };
                let n = u.left();
                let da = (*base - *a).dot(n);
                let db = (*base - *b).dot(n);
                let l = *a + n * da;
                let r = *b + n * db;
                let tick = (u + n) * (*h * 0.46);
                let value = language.dimension((*b - *a).dot(u).abs());
                let mut out = vec![
                    Line(l, r),
                    Line(l - tick, l + tick),
                    Line(r - tick, r + tick),
                    Text((l + r) * 0.5 + n * (h * 1.04), value, *h, u.angle()),
                ];
                for (p, q) in [(*a, l), (*b, r)] {
                    if (p - q).len() > *h * 0.4 {
                        let ext = (q - p).unit() * (h * 0.54);
                        out.push(Line(p + ext * 0.5, q + ext))
                    }
                }
                out
            }
            _ => vec![self.clone()],
        }
    }
}
pub fn arc_steps(a: f64, b: f64) -> impl Iterator<Item = f64> {
    let delta = (b - a).rem_euclid(360.);
    let n = (delta / 3.).ceil().max(1.) as usize;
    (0..=n).map(move |i| a + delta * i as f64 / n as f64)
}
pub fn dim_text(n: f64) -> String {
    Language::Ru.dimension(n)
}
pub fn elevation(z: f64) -> String {
    Language::Ru.elevation(z)
}
pub fn area_text(a: f64) -> String {
    Language::Ru.area(a)
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Item {
    pub id: String,
    pub layer: String,
    pub role: String,
    pub entity: Entity,
}
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Drawing {
    #[serde(skip)]
    pub(crate) language: Language,
    pub id: String,
    pub items: Vec<Item>,
    pub scale: f64,
    pub offset: P,
    pub bounds: Bounds,
    #[serde(skip)]
    pub(crate) seen: BTreeSet<(String, String, (i64, i64), (i64, i64))>,
}
impl Drawing {
    pub fn put(&mut self, id: &str, layer: &str, role: &str, entity: Entity) {
        if let Line(a, b) = entity {
            let (k, l) = (a.key(), b.key());
            if k == l
                || !self
                    .seen
                    .insert((layer.into(), role.into(), k.min(l), k.max(l)))
            {
                return;
            }
        }
        let b = entity.bounds();
        self.bounds.add(b.lo);
        self.bounds.add(b.hi);
        self.items.push(Item {
            id: id.into(),
            layer: layer.into(),
            role: role.into(),
            entity,
        })
    }
    pub fn text(&mut self, id: &str, layer: &str, p: P, s: impl Into<String>, h: f64) {
        self.put(id, layer, "label", Text(p, s.into(), h, 0.))
    }
    pub fn line(&mut self, id: &str, layer: &str, role: &str, a: P, b: P) {
        self.put(id, layer, role, Line(a, b))
    }
    pub fn issue_list(&self) -> Vec<String> {
        let mut labels: Vec<(&str, Bounds)> = vec![];
        let mut issues = vec![];
        for item in &self.items {
            for e in item.entity.expand() {
                if let Text(_, s, h, _) = &e {
                    let b = e.bounds().pad(-0.02 * h);
                    if issues.len() >= 64 {
                        issues.push("MORE_LABEL_WARNINGS".into());
                        return issues;
                    }
                    for (id, other) in &labels {
                        if b.intersects(*other) {
                            issues.push(format!("LABEL_OVERLAP {} / {} / {}", self.id, id, item.id))
                        }
                    }
                    if s.chars().any(|ch| font().glyph_index(ch).is_none()) {
                        issues.push(format!("MISSING_GLYPH {}", item.id))
                    }
                    labels.push((&item.id, b))
                }
            }
        }
        issues
    }
}
pub fn draft(m: &Model, v: &View, g: &Geometry, scale: f64, style: &Style) -> Result<Drawing> {
    let mut d = Drawing {
        language: style.language,
        id: v.id.clone(),
        scale,
        ..Default::default()
    };
    if v.kind == "plan" {
        for refdata in m.underlays.values().filter(|r| !r.id.starts_with('_')) {
            for e in &refdata.items {
                d.put(&refdata.id, "ref", "underlay", e.entity.clone())
            }
        }
    }
    // At a window the near face of the wall below the cut may coincide
    // exactly with the sill. Keep one edge and retain both XDATA sources.
    let segment = |a: P, b: P| {
        let (a, b) = (a.key(), b.key());
        (a.min(b), a.max(b))
    };
    let mut sills = Map::new();
    if v.kind == "plan" {
        for id in &g.openings {
            let opening = &m.openings[id];
            if opening.kind == "window" {
                sills.insert(segment(opening.a, opening.b), id);
            }
        }
    }
    for (id, r) in &g.projection {
        for ring in r.iter().flatten() {
            for (a, b) in edges(ring) {
                if let Some(window) = sills.get(&segment(a, b)) {
                    d.line(&format!("{id},{window}"), "view", "sill", a, b);
                } else {
                    d.line(id, "view", "projection", a, b);
                }
            }
        }
    }
    for (id, r) in &g.overhead {
        for ring in r.iter().flatten() {
            d.put(id, "hidden", "overhead", Poly(ring.clone(), true))
        }
    }
    for (kind, r) in &g.cut {
        let layer = if kind == "slab" { "slab" } else { "wall" };
        for (idx, shape) in r.iter().enumerate() {
            let ids = g.sources[kind][idx].join(",");
            d.put(
                &ids,
                "hatch",
                "cut",
                Hatch(
                    shape.clone(),
                    scale * if kind == "slab" { 2.1 } else { 1.45 },
                ),
            );
            for ring in shape {
                d.put(&ids, layer, "cut", Poly(ring.clone(), true))
            }
        }
    }
    if v.kind == "schedule" {
        return crate::schedule::draw(m, v, d, style);
    }
    if v.kind == "plan" {
        plan(&mut d, m, v, g, style)?
    } else if !matches!(v.kind.as_str(), "axonometry" | "detail") {
        section(&mut d, m, v, g, style)?
    }
    for x in v.measures.iter().rev() {
        d.put(
            &x.refs.join(","),
            "dim",
            "dimension",
            Dimension {
                a: x.a,
                b: x.b,
                base: x.base,
                height: style.text * scale,
                vertical: x.vertical,
            },
        );
    }
    crate::detail::draw(&mut d, m, v, style)?;
    crate::services::draw(&mut d, m, v, style)?;
    if d.items.is_empty() {
        d.bounds = Bounds {
            lo: O,
            hi: P(10., 10.),
        }
    }
    Ok(d)
}

pub(crate) fn spds_view(m: &Model, v: &View) -> bool {
    m.sheets.values().any(|sheet| {
        sheet.views.contains(&v.id) && sheet.stamp.as_ref().is_some_and(|t| t.is_spds())
    })
}

// Infer the four centre lines only for an unambiguous rectangular shell.
// Never invent a grid for an underlay, oblique section or multi-building plan.
fn shell_axes(d: &mut Drawing, m: &Model, v: &View, g: &Geometry, h: f64) {
    if !spds_view(m, v)
        || !m.axes.is_empty()
        || !m.underlays.is_empty()
        || v.options
            .get("grid")
            .is_some_and(|g| g.iter().any(|a| a == "none"))
    {
        return;
    }
    let plan = v.kind == "plan";
    let x = v.u.0.abs() > 1. - EPS;
    if !plan && (v.kind != "section" || !x && v.u.1.abs() < 1. - EPS) {
        return;
    }
    let mut shells = m.hosts.values().filter(|w| {
        let Some(id) = w.id.strip_suffix(".south") else {
            return false;
        };
        if plan {
            w.level == v.level && w.base <= v.z && w.top > v.z
        } else {
            !slice(&m.contours[id], v.origin, v.u).is_empty()
        }
    });
    let Some(w) = shells.next() else { return };
    if shells.next().is_some() {
        return;
    }
    let id = w.id.trim_end_matches(".south");
    let b = bounds(&m.contours[id]);
    let grid = b.pad(-0.5 * w.thickness);
    let s = d.scale;
    let letters = if d.language == Language::En {
        ["A", "B"]
    } else {
        ["А", "Б"]
    };
    for along_x in [true, false] {
        if !plan && along_x != x {
            continue;
        }
        let (ends, marks) = if along_x {
            ([grid.lo.0, grid.hi.0], ["1", "2"])
        } else {
            ([grid.lo.1, grid.hi.1], letters)
        };
        if ends[1] - ends[0] < h * 4. {
            continue;
        }
        for (coord, mark) in ends.into_iter().zip(marks) {
            let (start, end, dir, offset) = if !plan {
                let p = if x {
                    P(coord, v.origin.1)
                } else {
                    P(v.origin.0, coord)
                };
                let z = g.bounds();
                if z.lo.1 >= z.hi.1 {
                    continue;
                }
                let pos = (p - v.origin).dot(v.u);
                (P(pos, z.lo.1), P(pos, z.hi.1), -Y, 12.)
            } else if along_x {
                (
                    P(coord, b.lo.1),
                    P(coord, b.hi.1),
                    -Y,
                    if v.has("dimensions", "overall") {
                        32.
                    } else if v.has("dimensions", "openings") {
                        22.
                    } else {
                        12.
                    },
                )
            } else {
                (
                    P(b.lo.0, coord),
                    P(b.hi.0, coord),
                    -X,
                    if v.has("dimensions", "overall") || v.has("dimensions", "openings") {
                        23.
                    } else {
                        12.
                    },
                )
            };
            let center = start + dir * (offset * s);
            d.line(
                id,
                "grid",
                "axis",
                end - dir * (4. * s),
                center - dir * (1.65 * h),
            );
            d.put(
                id,
                "text",
                "mark",
                Mark(center, mark.into(), h, "axis".into()),
            );
        }
    }
}

fn plan(d: &mut Drawing, m: &Model, v: &View, g: &Geometry, style: &Style) -> Result<()> {
    let s = d.scale;
    let h = style.text * s;
    shell_axes(d, m, v, g, h);
    let grid_start = d.items.len();
    crate::building::plan_details(d, m, v, g.bounds(), h);
    let grid_end = d.items.len();
    let active: Vec<_> = g.openings.iter().map(|id| &m.openings[id]).collect();
    for &o in &active {
        let id = o.id.as_str();
        let a = o.a;
        let b = o.b;
        let n = o.n;
        if o.kind == "door" {
            let outward = o.swing == "out";
            let (mut hinge, mut end) = if matches!(o.hinge.as_str(), "end" | "max_x" | "max_y") {
                (b, a)
            } else {
                (a, b)
            };
            if outward {
                hinge = hinge + n;
                end = end + n;
            }
            let dir = n.unit() * if outward { 1. } else { -1. };
            let leaf = hinge + dir * o.width;
            let (mut start, mut finish) = ((end - hinge).angle(), dir.angle());
            if (end - hinge).cross(dir) < 0. {
                std::mem::swap(&mut start, &mut finish)
            }
            d.put(id, "door", "symbol", Arc(hinge, o.width, start, finish));
            d.line(id, "door", "symbol", hinge, leaf);
            d.put(id, "door", "symbol", Circle(hinge, 0.5 * s));
        } else {
            for k in [0.24, 0.5, 0.76] {
                d.line(id, "window", "symbol", a + n * k, b + n * k)
            }
            for k in [0.04, 0.5, 0.96] {
                let p = a + (b - a) * k;
                d.line(id, "window", "symbol", p + n * 0.24, p + n * 0.76)
            }
            d.line(id, "view", "sill", a, b);
        }
        if v.has("labels", "openings") {
            d.put(
                id,
                "accent",
                "mark",
                Mark(
                    (a + b) * 0.5 + n + n.unit() * (s * 4.6),
                    o.mark.clone(),
                    h,
                    "opening".into(),
                ),
            )
        }
    }
    let hosts: Vec<_> = m
        .hosts
        .values()
        .filter(|h| h.level == v.level && h.id.ends_with(".south") && h.base <= v.z && h.top > v.z)
        .collect();
    for r in m
        .rooms
        .values()
        .filter(|r| r.level == v.level && !r.id.starts_with('_'))
    {
        if v.has("labels", "rooms") {
            let p = r.label;
            let id = &r.id;
            if !r.number.is_empty() {
                d.text(id, "accent", p + Y * (h * 2.35), &r.number, h)
            }
            d.text(id, "text", p, &r.name, h * 1.22);
            let area = style.language.area(r.area_m2);
            let u = X * (width(&area, h) * 0.5);
            d.text(id, "text", p - Y * (h * 2.6), area, h);
            d.line(
                id,
                "fine",
                "label",
                p - u - Y * (h * 3.6),
                p + u - Y * (h * 3.6),
            )
        } else if v.has("labels", "room_numbers") && !r.number.is_empty() {
            d.text(&r.id, "accent", r.label, &r.number, h * 1.25)
        }
    }
    for host in hosts {
        let id = host.id.trim_end_matches(".south");
        let b = bounds(&m.contours[id]);
        let [sw, se, _, nw]: [P; 4] = b.ring().try_into().unwrap();
        let [a, _, c, _]: [P; 4] = b.pad(-host.thickness).ring().try_into().unwrap();
        let dim = |d: &mut Drawing, l: P, r: P, base: P, vertical: bool| {
            d.put(
                id,
                "dim",
                "dimension",
                Dimension {
                    a: l,
                    b: r,
                    base,
                    height: h,
                    vertical,
                },
            )
        };
        if v.has("dimensions", "inside") {
            let k = (s * 11.).min((c.1 - a.1) * 0.24);
            dim(d, P(a.0, c.1), c, c - Y * k, false);
            dim(
                d,
                P(c.0, a.1),
                c,
                c - X * (s * 11.).min((c.0 - a.0) * 0.21),
                true,
            );
        }
        if v.has("dimensions", "overall") {
            let overall = if v.has("grid", "all")
                && v.has("dimensions", "grid")
                && v.has("dimensions", "openings")
            {
                32.
            } else {
                22.
            };
            dim(d, sw, se, sw - Y * (s * overall), false);
            dim(d, sw, nw, sw - X * (s * 13.), true);
        }
        if v.has("dimensions", "openings") {
            for face in ["north", "south", "west", "east"] {
                let wall = &m.hosts[&format!("{id}.{face}")];
                let axis = wall.u();
                let mut pts = vec![0., (wall.b - wall.a).len()];
                for &o in &active {
                    if o.host == wall.id {
                        pts.extend([o.offset, o.offset + o.width])
                    }
                }
                if pts.len() == 2 {
                    continue;
                }
                let base = wall.a + wall.n;
                for pair in sorted(pts).windows(2) {
                    let line = base + wall.n.unit() * (s * 12.);
                    // A grid extension through a door-chain label can be
                    // shortened without moving its measured X or its tick.
                    if face == "south" && v.has("dimensions", "grid") {
                        let x = base.0 + axis.0 * (pair[0] + pair[1]) * 0.5;
                        let text = style.language.dimension(pair[1] - pair[0]);
                        let clear = width(&text, h) * 0.5 + s;
                        crate::budget::spend(grid_end - grid_start)?;
                        for item in &mut d.items[grid_start..grid_end] {
                            if let Dimension {
                                a,
                                b,
                                base,
                                vertical: false,
                                ..
                            } = &mut item.entity
                                && base.1 < line.1
                            {
                                for p in [a, b] {
                                    if p.1 > line.1 && (p.0 - x).abs() < clear {
                                        p.1 = line.1;
                                    }
                                }
                            }
                        }
                    }
                    dim(
                        d,
                        base + axis * pair[0],
                        base + axis * pair[1],
                        line,
                        (axis - Y).len() < 1e-10,
                    )
                }
            }
        }
        for sect in m
            .views
            .values()
            .filter(|w| !v.has("no_traces", "all") && w.kind == "section" && !w.id.starts_with('_'))
        {
            let spans = slice(&m.contours[id], sect.origin, sect.u);
            let mark = sect.mark.split('-').next().unwrap_or(&sect.mark);
            for [l, r] in spans {
                for (t, sign) in [(l, -1.), (r, 1.)] {
                    let u = sect.u * sign;
                    let dir = sect.u.left();
                    let p = sect.origin + sect.u * t;
                    let len = if u.1 < -0.5 && v.has("dimensions", "overall") {
                        if v.has("grid", "all")
                            && v.has("dimensions", "grid")
                            && v.has("dimensions", "openings")
                        {
                            39.
                        } else {
                            29.
                        }
                    } else {
                        20.
                    };
                    let q = p + u * (s * len);
                    d.line(
                        &sect.id,
                        "section",
                        "trace",
                        q - u * (s * 3.),
                        q + u * (s * 3.),
                    );
                    let tip = q + dir * (s * 7.);
                    d.line(&sect.id, "section", "trace", q - dir * (s * 1.5), tip);
                    for k in [-1., 1.] {
                        d.line(
                            &sect.id,
                            "section",
                            "trace",
                            tip,
                            tip - dir * (2.5 * s) + u * (k * s),
                        )
                    }
                    d.put(
                        &sect.id,
                        "accent",
                        "mark",
                        Mark(q + u * (s * 8.5), mark.into(), h, "section".into()),
                    );
                }
            }
        }
    }
    Ok(())
}
fn section(d: &mut Drawing, m: &Model, v: &View, g: &Geometry, style: &Style) -> Result<()> {
    let b = g.bounds();
    let g_center = b.center().0;
    let s = d.scale;
    let h = style.text * s;
    shell_axes(d, m, v, g, h);
    // One datum per height. A host level (including a door threshold)
    // takes precedence over opening edges and then exterior slab faces.
    let mut elevations: Vec<(f64, u8, usize)> = vec![];
    for x in &g.cut_intervals {
        if x.kind == "slab" && v.has("elevations", "slabs") {
            elevations.extend(x.z.map(|z| (z, 1, 0)))
        }
    }
    for host in m.hosts.values() {
        if !g.cut_intervals.iter().any(|i| i.id == host.id) && !g.projection.contains_key(&host.id)
        {
            continue;
        }
        if v.has("elevations", "floor") {
            elevations.push((host.base, 3, 1))
        }
        if v.has("elevations", "ceiling") {
            elevations.push((host.top, 3, 1))
        }
    }
    if v.kind == "facade" && v.has("elevations", "slabs") {
        for x in m.solids.iter().filter(|s| s.kind == "slab") {
            elevations.extend([x.z0, x.z1].map(|z| (z, 1, 0)))
        }
    }
    for (id, r) in &g.projection {
        if let Some(o) = m.openings.get(id) {
            for shape in r {
                let b = bounds(&vec![shape.clone()]);
                if b.size().0 > 170.
                    && b.size().1 > 170.
                    && (b.size().1 - o.height).abs() < 0.1
                    && (b.size().0 * b.size().1 - area(&vec![shape.clone()])).abs() < 0.1
                {
                    let inner = b.pad(-55.);
                    let layer = if o.kind == "door" { "door" } else { "window" };
                    d.put(id, layer, "frame", Poly(inner.ring(), true));
                    if o.kind == "window" {
                        let x = inner.center().0;
                        d.line(id, layer, "frame", P(x, inner.lo.1), P(x, inner.hi.1))
                    }
                }
            }
        }
    }
    for id in &g.openings {
        let o = &m.openings[id];
        let layer = if o.kind == "window" { "window" } else { "door" };
        for [a, b] in slice(&o.region(), v.origin, v.u) {
            if v.has("elevations", "openings") {
                let side = usize::from((a + b) * 0.5 >= g_center);
                elevations.extend([o.z0, o.z1].map(|z| (z, 2, side)));
            }
            for k in [0.35, 0.65] {
                let x = a + (b - a) * k;
                d.line(id, layer, "symbol", P(x, o.z0), P(x, o.z1))
            }
            if o.kind == "window" {
                for k in [0.05, 0.95] {
                    let z = o.z0 + o.height * k;
                    d.line(id, layer, "symbol", P(a, z), P(b, z))
                }
            }
        }
    }
    elevations.sort_by(|a, b| a.0.total_cmp(&b.0));
    elevations.dedup_by(|a, b| {
        if (a.0 - b.0).abs() >= EPS {
            return false;
        }
        if a.1 > b.1 {
            *b = *a;
        }
        true
    });
    let mut clear = [f64::NEG_INFINITY; 2];
    let span = elevations
        .iter()
        .map(|(z, _, _)| width(&style.language.elevation(*z), h) + 2. * s)
        .fold(15. * s, f64::max);
    for (z, _, preferred) in elevations {
        let opposite = 1 - preferred;
        let side = if clear[preferred] > z && clear[opposite] < clear[preferred] {
            opposite
        } else {
            preferred
        };
        let outward = if side == 0 { X * -1. } else { X };
        let edge = P(if side == 0 { b.lo.0 } else { b.hi.0 }, z);
        let tip = edge + outward * (7.4 * s);
        let shelf = P(tip.0, (z + 3.3 * s).max(clear[side]));
        clear[side] = shelf.1 + h * 1.75;
        d.line(
            &v.id,
            "level",
            "level",
            edge + outward * (0.8 * s),
            tip + outward * (2.2 * s),
        );
        for dx in [-1., 1.] {
            d.line(
                &v.id,
                "level",
                "level_tip",
                tip,
                tip + P(dx, 1.) * (1.6 * s),
            );
        }
        d.line(&v.id, "level", "level_stem", tip, shelf);
        d.line(&v.id, "level", "level_shelf", shelf, shelf + outward * span);
        d.text(
            &v.id,
            "level",
            shelf + outward * (span * 0.5) + Y * (h * 0.94),
            style.language.elevation(z),
            h,
        );
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Program;
    #[test]
    fn draft_room() {
        for w in [6000, 7200] {
            let m = Model::build(
                &Program::default()
                    .apply(include_str!("../../../examples/room.ap"))
                    .unwrap()
                    .apply(&format!("set W={w}"))
                    .unwrap(),
            )
            .unwrap();
            for v in m.views.values() {
                let d = draft(&m, v, &derive(&m, v).unwrap(), 50., &Style::default()).unwrap();
                assert!(d.issue_list().is_empty(), "{:?}", d.issue_list());
                if v.kind == "plan" {
                    assert_eq!(
                        d.items
                            .iter()
                            .filter(|e| matches!(e.entity, Dimension { .. }))
                            .count(),
                        10
                    )
                }
            }
        }
    }
}
