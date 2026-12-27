//! Independent, read-only gate for CADBereit service drawings. Inspect geometry
//! decoded from the saved file, not a pre-computed "passed" flag. All
//! schedules consist of bounded JSON data. No path, URL or code is followed.
mod building;
mod diagram;
mod heat;
mod input;
mod intake;
mod ventilation;

use crate::{
    Error, Result, budget,
    geom::{P, Region, area, inside, intersect, minus, polygon, union},
};
use input::{Drawing, Item};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap as Map, BTreeSet as Set};

#[derive(Deserialize)]
struct Room {
    flat: usize,
    hall: bool,
    net: f64,
    gross: f64,
    air: f64,
    heat: f64,
    load: f64,
}
#[derive(Deserialize)]
struct Panel {
    room: String,
    width: f64,
    window: f64,
    power: f64,
    t1: f64,
    t2: f64,
}
#[derive(Deserialize)]
struct Outlet {
    room: String,
    flow: f64,
    diameter: f64,
    grid: f64,
    length: f64,
}
#[derive(Deserialize)]
struct System {
    common_m: f64,
    kitchen_d: f64,
    sanitary_d: f64,
    flow: f64,
    intake_dynamic: f64,
    outlets: Map<String, Outlet>,
    paths: Vec<Vec<[f64; 4]>>,
}
#[derive(Deserialize)]
struct Riser {
    prefix: String,
    system: String,
    heights: Vec<f64>,
    satellite: f64,
    step: f64,
}
#[derive(Deserialize)]
struct District {
    lengths: Vec<f64>,
    total: f64,
    equipment: Map<String, usize>,
}
#[derive(Deserialize)]
struct Schedule {
    schema: String,
    rooms: Map<String, Room>,
    panels: Map<String, Panel>,
    systems: Map<String, System>,
    groups: Map<String, [f64; 2]>,
    levels: usize,
    scales: Vec<f64>,
    origin_h: P,
    origin_v: P,
    doors: usize,
    windows: usize,
    openings: usize,
    min_bend: f64,
    pitch: f64,
    diameter: f64,
    valve_zeta: f64,
    added_pa: f64,
    #[serde(default = "profile_depths")]
    depths_mm: [f64; 2],
    #[serde(default = "profile_clearance")]
    pipe_clearance: f64,
    heat_w: f64,
    floor_flow: f64,
    district: Option<District>,
    diagram: Option<Riser>,
}
// The first cadbereit.tgv/1 floor drawings used the same two elevations
// without writing these settings separately into the schedule.
fn profile_depths() -> [f64; 2] {
    [-45., -105.]
}
fn profile_clearance() -> f64 {
    32.
}
#[derive(Default)]
struct Log {
    findings: Vec<Value>,
    errors: usize,
    notes: usize,
    metrics: Map<&'static str, Value>,
}
impl Log {
    fn check(&mut self, ok: bool, code: &'static str, obj: impl AsRef<str>, detail: &str) {
        if !ok {
            self.errors += 1;
            if self.findings.len() < 60 {
                self.findings
                    .push(json!({"code":code,"object":obj.as_ref(),"detail":detail}));
            }
        }
    }
    fn metric(&mut self, k: &'static str, v: impl serde::Serialize) {
        self.metrics.insert(k, json!(v));
    }
}
fn invalid() -> Box<Error> {
    Error::new(
        "SERVICE_INPUT",
        "Incomplete or invalid typed service geometry",
    )
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}
fn same(a: P, b: P) -> bool {
    (a - b).len() < 0.02
}
fn delta(a: &Region, b: &Region) -> f64 {
    area(&minus(a, b)) + area(&minus(b, a))
}
fn over(a: &Region, b: &Region) -> bool {
    area(&intersect(a, b)) > 0.1
}
fn subset(a: &Region, b: &Region) -> bool {
    !a.is_empty() && area(&minus(a, b)) < 0.1
}
fn merge(regions: impl IntoIterator<Item = Region>) -> Region {
    let all: Region = regions.into_iter().flatten().collect();
    if all.is_empty() { vec![] } else { union(&all) }
}
fn require(valid: bool) -> Result<()> {
    if valid { Ok(()) } else { Err(invalid()) }
}
fn check_district(d: &Drawing, p: &Schedule, log: &mut Log) {
    if let Some(site) = &p.district {
        let mut lengths = site.lengths.clone();
        let mut seen: Vec<_> = d.site_lengths.iter().map(|mm| mm / 1000.).collect();
        lengths.sort_by(f64::total_cmp);
        seen.sort_by(f64::total_cmp);
        let total: f64 = seen.iter().sum();
        log.check(
            !seen.is_empty()
                && seen.len() == lengths.len()
                && near(site.total, total)
                && seen
                    .iter()
                    .zip(&lengths)
                    .all(|(a, b)| (*a - *b).abs() < 0.001),
            "S1",
            "TS-HEAT",
            "Measured axes disagree with network sections",
        );
        log.check(
            site.equipment == d.equipment,
            "S2",
            "district",
            "Mismatch in chamber or equipment count",
        );
        log.metric("network_length_m", total);
        log.metric("sections", seen.len());
        log.metric("site_equipment", &d.equipment);
    }
    let mut scales = p.scales.clone();
    let mut actual = d.scales.clone();
    scales.sort_by(f64::total_cmp);
    actual.sort_by(f64::total_cmp);
    log.check(
        scales.len() == actual.len() && scales.iter().zip(&actual).all(|(x, y)| near(*x, *y)),
        "PAPER",
        "viewports",
        "Missing, extra or rescaled viewport",
    );
    log.metric("scale_denominators", actual);
}

