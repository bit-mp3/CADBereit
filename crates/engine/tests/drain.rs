use cadbereit_engine::{drawing::Entity, project::Project};

const MODEL: &str = r#"
units("mm")
level0 = level(z=0)
trap = block("drain",size=(300,300,90))
riser = block("riser",size=(330,330,300))
t = insert(trap,at=(0,1120,0),mark="Т-01",system="К1")
p = pipe([t.port,(0,0),(3000,0)],diameter=110,slope=0.02,system="К1",mark="К1")
s = insert(riser,at=p.end,mark="Ст-01",system="К1")
down = pipe([p.end,(3000,0,-1350)],diameter=110,system="К1")
plan1 = plan(level=level0,cut=1200) | systems("К1")
axon = axonometry(system="К1")
"#;

#[test]
fn schematic_scope() {
    for sys in ["К1", "K1", "К10", "В1"] {
        let project = Project::empty().eval(&MODEL.replace("К1", sys)).unwrap();
        let schematic = cfg!(feature = "share") && matches!(sys, "К1" | "K1");
        for view in ["plan1", "axon"] {
            let filled = project.book.drawings[view]
                .items
                .iter()
                .filter(|item| item.id == "p")
                .flat_map(|item| item.entity.expand())
                .any(|e| matches!(e, Entity::Fill(..)));
            assert_ne!(filled, schematic, "{sys}/{view}");
        }
    }
}

#[test]
#[cfg(feature = "share")]
fn drain_joints_symbols_and_metadata() {
    let project = Project::empty().eval(MODEL).unwrap();
    assert!((project.model.services.routes["p"].drop_mm - 82.4).abs() < 1e-6);
    for view in ["plan1", "axon"] {
        let d = &project.book.drawings[view];
        assert!(d.issue_list().is_empty());
        assert!(d.bounds.size().len() < 20_000.);
        let mut lengths = vec![];
        let mut pipes = vec![];
        let mut arrows = vec![];
        for item in &d.items {
            if item.id != "p" || item.role != "component" {
                continue;
            }
            let Entity::Symbol { attrs, .. } = &item.entity else {
                panic!()
            };
            let attr = |name| attrs.iter().find(|(k, _)| k == name).unwrap().1.as_str();
            assert_eq!(attr("SYSTEM"), "К1");
            assert_eq!(attr("SLOPE"), "0.02");
            assert_eq!(attr("DN_MM"), "110");
            lengths.push(attr("LENGTH_MM"));
            for primitive in item.entity.expand() {
                match primitive {
                    Entity::Line(a, b) => pipes.push((a, b)),
                    Entity::Poly(points, false) => arrows.push(points),
                    _ => panic!("Unexpected drain graphic"),
                }
            }
        }
        assert_eq!(lengths, ["1120,22", "3000,6", "0"]);
        assert_eq!(pipes.len(), 3);
        assert!((pipes[0].1 - pipes[2].0).len() < 1e-6);
        assert!((pipes[1].0 - pipes[2].1).len() < 1e-6);
        if view == "plan1" {
            assert_eq!(arrows.len(), 1);
            assert!(arrows[0][1].0 > arrows[0][0].0);
            assert!((pipes[0].0.1 - 970.).abs() < 1e-6);
            assert!((pipes[1].1.0 - 2835.).abs() < 1e-6);
            assert!(((pipes[2].1 - pipes[2].0).angle() + 45.).abs() < 1e-6);
            assert_eq!(
                d.items
                    .iter()
                    .flat_map(|i| i.entity.expand())
                    .filter(|e| matches!(e, Entity::Circle(..)))
                    .count(),
                1
            );
            for item in d.items.iter().filter(|item| item.role == "leader") {
                let Entity::Line(a, b) = item.entity else {
                    panic!()
                };
                for i in 0..=50 {
                    let q = a + (b - a) * (i as f64 / 50.);
                    assert!(q.0.abs().max((q.1 - 1120.).abs()) >= 150. - 1e-6);
                    assert!((q.0 - 3000.).hypot(q.1) >= 165. - 1e-6);
                }
            }
        } else {
            assert!(arrows.is_empty());
        }
    }
}
