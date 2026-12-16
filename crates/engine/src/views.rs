//! Orthographic views. All coordinates remain in model millimetres.
use crate::{Result, err, geom::*, model::*};
use serde::Serialize;
use std::collections::BTreeMap as Map;
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Interval {
    pub id: String,
    pub kind: String,
    pub span: [f64; 2],
    pub z: [f64; 2],
}
#[derive(Clone, Debug, Serialize, PartialEq, Default)]
pub struct Geometry {
    pub cut: Map<String, Region>,
    pub sources: Map<String, Vec<Vec<String>>>,
    pub cut_intervals: Vec<Interval>,
    pub projection: Map<String, Region>,
    pub overhead: Map<String, Region>,
    pub openings: Vec<String>,
    pub mode: String,
}
impl Geometry {
    pub fn all(&self) -> Region {
        union(&self.cut.values().flatten().cloned().collect())
    }
    pub fn bounds(&self) -> Bounds {
        let mut b = Bounds::default();
        for r in self
            .cut
            .values()
            .chain(self.projection.values())
            .chain(self.overhead.values())
        {
            if !r.is_empty() {
                let bb = bounds(r);
                b.add(bb.lo);
                b.add(bb.hi)
            }
        }
        b
    }
}
pub fn derive(m: &Model, v: &View) -> Result<Geometry> {
    if matches!(v.kind.as_str(), "axonometry" | "schedule" | "detail") {
        return Ok(Geometry {
            mode: v.kind.clone(),
            ..Default::default()
        });
    }
    let plan = v.kind == "plan";
    let mut g = Geometry {
        mode: if !plan && v.depth == 0. {
            "cut_only"
        } else {
            "visible"
        }
        .into(),
        ..Default::default()
    };
    let mut raw = Map::<String, Map<String, Region>>::new();
    for s in &m.solids {
        crate::budget::spend(8)?;
        if s.id.starts_with('_') {
            continue;
        }
        let mut cut = vec![];
        if plan {
            if s.active(v.z) {
                cut = s.region.clone()
            }
            if v.has("above", "all") && s.z0 > v.z {
                g.overhead
                    .entry(s.id.clone())
                    .or_default()
                    .extend(s.region.clone())
            }
        } else {
            for [l, h] in slice(&s.region, v.origin, v.u) {
                cut.extend(rect(P(l, s.z0), P(h, s.z1)));
                g.cut_intervals.push(Interval {
                    id: s.id.clone(),
                    kind: s.kind.clone(),
                    span: [l, h],
                    z: [s.z0, s.z1],
                });
            }
        }
        if !cut.is_empty() {
            g.cut.entry(s.kind.clone()).or_default().extend(cut.clone());
            raw.entry(s.kind.clone())
                .or_default()
                .entry(s.id.clone())
                .or_default()
                .extend(cut);
        }
    }
    // A remote opening may split a host into horizontal strata even where
    // this particular cut is continuous. Report only maximal intervals.
    g.cut_intervals.sort_by(|a, b| {
        a.id.cmp(&b.id)
            .then(a.span[0].total_cmp(&b.span[0]))
            .then(a.span[1].total_cmp(&b.span[1]))
            .then(a.z[0].total_cmp(&b.z[0]))
    });
    g.cut_intervals.dedup_by(|b, a| {
        if a.id == b.id && a.span == b.span && (a.z[1] - b.z[0]).abs() < EPS {
            a.z[1] = b.z[1];
            true
        } else {
            false
        }
    });
    for r in g.cut.values_mut().chain(g.overhead.values_mut()) {
        *r = union(r)
    }
    for (kind, region) in &g.cut {
        for piece in region {
            let part = vec![piece.clone()];
            let clip = bounds(&part);
            let mut ids = vec![];
            crate::budget::spend(raw[kind].len())?;
            for (id, r) in &raw[kind] {
                if clip.intersects(bounds(r)) && area(&intersect(r, &part)) > 0. {
                    ids.push(id.clone())
                }
            }
            if ids.iter().map(|s| s.len() + 4).sum::<usize>() > 15000 {
                return err("LIMIT", "Превышен размер DXF XDATA. Разделите модель");
            }
            g.sources.entry(kind.clone()).or_default().push(ids)
        }
    }
    for o in m.openings.values() {
        if !o.id.starts_with('_')
            && if plan {
                o.active(v.z)
            } else {
                !slice(&o.region(), v.origin, v.u).is_empty()
            }
        {
            g.openings.push(o.id.clone())
        }
    }
    let all = g.all();
    if plan {
        let mut below: Vec<_> = m
            .solids
            .iter()
            .filter(|s| s.z1 <= v.z && !s.id.starts_with('_'))
            .collect();
        below.sort_by(|a, b| b.z1.total_cmp(&a.z1));
        let mut covered = all;
        for s in below {
            crate::budget::spend(1 + covered.len())?;
            let visible = minus(&s.region, &covered);
            if !visible.is_empty() {
                covered.extend(visible.clone());
                covered = union(&covered);
                g.projection
                    .entry(s.id.clone())
                    .or_default()
                    .extend(visible)
            }
        }
    } else if v.depth > 0. {
        g.projection = project(m, v, &all)?;
    }
    Ok(g)
}

