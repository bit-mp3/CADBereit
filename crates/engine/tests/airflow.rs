use cadbereit_engine::project::Project;
use std::f64::consts::PI;

const NET: &str = r#"
units("mm")
param Q=900
a = duct([(0,0,2800),(3000,0,2800)],size=(500,250),system="П1",flow_m3h=Q)
b = duct([(0,2000,2800),(4000,2000,2800)],diameter=200,system="П1",flow_m3h=Q/3)
c = duct([(0,4000,2800),(5000,4000,2800)],diameter=200,system="П1")
d = duct([(0,6000,2800),(5000,6000,2800)],diameter=200,system="П2",flow_m3h=210)
air = schedule("airflow",system="П1")
"#;

#[test]
fn duct_airflow_recomputed_and_tabulated() {
    let a = Project::empty().eval(NET).unwrap();
    let b = a.eval("set Q=1350").unwrap();
    let c = b.eval(r#"edit("a",size=(500,500))"#).unwrap();
    for (p, speed, q, label) in [
        (&a, 2., 900., "2,00"),
        (&b, 3., 1350., "3,00"),
        (&c, 1.5, 1350., "1,50"),
    ] {
        let v = p.model.services.value("a").unwrap();
        assert_eq!(v["flow_m3h"], q);
        assert_eq!(v["velocity_ms"], speed);
        let round = p.model.services.value("b").unwrap();
        assert!(
            (round["velocity_ms"].as_f64().unwrap() - q / 3. / 3600. / (PI * 0.01)).abs() < 1e-10
        );
        assert!(
            p.model
                .services
                .value("c")
                .unwrap()
                .get("velocity_ms")
                .is_none()
        );
        let t = cadbereit_engine::schedule::table(&p.model, &p.model.views["air"]).unwrap();
        assert_eq!(t.rows.len(), 3);
        assert_eq!(t.rows[0][2], label);
        assert_eq!(t.rows[2][2], "нет данных");
    }
}
#[test]
fn duplicate_marks_keep_their_ids() {
    let source = NET
        .replace("system=\"П1\"", "system=\"П1\",mark=\"П1\"")
        .replace(
            "schedule(\"airflow\",system=\"П1\",mark=\"П1\")",
            "schedule(\"airflow\",system=\"П1\")",
        )
        .replace("diameter=200", "size=(500,250)");
    let p = Project::empty().eval(&source).unwrap();
    let t = cadbereit_engine::schedule::table(&p.model, &p.model.views["air"]).unwrap();
    assert!(t.rows[0][0].contains("(a)"));
    assert!(t.rows[1][0].contains("(b)"));
}

#[test]
fn airflow_leaders_leave_room_for_other_labels() {
    let p = Project::empty()
        .eval(include_str!("../../../examples/airflow.ap"))
        .unwrap();
    for view in ["vp", "va"] {
        let tags: Vec<_> = p.book.drawings[view]
            .items
            .iter()
            .filter(|i| i.layer == "duct_note" && i.role == "mark")
            .collect();
        assert_eq!(tags.len(), 7);
        for (i, t) in tags.iter().enumerate() {
            for other in &tags[..i] {
                assert!(
                    !t.entity.bounds().pad(20.).intersects(other.entity.bounds()),
                    "{} {} {}",
                    view,
                    t.id,
                    other.id
                );
            }
        }
    }
}

#[test]
fn verified_units_and_bounds() {
    let p = Project::empty()
        .eval(
            &NET.replace("units(\"mm\")", "units(\"m\")")
                .replace("(500,250)", "(0.5,0.25)"),
        )
        .unwrap();
    p.eval(
        r#"v=verify(a.velocity_ms,equals=2,unit="m/s",source="Test")
q=verify(a.flow_m3h,equals=900,unit="m3/h",source="Test")"#,
    )
    .unwrap();
    assert!(
        p.eval(r#"v=verify(a.velocity_ms,equals=2,unit="m",source="Test")"#)
            .is_err()
    );
    assert!(p.eval("set Q=-1").is_err());
    assert!(p.eval("set Q=0").is_err());
    assert!(
        p.eval(r#"t = pipe([(0,0,0),(1,0,0)],diameter=0.1,system="K1",flow_m3h=42)"#)
            .is_err()
    );
}
