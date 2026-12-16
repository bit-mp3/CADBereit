use cadbereit_engine::{
    drawing::Style, geom::P, lang::Program, project::*, templates, underlay::Assets,
};
use serde_json::{Value, json};
#[cfg(feature = "share")]
const ALBUM: &str = include_str!("../../../agents/share/album.ap");

#[test]
fn dxf_preserves_autocad_viewport_and_linetype_conventions() {
    let p = Project::empty().eval(ALBUM).unwrap();
    let dxf = String::from_utf8(p.bytes(1, "dxf", Default::default()).unwrap()).unwrap();
    let lines: Vec<_> = dxf.lines().collect();
    let tags: Vec<_> = lines.chunks_exact(2).map(|p| (p[0].trim(), p[1])).collect();
    let mut ports = vec![];
    let mut linetypes = vec![];
    for record in tags.chunk_by(|_, next| next.0 != "0") {
        let tag = |code| record.iter().find(|t| t.0 == code).unwrap().1;
        match record[0].1 {
            "VIEWPORT" => ports.push((tag("8"), tag("69"), tag("90"))),
            "LTYPE" => linetypes.push(tag("2")),
            _ => {}
        }
    }
    assert!(linetypes.starts_with(&["ByBlock", "ByLayer", "Continuous"]));
    assert_eq!(
        ports,
        [("0", "1", "557088"), ("AP-VPORT", "2", "16384")].repeat(p.model.sheet_order.len())
    );
}

#[test]
fn edit_reopen_and_renumber() {
    let p = Project::empty().eval(ALBUM).unwrap();
    let sheets = p.inspect(None, None, Some("sheets"), false).unwrap()["sheets"].clone();
    assert_eq!(sheets[0]["id"], "z_plan");
    assert_eq!(sheets[0]["stamp"]["number"], "007");
    assert_eq!(sheets[1]["stamp"]["volume"], "013");
    assert_eq!(sheets[2]["stamp"]["total"], "9");
    assert_eq!(sheets[0]["size"], json!([210., 297.]));
    assert_ne!(sheets[0]["stamp"]["form"], sheets[1]["stamp"]["form"]);
    let q = p
        .eval(
            r#"fill("job",code="АП-77",start="099",volume="007")
fill("a_section",code="ВК-01")
c=sheet("A3",scale=50,views=[p1],title="Повторно")"#,
        )
        .unwrap();
    for (i, key) in q.model.sheet_order.iter().enumerate() {
        let s = q.model.sheets[key].stamp.as_ref().unwrap();
        assert_eq!(s.number, format!("{:03}", 99 + i));
        assert_eq!(s.volume, format!("{:03}", 7 + i));
        assert_eq!(s.total, "102");
        assert_eq!(s.fields["code"], if i == 1 { "ВК-01" } else { "АП-77" });
    }
    assert_eq!(q.model.sheets["a_section"].views, ["a1"]);
    assert_eq!(q.model.sheets["c"].views, ["p1"]);
    assert!(!q.program.source().contains("fill("));
    let bytes = q.bytes(4, "aproj", Default::default()).unwrap();
    let (from_snapshot, rev) = Project::load(std::str::from_utf8(&bytes).unwrap()).unwrap();
    assert_eq!(rev, 4);
    assert_eq!(from_snapshot.model, q.model);
    assert!(from_snapshot.assets.contains_key(templates::KEY));
    let dxf = q.bytes(4, "dxf", Default::default()).unwrap();
    assert_eq!(
        dxf,
        from_snapshot.bytes(4, "dxf", Default::default()).unwrap()
    );
    assert_eq!(
        dxf,
        Project::empty()
            .eval(&q.program.source())
            .unwrap()
            .bytes(4, "dxf", Default::default())
            .unwrap()
    );
    assert!(
        !q.book
            .warnings
            .iter()
            .any(|w| w.starts_with("LABEL_OVERLAP"))
    );
}
#[test]
fn guard_against_misleading_and_nonprinting_sheets() {
    let p = Project::empty().eval(ALBUM).unwrap();
    for (source, expected) in [
        (r#"fill("job",total="1")"#, "SHEET_TOTAL"),
        (r#"fill("job",start="99999999")"#, "SHEET_NUMBER"),
        (r#"fill("job",volume="3A")"#, "SHEET_NUMBER"),
        (r#"fill("p1",code="x")"#, "STAMP_TARGET"),
        (r#"fill("job",team="unknown!")"#, "STAMP_TEAM"),
        (r#"fill("job",first=199)"#, "STAMP_FORM"),
        (
            r#"fill("job",code="ЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖЖ")"#,
            "STAMP_TEXT_OVERFLOW",
        ),
        (r#"other=album("builtin")"#, "ALBUM"),
        (
            r#"t=sheet("A5",orientation="portrait",views=[],scale=1)"#,
            "STAMP_OVERFLOW",
        ),
        (r#"t=sheet("A4x20",views=[],scale=1)"#, "SHEET_SIZE"),
        (
            r#"t=sheet("custom",size=(5001,600),views=[],scale=1)"#,
            "SHEET_SIZE",
        ),
    ] {
        assert_eq!(
            p.eval(source).err().map(|e| e.code).as_deref(),
            Some(expected),
            "{source}"
        );
    }
    assert_eq!(
        p.model.sheets["z_plan"].stamp.as_ref().unwrap().number,
        "007"
    );
    let q = Project::empty()
        .eval(r#"r=sheet("custom",size=(510,610),form=0,views=[],scale=1)"#)
        .unwrap();
    assert_eq!(q.book.pages["r"].size, P(510., 610.));
    let d = String::from_utf8(q.bytes(1, "dxf", Default::default()).unwrap()).unwrap();
    assert!(!d.contains("AP_STAMP_F") && d.contains("AP_FRAME_"));
}
#[test]
fn validate_data_only_template_files() {
    let raw = include_str!("../../../assets/frames-share.json");
    let mut invalid: Value = serde_json::from_str(raw).unwrap();
    invalid["forms"]["1"]["cells"][0]["rect"] = json!([1, 0, 110, 10]);
    assert!(templates::list(&invalid.to_string()).is_err());
    let src = r#"job=album("templates/custom.json",first=1,next=2,code="УЧ-02")
z=sheet("A3",views=[],scale=1,title="Главный")
a=sheet("A3",views=[],scale=1,title="Рабочий")"#;
    let mut assets = Assets::new();
    assets.insert("templates/custom.json".into(), raw.into());
    let p = Project::build_with(
        Program::default().apply(src).unwrap(),
        Style::default(),
        assets,
    )
    .unwrap();
    assert_eq!(
        p.inspect(None, None, Some("templates"), false).unwrap()["library"],
        "CADBereit"
    );
    assert_eq!(
        p.inspect(None, Some("a"), Some("stamp"), false).unwrap()["stamp"]["fields"]["code"],
        "УЧ-02"
    );
    assert!(p.assets.get(templates::KEY).is_none());
    let out = p.bytes(2, "aproj", Default::default()).unwrap();
    let (b, _) = Project::load(std::str::from_utf8(&out).unwrap()).unwrap();
    assert_eq!(b.model, p.model);
}
