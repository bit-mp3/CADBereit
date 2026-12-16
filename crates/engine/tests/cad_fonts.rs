#![cfg(feature = "share")]

use cadbereit_engine::project::Project;

#[test]
fn frame_attributes_and_captions_follow_the_binding_edge() {
    for (paper, angle) in [("A3", 90_f64), ("A4", 0.)] {
        let project = Project::empty()
            .eval(&format!(
                r#"units("mm")
sheet1=sheet("{paper}",form=3,scale=50,views=[],orientation="landscape",title="Разрез −1")"#
            ))
            .unwrap();
        let dxf = String::from_utf8(project.bytes(1, "dxf", Default::default()).unwrap()).unwrap();
        if !cfg!(target_os = "windows")
            || std::env::var("CADBEREIT_PORTABLE_FONTS").as_deref() == Ok("1")
        {
            assert!(!dxf.contains("AP_GOST_"));
        }
        let lines: Vec<_> = dxf.lines().collect();
        let tags: Vec<_> = lines.chunks_exact(2).map(|p| (p[0].trim(), p[1])).collect();
        let mut archive = 0;
        let mut captions = 0;
        let mut titles = 0;
        for record in tags.chunk_by(|_, next| next.0 != "0") {
            let tag = |code| record.iter().find(|t| t.0 == code).unwrap().1;
            let num = |code| tag(code).parse::<f64>().unwrap();
            match record[0].1 {
                "ATTDEF" | "ATTRIB"
                    if matches!(tag("2"), "INVENTORY" | "ARCHIVE_DATE" | "REPLACES")
                        || tag("2").starts_with("AGREE_") =>
                {
                    archive += 1;
                    assert_eq!(num("50"), angle, "{} {}", record[0].1, tag("2"));
                }
                "ATTRIB" if tag("2") == "TITLE" => {
                    titles += 1;
                    assert_eq!(tag("1"), "Разрез −1");
                    assert!(matches!(tag("7"), "AP" | "AP_GOST_A"));
                    assert_eq!(num("50"), 0.);
                }
                "TEXT" if tag("1") == "Инв. № подл." => {
                    captions += 1;
                    assert_eq!(num("50"), angle);
                    assert_eq!(
                        tag("7"),
                        if dxf.contains("GOST2304A.ttf") {
                            "AP_GOST_A"
                        } else {
                            "AP"
                        }
                    );
                    let (sin, cos) = angle.to_radians().sin_cos();
                    let dx = num("11") - num("10");
                    let dy = num("21") - num("20");
                    assert!((dy * cos - dx * sin - num("40") / 2.).abs() < 1e-8);
                    assert!(dx * cos + dy * sin > 0.);
                }
                _ => {}
            }
        }
        assert_eq!((archive, captions, titles), (22, 1, 1));
    }
}
