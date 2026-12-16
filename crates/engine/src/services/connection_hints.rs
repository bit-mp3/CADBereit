//! Advisory proximity checks. Connectivity remains defined by exact joints.
use super::{Endpoint, Network, Services, node_key};
use crate::{Result, budget};
use serde::Serialize;
use std::collections::BTreeMap;

const TICKS_PER_MM: i64 = 10_000;
const RADIUS: i64 = 50 * TICKS_PER_MM;
const MAX_HINTS: usize = 100;
const MAX_COMPARISONS: usize = 50_000;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ConnectionHint {
    pub kind: &'static str,
    pub a: Endpoint,
    pub b: Endpoint,
    pub xy_mm: f64,
    /// Signed elevation change from a to b, ordered by XYZ.
    pub dz_mm: f64,
}

impl Network {
    pub(super) fn find_connection_hints(&mut self, services: &Services) -> Result<()> {
        if self.components.len() < 2 || self.open_ends.len() < 2 {
            return Ok(());
        }
        budget::spend(self.routes + self.devices)?;
        let mut component = BTreeMap::new();
        for (i, group) in self.components.iter().enumerate() {
            for id in group {
                component.insert(id, i);
            }
        }

        // Index prior endpoints by route kind and 50 mm plan cell, then
        // by component. Keep all elevations for vertical discontinuities.
        type Groups<'a> = BTreeMap<usize, Vec<&'a Endpoint>>;
        let mut cells = BTreeMap::<(&str, i64, i64), Groups>::new();
        let mut comparisons = 0;
        'scan: for b in &self.open_ends {
            budget::spend(9)?;
            let group = component[&b.route];
            let kind = services.routes[&b.route].kind.as_str();
            let (x, y, z) = node_key(b.xyz_mm);
            let (u, v) = (x.div_euclid(RADIUS), y.div_euclid(RADIUS));
            for i in u - 1..=u + 1 {
                for j in v - 1..=v + 1 {
                    let Some(groups) = cells.get(&(kind, i, j)) else {
                        continue;
                    };
                    for (&peer, ends) in groups {
                        if peer == group {
                            continue;
                        }
                        for &a in ends {
                            if comparisons == MAX_COMPARISONS {
                                self.connection_hints_truncated = true;
                                break 'scan;
                            }
                            comparisons += 1;
                            budget::spend(1)?;
                            let (ax, ay, az) = node_key(a.xyz_mm);
                            // Integer checks on the joint grid keep the boundary inclusive.
                            let xy2 = (x - ax).pow(2) + (y - ay).pow(2);
                            let dz = z - az;
                            if xy2 > RADIUS.pow(2) || (xy2 != 0 && dz.abs() > RADIUS) {
                                continue;
                            }
                            if self.connection_hints.len() == MAX_HINTS {
                                self.connection_hints_truncated = true;
                                break 'scan;
                            }
                            self.connection_hints.push(ConnectionHint {
                                kind: if xy2 == 0 { "height" } else { "gap" },
                                a: a.clone(),
                                b: b.clone(),
                                xy_mm: libm::sqrt(xy2 as f64) / TICKS_PER_MM as f64,
                                dz_mm: dz as f64 / TICKS_PER_MM as f64,
                            });
                        }
                    }
                }
            }
            cells
                .entry((kind, u, v))
                .or_default()
                .entry(group)
                .or_default()
                .push(b);
        }
        self.connection_hints
            .sort_unstable_by_key(|h| (node_key(h.a.xyz_mm), node_key(h.b.xyz_mm)));
        Ok(())
    }
}
