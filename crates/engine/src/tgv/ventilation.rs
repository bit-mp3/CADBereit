use super::{building::Space, *};

fn transform(e: &Item, o: P, ring: &[P]) -> Result<Region> {
    polygon(ring.iter().map(|q| e.tx(*q) - o).collect())
}
fn circle(c: P, r: f64) -> Result<Region> {
    polygon(
        (0..32)
            .map(|i| c + P::polar(i as f64 * 11.25) * r)
            .collect(),
    )
}
fn rectangle(e: &Item, o: P, w: f64, h: f64) -> Result<Region> {
    transform(e, o, &[P(0., 0.), P(w, 0.), P(w, h), P(0., h)])
}

/// Recompute the pressure reserve from its components for every branch on
/// every floor. Do not equate available natural head with a fan selection.
fn pressure(p: &Schedule, log: &mut Log) -> Result<()> {
    let mut cases = 0;
    let mut negative = 0;
    let mut levels = Map::new();
    let mut affected = 0;
    let mut valve_count = 0;
    let mut valve_paths = 0;
    let mut after = Map::new();
    let mut reserve_min = f64::INFINITY;
    let mut worst = 0_f64;
    let mut needs = Map::new();
    for (id, s) in &p.systems {
        require(s.paths.len() == p.levels && s.intake_dynamic > 0.)?;
        let mut min = 0_f64;
        for (i, f) in s.paths.iter().enumerate() {
            require(f.len() == s.outlets.len())?;
            let mut raw = false;
            let mut working = false;
            for &[available, friction, local, declared] in f {
                let reserve = available - friction - local;
                cases += 1;
                reserve_min = reserve_min.min(reserve);
                log.check(
                    available > 0.
                        && friction >= 0.
                        && local > 0.
                        && (reserve - declared).abs() < 0.00001,
                    "V6",
                    id,
                    "Missing local losses or wrong pressure balance",
                );
                min = min.min(reserve - s.intake_dynamic * p.valve_zeta);
                if reserve < -1e-6 {
                    negative += 1;
                    raw = true;
                }
                if reserve - s.intake_dynamic * p.valve_zeta + p.added_pa < -1e-6 {
                    working = true;
                    valve_paths += 1;
                }
            }
            if raw {
                affected += 1;
                *levels.entry(i + 1).or_insert(0) += 1;
            }
            if working {
                valve_count += 1;
                *after.entry(i + 1).or_insert(0) += 1;
            }
        }
        worst = worst.max(-min);
        needs.insert(id, -min);
    }
    if affected > 0 || valve_count > 0 {
        log.notes += 1;
        log.findings.push(json!({"code":"V6_REVIEW","detail":"Insufficient natural draft. Verify inlet and duct resistances before issue",
        "flats_before_intake":affected,"flats_in_scenario":valve_count,"floors_before_intake":levels,"floors":after}));
    }
    log.metric("air_paths", cases);
    log.metric("negative_paths", negative);
    log.metric("negative_flats", affected);
    log.metric("negative_flats_with_inlet", valve_count);
    log.metric("negative_paths_with_inlet", valve_paths);
    log.metric("negative_floors_with_inlet", after);
    log.metric("minimum_before_inlet_pa", reserve_min);
    log.metric("valve_zeta", p.valve_zeta);
    log.metric("added_pa", p.added_pa);
    log.metric("lower_bound_pa", needs);
    log.metric("max_lower_bound_pa", worst);
    Ok(())
}

