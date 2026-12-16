use cadbereit_engine::project::*;
#[test]
fn traceable_checks() {
    let p = Project::empty()
        .eval("param W=6000\nc=verify(W,min=5500,unit=\"mm\",source=\"Задание, п. 1\")")
        .unwrap();
    assert_eq!(
        p.inspect(None, None, Some("checks"), false).unwrap()["checks"][0]["passed"],
        true
    );
    assert_eq!(p.eval("set W=4900").unwrap_err().code, "REQUIREMENT_FAILED");
}

#[test]
fn final_counts_and_units() {
    let bad = "b=block(\"fan\",size=(500,500,200))\ncheck=verify(count(block=b),equals=0,unit=\"pcs\",source=\"A\")\na=insert(b,at=(0,0,50),system=\"V\")";
    assert_eq!(
        Project::empty().eval(bad).unwrap_err().code,
        "REQUIREMENT_FAILED"
    );
    let source =
        "units(\"m\")\nr=rect((0,0),(6,3))\nx=verify(r.width,equals=6000,unit=\"mm\",source=\"B\")";
    assert!(Project::empty().eval(source).is_ok());
    assert!(Project::empty().eval(&source.replace("6000", "6")).is_err());
}
#[test]
fn recoverable_non_strict() {
    let code = "param W=2\nc=verify(W,min=3,unit=\"mm\",source=\"B\")";
    let p = Project::compile(
        cadbereit_engine::lang::Program::default()
            .apply(code)
            .unwrap(),
        Default::default(),
        Default::default(),
        false,
    )
    .unwrap();
    let bytes = p.bytes(1, "aproj", Default::default()).unwrap();
    let (q, _) = Project::load(std::str::from_utf8(&bytes).unwrap()).unwrap();
    assert_eq!(q.inspect(None, None, None, true).unwrap()["valid"], false);
    assert!(q.eval("set W=3").is_ok());
}

#[test]
fn inference_for_derived_quantities() {
    let s = Project::empty()
        .eval("units(\"m\")\nr=rect((0,0),(6,3))\nx=r.area+0")
        .unwrap();
    for target in ["r.area+0", "x"] {
        assert_eq!(
            s.eval(&format!(
                r#"t=verify({target},equals=18000,unit="mm",source="Test")"#
            ))
            .unwrap_err()
            .code,
            "UNIT_MISMATCH"
        )
    }
    for test in [
        r#"t=verify(r.width,equals=r.width,unit="mm",source="Test")"#,
        r#"t=verify(r.width*r.depth,equals=18,unit="m2",source="Area")"#,
        r#"t=verify(r.area/r.depth,equals=6000,unit="mm",source="Length")"#,
        r#"t=verify(r.width/r.depth,equals=2,unit="m/m",source="Ratio")"#,
    ] {
        s.eval(test).unwrap();
    }
}
#[test]
fn hidden_components_and_unplaced_views() {
    #[cfg(feature = "share")]
    let src = include_str!("../../../agents/share/workshop.ap");
    let p = Project::empty().eval(src).unwrap();
    assert!(
        p.eval(r#"s03=sheet("A3",scale=50,views=[parts],title="AXO")"#)
            .is_err()
    );
    assert!(Project::empty().eval(&src.replace("a3", "_a3")).is_err());
    assert!(
        p.eval(r#"t=verify(main.diameter,equals=500,unit="mm",source="Diameter")"#)
            .is_err()
    );
    assert!(p.eval("set Xwash=6580").is_err());
    let q = p.inspect(None, None, Some("crossings"), false).unwrap();
    assert!(
        q["crossings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["wall"] == "wash_north" && o["route"] == "right")
    );
}
