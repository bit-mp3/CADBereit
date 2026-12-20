//! Planar regions. Outer rings run counterclockwise, holes clockwise.
//! Overlay coordinates use a fixed grid of 1/10000 mm.
use crate::{Result, err};
use i_overlay::{
    core::{
        fill_rule::FillRule,
        overlay::{Overlay, ShapeType},
        overlay_rule::OverlayRule,
    },
    i_float::int::point::IntPoint,
};
use serde::{Deserialize, Serialize};
use std::ops::{Add, Mul, Neg, Sub};
pub const EPS: f64 = 0.00005;
const Q: f64 = 10000.;
#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct P(pub f64, pub f64);
// For minimum-size validation only. Subtracting two translated coordinates
// can put an exact 0.001 mm span just below its limit. Keep the actual
// geometry and any lengths used for rendering or reporting untouched.
pub(crate) fn checked_span(a: P, b: P) -> f64 {
    let d = (b - a).len();
    let magnitude = a.0.abs().max(b.0.abs()).max(a.1.abs()).max(b.1.abs());
    if d < 0.001 && 0.001 - d <= 2.0 * f64::EPSILON * magnitude.min(1e8) {
        0.001
    } else {
        d
    }
}

impl Add for P {
    type Output = P;
    fn add(self, p: P) -> P {
        P(self.0 + p.0, self.1 + p.1)
    }
}
impl Sub for P {
    type Output = P;
    fn sub(self, p: P) -> P {
        P(self.0 - p.0, self.1 - p.1)
    }
}
impl Mul<f64> for P {
    type Output = P;
    fn mul(self, v: f64) -> P {
        P(self.0 * v, self.1 * v)
    }
}
impl Neg for P {
    type Output = P;
    fn neg(self) -> P {
        self * -1.
    }
}
impl P {
    pub fn dot(self, p: P) -> f64 {
        self.0 * p.0 + self.1 * p.1
    }
    pub fn cross(self, p: P) -> f64 {
        self.0 * p.1 - self.1 * p.0
    }
    pub fn len(self) -> f64 {
        libm::hypot(self.0, self.1)
    }
    pub fn unit(self) -> P {
        let l = self.len();
        P(self.0 / l, self.1 / l)
    }
    pub fn left(self) -> P {
        P(-self.1, self.0)
    }
    pub fn angle(self) -> f64 {
        libm::atan2(self.1, self.0).to_degrees()
    }
    pub fn polar(deg: f64) -> P {
        // Preserve the complete input precision, with the same trigonometry
        // on Windows, Linux and WebAssembly.
        let (s, c) = libm::sincos(deg.to_radians());
        P(c, s)
    }
    pub fn key(self) -> (i64, i64) {
        ((self.0 * Q).round() as i64, (self.1 * Q).round() as i64)
    }
}
pub const X: P = P(1., 0.);
pub const Y: P = P(0., 1.);
pub const O: P = P(0., 0.);
pub type Ring = Vec<P>;
pub type Shape = Vec<Ring>;
pub type Region = Vec<Shape>;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Bounds {
    pub lo: P,
    pub hi: P,
}
impl Default for Bounds {
    fn default() -> Self {
        Self {
            lo: P(1e30, 1e30),
            hi: P(-1e30, -1e30),
        }
    }
}
impl Bounds {
    pub fn add(&mut self, p: P) {
        self.lo = P(self.lo.0.min(p.0), self.lo.1.min(p.1));
        self.hi = P(self.hi.0.max(p.0), self.hi.1.max(p.1));
    }
    pub fn pad(self, d: f64) -> Self {
        Self {
            lo: self.lo - P(d, d),
            hi: self.hi + P(d, d),
        }
    }
    pub fn center(self) -> P {
        (self.lo + self.hi) * 0.5
    }
    pub fn size(self) -> P {
        self.hi - self.lo
    }
    pub fn intersects(self, b: Self) -> bool {
        self.lo.0 < b.hi.0 && b.lo.0 < self.hi.0 && self.lo.1 < b.hi.1 && b.lo.1 < self.hi.1
    }
    pub fn ring(self) -> Ring {
        vec![
            self.lo,
            P(self.hi.0, self.lo.1),
            self.hi,
            P(self.lo.0, self.hi.1),
        ]
    }
    pub fn contains(self, p: P) -> bool {
        p.0 >= self.lo.0 && p.0 <= self.hi.0 && p.1 >= self.lo.1 && p.1 <= self.hi.1
    }
}
pub fn bounds(r: &Region) -> Bounds {
    let mut b = Bounds::default();
    for &p in r.iter().flatten().flatten() {
        b.add(p)
    }
    b
}
pub fn rect(a: P, b: P) -> Region {
    vec![vec![Bounds { lo: a, hi: b }.ring()]]
}
pub fn band(a: P, b: P, n: P) -> Region {
    let mut r = vec![a, b, b + n, a + n];
    if signed(&r) < 0. {
        r.reverse()
    }
    vec![vec![r]]
}
pub fn edges(p: &[P]) -> impl Iterator<Item = (P, P)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}
pub fn signed(p: &[P]) -> f64 {
    edges(p)
        .map(|(a, b)| (a - p[0]).cross(b - p[0]))
        .sum::<f64>()
        * 0.5
}
pub fn area(r: &Region) -> f64 {
    r.iter().flatten().map(|p| signed(p)).sum()
}
pub fn polygon(mut p: Ring) -> Result<Region> {
    if p.first() == p.last() {
        p.pop();
    }
    if p.len() < 3 || p.len() > 512 {
        return err("CONTOUR", "Допустимо от 3 до 512 вершин");
    }
    for (i, (a, b)) in edges(&p).enumerate() {
        if (b - a).len() < 0.001 {
            return err("CONTOUR", "Нулевая сторона");
        }
        for (j, (c, d)) in edges(&p).enumerate().skip(i + 2) {
            if i == 0 && j == p.len() - 1 {
                continue;
            }
            let side = |u: P, v: P, w: P| (v - u).cross(w - u);
            let overlap =
                |a: f64, b: f64, c: f64, d: f64| a.min(b) <= c.max(d) && c.min(d) <= a.max(b);
            if side(a, b, c) * side(a, b, d) <= 0.
                && side(c, d, a) * side(c, d, b) <= 0.
                && overlap(a.0, b.0, c.0, d.0)
                && overlap(a.1, b.1, c.1, d.1)
            {
                return err(
                    "SELF_INTERSECTION",
                    format!("Пересеклись стороны {} и {}", i + 1, j + 1),
                );
            }
        }
    }
    if signed(&p).abs() < EPS {
        return err("CONTOUR", "Вырожденный контур");
    }
    if signed(&p) < 0. {
        p.reverse()
    }
    Ok(vec![vec![p]])
}
fn combine(a: &Region, b: &Region, rule: OverlayRule) -> Region {
    let mut op = Overlay::<i64>::new((a.len() + b.len()) * 4);
    for (r, kind) in [(a, ShapeType::Subject), (b, ShapeType::Clip)] {
        for ring in r.iter().flatten() {
            op.add_path_iter(
                ring.iter().map(|p| {
                    let (x, y) = p.key();
                    IntPoint { x, y }
                }),
                kind,
            );
        }
    }
    op.overlay(rule, FillRule::NonZero)
        .into_iter()
        .map(|s| {
            s.into_iter()
                .map(|r| {
                    r.into_iter()
                        .map(|p| P(p.x as f64 / Q, p.y as f64 / Q))
                        .collect()
                })
                .collect()
        })
        .collect()
}
pub fn union(a: &Region) -> Region {
    combine(a, &vec![], OverlayRule::Union)
}
pub fn minus(a: &Region, b: &Region) -> Region {
    if b.is_empty() {
        a.clone()
    } else {
        combine(a, b, OverlayRule::Difference)
    }
}
pub fn intersect(a: &Region, b: &Region) -> Region {
    combine(a, b, OverlayRule::Intersect)
}
/// Even/odd crossing. An edge on the plane belongs to the positive half-space.
pub fn slice(region: &Region, origin: P, u: P) -> Vec<[f64; 2]> {
    // Canonical direction fixes half-open boundary ownership when the
    // viewer reverses direction. For orthogonal cuts choose +X or -Y.
    if u.0 < 0. || (u.0 == 0. && u.1 > 0.) {
        return slice(region, origin, -u)
            .into_iter()
            .rev()
            .map(|[a, b]| [-b, -a])
            .collect();
    }
    let mut hits = vec![];
    for ring in region.iter().flatten() {
        for (a, b) in edges(ring) {
            let h = |p: P| {
                let z = u.cross(p - origin);
                if z.abs() < EPS { 0. } else { z }
            };
            let (s, t) = (h(a), h(b));
            if (s > 0.) != (t > 0.) {
                hits.push(((a - origin) + (b - a) * (s / (s - t))).dot(u))
            }
        }
    }
    hits.sort_by(f64::total_cmp);
    hits.chunks_exact(2)
        .filter(|p| p[1] - p[0] > EPS)
        .map(|p| [p[0], p[1]])
        .collect()
}
pub fn inside(r: &Region, p: P) -> bool {
    slice(r, p, X).iter().any(|[a, b]| *a <= 0. && *b > 0.)
}
pub fn sorted(mut v: Vec<f64>) -> Vec<f64> {
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < EPS);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ring_and_door() {
        let original = minus(
            &rect(P(-200., -200.), P(6200., 4200.)),
            &rect(O, P(6000., 4000.)),
        );
        assert_eq!(original[0].len(), 2);
        let r = minus(&original, &rect(P(1000., -200.), P(1900., 0.)));
        assert_eq!(area(&r), 3980000.);
        assert_eq!(slice(&r, P(1450., 0.), Y), vec![[4000., 4200.]]);
        assert_eq!(
            slice(&r, P(1950., 0.), -Y),
            vec![[-4200., -4000.], [0., 200.]]
        );
        assert!(polygon(vec![O, P(1., 1.), X, Y]).is_err());
    }
    #[test]
    fn joint() {
        let mut r = rect(O, P(8., 2.));
        r.extend(rect(P(3., 1.), P(5., 7.)));
        assert_eq!(area(&union(&r)), 26.);
        assert!(inside(&union(&r), P(4., 2.)));
    }
}
