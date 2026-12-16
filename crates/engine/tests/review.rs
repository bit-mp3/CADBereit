use cadbereit_engine::project::*;
const SRC: &str = include_str!("../../../examples/room.ap");
const ITEM: &str =
    r#"r=review("Направление двери и разрез А-А",source="Методичка, с. 5",target=sheet1"#;
#[test]
fn sheet_change_requires_fresh_visual_check() {
    let p = Project::empty().eval(&format!("{SRC}\n{ITEM})")).unwrap();
    let row = &p.reviews[0];
    assert_eq!(row.status, "pending");
    assert!(!p.ready());
    let approve = format!(
        r#"{ITEM},status="checked",stamp="{}",note="Дуга внутрь, стрелки влево.")"#,
        row.stamp
    );
    let ok = p.eval(&approve).unwrap();
    assert!(ok.ready());
    let raw = ok.bytes(5, "aproj", Default::default()).unwrap();
    let (rt, _) = Project::load(std::str::from_utf8(&raw).unwrap()).unwrap();
    assert!(rt.ready());
    let changed = rt.eval("set W=7200").unwrap();
    assert_eq!(changed.reviews[0].status, "stale");
    assert!(!changed.ready());
    let text = String::from_utf8(changed.bytes(6, "md", Default::default()).unwrap()).unwrap();
    assert!(
        text.contains("Методичка, с. 5") && text.contains("Повторить") && text.contains("sheet1")
    );
    assert!(changed.eval("set W=6000").unwrap().ready());
    assert!(!rt.eval(&approve.replace("с. 5", "с. 6")).unwrap().ready());
    assert!(rt.eval("param Unrelated=42").unwrap().ready());
}
#[test]
fn decisions_require_evidence_and_visible_target() {
    let p = Project::empty().eval(SRC).unwrap();
    for x in [
        r#",status="checked")"#,
        r#",status="excluded")"#,
        r#",status="yes")"#,
    ] {
        assert!(p.eval(&format!("{ITEM}{x}")).is_err());
    }
    assert!(
        p.eval(&format!("{})", ITEM.replace("sheet1", "W")))
            .is_err()
    );
    let a = p
        .eval(&format!(
            r#"{ITEM},status="assumption",note="Ширина | <ввод> *900*")"#
        ))
        .unwrap();
    let md = String::from_utf8(a.bytes(1, "md", Default::default()).unwrap()).unwrap();
    assert!(a.ready() && md.contains("Допущение") && !md.contains("<ввод>"));
}
