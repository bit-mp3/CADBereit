use cadbereit_engine::{lang::Program, project::*};
const DXF: &str = include_str!("../../../examples/survey.dxf");
const CODE: &str = include_str!("../../../examples/underlay.ap");
#[test]
fn unknown_units() {
    let p = Project::empty()
        .eval("s=underlay(\"examples/survey.dxf\")")
        .unwrap_err();
    assert_eq!(p.code, "ASSET_REQUIRED");
    let raw = DXF.replace("$INSUNITS", "$UNDEFINED");
    let make = |src| {
        Project::build_with(
            Program::default().apply(src).unwrap(),
            Default::default(),
            [("a.dxf".to_string(), raw.clone())].into(),
        )
    };
    assert_eq!(
        make("r=underlay(\"a.dxf\")").unwrap_err().code,
        "UNIT_UNKNOWN"
    );
    assert!(make("r=underlay(\"a.dxf\",units=\"mm\")").is_ok())
}
#[test]
fn transformed() {
    let p = Project::build_with(
        Program::default().apply(CODE).unwrap(),
        Default::default(),
        [("examples/survey.dxf".into(), DXF.into())].into(),
    )
    .unwrap();
    let u = &p.model.underlays["survey"];
    assert_eq!(u.filtered, 1);
    assert_eq!(u.losses["ELLIPSE"], 1);
    let pairs = u.inspect("candidates").unwrap();
    assert_eq!(pairs["candidates"].as_array().unwrap().len(), 2);
    let q = u
        .inspect("find(layer=\"TRACE\",type=\"LINE\",box=(0,0,500,6800))")
        .unwrap();
    assert_eq!(q["count"], 2);
    let bytes = p.bytes(1, "aproj", Default::default()).unwrap();
    let (p, _) = Project::load(std::str::from_utf8(&bytes).unwrap()).unwrap();
    assert!(p.eval("set A=0").is_ok())
}
