//! Parametric component library for rectangular air distribution.
//! Block origins are connector centres. All trimming is done in model units.
use crate::{Result, drawing::*, err, geom::*, services::*};
use Entity::*;
use std::collections::BTreeMap as Map;
const TOP: u32 = 0xE2F0F5;
const SIDE: u32 = 0xBDDBE6;
const SIDE2: u32 = 0x90C4D8;
const EDGE: u32 = 0x377F97;
const WHITE: u32 = 0xFFFFFF;
fn panel(parts: &mut Vec<Entity>, r: Ring, c: u32) {
    parts.push(Fill(r.clone(), c));
    parts.push(Poly(r, true))
}
fn box2(a: P, b: P) -> Ring {
    Bounds { lo: a, hi: b }.ring()
}
fn box_part(out: &mut Vec<Entity>, a: P, b: P, ink: u32) {
    panel(out, box2(a, b), ink)
}
fn impeller(parts: &mut Vec<Entity>, p: P, r: f64) {
    parts.push(Circle(p, r));
    parts.push(Circle(p, r * 0.84));
    for i in 0..6 {
        let a = i as f64 * 60.;
        let ring = vec![
            p + P::polar(a) * r * 0.19,
            p + P::polar(a + 9.) * r * 0.63,
            p + P::polar(a + 35.) * r * 0.77,
            p + P::polar(a + 33.) * r * 0.48,
            p + P::polar(a + 21.) * r * 0.17,
        ];
        parts.push(Fill(ring, EDGE))
    }
    parts.push(Circle(p, r * 0.16))
}
pub fn details(kind: &str, size: Point3) -> Vec<Entity> {
    let P(w, h) = size.xy() * 0.5;
    let mut parts = vec![];
    match kind {
        "ahu" => {
            let unit = |x: f64, y: f64| P(x * w, y * h);
            box_part(&mut parts, unit(-1., -1.), unit(1., 1.), TOP);
            box_part(&mut parts, unit(-0.94, -0.87), unit(0.94, 0.87), WHITE);
            for k in [-0.86, -0.45, 0.08] {
                parts.push(Line(unit(k, -0.87), unit(k, 0.87)))
            }
            let pleats = (0..=8)
                .map(|i| unit(if i % 2 == 0 { -0.81 } else { -0.5 }, -0.8 + i as f64 * 0.2))
                .collect();
            parts.push(Poly(pleats, false));
            for i in 0..=4 {
                let x = -0.38 + 0.096 * i as f64;
                parts.push(Line(unit(x, -0.78), unit(x, 0.78)));
            }
            parts.push(Line(unit(-0.38, -0.78), unit(0.004, 0.78)));
            impeller(&mut parts, unit(0.51, 0.), (0.36 * w).min(h * 0.72));
        }
        "damper" => {
            box_part(&mut parts, P(-w, -h), P(w, h), WHITE);
            parts.push(Line(P(-0.68 * w, -0.8 * h), P(0.68 * w, 0.8 * h)));
            parts.push(Circle(O, h * 0.19));
            box_part(&mut parts, P(-w * 0.25, h), P(w * 0.25, h * 1.6), SIDE2);
        }
        "silencer" => {
            box_part(&mut parts, P(-w, -h), P(w, h), WHITE);
            for i in [-1., 0., 1.] {
                let y = 0.62 * i * h;
                let tip = 0.1 * w;
                let thick = h * 0.13;
                panel(
                    &mut parts,
                    vec![
                        P(-w + tip, y),
                        P(-w + 2. * tip, y - thick),
                        P(w - tip, y - thick),
                        P(w - tip, y + thick),
                        P(-w + 2. * tip, y + thick),
                    ],
                    SIDE,
                )
            }
        }
        "fan" => {
            box_part(&mut parts, P(-w, -h), P(w, h), WHITE);
            impeller(&mut parts, O, w.min(h) * 0.83)
        }
        "diffuser" => {
            box_part(&mut parts, P(-w, -h), P(w, h), WHITE);
            for k in [0.83, 0.59, 0.34] {
                box_part(
                    &mut parts,
                    P(-w * k, -h * k),
                    P(w * k, h * k),
                    if k == 0.34 { SIDE2 } else { TOP },
                );
            }
            for i in [-1., 1.] {
                for j in [-1., 1.] {
                    parts.push(Line(P(i * w, j * h) * 0.83, P(i * w, j * h) * 0.34))
                }
            }
        }
        _ => (),
    }
    if matches!(kind, "silencer" | "damper" | "ahu") {
        for x in [-w, w] {
            box_part(
                &mut parts,
                P(x - w * 0.03, -h * 1.07),
                P(x + w * 0.03, h * 1.07),
                SIDE2,
            )
        }
    }
    parts
}
fn flat(p: P) -> P {
    P::polar(30.) * p.0 + P::polar(150.) * p.1
}
pub fn iso(p: Point3) -> P {
    flat(p.xy()) + Y * p.2
}
fn rotate(p: P, a: f64) -> P {
    let u = P::polar(a);
    u * p.0 + u.left() * p.1
}
fn extrude(out: &mut Vec<Entity>, r: &Ring, heights: &[f64], top: u32) {
    extrude_open(out, r, heights, top, &[])
}
fn extrude_open(out: &mut Vec<Entity>, r: &Ring, heights: &[f64], top: u32, open: &[usize]) {
    let high = |i: usize| flat(r[i]) + Y * heights[i] * 0.5;
    let low = |i: usize| flat(r[i]) - Y * heights[i] * 0.5;
    // Show only the sides facing the observer. Do not draw the back edges.
    let mut visible = vec![];
    let orient = signed(r).signum();
    for i in 0..r.len() {
        let j = (i + 1) % r.len();
        if open.contains(&i) {
            continue;
        }
        if (flat(r[j]) - flat(r[i])).0 * orient <= EPS {
            continue;
        }
        let face = vec![high(i), low(i), low(j), high(j)];
        out.push(Fill(
            face,
            if (r[j].0 - r[i].0).abs() > (r[j].1 - r[i].1).abs() {
                SIDE
            } else {
                SIDE2
            },
        ));
        out.push(Line(low(i), low(j)));
        visible.push(i);
        visible.push(j)
    }
    visible.sort();
    visible.dedup();
    for i in visible {
        let a = r[(i + r.len() - 1) % r.len()];
        let b = r[i];
        let c = r[(i + 1) % r.len()];
        if (a - b).unit().dot((c - b).unit()) > -0.96 {
            out.push(Line(low(i), high(i)))
        }
    }
    panel(out, (0..r.len()).map(high).collect(), top);
}
pub fn device(b: &BlockDef, rotation: f64, axon: bool, neck: f64) -> Vec<Entity> {
    if !axon {
        return b.parts.clone();
    }
    let mut parts = vec![];
    let u = b.size.xy() * 0.5;
    let r: Ring = box2(-u, u)
        .into_iter()
        .map(|p| rotate(p, rotation))
        .collect();
    if b.symbol == "diffuser" {
        let front = |x: f64, z: f64| flat(rotate(P(x, -u.1), rotation)) + Y * z;
        if libm::cos(rotation.to_radians()) > 0. {
            for side in [-1., 1.] {
                let (l, r) = ((neck * 0.5).min(u.0) * side, u.0 * side);
                let z = b.size.2 * 0.5;
                panel(
                    &mut parts,
                    vec![front(l, z), front(l, -z), front(r, -z), front(r, z)],
                    SIDE,
                );
            }
        }
    }
    let open: &[usize] = match b.symbol.as_str() {
        "silencer" | "damper" => &[1, 3],
        "ahu" => &[1],
        "diffuser" => &[0],
        _ => &[],
    };
    extrude_open(&mut parts, &r, &[b.size.2; 4], TOP, open);
    for e in &b.parts {
        let q = transformed(e, O, rotation);
        parts.push(crate::services::projected(&q, |p| {
            flat(p) + Y * (b.size.2 * 0.5)
        }))
    }
    parts
}