// A vertical face spans [x0,x1] on screen. Its depth is linear in x.
// Subdivide at every endpoint and depth crossing, then sweep Z front to back.
#[derive(Clone)]
struct Face {
    key: String,
    x0: f64,
    x1: f64,
    z0: f64,
    z1: f64,
    k: f64,
    b: f64,
}
impl Face {
    fn depth(&self, x: f64) -> f64 {
        self.k * x + self.b
    }
    fn new(v: &View, id: &str, a: P, b: P, z0: f64, z1: f64) -> Option<Self> {
        let local = |p: P| P((p - v.origin).dot(v.u), (p - v.origin).dot(v.u.left()));
        let (a, b) = (local(a), local(b));
        if (b.0 - a.0).abs() < EPS {
            return None;
        }
        let k = (b.1 - a.1) / (b.0 - a.0);
        let c = a.1 - k * a.0;
        let (mut l, mut r) = (a.0.min(b.0), a.0.max(b.0));
        if k.abs() > 1e-12 {
            let (x, y) = (-c / k, (v.depth - c) / k);
            l = l.max(x.min(y));
            r = r.min(x.max(y));
        } else if !(0.0..=v.depth).contains(&c) {
            return None;
        }
        if r - l < EPS {
            return None;
        }
        Some(Self {
            key: format!("{id}@{:.8}/{:.4}", k + 0., c + 0.),
            x0: l,
            x1: r,
            z0,
            z1,
            k,
            b: c,
        })
    }
}
fn project(m: &Model, v: &View, cut: &Region) -> Result<Map<String, Region>> {
    let mut faces = vec![];
    for s in &m.solids {
        if s.id.starts_with('_') {
            continue;
        }
        for ring in s.region.iter().flatten() {
            for (a, b) in edges(ring) {
                if let Some(f) = Face::new(v, &s.id, a, b, s.z0, s.z1) {
                    faces.push(f)
                }
            }
        }
    }
    for o in m.openings.values() {
        if !o.id.starts_with('_')
            && let Some(f) = Face::new(v, &o.id, o.a + o.n * 0.5, o.b + o.n * 0.5, o.z0, o.z1)
        {
            faces.push(f)
        }
    }
    if faces.len() > 1500 {
        return err("LIMIT", "Больше 1500 граней проекции");
    }
    let mut xs: Vec<f64> = faces.iter().flat_map(|f| [f.x0, f.x1]).collect();
    for (i, a) in faces.iter().enumerate() {
        for b in &faces[..i] {
            if a.z0 >= b.z1 || b.z0 >= a.z1 || (a.k - b.k).abs() < 1e-12 {
                continue;
            }
            let x = (b.b - a.b) / (a.k - b.k);
            if x > a.x0.max(b.x0) && x < a.x1.min(b.x1) {
                xs.push(x)
            }
            if xs.len() > 8192 {
                return err("LIMIT", "Слишком сложная проекция");
            }
        }
    }
    let mut patches = Map::<String, Region>::new();
    let mut budget = 0;
    for pair in sorted(xs).windows(2) {
        crate::budget::spend(faces.len())?;
        let x = (pair[0] + pair[1]) * 0.5;
        let mut active: Vec<_> = faces.iter().filter(|f| x >= f.x0 && x < f.x1).collect();
        active.sort_by(|a, b| a.depth(x).total_cmp(&b.depth(x)));
        let zs = sorted(active.iter().flat_map(|f| [f.z0, f.z1]).collect());
        budget += zs.len() * active.len();
        if budget > 4_000_000 {
            return err("LIMIT", "Слишком много наложений");
        }
        for z in zs.windows(2) {
            if let Some(f) = active.iter().find(|f| f.z0 <= z[0] && z[0] < f.z1) {
                patches
                    .entry(f.key.clone())
                    .or_default()
                    .extend(rect(P(pair[0], z[0]), P(pair[1], z[1])));
            }
        }
    }
    let mut out = Map::<String, Region>::new();
    for (key, r) in patches {
        let visible = minus(&union(&r), cut);
        if !visible.is_empty() {
            out.entry(key.split('@').next().unwrap().into())
                .or_default()
                .extend(visible)
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Program;
    #[test]
    fn sections() {
        let p=Program::default().apply(include_str!("../../../examples/room.ap")).unwrap().apply("d=section(x=1450,look=\"west\")\ne=section(x=1450,look=\"east\")\nf=section(y=1000,look=\"north\")").unwrap();
        for w in [6000, 7200] {
            let m = Model::build(&p.apply(&format!("set W={w}")).unwrap()).unwrap();
            let view = |id: &str| derive(&m, &m.views[id]).unwrap();
            for id in ["a1", "b1"] {
                let g = view(id);
                assert_eq!(
                    slice(&g.cut["wall"], P(4100., 0.), Y),
                    if (w == 6000) == (id == "a1") {
                        vec![[0., 900.], [2400., 3000.]]
                    } else {
                        vec![[0., 3000.]]
                    }
                );
                assert_eq!(g.openings.len(), usize::from((w == 6000) == (id == "a1")));
                assert_eq!(
                    g.cut_intervals
                        .iter()
                        .filter(|x| x.id == "walls.north")
                        .count(),
                    1 + g.openings.len()
                );
            }
            assert_eq!(
                slice(&view("d").cut["wall"], P(-100., 0.), Y),
                vec![[2100., 3000.]]
            );
            assert_eq!(
                slice(&view("e").cut["wall"], P(100., 0.), Y),
                vec![[2100., 3000.]]
            );
            assert!(view("f").projection.contains_key("win1"));
            assert_eq!(view("p1").openings.len(), 2);
        }
    }
}
