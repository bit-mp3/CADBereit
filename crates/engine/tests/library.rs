use cadbereit_engine::{drawing::Style, dxf::Tags, render, underlay};
const DXF: &str = include_str!("../../../examples/survey.dxf");
#[test]
fn survey_library_is_read_only() {
    let (page, canvas) = underlay::library(Some(DXF), "poi", 0).unwrap();
    assert_eq!(page["count"], 1);
    let b = &page["blocks"][0];
    assert_eq!(b["name"], "POINT");
    assert_eq!(b["entities"], 3);
    assert_eq!(b["size"], serde_json::json!([440.0, 440.0]));
    assert_eq!(page["losses"]["ELLIPSE"], 1);
    assert_eq!(b["losses"], serde_json::json!({}));
    assert!(
        render::png(&canvas, &Style::default(), 600)
            .unwrap()
            .starts_with(b"\x89PNG")
    );
}
#[test]
fn pages_search_cyrillic_and_unknown_units() {
    let (page, _) = underlay::library(None, "", 0).unwrap();
    assert_eq!(
        page["count"],
        if cfg!(feature = "share") { 13 } else { 126 }
    );
    assert_eq!(page["next"], 12);
    let (last, _) =
        underlay::library(None, "ов_", if cfg!(feature = "share") { 0 } else { 36 }).unwrap();
    assert_eq!(last["count"], if cfg!(feature = "share") { 5 } else { 46 });
    assert!(last["next"].is_null());
    let (none, _) = underlay::library(None, "xyznotthere", 0).unwrap();
    assert_eq!(none["count"], 0);
    let (q, _) = underlay::library(Some(&DXF.replace("$INSUNITS", "$GONE")), "", 0).unwrap();
    assert!(q["units"].is_null());
}
#[test]
fn preserve_full_dxf_precision() {
    let mut a = Tags::default();
    a.pt(
        10,
        cadbereit_engine::geom::P(101.52222491936675, -0.0000000000001),
    );
    let mut b = Tags::default();
    b.pt(10, cadbereit_engine::geom::P(101.5222249193668, 0.));
    assert_ne!(a.0, b.0);
    assert_eq!(
        a.0.lines().nth(1).unwrap().parse::<f64>().unwrap(),
        101.52222491936675
    );
}
