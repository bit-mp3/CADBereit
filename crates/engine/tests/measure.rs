use cadbereit_engine::{drawing::Entity, project::*};
const BASE: &str = r#"
units("mm")
param W = 4500
L = level(z=0)
b = block("diffuser",size=(600,600,200))
a = insert(b,at=(1000,2000,2400),system="V")
c = insert(b,at=(W,2800,2400),system="V")
p = plan(level=L,cut=1200) | systems("V")
    | measure("x", a.at, c.at, at=3700)
    | measure("y", c.at, (W,0), at=W+1100)
"#;
#[test]
fn moving_anchors_and_projection() {
    let p = Project::empty().eval(BASE).unwrap();
    for (model, length) in [(p.clone(), 3500.), (p.eval("set W=5300").unwrap(), 4300.)] {
        let v = model
            .inspect(None, Some("p"), Some("dimensions"), false)
            .unwrap();
        let mut mm: Vec<_> = v["dimensions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["mm"].as_f64().unwrap() as i64)
            .collect();
        mm.sort();
        assert_eq!(mm, [2800, length as i64]);
        assert_eq!(
            model.book.drawings["p"]
                .items
                .iter()
                .filter(|i| matches!(i.entity, Entity::Dimension { .. }))
                .count(),
            2
        );
    }
    let b = p.eval("set W=1000").unwrap_err();
    assert_eq!(b.code, "DIMENSION_ZERO");
}
#[test]
fn crossing_leaders() {
    #[cfg(feature = "share")]
    let p = Project::empty()
        .eval(include_str!("../../../agents/share/workshop.ap"))
        .unwrap();
    for d in p.book.drawings.values() {
        for (i, u) in d.items.iter().enumerate() {
            if u.role != "leader" {
                continue;
            }
            for v in &d.items[i + 1..] {
                if v.role != "leader" || v.id == u.id {
                    continue;
                }
                if let (Entity::Line(a, b), Entity::Line(x, y)) = (&u.entity, &v.entity) {
                    let sign =
                        |p: cadbereit_engine::geom::P,
                         q: cadbereit_engine::geom::P,
                         r: cadbereit_engine::geom::P| (q - p).cross(r - p);
                    assert!(
                        sign(*a, *b, *x) * sign(*a, *b, *y) >= 0.
                            || sign(*x, *y, *a) * sign(*x, *y, *b) >= 0.,
                        "{} {} {}",
                        d.id,
                        u.id,
                        v.id
                    );
                }
            }
        }
    }
}