/// Decode and verify the embedded schedule against entities. An ordinary
/// untagged DWG, even a visually perfect one, is never classified as verified.
pub fn verify(raw: &str) -> Result<Value> {
    verify_with_curve(raw, None)
}

/// Optional manufacturer curve ordered by flow per device in m³/h, loss in Pa.
pub fn verify_with_curve(raw: &str, curve: Option<&[[f64; 2]]>) -> Result<Value> {
    let _guard = budget::Guard::request();
    if let Some(points) = curve {
        intake::validate(points)?;
    }
    let (drawing, plan) = input::read(raw)?;
    let Some(plan) = plan else {
        return Ok(json!({
            "status":"unverified","releasable":false,"geometry_ok":null,"scope":"cadbereit.tgv/1",
            "reason":"NO_EMBEDDED_SCHEDULE","tagged":drawing.items.len()
        }));
    };
    require(
        plan.schema == "cadbereit.tgv/1"
            && !plan.rooms.is_empty()
            && plan.rooms.len() <= 512
            && (1..=128).contains(&plan.levels)
            && !plan.panels.is_empty()
            && !plan.systems.is_empty()
            && plan.systems.len() <= 128
            && plan.panels.len() <= 512
            && (1..=1024).contains(&plan.doors)
            && plan.windows <= 1024
            && plan.openings <= 2048
            && plan.valve_zeta >= 0.
            && plan.added_pa >= 0.
            && plan.diameter > 0.
            && plan.min_bend >= plan.diameter
            && plan.pitch >= plan.diameter
            && plan.depths_mm.iter().all(|z| z.abs() <= 1e5)
            && plan.depths_mm[0] - plan.depths_mm[1] >= plan.diameter.max(60.)
            && plan.pipe_clearance >= plan.diameter
            && plan.pipe_clearance <= 10000.
            && plan
                .rooms
                .values()
                .all(|r| r.air >= 0. && r.heat >= 0. && r.net > 0. && r.gross >= r.net)
            && plan.panels.values().all(|s| {
                s.window >= 0.
                    && s.power > 0.
                    && s.width > 0.
                    && s.width < 1e5
                    && s.t1 > 0.
                    && s.t2 > 0.
            })
            && plan.systems.values().all(|s| {
                s.outlets.len() == 3
                    && s.flow > 0.
                    && s.common_m > 0.
                    && s.common_m < 1e3
                    && s.kitchen_d > 0.
                    && s.kitchen_d <= 1e4
                    && s.sanitary_d > 0.
                    && s.sanitary_d <= 1e4
                    && s.outlets.values().all(|t| {
                        t.flow > 0.
                            && t.diameter > 0.
                            && t.diameter <= 1e4
                            && t.length > 0.
                            && t.grid > 0.
                    })
            })
            && !plan.groups.is_empty()
            && plan.groups.len() <= 1024
            && !plan.scales.is_empty()
            && plan.scales.iter().all(|s| *s > 0.)
            && plan.heat_w > 0.
            && plan.floor_flow > 0.
            && plan.groups.values().all(|l| l[0] > 0. && l[1] > 0.)
            && [plan.origin_h, plan.origin_v].iter().all(|p| p.len() < 1e8),
    )?;
    let mut log = Log::default();
    log.check(drawing.mm, "UNITS", "$INSUNITS", "Expected millimetres");
    log.check(
        drawing.untagged == 0,
        "EXTRA",
        "model",
        "Unidentified objects on a dedicated layer",
    );
    log.check(
        drawing.invisible == 0,
        "HIDDEN",
        "model",
        "Hidden or non-printing production objects",
    );
    log.metric("objects", drawing.items.len());
    let space = building::check(&drawing, &plan, &mut log)?;
    heat::check(&drawing, &plan, &space, &mut log)?;
    ventilation::check(&drawing, &plan, &space, &mut log)?;
    intake::check(&plan, curve, &mut log)?;
    diagram::check(&drawing, &plan, &mut log)?;
    check_district(&drawing, &plan, &mut log);
    let status = if log.errors > 0 {
        "failed"
    } else if log.notes > 0 {
        "needs_review"
    } else {
        "checked"
    };
    Ok(
        json!({"status":status,"schema":plan.schema,"geometry_ok":log.errors==0,
        "releasable":log.errors==0&&log.notes==0,"errors":log.errors,"warnings":log.notes,
        "issues":log.findings,"metrics":log.metrics,
        "scope":"typed floor, heating, exhaust, site and sheet scales. Not a compliance certificate"}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fragment(records: &str) -> String {
        format!("0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n{records}0\nENDSEC\n0\nEOF\n")
    }
    #[test]
    fn unknown_drawing_has_no_engineering_clearance() {
        let plain = verify(&fragment("")).unwrap();
        assert_eq!(plain["status"], "unverified");
        assert!(plain["geometry_ok"].is_null());
        assert_eq!(plain["releasable"], false);
        assert!(verify("0\nSECTION\n2").is_err());
    }
    #[test]
    fn malformed_embedded_payload_never_passes() {
        for body in [
            "CB1:0:1:AAAA",
            "CB1:1:1:AAAA",
            "CB1:0:2:AAAA",
            "CB1:0:2049:AAAA",
            "CB1:0:1:999:AA",
            "CB1:0:1:***",
            "CB1:0:2:AA\n1000\nCB1:0:2:AA",
            "CB1:1:2:AA\n1000\nCB1:0:1:AA",
        ] {
            let raw = fragment(&format!("1001\nCADBEREIT_PLAN\n1000\n{body}\n"));
            assert!(verify(&raw).is_err());
        }
        let raw = fragment("1001\nOTHER\n1000\nCB1:0:2:AAAA\n");
        assert_eq!(verify(&raw).unwrap()["status"], "unverified");
    }
    #[test]
    fn repeated_identity_and_invalid_coordinates_are_rejected() {
        let tag = "1001\nCADBEREIT\n1000\n[\"wall\",1]\n";
        for bad in [tag, "10\nNaN\n", "20\nInfinity\n", "10\n1e90\n"] {
            assert!(verify(&fragment(&format!("{tag}{bad}"))).is_err());
        }
    }
}