/// Every side of a reserved bay must be covered by a wall or a visible casing.
fn covered(a: P, b: P, edges: &[(P, P)]) -> bool {
    let span = (b - a).len();
    if span < 0.01 {
        return false;
    }
    let u = (b - a).unit();
    let mut runs = edges
        .iter()
        .filter_map(|&(x, y)| {
            if (x - a).cross(u).abs() > 0.02 || (y - a).cross(u).abs() > 0.02 {
                return None;
            }
            let (p, q) = ((x - a).dot(u), (y - a).dot(u));
            Some((p.min(q), p.max(q)))
        })
        .collect::<Vec<_>>();
    runs.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut end = 0f64;
    for (x, y) in runs {
        if x > end + 0.02 {
            return false;
        }
        end = end.max(y);
        if end > span - 0.02 {
            return true;
        }
    }
    false
}
pub(super) fn check(d: &Drawing, p: &Schedule, space: &Space, log: &mut Log) -> Result<()> {
    let v = p.origin_v;
    let case_edges = |origin: P| {
        space
            .walls
            .iter()
            .flatten()
            .flat_map(|r| crate::geom::edges(r))
            .chain(d.casing.iter().map(|&(a, b)| (a - origin, b - origin)))
            .collect::<Vec<_>>()
    };
    let casing = [case_edges(v), case_edges(p.origin_h)];
    let mut air = Map::<usize, f64>::new();
    let inlets = d.index("inlet")?;
    for (k, r) in &p.rooms {
        if r.air <= 0. {
            continue;
        }
        let Some(e) = inlets.get(k.as_str()) else {
            log.check(false, "V2", k, "Missing supply device");
            continue;
        };
        let room = space.rooms.get(k).ok_or_else(invalid)?;
        let triangle = transform(e, v, &[P(-130., -420.), P(0., -200.), P(130., -420.)])?;
        let frame = transform(
            e,
            v,
            &[P(-75., -200.), P(75., -200.), P(75., 200.), P(-75., 200.)],
        )?;
        let geometry = d.block(e).is_some_and(|body| {
            body.iter()
                .any(|q| q.outline(&[P(-130., -420.), P(0., -200.), P(130., -420.)]))
                && body
                    .iter()
                    .any(|q| q.rectangle(P(-75., -200.), P(75., 200.)))
        });
        log.check(
            geometry
                && subset(&frame, &space.walls)
                && near(e.number(3), 125.)
                && r.air <= 75.
                && e.insert("KIV125")
                && near(e.number(2), r.air)
                && subset(&triangle, room)
                && inside(&space.walls, e.a - v),
            "V2",
            k,
            "Supply terminal outside wall or wrong room",
        );
        *air.entry(r.flat).or_default() += r.air;
    }
    let stacks = d
        .by("stack")
        .map(|e| (e.index(1), e))
        .collect::<Map<_, _>>();
    let mut labels = Map::new();
    for e in d.by("stack-id") {
        require(labels.insert(e.index(1), e).is_none())?;
    }
    let mut total = 0.;
    let mut paths = Map::new();
    for e in d.by("duct") {
        require(e.kind == "LINE" && paths.insert((e.index(1), e.index(2)), e).is_none())?;
    }
    let mut marks = Map::new();
    for e in d.by("grille-id") {
        require(marks.insert((e.index(1), e.field(2)), e).is_none())?;
    }
    let mut ends = Map::new();
    for e in d.by("grille") {
        require(ends.insert((e.index(1), e.field(2)), e).is_none())?;
    }
    for (id, s) in &p.systems {
        let n = id.parse::<usize>().map_err(|_| invalid())?;
        let Some(e) = stacks.get(&n) else {
            log.check(false, "V7", id, "Missing shaft");
            continue;
        };
        let shaft = space.niches.get(&n).ok_or_else(invalid)?;
        let (Some(k), Some(b), Some(w)) = (
            s.outlets.get("kitchen"),
            s.outlets.get("bath"),
            s.outlets.get("wc"),
        ) else {
            return Err(invalid());
        };
        let clear = rectangle(e, v, 1000., 600.)?;
        let crossing = transform(
            e,
            v,
            &[P(300., 50.), P(700., 50.), P(700., 550.), P(300., 550.)],
        )?;
        let body = d.block(e).unwrap_or_default();
        let r = transform(
            e,
            v,
            &[P(-60., -60.), P(1060., -60.), P(1060., 660.), P(-60., 660.)],
        )?;
        let contours = body.iter().filter(|x| x.kind == "LWPOLYLINE").count() == 2
            && body.iter().any(|x| x.rectangle(P(0., 0.), P(1000., 600.)))
            && body
                .iter()
                .any(|x| x.rectangle(P(300., 50.), P(700., 550.)));
        let cover = shaft
            .iter()
            .flatten()
            .flat_map(|ring| crate::geom::edges(ring))
            .all(|(a, b)| casing.iter().all(|parts| covered(a, b, parts)));
        log.check(
            contours
                && cover
                && delta(&r, shaft) < 0.2
                && body.iter().filter(|x| x.kind == "CIRCLE").count() == 2,
            "V7",
            id,
            "Shaft outline, casing or satellite count mismatch",
        );
        log.check(
            labels.get(&n).is_some_and(|t| {
                t.kind == "TEXT"
                    && t.centred
                    && t.text == format!("ВЕ{n}")
                    && space.rooms.get(&k.room).is_some_and(|m| inside(m, t.b - v))
            }),
            "V2",
            id,
            "System mark missing or misplaced",
        );
        let mut satellites = Map::new();
        for part in body.iter().filter(|t| t.kind == "CIRCLE") {
            let where_ = e.tx(part.a);
            let section = circle(where_ - v, part.radius)?;
            log.check(
                subset(&section, &clear)
                    && !over(&section, &space.walls)
                    && !over(&section, &crossing),
                "V7",
                id,
                "Satellite passes through wall or common shaft",
            );
            satellites.insert(
                if part.a.0 < 500. { 0 } else { 1 },
                (where_, part.radius * 2.),
            );
        }
        log.check(
            (e.insert("shaft") || e.insert("shaft135"))
                && subset(&clear, shaft)
                && !over(shaft, &space.swings)
                && !over(&clear, &space.walls)
                && satellites.len() == 2,
            "V1",
            id,
            "Shaft outside its bay or door collision",
        );
        let (Some(ka), Some(sa), Some(sb), Some(wc)) = (
            paths.get(&(n, 0)),
            paths.get(&(n, 1)),
            paths.get(&(n, 2)),
            paths.get(&(n, 3)),
        ) else {
            log.check(false, "V5", id, "Incomplete branches");
            continue;
        };
        let satellite = |i: usize, run: &Item, dia: f64| {
            satellites
                .get(&i)
                .is_some_and(|(x, dia_)| same(*x, run.a) && near(*dia_, dia))
        };
        log.check(
            satellite(0, ka, s.kitchen_d)
                && near(e.number(2), s.kitchen_d)
                && satellite(1, sa, s.sanitary_d)
                && near(e.number(3), s.sanitary_d)
                && same(sa.b, sb.a)
                && same(wc.a, sb.a),
            "V7",
            id,
            "Broken duct or shaft connection",
        );
        let building = merge(
            p.rooms
                .iter()
                .filter(|(_, r)| r.flat == n)
                .filter_map(|(room, _)| space.rooms.get(room).cloned())
                .chain([shaft.clone()]),
        );
        log.check(
            near((sa.b - sa.a).len(), s.common_m * 1000.),
            "V5",
            id,
            "Shared sanitary feed length differs from calculation",
        );
        let mut predicted = vec![];
        for (run, size) in [
            (ka, k.diameter),
            (sa, s.sanitary_d),
            (sb, b.diameter),
            (wc, w.diameter),
        ] {
            let u = run.b - run.a;
            require(u.len() > 1.)?;
            let off = u.unit().left() * (size / 2.);
            predicted.extend(polygon(vec![
                run.a - v + off,
                run.b - v + off,
                run.b - v - off,
                run.a - v - off,
            ])?);
            log.check(
                near(run.number(3), size),
                "V4",
                &run.handle,
                "Nominal diameter mismatch",
            );
            log.check(
                [run.a - v, run.b - v].iter().all(|&pt| {
                    inside(&building, pt)
                        || inside(&space.walls, pt)
                        || inside(&building, pt - u.unit() * 0.1)
                        || inside(&building, pt + u.unit() * 0.1)
                }),
                "V2",
                id,
                "Duct in another apartment",
            );
        }
        let drawn = shape_set(d, n, v)?;
        let expected = union(&predicted);
        let foreign = p.rooms.iter().any(|(key, room)| {
            room.flat != n && space.rooms.get(key).is_some_and(|g| over(g, &expected))
        });
        log.check(
            !over(&expected, &space.swings),
            "V1",
            id,
            "Duct crosses a door swing",
        );
        log.check(!foreign, "V2", id, "Duct crosses another apartment");
        log.check(
            delta(&expected, &drawn) < 0.2 && (area(&drawn) - area(&expected)).abs() < 0.2,
            "V4",
            id,
            "Duct outlines disagree with calculated diameters",
        );
        for (key, t, run, length) in [
            ("kitchen", k, ka, (ka.b - ka.a).len()),
            ("wc", w, wc, (wc.b - wc.a).len()),
            ("bath", b, sb, (sb.b - sb.a).len()),
        ] {
            let Some(grille) = ends.get(&(n, key)) else {
                log.check(false, "V2", id, "Missing grille");
                continue;
            };
            let mask = space.rooms.get(&t.room).ok_or_else(invalid)?;
            let prefix = match key {
                "bath" => "В",
                "wc" => "У",
                _ => "К",
            };
            log.check(
                marks.get(&(n, key)).is_some_and(|tag| {
                    tag.kind == "TEXT"
                        && tag.centred
                        && tag.field(3) == t.room
                        && tag.text == format!("{prefix}{}", t.flow)
                        && inside(mask, tag.b - v)
                        && (tag.b - grille.a).len() < 1650.
                }),
                "V2",
                &t.room,
                "Grille mark missing, incorrect or detached",
            );
            let tip = transform(grille, v, &[P(0., 0.), P(-140., 235.), P(140., 235.)])?;
            log.check(
                d.block(grille).is_some_and(|body| {
                    body.iter()
                        .any(|x| x.outline(&[P(0., 0.), P(-140., 235.), P(140., 235.)]))
                }) && same(grille.v, (run.b - run.a).unit())
                    && grille.insert("EX_GRILLE")
                    && grille.field(3) == t.room
                    && same(grille.a, run.b)
                    && near(t.flow, grille.number(4))
                    && near(t.diameter, grille.number(5))
                    && near(t.grid, grille.number(6))
                    && subset(&tip, mask)
                    && !over(&tip, &space.swings)
                    && p.rooms.get(&t.room).is_some_and(|r| r.flat == n),
                if key == "wc" { "V3" } else { "V2" },
                &t.room,
                "Misplaced grille, collar or terminal",
            );
            log.check(
                near(t.length * 1000., length),
                "V5",
                &t.room,
                "Duct length differs from pressure calculation",
            );
        }
        total += s.flow;
        log.check(
            near(air.get(&n).copied().unwrap_or(0.), s.flow)
                && near(k.flow + b.flow + w.flow, s.flow)
                && near(e.number(4), s.flow),
            "V2",
            id,
            "Unbalanced air flow",
        );
    }
    let n = p.systems.len();
    log.check(
        inlets.len() == p.rooms.values().filter(|r| r.air > 0.).count()
            && labels.len() == n
            && d.by("stack").count() == n
            && paths.len() == 4 * n
            && marks.len() == 3 * n
            && ends.len() == 3 * n
            && near(total, p.floor_flow),
        "V2",
        "floor",
        "Terminal inventory mismatch",
    );
    log.metric("air_m3_h", total);
    log.metric("grilles", ends.len());
    log.metric("grille_labels", marks.len());
    log.metric("inlets", inlets.len());
    log.metric("stacks", stacks.len());
    pressure(p, log)
}
fn shape_set(d: &Drawing, n: usize, v: P) -> Result<Region> {
    let mut shapes = vec![];
    for e in d.by("duct-wall").filter(|e| e.index(1) == n) {
        shapes.extend(e.shape(v)?);
    }
    Ok(shapes)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn casing_may_be_split_but_must_be_continuous() {
        let a = P(10., 0.);
        let end = P(10., 100.);
        let first = (P(10., -40.), P(10., 32.));
        let next = (P(10., 110.), P(10., 32.));
        assert!(covered(a, end, &[next, first]));
        assert!(covered(end, a, &[first, next]));
        assert!(!covered(a, end, &[first, (P(10., 34.), end)]));
        assert!(!covered(a, end, &[first, (P(11., 32.), P(11., 100.))]));
        assert!(!covered(a, a, &[first, next]));
    }
}
