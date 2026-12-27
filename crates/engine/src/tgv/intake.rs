//! Apply measured pressure drops to a parallel set of identical inlets.
//! A trial zeta profile, duct resistance and measured points remain distinct.
//! No curve fitting, extrapolation or claimed product certification.
use super::*;

pub(super) fn validate(curve: &[[f64; 2]]) -> Result<()> {
    if !(2..=128).contains(&curve.len())
        || curve.iter().flatten().any(|v| !(0.0..=1e6).contains(v))
        || !curve
            .windows(2)
            .all(|a| a[0][0] < a[1][0] && a[0][1] <= a[1][1])
    {
        return Err(Error::new(
            "ARGUMENT",
            "Expected 2..128 increasing [flow_m3_h, pressure_Pa] points with nondecreasing loss",
        ));
    }
    Ok(())
}

#[derive(Debug, PartialEq)]
enum Loss {
    Known(f64),
    LowerBound(f64),
    BelowRange,
}
fn loss(points: &[[f64; 2]], q: f64) -> Loss {
    for pair in points.windows(2) {
        let [a, b] = pair[0];
        let [x, y] = pair[1];
        if (a..=x).contains(&q) {
            return Loss::Known(b + (q - a) * (y - b) / (x - a));
        }
    }
    if let Some(&[x, y]) = points.last()
        && q > x
    {
        return Loss::LowerBound(y);
    }
    Loss::BelowRange
}

pub(super) fn check(p: &Schedule, curve: Option<&[[f64; 2]]>, log: &mut Log) -> Result<()> {
    let mut systems = Map::new();
    let mut count = 0usize;
    let mut outside = 0usize;
    let mut highest = f64::NEG_INFINITY;
    for (id, s) in &p.systems {
        let n = id.parse::<usize>().map_err(|_| invalid())?;
        // Simultaneous parallel inlets. The largest branch flow controls
        // the lower bound on the pressure drop, not the sum of the drops.
        let q = p
            .rooms
            .values()
            .filter(|r| r.flat == n)
            .map(|r| r.air)
            .fold(0., f64::max);
        require(q > 0.)?;
        let available = s
            .paths
            .iter()
            .map(|paths| {
                paths
                    .iter()
                    .map(|[a, f, l, _]| a - f - l)
                    .fold(f64::INFINITY, f64::min)
            })
            .collect::<Vec<_>>();
        let mut item = json!({"per_inlet_max_m3_h":q,
             "worst_floor_pa":available.iter().copied().fold(f64::INFINITY,f64::min),
             "best_floor_pa":available.iter().copied().fold(f64::NEG_INFINITY,f64::max)});
        if let Some(points) = curve {
            let value = loss(points, q);
            let result = match value {
                Loss::Known(dp) => {
                    item["pressure_pa"] = json!(dp);
                    Some(dp)
                }
                Loss::LowerBound(dp) => {
                    item["at_least_pa"] = json!(dp);
                    outside += available.len();
                    Some(dp)
                }
                Loss::BelowRange => {
                    outside += available.len();
                    None
                }
            };
            item["within_curve"] = json!(matches!(value, Loss::Known(_)));
            if let Some(dp) = result {
                let mut failed = vec![];
                for (i, &head) in available.iter().enumerate() {
                    let deficit = dp - (head + p.added_pa);
                    highest = highest.max(deficit);
                    if deficit > 1e-6 {
                        failed.push(i + 1);
                    }
                }
                count += failed.len();
                item["insufficient_floors"] = json!(failed);
            }
        }
        systems.insert(id, item);
    }
    log.metric("inlet_allowance", systems);
    if let Some(points) = curve {
        log.metric("inlet_curve", points);
        log.metric("inlet_curve_deficit_flats", count);
        log.metric("inlet_curve_outside_flats", outside);
        log.metric("inlet_curve_max_shortfall_at_least_pa", highest.max(0.));
        if count > 0 || outside > 0 {
            log.notes += 1;
            log.findings.push(json!({"code":"V6_CURVE","detail":"Check actual inlet pressure loss. Out-of-range points are not extrapolated. Insufficient counts include proven lower bounds.",
                "insufficient_flats":count,"outside_curve_flats":outside}));
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_interpolation_only() {
        let points = [[12., 0.5], [20., 1.5], [30., 3.]];
        validate(&points).unwrap();
        assert_eq!(loss(&points, 12.), Loss::Known(0.5));
        assert_eq!(loss(&points, 25.), Loss::Known(2.25));
        assert_eq!(loss(&points, 30.), Loss::Known(3.));
        assert_eq!(loss(&points, 31.), Loss::LowerBound(3.));
        assert_eq!(loss(&points, 11.), Loss::BelowRange);
    }
    #[test]
    fn reject_invalid_curves() {
        assert!(validate(&[]).is_err());
        assert!(validate(&[[1., 0.]]).is_err());
        for v in [[0., 1.], [2., -1.], [3., 0.5], [f64::NAN, 0.], [1., 2.]] {
            assert!(validate(&[[1., 1.], v]).is_err());
        }
    }
}
