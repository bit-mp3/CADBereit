use cadbereit_engine::project::*;
use serde_json::json;
#[cfg(feature = "share")]
const WORK: &str = include_str!("../../../agents/share/workshop.ap");
#[test]
fn locate_break() {
    let code = r#"
param X=2500
d = block("drain",size=(400,400,200))
a = insert(d,at=(0,0,0),system="K1")
b = insert(d,at=(3000,0,0),system="K1")
p = pipe([a.port,(2500,0,0)],diameter=110,system="K1")
q = pipe([(X,0,0),b.port],diameter=110,system="K1")
"#;
    let p = Project::empty().eval(code).unwrap();
    let q = p.inspect(None, None, Some("network:K1"), false).unwrap();
    assert_eq!(q["open_ends"], json!([]));
    assert_eq!(q["components"].as_array().unwrap().len(), 1);
    let broken = p.eval("set X=2510").unwrap();
    let q = broken
        .inspect(None, None, Some("network:K1"), false)
        .unwrap();
    assert_eq!(q["open_ends"].as_array().unwrap().len(), 2);
    assert_eq!(q["components"].as_array().unwrap().len(), 2);
    assert_eq!(
        broken
            .eval(r#"check=verify(open_ends(system="K1"),equals=0,unit="pcs",source="K1")"#)
            .unwrap_err()
            .code,
        "REQUIREMENT_FAILED"
    );
    assert_eq!(
        broken
            .eval(r#"check=verify(components(system="K1"),equals=1,unit="pcs",source="K1")"#)
            .unwrap_err()
            .code,
        "REQUIREMENT_FAILED"
    );
}
#[test]
fn query_project() {
    let p = Project::empty().eval(WORK).unwrap();
    assert_eq!(
        p.select(r#"select(type="insert",system="П1",block=terminal)"#)
            .unwrap(),
        ["a1", "a2", "a3"]
    );
    let v = p
        .inspect(None, Some("equipment"), Some("schedule"), false)
        .unwrap();
    assert_eq!(v["rows"].as_array().unwrap().len(), 7);
    let v = p
        .inspect(None, Some("vp"), Some("components"), false)
        .unwrap();
    assert!(v["components"].as_array().unwrap().len() >= 23);
    assert_eq!(
        p.inspect(None, None, Some("network:П1"), false).unwrap()["open_ends"],
        json!([])
    );
    assert_eq!(
        p.inspect(None, None, Some("network:К1"), false).unwrap()["open_ends"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let r = Project::empty()
        .eval(include_str!("../../../examples/room.ap"))
        .unwrap();
    assert_eq!(
        r.inspect(None, None, Some("wall_area(z=450)"), false)
            .unwrap()["area_m2"],
        3.98
    );
}
