use super::*;

pub(super) struct Space {
    pub rooms: Map<String, Region>,
    pub niches: Map<usize, Region>,
    pub swings: Region,
    pub walls: Region,
    pub badges: Vec<(P, f64)>,
    pub annotation: Region,
    pub windows: Map<String, Vec<(P, P, f64)>>,
}
fn shape_set<'a>(g: impl Iterator<Item = &'a Item>, p: P) -> Result<Region> {
    let mut list = vec![];
    let mut vertices = 0;
    for e in g {
        vertices += e.pts.len();
        require(vertices <= 24000)?;
        list.extend(e.shape(p)?)
    }
    Ok(list)
}
fn wall_set(d: &Drawing, p: P, view: &str, log: &mut Log) -> Result<Region> {
    let mut ids = Set::new();
    let mut cuts: Map<usize, Region> = Map::new();
    let mut pieces = vec![];
    for e in d.by("wall-hole").filter(|e| e.field(1) == view) {
        cuts.entry(e.index(2)).or_default().extend(e.shape(p)?);
    }
    for e in d.by("wall").filter(|e| e.field(1) == view) {
        let key = e.index(2);
        log.check(
            ids.insert(key) && e.layer == "A-WALL",
            "A5",
            &e.handle,
            "Duplicate wall identifier or wrong layer",
        );
        let g = e.shape(p)?;
        if let Some(holes) = cuts.remove(&key) {
            let h = union(&holes);
            log.check(
                subset(&h, &g) && (area(&holes) - area(&h)).abs() < 0.1,
                "A5",
                &e.handle,
                "Invalid wall hole",
            );
            pieces.extend(minus(&g, &h));
        } else {
            pieces.extend(g);
        }
    }
    let solid = union(&pieces);
    log.check(
        cuts.is_empty() && (area(&pieces) - area(&solid)).abs() < 0.2,
        "A5",
        view,
        "Overlapping walls or orphan cutout",
    );
    Ok(solid)
}
fn grid(d: &Drawing, p: &Schedule, log: &mut Log) -> Result<()> {
    let mut axes = [vec![], vec![]];
    let mut spans = [vec![], vec![]];
    for e in d.by("grid").chain(d.by("measure")) {
        let (i, o) = match e.field(1) {
            "h" => (0, p.origin_h),
            "v" => (1, p.origin_v),
            _ => return Err(invalid()),
        };
        if e.field(0) == "grid" {
            axes[i].push((e.text.as_str(), (e.b - o).key()));
            log.check(
                e.kind == "TEXT" && e.centred && !e.text.is_empty() && e.text == e.field(2),
                "GRID",
                &e.handle,
                "Grid caption and identifier disagree",
            );
        } else {
            spans[i].push((e.dimension * 100.).round() as i64);
            log.check(
                e.kind == "DIMENSION"
                    && matches!(e.text.as_str(), "" | "<>")
                    && e.dimension > 0.
                    && near(e.number(2), e.dimension),
                "GRID",
                &e.handle,
                "Overridden dimension or wrong projection",
            );
        }
    }
    for a in &mut axes {
        a.sort_unstable();
    }
    for s in &mut spans {
        s.sort_unstable();
    }
    log.check(
        !axes[0].is_empty() && !spans[0].is_empty() && axes[0] == axes[1] && spans[0] == spans[1],
        "GRID",
        "plans",
        "Grid positions or dimension chains differ",
    );
    log.metric("axes_per_plan", axes[0].len());
    log.metric("dimensions_per_plan", spans[0].len());
    Ok(())
}
fn determine_flats(plan: &Schedule) -> Set<usize> {
    plan.rooms
        .values()
        .map(|r| r.flat)
        .filter(|n| *n > 0)
        .collect()
}
pub(super) fn check(d: &Drawing, p: &Schedule, log: &mut Log) -> Result<Space> {
    let h = p.origin_h;
    let v = p.origin_v;
    grid(d, p, log)?;
    let walls = wall_set(d, h, "h", log)?;
    let vent = wall_set(d, v, "v", log)?;
    log.check(
        !walls.is_empty() && delta(&walls, &vent) < 0.2,
        "A5",
        "walls",
        "Plans have different wall openings",
    );
    let shell = shape_set(d.by("envelope"), h)?;
    log.check(
        subset(&walls, &shell),
        "A5",
        "walls",
        "Wall outside the envelope",
    );
    let plugs = shape_set(d.by("opening"), h)?;
    let all_niches = shape_set(d.by("niche"), h)?;
    let nh = all_niches.len();
    let mut niches = Map::new();
    for e in d.by("niche") {
        let g = e.shape(h)?;
        let n = e.index(1);
        require(niches.insert(n, g).is_none())?;
        log.check(
            p.rooms.get(e.field(2)).is_some_and(|r| r.flat == n),
            "V7",
            e.field(2),
            "Assigned shaft and dwelling disagree",
        );
    }
    let cut = merge([plugs.clone(), all_niches.clone()]);
    log.check(
        plugs.len() == p.openings
            && p.doors + p.windows <= p.openings
            && (area(&cut) - area(&plugs) - area(&all_niches)).abs() < 0.1
            && !over(&walls, &cut),
        "A5",
        "openings",
        "Overlapping shaft, door, window or wall",
    );
    let free = minus(&minus(&shell, &walls), &cut);
    let mut space = Space {
        rooms: Map::new(),
        niches,
        swings: vec![],
        walls,
        badges: vec![],
        annotation: vec![],
        windows: Map::new(),
    };
    let gross = d.index("gross")?;
    let labels = d.index("label")?;
    let bubbles = d.index("bubble")?;
    let power = d.index("power")?;
    let mut all = vec![];
    let mut net = 0.;
    let mut total = 0.;
    let mut flats = 0.;
    let count = p.rooms.len();
    for e in d.by("room").chain(d.by("lift")) {
        let id = e.field(1);
        let g = e.shape(h)?;
        require(space.rooms.insert(id.to_string(), g.clone()).is_none())?;
        all.extend(g.clone());
        if e.field(0) == "lift" {
            continue;
        }
        let Some(r) = p.rooms.get(id) else {
            log.check(false, "A4", id, "Missing room schedule");
            continue;
        };
        let gross_region = gross.get(id).ok_or_else(invalid)?.shape(h)?;
        let holes = shape_set(d.by("void").filter(|e| e.field(1) == id), h)?;
        let gross_area = area(&minus(&gross_region, &holes)) / 1e6;
        let a = area(&g) / 1e6;
        log.check(
            r.flat == e.index(2)
                && r.net > 0.
                && r.gross >= r.net
                && (r.net - a).abs() < 0.00001
                && (r.gross - gross_area).abs() < 0.00001,
            "A4",
            id,
            "Room area differs from the load calculation",
        );
        net += a;
        total += gross_area;
        if r.flat != 0 {
            flats += a;
        }
        let label = labels.get(id);
        let badge = bubbles.get(id);
        let energy = power.get(id);
        if let Some((c, t)) = badge.zip(energy) {
            let pos = t.b - h;
            let size = P(66. * t.text.chars().count() as f64 + 12., t.radius * 0.601);
            let ink = crate::geom::rect(pos - size, pos + size);
            let center = c.a - h;
            let gap = P(
                ((center - pos).0.abs() - size.0).max(0.),
                ((center - pos).1.abs() - size.1).max(0.),
            )
            .len()
                - c.radius;
            let clear = crate::geom::edges;
            let margin = g
                .iter()
                .flatten()
                .flat_map(|r| clear(r))
                .map(|(a, b)| super::heat::point_segment(center, a, b))
                .fold(f64::INFINITY, f64::min)
                - c.radius;
            log.check(
                gap >= 15.
                    && margin >= 25.
                    && c.radius > 0.
                    && (1.0..=250.).contains(&t.radius)
                    && near(t.start_angle, 0.)
                    && subset(&ink, &g),
                "A3",
                id,
                "Load text or room badge overlaps an edge or another mark",
            );
            space.badges.push((center, c.radius));
            space.annotation.extend(ink);
            space.annotation.extend(polygon(
                (0..32)
                    .map(|i| center + P::polar(i as f64 * 11.25) * c.radius)
                    .collect(),
            )?);
        }
        log.check(
            label.zip(badge).is_some_and(|(t, c)| {
                let at = c.a - h;
                t.kind == "TEXT"
                    && c.kind == "CIRCLE"
                    && t.text == id
                    && t.centred
                    && same(t.b, c.a)
                    && c.radius > 0.
                    && (0..32).all(|n| inside(&g, at + P::polar(n as f64 * 11.25) * c.radius))
            }),
            "A3",
            id,
            "Room number or circle misplaced",
        );
        log.check(
            energy.is_some_and(|t| {
                t.kind == "TEXT"
                    && t.centred
                    && inside(&g, t.b - h)
                    && t.text
                        .parse::<f64>()
                        .is_ok_and(|x| (x - r.load).abs() <= 0.50001)
            }),
            "A4",
            id,
            "Missing or inconsistent heat loss text",
        );
    }
    log.check(
        [
            labels.len(),
            bubbles.len(),
            power.len(),
            d.by("room").count(),
        ]
        .iter()
        .all(|n| *n == count)
            && space.rooms.len() == free.len()
            && delta(&union(&all), &free) < 0.2
            && (area(&all) - area(&free)).abs() < 0.2,
        "A4",
        "floor",
        "Room contours do not match closed spaces after plugging openings",
    );
    log.metric("rooms", count);
    log.metric("closed_regions", free.len());
    log.metric("net_m2", net);
    log.metric("apartments_m2", flats);
    log.metric("gross_m2", total);
    let mut access = Map::<usize, Vec<String>>::new();
    let mut graph = Map::<String, Vec<String>>::new();
    let mut doors = Map::<usize, &Item>::new();
    let mut swings = vec![];
    let mut window_map = Map::<usize, &Item>::new();
    let mut blocked = Set::new();
    for e in d.by("door").filter(|e| e.field(1) == "h") {
        let i = e.index(2);
        let a = e.field(3);
        let b = e.field(4);
        let width = e.number(5);
        let target = e.field(6);
        let (Some(x), Some(y)) = (p.rooms.get(a), p.rooms.get(b)) else {
            return Err(invalid());
        };
        require(doors.insert(i, e).is_none() && width > 0. && width < 20000.)?;
        let origin = P(0., 0.);
        let block_ok = d.block(e).is_some_and(|body| {
            body.len() == 2
                && body.iter().any(|q| q.connects(origin, P(0., width)))
                && body.iter().any(|q| {
                    q.kind == "ARC"
                        && same(q.a, origin)
                        && near(q.radius, width)
                        && near(q.start_angle, 0.)
                        && near(q.end_angle, 90.)
                })
        });
        log.check(
            block_ok,
            "A6",
            &e.handle,
            "Door arc, hinge or leaf changed in block definition",
        );
        let t = if a == target { b } else { a };
        let mid = e.a - h + e.u * (width / 2.);
        let at = |room: &str, s: f64| {
            space.rooms.get(room).is_some_and(|g| {
                [60., 105., 155., 220., 300.]
                    .iter()
                    .any(|offset| inside(g, mid + e.v * (*offset * s)))
            })
        };
        let correct = e.insert(&format!("DOOR_{:.0}", width))
            && (a == target || b == target)
            && at(target, 1.)
            && at(t, -1.)
            && inside(&plugs, mid);
        let mut points = vec![e.a - h];
        for i in 0..=48 {
            points.push(e.tx(P::polar(i as f64 * 90. / 48.) * width) - h);
        }
        let sweep = polygon(points)?;
        let shape_ok = correct && !over(&sweep, &space.walls) && !over(&sweep, &all_niches);
        log.check(
            correct,
            "A1",
            &e.handle,
            "Door does not connect the declared rooms",
        );
        log.check(
            shape_ok,
            "A6",
            &e.handle,
            "Door sweep touches an obstruction",
        );
        budget::spend(2400 + swings.len() * 50)?;
        swings.extend(sweep);
        if x.flat != y.flat {
            let (id, r) = if x.flat == 0 { (b, y) } else { (a, x) };
            log.check(
                x.flat == 0 || y.flat == 0,
                "A1",
                id,
                "Door between apartments",
            );
            log.check(r.hall, "A2", id, "Entrance is not in the hall");
            access.entry(r.flat).or_default().push(id.into());
        } else {
            graph.entry(a.into()).or_default().push(b.into());
            graph.entry(b.into()).or_default().push(a.into());
        }
    }
    let merged = union(&swings);
    log.check(
        (area(&swings) - area(&merged)).abs() < 10.,
        "A6",
        "swings",
        "Intersecting door swings",
    );
    log.check(
        !over(&space.annotation, &merged),
        "A3",
        "labels",
        "Annotation intersects door swing",
    );
    space.swings = merged;
    for e in d.by("door").filter(|e| e.field(1) == "v") {
        let i = e.index(2);
        log.check(
            blocked.insert(i)
                && doors.get(&i).is_some_and(|base| {
                    same(e.a - v, base.a - h)
                        && same(e.u, base.u)
                        && same(e.v, base.v)
                        && e.name == base.name
                }),
            "A1",
            &e.handle,
            "Door differs between plans",
        );
    }
    log.check(
        doors.len() == p.doors && blocked.len() == p.doors && d.by("door").count() == 2 * p.doors,
        "A1",
        "doors",
        "Door count changed",
    );
    let apartments = determine_flats(p);
    for a in &apartments {
        let mut queue = access.get(a).cloned().unwrap_or_default();
        log.check(queue.len() == 1, "A1", a.to_string(), "Expected one entry");
        let mut seen = Set::new();
        while let Some(k) = queue.pop() {
            if seen.insert(k.clone())
                && let Some(next) = graph.get(&k)
            {
                queue.extend(next.clone());
            }
        }
        let rooms = p
            .rooms
            .iter()
            .filter(|(_, r)| r.flat == *a)
            .map(|(k, _)| k.clone())
            .collect::<Set<_>>();
        log.check(seen == rooms, "A3", a.to_string(), "Inaccessible room");
    }
    log.check(
        relevant(&apartments, &space.niches) && nh == p.systems.len(),
        "V7",
        "niches",
        "Shaft and apartment count mismatch",
    );
    log.metric("apartments", apartments.len());
    log.metric("doors", doors.len());
    for w in d.by("window").filter(|e| e.field(1) == "h") {
        let k = w.field(2);
        let id = w.index(3);
        require(window_map.insert(id, w).is_none())?;
        let width = w.number(4);
        let c = w.a - h;
        let ring = polygon(
            [
                P(-width / 2., -62.),
                P(width / 2., -62.),
                P(width / 2., 62.),
                P(-width / 2., 62.),
            ]
            .iter()
            .map(|q| w.tx(*q) - h)
            .collect(),
        )?;
        let in_room = space.rooms.get(k).is_some_and(|g| {
            [-0.48, 0., 0.48]
                .iter()
                .all(|t| inside(g, c + w.u * (width * t) - w.v * 215.))
        });
        let half = width / 2.;
        let block_ok = d.block(w).is_some_and(|v| {
            v.iter().any(|s| s.rectangle(P(-half, -62.), P(half, 62.)))
                && v.iter().any(|s| s.connects(P(-half, 0.), P(half, 0.)))
        });
        log.check(
            block_ok
                && w.insert(&format!("W{:.0}", width))
                && subset(&ring, &plugs)
                && !over(&ring, &space.walls)
                && in_room,
            "H1",
            k,
            "Window crosses a wall or faces the wrong room",
        );
        space
            .windows
            .entry(k.into())
            .or_default()
            .push((c, w.u, width));
    }
    let mut seen = Set::new();
    for w in d.by("window").filter(|e| e.field(1) == "v") {
        log.check(
            seen.insert(w.index(3))
                && window_map
                    .get(&w.index(3))
                    .is_some_and(|q| same(q.a - h, w.a - v) && same(q.u, w.u) && q.name == w.name),
            "H1",
            &w.handle,
            "Window differs between plans",
        );
    }
    log.check(
        window_map.len() == p.windows && seen.len() == p.windows,
        "H1",
        "windows",
        "Window count changed",
    );
    log.metric("windows", window_map.len());
    Ok(space)
}

fn relevant(flats: &Set<usize>, niches: &Map<usize, Region>) -> bool {
    flats.len() == niches.len() && flats.iter().all(|id| niches.contains_key(id))
}
