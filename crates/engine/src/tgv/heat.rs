use super::{building::Space, *};

pub(super) fn point_segment(q: P, a: P, b: P) -> f64 {
    let t = b - a;
    if t.len() < 1e-8 {
        return (a - q).len();
    }
    (a + t * ((q - a).dot(t) / t.dot(t)).clamp(0., 1.) - q).len()
}
enum Hit {
    None,
    At(P),
    Overlap,
}
fn contact(a: P, b: P, c: P, d: P) -> Hit {
    let u = b - a;
    let v = d - c;
    let s = u.cross(v);
    if s.abs() < 1e-6 {
        if (c - a).cross(u).abs() > 1e-6 || u.len() < 1e-6 {
            return Hit::None;
        }
        let x = (c - a).dot(u.unit());
        let y = (d - a).dot(u.unit());
        let overlap = x.max(y).min(u.len()) - x.min(y).max(0.);
        return if overlap > 0.01 {
            Hit::Overlap
        } else if overlap >= -0.01 {
            Hit::At(a + u.unit() * x.min(y).max(0.))
        } else {
            Hit::None
        };
    }
    let t = (c - a).cross(v) / s;
    let k = (c - a).cross(u) / s;
    if (-1e-7..=1.0000001).contains(&t) && (-1e-7..=1.0000001).contains(&k) {
        Hit::At(a + u * t)
    } else {
        Hit::None
    }
}
fn trace(e: &Item, min: &mut f64) -> Result<Vec<P>> {
    let mut pts = vec![e.a];
    for (v, &b) in e.pts.windows(2).zip(&e.bulges) {
        let dir = v[1] - v[0];
        require(dir.len() > 0.01 && b.abs() <= 1.000001)?;
        if b.abs() > 1e-8 {
            let angle = 4. * libm::atan(b);
            let center = (v[0] + v[1]) * 0.5 + dir.left() * ((1. - b * b) / (4. * b));
            let start = (v[0] - center).angle();
            let radius = dir.len() * (1. + b * b) / (4. * b.abs());
            *min = min.min(radius);
            let n = (angle.to_degrees().abs() / 4.).ceil() as usize;
            for step in 1..n {
                pts.push(
                    center + P::polar(start + angle.to_degrees() * step as f64 / n as f64) * radius,
                );
            }
        }
        pts.push(v[1])
    }
    Ok(pts)
}
fn collisions(lines: &[(&Item, Vec<P>)], min: f64, z_gap: f64, log: &mut Log) -> Result<()> {
    let n = lines.iter().map(|(_, x)| x.len()).sum::<usize>();
    require(n <= 5800)?;
    budget::spend(n * n / 2)?;
    let mut crossings = Set::new();
    for (i, (a, u)) in lines.iter().enumerate() {
        for (j, (b, v)) in lines.iter().enumerate().skip(i) {
            let mut gap = f64::INFINITY;
            let mut hit = false;
            for (ix, ab) in u.windows(2).enumerate() {
                for cd in v.windows(2).skip(if i == j { ix + 2 } else { 0 }) {
                    let (x, y, z, t) = (ab[0], ab[1], cd[0], cd[1]);
                    if x.0.min(y.0) > z.0.max(t.0) + min
                        || x.0.max(y.0) < z.0.min(t.0) - min
                        || x.1.min(y.1) > z.1.max(t.1) + min
                        || x.1.max(y.1) < z.1.min(t.1) - min
                    {
                        continue;
                    }
                    match contact(x, y, z, t) {
                        Hit::Overlap => {
                            hit = true;
                            log.check(false, "H3", &a.handle, "Coincident pipe segments")
                        }
                        Hit::At(q) => {
                            hit = true;
                            let (m1, m2) = a.coords();
                            let (n1, n2) = b.coords();
                            let endpoint = [m1, m2, n1, n2].iter().any(|pt| same(*pt, q));
                            let joint = a.field(1) == b.field(1)
                                && a.field(2) == b.field(2)
                                && endpoint
                                && ((a.field(3) == "header") ^ (b.field(3) == "header"));
                            let split = a.field(2) != b.field(2)
                                && !endpoint
                                && (a.z - b.z).abs() >= z_gap - 0.01;
                            if split {
                                crossings.insert((i, j, q.key()));
                            }
                            log.check(
                                joint || split,
                                "H4",
                                &a.handle,
                                "Unsafe crossing or mixed terminal",
                            );
                        }
                        Hit::None if i != j => {
                            gap = gap
                                .min(point_segment(x, z, t))
                                .min(point_segment(y, z, t))
                                .min(point_segment(z, x, y))
                                .min(point_segment(t, x, y));
                        }
                        _ => {}
                    }
                }
            }
            log.check(
                hit || gap > min - 0.01,
                "H2",
                &a.handle,
                "Insufficient clearance between pipes",
            );
        }
    }
    log.metric("separated_crossings", crossings.len());
    Ok(())
}
fn corridor(
    trace: &[P],
    group: &str,
    space: &Space,
    plan: &Schedule,
    log: &mut Log,
    handle: &str,
) -> Result<()> {
    use crate::geom::{Bounds, bounds, edges, slice};
    let mut bounds_all = Bounds::default();
    for &p in trace {
        bounds_all.add(p - plan.origin_h);
    }
    let limits = bounds_all.pad(29.);
    for (id, g) in &space.rooms {
        let foreign = plan
            .rooms
            .get(id)
            .is_none_or(|r| r.flat > 0 && r.flat.to_string() != group);
        if !foreign || !limits.intersects(bounds(g)) {
            continue;
        }
        budget::spend(trace.len() * g.iter().flatten().map(|r| r.len()).sum::<usize>())?;
        let hits = trace.windows(2).any(|s| {
            let u = s[1] - s[0];
            slice(g, s[0] - plan.origin_h, u.unit())
                .iter()
                .any(|&[a, b]| b.min(u.len()) - a.max(0.) > 0.02)
        });
        log.check(!hits, "H4", handle, "Pipe enters another apartment or lift");
    }
    for g in space.niches.values() {
        if !limits.intersects(bounds(g)) {
            continue;
        }
        let conflict = trace.windows(2).any(|s| {
            let (a, b) = (s[0] - plan.origin_h, s[1] - plan.origin_h);
            inside(g, a)
                || g.iter().flatten().flat_map(|r| edges(r)).any(|(x, y)| {
                    !matches!(contact(a, b, x, y), Hit::None)
                        || [
                            point_segment(a, x, y),
                            point_segment(b, x, y),
                            point_segment(x, a, b),
                            point_segment(y, a, b),
                        ]
                        .iter()
                        .any(|v| *v < 27.99)
                })
        });
        log.check(
            !conflict,
            "H4",
            handle,
            "Pipe in a reserved ventilation bay",
        );
    }
    budget::spend(trace.len() * space.badges.len())?;
    for &(center, r) in &space.badges {
        let q = center + plan.origin_h;
        if !bounds_all.pad(r + 16.).contains(center) {
            continue;
        }
        log.check(
            trace
                .windows(2)
                .all(|s| point_segment(q, s[0], s[1]) > r + 15.),
            "A3",
            handle,
            "Pipe on a room number",
        );
    }
    Ok(())
}
/// Numeric order of type, height, length. Lexical order would put 1000 before 400.
fn model_key(s: &str) -> Result<[u32; 3]> {
    let dims = s
        .split_whitespace()
        .nth(1)
        .ok_or_else(invalid)?
        .split('-')
        .map(|x| x.parse::<u32>().map_err(|_| invalid()))
        .collect::<Result<Vec<_>>>()?;
    dims.try_into().map_err(|_| invalid())
}
pub(super) fn check(d: &Drawing, p: &Schedule, space: &Space, log: &mut Log) -> Result<()> {
    let h = p.origin_h;
    let panels = d.index("panel")?;
    let captions = d.index("position")?;
    let roster = panels
        .values()
        .map(|e| model_key(e.field(4)))
        .collect::<Result<Set<_>>>()?;
    let cabinets = d.index("cabinet")?;
    let cabinet_ids = d.index("cabinet-id")?;
    let mut outlets = Set::new();
    for (id, e) in &cabinets {
        let body = e.shape(h)?;
        let bb = crate::geom::bounds(&body);
        let width = (if id.chars().count() > 2 { 650. } else { 510. }) / 2.;
        let text_ok = cabinet_ids.get(id).is_some_and(|t| {
            let size = P(width, 160.);
            let center = t.b - h;
            let ink = crate::geom::rect(center - size, center + size);
            t.kind == "TEXT"
                && t.centred
                && t.text == *id
                && near(t.start_angle, 0.)
                && bb.pad(1400.).contains(center)
                && !over(&ink, &body)
                && !over(&ink, &space.annotation)
                && !over(&ink, &space.swings)
                && !over(&ink, &space.walls)
                && p.rooms.iter().any(|(k, r)| {
                    r.flat == 0
                        && space
                            .rooms
                            .get(k)
                            .is_some_and(|g| subset(&body, g) && subset(&ink, g))
                })
        });
        log.check(
            text_ok,
            "A3",
            id,
            "Cabinet caption missing, ambiguous or obstructed",
        );
        log.check(
            !over(&body, &space.walls) && !over(&body, &space.swings),
            "H5",
            id,
            "Cabinet obstructed",
        );
        for s in d.by("port").filter(|s| s.field(1) == *id) {
            let on_face = body
                .iter()
                .flatten()
                .flat_map(|r| crate::geom::edges(r))
                .any(|(a, b)| point_segment(s.a - h, a, b) < 0.02);
            let tagged = e.tag.as_array().is_some_and(|t| {
                t.iter()
                    .skip(2)
                    .any(|n| n.as_u64() == Some(s.index(2) as u64))
            });
            log.check(
                tagged && on_face && s.kind == "CIRCLE" && outlets.insert((s.index(2), s.field(3))),
                "H5",
                id,
                "Port detached from cabinet or assigned to another flat",
            );
        }
    }
    log.check(
        !cabinets.is_empty()
            && cabinet_ids.len() == cabinets.len()
            && outlets.len() == d.by("port").count(),
        "H5",
        "cabinets",
        "Missing cabinet or duplicated port",
    );
    let mut supply = Map::<(&str, &str), &Item>::new();
    let mut mains = Map::<(&str, &str), &Item>::new();
    let mut headers = Map::<(&str, &str), &Item>::new();
    let mut ports = Map::new();
    let mut risers = Map::new();
    let mut total = Map::<&str, [f64; 2]>::new();
    let mut curves = vec![];
    let mut min_bend = f64::INFINITY;
    for s in d.by("port") {
        require(ports.insert((s.index(2), s.field(3)), s.a).is_none())?;
    }
    for s in d.by("riser") {
        require(risers.insert((s.field(3), s.field(2)), s.a).is_none())?;
    }
    for line in d.by("tube") {
        let group = line.field(1);
        let side = line.field(2);
        let k = (group, side);
        require(line.pts.len() >= 2 && line.kind == "LWPOLYLINE" && matches!(side, "T1" | "T2"))?;
        let path = trace(line, &mut min_bend)?;
        log.check(
            near(line.z, p.depths_mm[usize::from(side == "T2")]),
            "H4",
            &line.handle,
            "Pipe elevation does not match the circuit",
        );
        corridor(&path, group, space, p, log, &line.handle)?;
        let l = line.length() / 1000.;
        total.entry(group).or_default()[usize::from(side == "T2")] += l;
        log.check(
            l > 0.
                && !line.closed
                && line.layer == format!("OV-{side}")
                && p.groups.contains_key(group),
            "H5",
            &line.handle,
            "Unscheduled pipe",
        );
        let ok = match line.field(3) {
            "main" => {
                mains.insert(k, line).is_none()
                    && group
                        .parse::<usize>()
                        .is_ok_and(|n| ports.get(&(n, side)).is_some_and(|&a| same(a, line.a)))
            }
            "header" => {
                headers.insert(k, line).is_none() && line.pts.len() == 2 && near(line.bulges[0], 0.)
            }
            "tail" => supply.insert((line.field(4), side), line).is_none(),
            _ => false,
        };
        log.check(ok, "H5", &line.handle, "Duplicate or disconnected branch");
        curves.push((line, path));
    }
    // A branch can be on the correct header and still leave insufficient
    // space for two neighbouring takeoffs. Use the same pitch as the router.
    let mut min_tee = f64::INFINITY;
    for (&(id, side), header) in &headers {
        let Some(main) = mains.get(&(id, side)) else {
            log.check(false, "H5", &header.handle, "Header without a main");
            continue;
        };
        let (a, b) = header.coords();
        let mut positions = vec![(main.coords().1 - a).len()];
        positions.extend(
            supply
                .values()
                .filter(|t| t.field(1) == id && t.field(2) == side)
                .map(|t| (t.coords().0 - a).len()),
        );
        positions.sort_by(f64::total_cmp);
        log.check(
            positions.len() > 1
                && near(positions[0], 0.)
                && near(positions[positions.len() - 1], (b - a).len()),
            "H5",
            &header.handle,
            "Unconnected header end",
        );
        for pair in positions.windows(2) {
            let space = pair[1] - pair[0];
            min_tee = min_tee.min(space);
            log.check(
                space >= p.pitch.max(40.) - 0.01,
                "H2",
                &header.handle,
                "Takeoffs closer than the header pitch",
            );
        }
    }
    if min_tee.is_finite() {
        log.metric("min_tee_mm", min_tee);
    }
    collisions(
        &curves,
        p.pipe_clearance,
        p.depths_mm[0] - p.depths_mm[1],
        log,
    )?;
    log.metric("levels_mm", p.depths_mm);
    log.metric("pipe_clearance_mm", p.pipe_clearance);
    log.metric("cabinets", cabinets.len());
    log.check(
        min_bend >= p.min_bend - 0.01,
        "H2",
        "bends",
        "Bend radius is too small",
    );
    if min_bend.is_finite() {
        log.metric("min_bend_mm", min_bend);
    }
    let mut sum = 0.;
    let mut common = 0.;
    for (id, expected) in &p.groups {
        log.check(
            total
                .get(id.as_str())
                .is_some_and(|a| a.iter().zip(expected).all(|(x, y)| (x - y).abs() < 0.00005)),
            "H5",
            id,
            "Measured supply/return length differs from hydraulic schedule",
        );
        if let Some(length) = total.get(id.as_str()) {
            sum += length[0] + length[1];
            if id.parse::<usize>().is_err() {
                common += length[0] + length[1];
            }
        }
    }
    let mut power = Map::<&str, f64>::new();
    let mut used = Set::new();
    let mut min_pitch = f64::INFINITY;
    for (k, unit) in &p.panels {
        let Some(e) = panels.get(k.as_str()) else {
            log.check(false, "H1", k, "Missing panel");
            continue;
        };
        let room = unit.room.as_str();
        let r = p.rooms.get(room).ok_or_else(invalid)?;
        let mask = space.rooms.get(room).ok_or_else(invalid)?;
        *power.entry(room).or_default() += unit.power;
        let width = unit.width;
        let w = width / 2.;
        let shape = polygon(
            [P(-w, -80.), P(w, -80.), P(w, 80.), P(-w, 80.)]
                .iter()
                .map(|q| e.tx(*q) - h)
                .collect(),
        )?;
        let at_window = unit.window == 0.
            || space.windows.get(room).is_some_and(|windows| {
                windows.iter().enumerate().any(|(i, (c, axis, size))| {
                    near(*size, unit.window)
                        && near((e.a - h - *c).dot(*axis), 0.)
                        && (e.a - h - *c).len() <= 650.
                        && near(e.u.dot(*axis).abs(), 1.)
                        && used.insert((room, i))
                })
            });
        let block = d.block(e);
        let valid_panel =
            block.is_some_and(|v| v.iter().any(|s| s.rectangle(P(-w, -80.), P(w, 80.))));
        let label = model_key(e.field(4))?;
        let tag = roster
            .iter()
            .position(|key| key == &label)
            .ok_or_else(invalid)?
            + 1;
        log.check(
            captions.get(k.as_str()).is_some_and(|t| {
                t.kind == "TEXT"
                    && t.centred
                    && t.field(2) == e.field(4)
                    && t.text == format!("Р{tag}")
                    && near(label[2] as f64, width)
                    && near(e.number(3), width)
                    && inside(mask, t.b - h)
                    && !inside(&space.annotation, t.b - h)
            }),
            "H1",
            k,
            "Radiator position mark differs from the roster",
        );
        log.check(
            unit.power > 0.
                && width >= unit.window * 0.5
                && e.field(2) == room
                && e.insert(&format!("RAD-{width:.0}"))
                && valid_panel
                && at_window
                && subset(&shape, mask)
                && !over(&shape, &space.swings),
            "H1",
            k,
            "Panel type, room, width, opening or swing conflict",
        );
        let mut ends = vec![];
        for (side, length, offset) in [("T1", unit.t1, 175.), ("T2", unit.t2, 75.)] {
            let Some(tail) = supply.get(&(k.as_str(), side)) else {
                log.check(false, "H5", k, "Missing terminal");
                continue;
            };
            let (start, end) = tail.coords();
            ends.push(end);
            let target = P(-w + offset, -136.);
            let mut path = tail.length();
            log.check(
                same(end, e.tx(target))
                    && block
                        .is_some_and(|v| v.iter().any(|s| s.connects(target, P(target.0, -80.)))),
                "H2",
                k,
                "Pipe does not end at the actual fitting",
            );
            let id = tail.field(1);
            if r.flat == 0 {
                log.check(
                    risers
                        .get(&(k.as_str(), side))
                        .is_some_and(|a| same(*a, start)),
                    "H5",
                    k,
                    "Missing common-area riser",
                );
            } else if let (Some(main), Some(header)) =
                (mains.get(&(id, side)), headers.get(&(id, side)))
            {
                let junction = main.coords().1;
                let (x, y) = header.coords();
                log.check(
                    id.parse::<usize>().ok() == Some(r.flat)
                        && point_segment(junction, x, y) < 0.02
                        && point_segment(start, x, y) < 0.02
                        && near(main.z, tail.z)
                        && near(header.z, tail.z),
                    "H5",
                    k,
                    "Branch disconnected from header",
                );
                path += main.length() + (junction - start).len();
            } else {
                log.check(false, "H5", k, "Missing main or header");
            }
            log.check(
                (path - length * 1000.).abs() < 0.05,
                "H5",
                k,
                "Hydraulic circuit length mismatch",
            );
        }
        if ends.len() == 2 {
            let pitch = (ends[0] - ends[1]).len();
            min_pitch = min_pitch.min(pitch);
            log.check(
                near(pitch, p.pitch) && pitch >= p.diameter,
                "H2",
                k,
                "Incorrect port spacing",
            );
        }
    }
    for (id, r) in &p.rooms {
        log.check(
            near(r.heat, *power.get(id.as_str()).unwrap_or(&0.)),
            "H1",
            id,
            "Emitter load mismatch",
        );
    }
    let count = p.panels.len();
    let ncommon = p
        .panels
        .values()
        .filter(|s| p.rooms.get(&s.room).is_some_and(|r| r.flat == 0))
        .count();
    let nf = p
        .rooms
        .values()
        .map(|r| r.flat)
        .filter(|n| *n > 0)
        .collect::<Set<_>>()
        .len();
    log.check(
        panels.len() == count
            && captions.len() == count
            && used.len() == p.windows
            && supply.len() == 2 * count
            && risers.len() == 2 * ncommon
            && ports.len() == 2 * nf
            && mains.len() == 2 * nf
            && headers.len() == 2 * nf
            && total.len() == p.groups.len()
            && near(power.values().sum(), p.heat_w)
            && near(p.rooms.values().map(|r| r.load).sum(), p.heat_w),
        "H5",
        "floor",
        "Missing circuits or heat balance mismatch",
    );
    log.metric("panels", panels.len());
    log.metric("tubes", curves.len());
    log.metric("length_m", sum);
    log.metric("common_m", common);
    log.metric("common_tails", risers.len());
    log.metric("heat_w", p.heat_w);
    if min_pitch.is_finite() {
        log.metric("min_pitch_mm", min_pitch);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn collinear_and_crossing() {
        let a = P(0., 0.);
        let b = P(150., 0.);
        assert!(matches!(contact(a, b, P(52., 0.), b), Hit::Overlap));
        assert!(matches!(
            contact(a, b, P(50., -5.), P(50., 50.)),
            Hit::At(_)
        ));
        assert!(matches!(contact(a, b, P(0., 16.), P(10., 16.)), Hit::None));
    }
}