#[derive(Clone, Copy)]
struct End<'a> {
    route: &'a Route,
    seg: usize,
    last: bool,
    dir: P,
    len: f64,
}
impl End<'_> {
    fn width(self) -> f64 {
        self.route.width
    }
    fn height(self) -> f64 {
        self.route.height
    }
}
#[derive(Clone)]
struct Part {
    id: String,
    system: String,
    kind: String,
    at: Point3,
    angle: f64,
    shape: Ring,
    heights: Vec<f64>,
    seams: Vec<(P, P)>,
    width: f64,
    height: f64,
    len: f64,
    flow: bool,
}
impl Part {
    fn new(r: &Route, k: &str, at: Point3, angle: f64, shape: Ring) -> Self {
        Self {
            id: r.id.clone(),
            system: r.system.clone(),
            kind: k.into(),
            at,
            angle,
            heights: vec![r.height; shape.len()],
            shape,
            seams: vec![],
            width: r.width,
            height: r.height,
            len: 0.,
            flow: false,
        }
    }
    fn put(&self, d: &mut Drawing, axon: bool) {
        let mut parts = vec![];
        let p = if axon { iso(self.at) } else { self.at.xy() };
        let rotate_world = |a: P| rotate(a, self.angle);
        let shape = if axon {
            self.shape.iter().copied().map(rotate_world).collect()
        } else {
            self.shape.clone()
        };
        if axon {
            let open: &[usize] = match self.kind.as_str() {
                "TEE" => &[1, 5, 9],
                "ELBOW" => &[18, 37],
                "BEND" => &[0, 2],
                _ => &[1, 3],
            };
            extrude_open(&mut parts, &shape, &self.heights, TOP, open);
        } else if self.kind == "ELBOW" {
            let r = self.len / std::f64::consts::FRAC_PI_2;
            let sign = self.shape[0].1.signum() * -1.;
            let center = P(-r, sign * r);
            let (a, b) = if sign > 0. { (-90., 0.) } else { (0., 90.) };
            parts.push(Fill(shape, TOP));
            for rad in [r - self.width * 0.5, r + self.width * 0.5] {
                parts.push(Arc(center, rad, a, b))
            }
        } else {
            panel(
                &mut parts,
                shape,
                if self.kind == "DUCT" { 0xF0F7FA } else { TOP },
            )
        }
        let front = |q: P| {
            if axon {
                flat(rotate_world(q)) + Y * (self.height * 0.5)
            } else {
                q
            }
        };
        for &(a, b) in &self.seams {
            let u = (b - a).unit();
            let x = u.left() * 13.;
            let l = a - u * 7.;
            let r = b + u * 7.;
            let pts = vec![l - x, r - x, r + x, l + x];
            if axon {
                extrude_open(
                    &mut parts,
                    &pts.into_iter().map(rotate_world).collect(),
                    &[self.height + 16.; 4],
                    SIDE2,
                    &[0, 2],
                )
            } else {
                panel(&mut parts, pts, SIDE2)
            }
        }
        if self.flow {
            let x = self.len * 0.52;
            let k = self.width.min(400.) * 0.21;
            let arrow = vec![
                P(x - k, 0.6 * k),
                P(x + k, 0.),
                P(x - k, -0.6 * k),
                P(x - k * 0.45, 0.),
            ];
            parts.push(Fill(arrow.into_iter().map(front).collect(), 0x166C8B))
        }
        let name = format!(
            "{}_{}_{:.0}x{:.0}_{}",
            if axon { "ISO" } else { "PLAN" },
            self.kind,
            self.width,
            self.height,
            (self.len * 10.).round() as i64
        );
        let attrs = vec![
            ("SYSTEM".into(), self.system.clone()),
            ("TYPE".into(), self.kind.clone()),
            ("WIDTH_MM".into(), dim_text(self.width)),
            ("HEIGHT_MM".into(), dim_text(self.height)),
            ("LENGTH_MM".into(), dim_text(self.len)),
            ("Z_MM".into(), dim_text(self.at.2)),
        ];
        d.put(
            &self.id,
            "duct",
            "component",
            Symbol {
                colors: vec![],
                name,
                p,
                angle: if axon { 0. } else { self.angle },
                parts,
                attrs,
                mark: String::new(),
                text: p,
                height: 2.5 * d.scale,
            },
        );
    }
}
type Node = (String, i64, i64, i64);
fn key(system: &str, p: Point3) -> Node {
    let (x, y) = p.xy().key();
    (system.into(), x, y, (p.2 * 10000.).round() as i64)
}
fn local(at: Point3, v: P) -> Point3 {
    Point3(at.0 + v.0, at.1 + v.1, at.2)
}
fn compatible(a: End, b: End) -> bool {
    (a.width() - b.width()).abs() < EPS && (a.height() - b.height()).abs() < EPS
}

