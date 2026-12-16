use cadbereit_engine::project::*;
#[cfg(feature = "share")]
#[test]
fn shared_blocks() {
    let p = Project::empty()
        .eval(include_str!("../../../agents/share/workshop.ap"))
        .unwrap();
    let data = p.inspect(None, None, Some("blocks"), false).unwrap();
    assert_eq!(data["count"], 13);
    let dxf = String::from_utf8(p.bytes(1, "dxf", Default::default()).unwrap()).unwrap();
    assert!(dxf.contains("ОВ_AP_Шахта"));
    assert!(dxf.contains("ОТ_AP_Коллектор_6"));
    assert!(p.inspect(None, None, Some("checks"), false).unwrap()["ready"] == true);
}
