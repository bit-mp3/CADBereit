use cadbereit_engine::{lang::Program, project::Project};

const ROOM: &str = include_str!("../../../examples/room.ap");

#[test]
fn patch_keeps_pipeline_dependencies_and_snapshots() {
    let before = Project::empty().eval(ROOM).unwrap();
    let after = before
        .eval(
            r#"edit("win1",width=B+600,mark="ОК-02")
edit("room1",name="Студия \"А\"")
edit("p1",title="План помещений")"#,
        )
        .unwrap();
    assert_eq!(before.model.rooms["room1"].name, "Кабинет");
    assert_eq!(after.model.rooms["room1"].name, "Студия \"А\"");
    assert_eq!(after.model.openings["win1"].mark, "ОК-02");
    assert_eq!(after.model.openings["win1"].width, 1500.);
    assert!(after.program.dependents("B").iter().any(|id| id == "win1"));
    let source = after.program.source();
    assert!(source.contains("| dimensions(") && source.contains("| labels("));
    assert!(!source.contains("edit("));
    let plain = Project::empty().eval(&source).unwrap();
    assert!(after.program.equivalent(&plain.program));
    let raw = after.bytes(7, "aproj", Default::default()).unwrap();
    let (rt, rev) = Project::load(std::str::from_utf8(&raw).unwrap()).unwrap();
    assert_eq!(rev, 7);
    assert!(rt.program.equivalent(&after.program));
    assert_eq!(
        rt.eval("set B=1000").unwrap().model.openings["win1"].width,
        1600.
    );
    let independent = rt.eval(r#"edit("win1",width=1400)"#).unwrap();
    assert!(!independent.program.defs["win1"].deps.contains("B"));
}

#[test]
fn replace_is_exact_scoped_and_counted() {
    let p = Program::default()
        .apply(
            r#"a = room(poly,name="Зал")
b = room(poly,name="Зал")
c = room(poly,name="Зал 1")
d = auto_room(at=(1,2),name="Зал")
e = cadblock("Зал",name="Зал",units="mm")
f = plan(title="Зал") | text("Зал",at=(1,1))
poly = rect((0,0),(2,2))"#,
        )
        .unwrap();
    let code = r#"replace_text("Зал","Холл",field="name",type="room",expect=2)"#;
    let q = p.apply(code).unwrap();
    for id in ["a", "b"] {
        assert!(q.defs[id].source.contains("Холл"));
    }
    for id in ["c", "d", "e", "f", "poly"] {
        assert_eq!(p.defs[id].source, q.defs[id].source);
    }
    let all = p
        .apply(&code.replace("type=\"room\",expect=2", "expect=3"))
        .unwrap();
    assert!(all.defs["d"].source.contains("Холл"));
    assert_eq!(p.defs["e"].source, all.defs["e"].source);
    assert!(all.equivalent(&Program::default().apply(&all.source()).unwrap()));
    let error = p.apply(&code.replace("expect=2", "expect=1")).unwrap_err();
    assert_eq!(error.code, "REPLACE_COUNT");
    assert_eq!(error.actual, 2);
}

#[test]
fn invalid_operations_have_no_effect() {
    let p = Project::empty().eval(ROOM).unwrap();
    let original = p.program.source();
    for (input, code) in [
        (r#"edit("unknown",name="Зал")"#, "UNKNOWN_REF"),
        (r#"edit("B",name="Зал")"#, "EDIT_TARGET"),
        (r#"edit("room1")"#, "ARGUMENT"),
        (r#"edit("room1",nme="Зал")"#, "ARGUMENT"),
        (r#"edit("win1",width=missing)"#, "UNKNOWN_REF"),
        (r#"edit("win1",width=win1.width)"#, "CYCLE"),
        (r#"edit("win1",width=90000)"#, "OPENING_OUTSIDE"),
        (r#"replace_text("Кабинет","Зал",field="name")"#, "ARGUMENT"),
        (
            r#"replace_text("Кабинет","Зал",field="name",expect=0)"#,
            "ARGUMENT",
        ),
        (
            r#"replace_text("Кабинет","Зал",field="name",expect=1.5)"#,
            "ARGUMENT",
        ),
        (
            r#"replace_text("Кабинет","Зал",field="status",expect=1)"#,
            "REPLACE_FIELD",
        ),
        (
            r#"replace_text("кабинет","Зал",field="name",expect=1)"#,
            "REPLACE_COUNT",
        ),
        (
            r#"edit("room1",number="201")
replace_text("Кабинет","Зал",field="name",expect=1)"#,
            "DUPLICATE_EDIT",
        ),
    ] {
        assert_eq!(p.eval(input).unwrap_err().code, code, "{input}");
    }
    assert_eq!(p.program.source(), original);
    let err = p.eval("\nedit(\"win1\",width=missing)").unwrap_err();
    assert_eq!((err.object.as_str(), err.line), ("win1", 2));
}

#[test]
fn edits_do_not_bypass_checks_or_visual_review() {
    let review = r#"r=review("Проверить план",source="Задание",target=sheet1"#;
    let p = Project::empty()
        .eval(&format!("{ROOM}\n{review})"))
        .unwrap();
    let ok = p
        .eval(&format!(
            r#"{review},status="checked",stamp="{}",note="Сверено")"#,
            p.reviews[0].stamp
        ))
        .unwrap();
    assert!(ok.ready());
    let after = ok
        .eval(r#"replace_text("Кабинет","Студия",field="name",expect=1)"#)
        .unwrap();
    assert_eq!(after.reviews[0].status, "stale");
    assert!(!after.ready());
    assert_eq!(
        after
            .eval(r#"edit("r",status="checked")"#)
            .unwrap_err()
            .code,
        "EDIT_TARGET"
    );
    let checked = ok
        .eval(r#"v=verify(win1.width,equals=1500,unit="mm",source="Проём")"#)
        .unwrap();
    assert!(checked.eval(r#"edit("win1",width=1400)"#).is_err());
    assert_eq!(
        checked.eval(r#"edit("v",equals=1400)"#).unwrap_err().code,
        "EDIT_TARGET"
    );
}
