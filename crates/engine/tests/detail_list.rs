use cadbereit_engine::project::Project;
#[test]
fn translating_the_minimum_detail_does_not_change_its_validity() {
    for (a, b) in [("1", "1.001"), ("1000000", "1000000.001")] {
        for operation in [
            format!("line(({a},0),({b},0))"),
            format!("polyline([({a},1),({b},1),(3,2)])"),
            format!("measure(\"x\",({a},0),({b},1),at=20)"),
            format!("measure(\"y\",(1,{a}),(1,{b}),at=30)"),
        ] {
            Project::empty()
                .eval(&format!("p=detail() | {operation}"))
                .unwrap();
        }
    }
    for op in [
        "line((1,0),(1.000999,0))",
        "polyline([(1,2),(1.000999,2)])",
        "measure(\"x\",(1,0),(1.000999,0),at=10)",
    ] {
        assert!(
            Project::empty()
                .eval(&format!("p=detail() | {op}"))
                .is_err()
        );
    }
}

fn repeated(n: usize) -> String {
    (0..n)
        .map(|i| format!("circle(({},{}),1)", i % 32 * 4, i / 32 * 4))
        .collect::<Vec<_>>()
        .join(",\n")
}
#[test]
fn flat_detail_avoids_deep_pipelines_and_preserves_snapshots() {
    let source = format!("p=detail(scale=1,items=[\n{}\n])", repeated(512));
    let large = Project::empty().eval(&source).unwrap();
    assert_eq!(large.model.views["p"].graphics.len(), 512);
    let snap = serde_json::to_string(&large.snapshot(9)).unwrap();
    let (saved, version) = Project::load(&snap).unwrap();
    assert_eq!(version, 9);
    assert_eq!(saved.program.source(), large.program.source());
    assert_eq!(saved.model.views["p"].graphics.len(), 512);
    for code in [
        format!("p=detail(items=[{}])", repeated(513)),
        format!("p=detail(items=[{}]) | line((0,0),(1,1))", repeated(512)),
    ] {
        assert_eq!(Project::empty().eval(&code).unwrap_err().code, "LIMIT");
    }
}
#[test]
fn flat_and_short_forms_render_the_same_items_in_the_same_order() {
    let a = "line((0,0),(W,0))";
    let b = "circle((W/2,10),4)";
    let c = "measure(\"x\",(0,0),(W,0),at=-10)";
    let d = "note(\"A\",at=(2,7))";
    let common = "param W=30\np=detail(scale=1";
    let inline = Project::empty()
        .eval(&format!("{common}) | {a} | {b} | {c} | {d}"))
        .unwrap();
    let flat = Project::empty()
        .eval(&format!("{common},items=[{a},{b},{c}]) | {d}"))
        .unwrap();
    for change in ["set W=40", "set W=70"] {
        let first = inline.eval(change).unwrap();
        let other = flat.eval(change).unwrap();
        assert_eq!(
            first.model.views["p"].graphics,
            other.model.views["p"].graphics
        );
        assert_eq!(
            first
                .inspect(None, Some("p"), Some("dimensions"), false)
                .unwrap(),
            other
                .inspect(None, Some("p"), Some("dimensions"), false)
                .unwrap()
        );
    }
    for bad in [
        "p=detail(items=[42])",
        "p=detail(items=[circle((0,0),-1)])",
        "p=detail(items=[detail()])",
        "p=detail(items=[line((0,0),(1,1)) | note(\"test\",at=(0,0))])",
    ] {
        assert!(Project::empty().eval(bad).is_err());
    }
}