pub fn assemble(d: &mut Drawing, routes: &[&Route], axon: bool) -> Result<()> {
    let mut nodes = Map::<Node, (Point3, Vec<End>)>::new();
    let mut segments = vec![];
    for &r in routes.iter().filter(|r| r.kind == "duct") {
        for pair in r.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let delta = b.xy() - a.xy();
            let len = delta.len();
            if len < EPS {
                let p = if axon { iso(a) } else { a.xy() };
                let dz = b.2 - a.2;
                let half = P(r.width, r.height) * 0.5;
                let mut parts = vec![];
                if axon {
                    let dz0 = dz.min(0.);
                    let dz1 = dz.max(0.);
                    let y = Y * ((dz0 + dz1) * 0.5);
                    let mut raw = vec![];
                    extrude(&mut raw, &box2(-half, half), &[dz1 - dz0; 4], TOP);
                    parts = raw.iter().map(|e| e.map(1., y)).collect()
                } else {
                    box_part(&mut parts, -half, half, WHITE);
                    parts.push(Line(-half, half));
                    parts.push(Line(P(-half.0, half.1), P(half.0, -half.1)))
                }
                d.put(
                    &r.id,
                    "duct",
                    "component",
                    Symbol {
                        colors: vec![],
                        name: format!("{}_RISER", if axon { "ISO" } else { "PLAN" }),
                        p,
                        angle: 0.,
                        parts,
                        attrs: vec![
                            ("SYSTEM".into(), r.system.clone()),
                            ("LENGTH_MM".into(), dim_text(dz.abs())),
                        ],
                        mark: String::new(),
                        text: p,
                        height: 2.5 * d.scale,
                    },
                );
                continue;
            }
            if (a.2 - b.2).abs() > EPS {
                return err(
                    "DUCT_SLOPE",
                    "Для воздуховода задайте горизонтальный участок и вертикальный перепад",
                );
            }
            let u = delta.unit();
            let seg = segments.len();
            for (p, dir, last) in [(a, u, false), (b, -u, true)] {
                nodes
                    .entry(key(&r.system, p))
                    .or_insert_with(|| (p, vec![]))
                    .1
                    .push(End {
                        route: r,
                        seg,
                        last,
                        dir,
                        len,
                    })
            }
            segments.push((r, a, u, len));
        }
    }
    let mut trim = vec![[0., 0.]; segments.len()];
    let mut pieces = vec![];
    for (p, ends) in nodes.values() {
        let mut cut = |e: End, r: f64| trim[e.seg][e.last as usize] = r;
        match &ends[..] {
            &[a, b] if a.dir.dot(b.dir) < -0.99999 => {
                if compatible(a, b) {
                    continue;
                }
                let u = -a.dir;
                let l = (a.width() - b.width())
                    .abs()
                    .max((a.height() - b.height()).abs())
                    .max(180.)
                    .min(a.len.min(b.len) * 0.42);
                let (w, t) = (a.width() * 0.5, b.width() * 0.5);
                let mut part = Part::new(
                    a.route,
                    "REDUCER",
                    *p,
                    u.angle(),
                    vec![P(-l, -w), P(l, -t), P(l, t), P(-l, w)],
                );
                part.heights = vec![a.height(), b.height(), b.height(), a.height()];
                part.len = 2. * l;
                cut(a, l);
                cut(b, l);
                pieces.push(part)
            }
            &[a, b] if a.dir.dot(b.dir).abs() < 0.00001 && compatible(a, b) => {
                let u = -a.dir;
                let sign = u.cross(b.dir).signum();
                let w = a.width() * 0.5;
                let radius = (a.width() * 0.98).min(a.len.min(b.len) * 0.44);
                if radius <= w + 1. {
                    return err(
                        "FITTING_CLEARANCE",
                        format!("{} не хватает места для отвода", a.route.id),
                    );
                }
                let o = P(-radius, sign * radius);
                let curve = |r: f64, i: usize| o + P::polar(sign * (-90. + i as f64 * 5.)) * r;
                let ring = (0..=18)
                    .map(|i| curve(radius + w, i))
                    .chain((0..=18).rev().map(|i| curve(radius - w, i)))
                    .collect();
                let mut part = Part::new(a.route, "ELBOW", *p, u.angle(), ring);
                part.len = std::f64::consts::FRAC_PI_2 * radius;
                cut(a, radius);
                cut(b, radius);
                pieces.push(part)
            }
            &[a, b] => {
                if a.dir.dot(b.dir) > 0.9999 {
                    return err("DUCT_OVERLAP", "Совпали направления двух ветвей");
                }
                // A mitred bend for a non-orthogonal route.
                let r = (a.width().max(b.width()) * 0.72).min(a.len.min(b.len) * 0.4);
                let (x, y) = (a.dir * r, b.dir * r);
                let (w, t) = (
                    a.dir.left() * (a.width() * 0.5),
                    b.dir.left() * (b.width() * 0.5),
                );
                let shape = vec![x - w, x + w, y - t, y + t];
                let mut part = Part::new(a.route, "BEND", *p, 0., shape);
                part.len = 2. * r;
                cut(a, r);
                cut(b, r);
                pieces.push(part)
            }
            [_, _, _] => {
                let mut order = None;
                for i in 0..3 {
                    let (a, b, c) = (ends[i], ends[(i + 1) % 3], ends[(i + 2) % 3]);
                    if a.dir.dot(b.dir) < -0.99999 && a.dir.dot(c.dir).abs() < 1e-5 {
                        order = Some((a, b, c));
                        break;
                    }
                }
                let Some((a, b, c)) = order else {
                    return err("JUNCTION", "Тройник требует перпендикулярную ветвь");
                };
                let mut u = -a.dir;
                if u.cross(c.dir) < 0. {
                    u = -u
                }
                let (w, v) = (a.width() * 0.5, c.width() * 0.5);
                if !compatible(a, b) {
                    return err("JUNCTION", "Разместите переход рядом с тройником");
                }
                let l = v + 135.;
                let r = w + 145.;
                if l >= a.len.min(b.len) * 0.55 || r >= c.len * 0.62 {
                    return err("FITTING_CLEARANCE", "Не хватает места для тройника");
                }
                let ring = vec![
                    P(-l, -w),
                    P(l, -w),
                    P(l, w),
                    P(v + 68., w),
                    P(v, w + 68.),
                    P(v, r),
                    P(-v, r),
                    P(-v, w + 68.),
                    P(-v - 68., w),
                    P(-l, w),
                ];
                let mut part = Part::new(a.route, "TEE", *p, u.angle(), ring);
                part.len = 2. * l;
                for i in 4..=7 {
                    part.heights[i] = c.height()
                }
                cut(a, l);
                cut(b, l);
                cut(c, r);
                pieces.push(part)
            }
            _ if ends.len() > 3 => {
                return err("JUNCTION", "Разнесите узлы, максимум три присоединения");
            }
            _ => (),
        }
    }
    // Straight sections use standard repeated modules, plus a closure piece.
    for ((r, p, u, l), [first, last]) in segments.into_iter().zip(trim) {
        let run = l - first - last;
        if run < 1. {
            return err(
                "FITTING_CLEARANCE",
                format!("{} слишком короткий участок", r.id),
            );
        }
        let count = (run / 1500.).ceil() as usize;
        if count > 128 {
            return err("LIMIT", "Слишком длинная трасса");
        }
        let length = run / count as f64;
        let w = r.width * 0.5;
        for i in 0..count {
            let origin = local(p, u * (first + i as f64 * length));
            let mut part = Part::new(r, "DUCT", origin, u.angle(), box2(P(0., -w), P(length, w)));
            part.len = length;
            part.flow = length > 680. && i == count / 2;
            part.seams.push((P(20., -w), P(20., w)));
            if i + 1 == count {
                part.seams.push((P(length - 20., -w), P(length - 20., w)))
            }
            pieces.push(part)
        }
    }
    if pieces.len() > 600 {
        return err("LIMIT", "Больше 600 элементов сети");
    }
    if axon {
        let depth = |a: &Part| {
            let mut average = O;
            for x in &a.shape {
                average = average + rotate(*x, a.angle)
            }
            let center = a.at.xy() + average * (1. / a.shape.len() as f64);
            center.0 + center.1 - a.at.2
        };
        pieces.sort_by(|a, b| depth(b).total_cmp(&depth(a)))
    }
    for piece in pieces {
        piece.put(d, axon)
    }
    Ok(())
}
