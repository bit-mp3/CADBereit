//! Compare the actual, editable riser against floor terminals and branch lengths.
//! Every grille must reach the right floor without a gap or reusing its neighbour's branch.
use super::*;

fn other(e: &Item, p: P) -> Option<P> {
    if same(e.a, p) {
        Some(e.b)
    } else if same(e.b, p) {
        Some(e.a)
    } else {
        None
    }
}
fn single(mut it: impl Iterator<Item = P>) -> Option<P> {
    let a = it.next()?;
    it.next().is_none().then_some(a)
}
fn vertical(e: &Item) -> (P, P) {
    if e.a.1 <= e.b.1 {
        (e.a, e.b)
    } else {
        (e.b, e.a)
    }
}

/// Standard representation uses two satellite ducts per floor, one shared
/// horizontal link from the sanitary tee and one straight feed per grille.
pub(super) fn check(d: &Drawing, p: &Schedule, log: &mut Log) -> Result<()> {
    let Some(spec) = p.diagram.as_ref() else {
        log.check(d.diagram.is_empty(), "V5", "riser", "No riser schedule");
        return Ok(());
    };
    require(
        spec.prefix.starts_with("VE")
            && spec.prefix.len() <= 32
            && spec.heights.len() == p.levels
            && spec.heights.iter().all(|l| *l > 0. && *l < 1e3)
            && spec.step > 0.
            && spec.satellite > 0.,
    )?;
    let s = p.systems.get(&spec.system).ok_or_else(invalid)?;
    let names = ["kitchen", "bath", "wc"];
    let mut mains = Vec::new();
    let mut ends = Vec::new();
    let mut ducts = Vec::new();
    let mut holes = Vec::new();
    let mut heights = 0;
    let grill = format!("{}-GRILLE", spec.prefix);
    for e in &d.diagram {
        match (e.kind.as_str(), e.layer.strip_prefix(&spec.prefix)) {
            ("LINE", Some("-MAIN")) => mains.push(vertical(e)),
            ("LINE", Some("-DUCT")) => ducts.push(e),
            ("CIRCLE", Some("-DUCT")) => holes.push(e.radius * 2.),
            ("DIMENSION", Some("-DIM")) => {
                if near(e.dimension, spec.step * 1000.) {
                    heights += 1;
                }
                log.check(
                    e.text.is_empty() || e.text == "<>",
                    "GRID",
                    &e.handle,
                    "Fixed dimension text in riser",
                );
            }
            ("INSERT", Some("-FIT")) if e.name == grill => ends.push(e),
            _ => log.check(false, "V5", &e.handle, "Incorrect diagram layer or block"),
        }
    }
    log.metric("diagram_levels", mains.len());
    log.metric("diagram_grilles", ends.len());
    log.check(
        heights == p.levels,
        "GRID",
        &spec.prefix,
        "Incorrect floor heights on diagram",
    );
    let mut diam = [s.kitchen_d, s.sanitary_d];
    diam.sort_by(f64::total_cmp);
    holes.sort_by(f64::total_cmp);
    log.check(
        holes.len() == 2 && holes.iter().zip(diam).all(|(a, b)| near(*a, b)),
        "V7",
        &spec.prefix,
        "Satellite cross section mismatch",
    );
    if mains.len() != p.levels || ends.len() != 3 * p.levels || ducts.len() > p.levels * 12 + 128 {
        log.check(false, "V5", &spec.prefix, "Diagram inventory mismatch");
        return Ok(());
    }
    mains.sort_by(|x, y| x.0.1.total_cmp(&y.0.1));
    for (i, &(base, top)) in mains.iter().enumerate() {
        log.check(
            near(base.0, top.0)
                && near(top.1 - base.1, spec.heights[i] * 1000.)
                && (i == 0 || same(base, mains[i - 1].1)),
            "V5",
            &spec.prefix,
            "Disconnected or resized main duct",
        );
    }
    let mut feeds: [Vec<P>; 3] = Default::default();
    for e in ends {
        let i = if e.u.0 > 0.9 * e.u.len() {
            0
        } else if e.u.0 < -0.9 * e.u.len() {
            1
        } else {
            2
        };
        let t = s.outlets.get(names[i]).ok_or_else(invalid)?;
        let tip = single(ducts.iter().filter_map(|z| other(z, e.a)));
        let Some(tip) = tip else {
            log.check(
                false,
                "V5",
                &e.handle,
                "Detached or duplicated grille branch",
            );
            continue;
        };
        let direction = tip - e.a;
        log.check(
            near(direction.len(), 1000. * t.length)
                && e.u.len() > 0.
                && e.v.len() > 0.
                && direction.len() > 0.
                && same(direction.unit(), e.u.unit()),
            "V5",
            &e.handle,
            "Wrong feed length or grille direction",
        );
        feeds[i].push(tip);
    }
    for list in &mut feeds {
        if list.len() != p.levels {
            log.check(false, "V5", &spec.prefix, "Missing diagram branch");
            return Ok(());
        }
        list.sort_by(|a, b| a.1.total_cmp(&b.1));
    }
    for (i, &(target, _)) in mains.iter().enumerate() {
        let tee = feeds[1][i];
        let kitchen = feeds[0][i];
        let shared = single(ducts.iter().filter_map(|z| other(z, tee)).filter(|&b| {
            near(b.1, tee.1) && b.0 < tee.0 && near((tee - b).len(), s.common_m * 1000.)
        }));
        log.check(
            same(tee, feeds[2][i]) && near(tee.1, kitchen.1) && shared.is_some(),
            "V5",
            &spec.prefix,
            "Invalid sanitary tee or shared feed",
        );
        for point in [Some(kitchen), shared].into_iter().flatten() {
            let arm = single(
                ducts
                    .iter()
                    .filter_map(|z| other(z, point))
                    .filter(|b| near(b.0, point.0) && b.1 > point.1),
            );
            log.check(
                arm.is_some_and(|elbow| {
                    near(elbow.1, target.1)
                        && near(
                            (target - elbow).len() + (elbow - point).len(),
                            spec.satellite * 1000.,
                        )
                        && ducts.iter().filter(|z| z.connects(elbow, target)).count() == 1
                }),
                "V5",
                &spec.prefix,
                "Disconnected or shortened satellite",
            );
        }
    }
    Ok(())
}
