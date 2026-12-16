//! Schematic plan and axonometric pipe blocks. The physical gradient
//! and 3D length stay on each insert, independent of the drawing projection.
use crate::{drawing::*, geom::*, services::*};
use Entity::*;
const WALL: u32 = 0xF9E8D8;
const SOCKET: u32 = 0xE2B391;
fn band(parts: &mut Vec<Entity>, a: P, b: P, c: u32) {
    let ring = Bounds { lo: a, hi: b }.ring();
    parts.push(Fill(ring.clone(), c));
    parts.push(Poly(ring, true))
}
fn component(
    d: &mut Drawing,
    r: &Route,
    iso: bool,
    kind: &str,
    p: P,
    a: f64,
    len: f64,
    z: f64,
    parts: Vec<Entity>,
) {
    let mut attrs = vec![
        ("SYSTEM".into(), r.system.clone()),
        ("TYPE".into(), kind.into()),
        ("DN_MM".into(), dim_text(r.width)),
        ("LENGTH_MM".into(), dim_text(len)),
        ("Z_MM".into(), dim_text(z)),
    ];
    if let Some(i) = r.slope {
        attrs.push(("SLOPE".into(), format!("{i}")))
    }
    d.put(
        &r.id,
        "pipe",
        "component",
        Symbol {
            colors: vec![],
            name: format!(
                "{}_{}_{:.0}",
                if iso { "ISO" } else { "PLAN" },
                kind,
                r.width
            ),
            p,
            angle: a,
            parts,
            attrs,
            mark: String::new(),
            text: p,
            height: 2.5 * d.scale,
        },
    );
}
fn bend(r: f64, turn: f64) -> Vec<Entity> {
    let s = turn.signum();
    let radius = r / (turn * 0.5).to_radians().tan().abs();
    let center = P(-r, s * radius);
    let a = -90. * s;
    let arc = |k: f64| -> Vec<P> {
        (0..=24)
            .map(|i| center + P::polar(a + turn * i as f64 / 24.) * k)
            .collect()
    };
    let w = r * 0.25;
    let ring: Vec<_> = arc(radius + w)
        .into_iter()
        .chain(arc(radius - w).into_iter().rev())
        .collect();
    let mut parts = vec![Fill(ring, WALL)];
    for k in [radius - w, radius + w] {
        let (a, b) = if s > 0. { (a, a + turn) } else { (a + turn, a) };
        parts.push(Arc(center, k, a, b))
    }
    parts
}
pub fn draw(d: &mut Drawing, r: &Route, iso: bool) {
    draw_with_fixtures(d, r, iso, cfg!(feature = "share"), None);
}

pub(crate) fn draw_with_fixtures(
    d: &mut Drawing,
    r: &Route,
    iso: bool,
    schematic: bool,
    rims: Option<&drain::Rims>,
) -> Option<P> {
    let proj = |p: Point3| if iso { crate::hvac::iso(p) } else { p.xy() };
    let rim = |p: P| rims.and_then(|items| items.get(&p.key()));
    let single = schematic && drain::sanitary(&r.system);
    let flow = if single && !iso {
        // One small open arrow on the longest descending run in plan.
        r.points
            .windows(2)
            .enumerate()
            .filter(|(_, p)| p[0].2 > p[1].2 + EPS)
            .max_by(|(_, p), (_, q)| {
                (p[1].xy() - p[0].xy())
                    .len()
                    .total_cmp(&(q[1].xy() - q[0].xy()).len())
            })
            .map(|(i, _)| i)
    } else {
        None
    };
    let w = r.width * 0.5;
    let mut anchor = None;
    let mut longest = 0.;
    let mut cuts = vec![0.; r.points.len()];
    let mut fittings = vec![];
    for (i, p) in r.points.windows(3).enumerate() {
        let (a, b, c) = (proj(p[0]), proj(p[1]), proj(p[2]));
        let (u, v) = (b - a, c - b);
        if u.len() < w * 6. || v.len() < w * 6. {
            continue;
        }
        let angle = (v.angle() - u.angle() + 180.).rem_euclid(360.) - 180.;
        if !(5.0..=133.).contains(&angle.abs()) {
            continue;
        }
        if single && rim(b).is_some() {
            continue;
        }
        let cut = if single {
            // Two adjacent chamfers must leave a positive straight length.
            (w * 4.).min(u.len() * 0.45).min(v.len() * 0.45)
        } else {
            w * 4.
        };
        cuts[i + 1] = cut;
        fittings.push((b, u.angle(), angle, p[1].2, cut))
    }
    for (i, pair) in r.points.windows(2).enumerate() {
        let (a, b) = (proj(pair[0]), proj(pair[1]));
        let delta = b - a;
        let z = pair[0].2;
        let length = libm::hypot((pair[0].xy() - pair[1].xy()).len(), z - pair[1].2);
        if delta.len() < EPS {
            component(
                d,
                r,
                iso,
                "STACK",
                a,
                0.,
                length,
                z,
                if !single {
                    vec![Circle(O, w * 1.5), Circle(O, w), Line(P(-w, -w), P(w, w))]
                } else if rim(a).is_some() {
                    vec![] // The coincident riser already draws the circle.
                } else {
                    vec![Circle(O, w * 1.5)]
                },
            );
            continue;
        }
        let start = a + delta.unit() * cuts[i];
        let l = delta.len() - cuts[i] - cuts[i + 1];
        let mut parts = vec![];
        if single {
            let unit = delta.unit();
            let lo = rim(a).map_or(0., |r| r.offset(unit));
            let hi = l - rim(b).map_or(0., |r| r.offset(-unit));
            if hi - lo > EPS {
                parts.push(Line(X * lo, X * hi));
                if hi - lo > longest {
                    longest = hi - lo;
                    anchor = Some(start + unit * (lo + longest * 0.36));
                }
                if flow == Some(i) && hi - lo >= d.scale * 5. {
                    let size = d.scale * 1.8;
                    let tip = lo + 0.64 * (hi - lo);
                    parts.push(Poly(
                        vec![
                            P(tip - size, size / 2.),
                            P(tip, 0.),
                            P(tip - size, -size / 2.),
                        ],
                        false,
                    ));
                }
            }
        } else {
            band(&mut parts, P(0., -w), P(l, w), WALL);
            if l > 3. * w {
                for x in [0., l - w * 0.7] {
                    band(
                        &mut parts,
                        P(x, -1.23 * w),
                        P(x + 0.7 * w, 1.23 * w),
                        SOCKET,
                    )
                }
            }
            if l > w * 11. {
                let x = l * 0.62;
                parts.push(Fill(
                    vec![
                        P(x - w * 2., w * 0.73),
                        P(x + w * 1.5, 0.),
                        P(x - w * 2., -w * 0.73),
                    ],
                    0xA14D23,
                ));
            }
        }
        component(
            d,
            r,
            iso,
            if (pair[0].xy() - pair[1].xy()).len() < EPS {
                "STACK"
            } else {
                "PIPE"
            },
            start,
            delta.angle(),
            length,
            z,
            parts,
        )
    }
    for (p, a, turn, z, cut) in fittings {
        let parts = if single {
            vec![Line(-X * cut, P::polar(turn) * cut)]
        } else {
            bend(cut, turn)
        };
        component(d, r, iso, "PIPE_BEND", p, a, 0., z, parts)
    }
    anchor
}
