use cadbereit_engine::{drawing::Entity, project::*};
const SERVICES: &str = include_str!("../../../examples/services.ap");
#[test]
fn system_views() {
    let a = Project::empty().eval(SERVICES).unwrap();
    let b = a.eval("set W=8600\nset I=0.03").unwrap();
    for (p, w, i) in [(&a, 8000., 0.02), (&b, 8600., 0.03)] {
        let q = p.inspect(Some("drain1.end"), None, None, false).unwrap();
        assert_eq!(q["value"][0], w - 1550.);
        assert!((q["value"][2].as_f64().unwrap() + (650. + w - 1550. - 900.) * i).abs() < 0.001);
        let view = &p.book.drawings["air"];
        assert!(view.items.iter().any(|e| e.id == "A2"));
        assert!(!view.items.iter().any(|e| e.id == "drain1"));
        assert!(
            p.book.drawings["water"]
                .items
                .iter()
                .any(|e| matches!(&e.entity,Entity::Mark(_,s,..) if s.contains("Ø110")))
        );
    }
    assert_ne!(a.book.drawings["air"].items, b.book.drawings["air"].items);
    assert!(a.eval("set I=-0.1").is_err());
}
