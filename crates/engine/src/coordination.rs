//! Coordination checks for vertical architectural faces.
//! Route crossings flag centre-lines only. They are never automatic openings.
use crate::{Result, budget, geom::*, model::Model, services::Point3};
use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Clash {
    pub system: String,
    pub device: String,
    pub obstacle: String,
    pub overlap_mm2: f64,
    pub z_mm: [f64; 2],
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Crossing {
    pub system: String,
    pub route: String,
    pub wall: String,
    pub xyz_mm: Point3,
    pub profile_mm: [f64; 2],
    pub round: bool,
    pub path_in_wall_mm: f64,
}
impl Model {
    pub fn coordinate(&mut self) -> Result<()> {
        for dev in self
            .services
            .devices
            .values()
            .filter(|v| !v.id.starts_with('_'))
        {
            let block = &self.services.blocks[&dev.block];
            if block.size.2 <= 0. || block.symbol == "external" {
                continue;
            }
            let xy = dev.at.xy();
            let u = P::polar(dev.rotation);
            let n = u.left();
            let half = block.size.xy() * 0.5;
            let points = Bounds {
                lo: -half,
                hi: half,
            }
            .ring()
            .into_iter()
            .map(|p| xy + u * p.0 + n * p.1)
            .collect();
            let outline = vec![vec![points]];
            let bb = bounds(&outline);
            let ht = block.size.2 * 0.5;
            for obj in self
                .solids
                .iter()
                .filter(|s| matches!(s.kind.as_str(), "wall" | "column"))
            {
                budget::spend(1)?;
                let low = (dev.at.2 - ht).max(obj.z0);
                let high = (dev.at.2 + ht).min(obj.z1);
                if low >= high - EPS || !bb.intersects(bounds(&obj.region)) {
                    continue;
                }
                let area = area(&intersect(&outline, &obj.region));
                if area > 0.01 {
                    self.clashes.push(Clash {
                        system: dev.system.clone(),
                        device: dev.id.clone(),
                        obstacle: obj.id.clone(),
                        overlap_mm2: area,
                        z_mm: [low, high],
                    })
                }
            }
        }
        for r in self
            .services
            .routes
            .values()
            .filter(|v| !v.id.starts_with('_'))
        {
            for pair in r.points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let delta = b.xy() - a.xy();
                let len = delta.len();
                let dz = b.2 - a.2;
                if len < EPS {
                    continue;
                }
                let mut bb = Bounds::default();
                bb.add(a.xy());
                bb.add(b.xy());
                let bb = bb.pad(EPS);
                for obj in self.solids.iter().filter(|s| s.kind == "wall") {
                    budget::spend(1)?;
                    if a.2.min(b.2) >= obj.z1
                        || a.2.max(b.2) < obj.z0
                        || !bb.intersects(bounds(&obj.region))
                    {
                        continue;
                    }
                    for [first, last] in slice(&obj.region, a.xy(), delta.unit()) {
                        let mut start = (first / len).max(0.);
                        let mut end = (last / len).min(1.);
                        if dz.abs() >= EPS {
                            let lo = (obj.z0 - a.2) / dz;
                            let hi = (obj.z1 - a.2) / dz;
                            start = start.max(lo.min(hi));
                            end = end.min(hi.max(lo));
                        }
                        if (end - start) * len < EPS {
                            continue;
                        }
                        let t = (start + end) * 0.5;
                        let p = a.xy() + delta * t;
                        self.crossings.push(Crossing {
                            system: r.system.clone(),
                            route: r.id.clone(),
                            wall: obj.id.clone(),
                            xyz_mm: Point3(p.0, p.1, a.2 + dz * t),
                            profile_mm: [r.width, r.height],
                            round: r.round,
                            path_in_wall_mm: (end - start) * libm::hypot(len, dz),
                        });
                    }
                }
            }
        }
        Ok(())
    }
}
