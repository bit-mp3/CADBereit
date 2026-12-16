//! Project the outer rim once. The pipe and the leaders terminate on the
//! same outline, including rotated grates and the projected riser ellipse.
use super::*;

pub(crate) fn sanitary(system: &str) -> bool {
    matches!(system, "К1" | "K1" | "к1" | "k1")
}

pub(crate) struct Rim {
    outline: Entity,
    pub bounds: Bounds,
}

impl Rim {
    /// Distance to the rim from its centre along a unit vector.
    pub fn offset(&self, dir: P) -> f64 {
        match &self.outline {
            Circle(_, r) => *r,
            Poly(points, _) => {
                for (a, b) in edges(points) {
                    let edge = b - a;
                    let det = dir.cross(edge);
                    if det.abs() > EPS {
                        let f = a.cross(dir) / det;
                        let t = a.cross(edge) / det;
                        if (-EPS..=1. + EPS).contains(&f) && t > 0. {
                            return t;
                        }
                    }
                }
                0.
            }
            _ => 0.,
        }
    }
}

pub(crate) type Rims = Map<(i64, i64), Rim>;

pub(super) fn fixtures<'a>(
    services: &'a Services,
    systems: impl Fn(&str) -> bool,
    iso: bool,
) -> Map<&'a str, Rims> {
    let mut groups = Map::new();
    for device in services.devices.values() {
        let system = device.system.as_str();
        let block = &services.blocks[&device.block];
        if !sanitary(system)
            || !systems(system)
            || device.id.starts_with('_')
            || !matches!(block.symbol.as_str(), "drain" | "riser")
        {
            continue;
        }
        let mut outline = transformed(&block.parts[0], O, device.rotation);
        let center = if iso {
            outline = projected(&outline, |p| crate::hvac::iso(Point3(p.0, p.1, 0.)));
            crate::hvac::iso(device.at)
        } else {
            device.at.xy()
        };
        let bounds = transformed(&outline, center, 0.).bounds();
        groups
            .entry(system)
            .or_insert_with(Rims::new)
            .insert(center.key(), Rim { outline, bounds });
    }
    groups
}

/// Keep any user-supplied primitives after the built-in symbol.
pub(super) fn fixture_parts(block: &BlockDef) -> Vec<Entity> {
    let mut parts = vec![block.parts[0].clone()];
    match block.symbol.as_str() {
        "drain" => {
            let x = block.size.0 * 0.5;
            let y = block.size.1 * 0.5;
            for f in [-0.6, -0.2, 0.2, 0.6] {
                parts.push(Line(P(x * f, -y), P(x * f, y)));
            }
            parts.extend_from_slice(&block.parts[4..]);
        }
        "riser" => parts.extend_from_slice(&block.parts[2..]),
        _ => unreachable!(),
    }
    parts
}
