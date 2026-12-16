use cadbereit_engine::{geom::*, lang::Program, model::Model, project::*, views::*};
const SRC: &str = include_str!("../../../examples/two_storey.ap");
#[test]
fn building() {
    let a = Project::empty().eval(SRC).unwrap();
    let b = a.eval("set H=3600").unwrap();
    for (p, h, count) in [(&a, 3200., 18), (&b, 3600., 20)] {
        assert_eq!(p.model.levels["L1"], h);
        assert_eq!(p.model.levels["L2"], h + 3200.);
        let stair = p.inspect(Some("flight"), None, None, false).unwrap();
        assert_eq!(stair["value"]["risers"], count);
        assert!((stair["value"]["rise_mm"].as_f64().unwrap() * count as f64 - h).abs() < 0.01);
        let g = &p.book.geometry["stairs"];
        assert_eq!(p.model.rooms.len(), 7);
        assert_eq!(p.model.rooms["r1"].area_m2, 4375. * 3525. / 1e6);
        assert!(!inside(&g.cut["slab"], P(3500., h - 100.)));
        assert!(inside(&g.cut["slab"], P(400., h - 100.)));
        assert_eq!(
            g.cut_intervals.iter().filter(|x| x.id == "flight").count(),
            count
        );
        assert!(p.book.geometry["south"].projection.contains_key("w5"));
    }
}
#[test]
fn occluded() {
    let p=Program::default().apply("L=level(z=0)\nf=wall((0,3500),(5000,3500),base=L,thickness=200,height=3000)\nw=window(f,offset=1000,width=1400,height=1500,sill=900)\ns=section(y=0,look=\"north\",depth=5000)\ndiag=section(from=(0,0),to=(4000,4000),look=\"left\")").unwrap();
    let visible = Model::build(&p).unwrap();
    assert!(
        derive(&visible, &visible.views["s"])
            .unwrap()
            .projection
            .contains_key("w")
    );
    assert!(
        !derive(&visible, &visible.views["diag"])
            .unwrap()
            .cut_intervals
            .is_empty()
    );
    let hide = Model::build(
        &p.apply("n=wall((0,900),(5000,900),base=L,thickness=180,height=2800)")
            .unwrap(),
    )
    .unwrap();
    assert!(
        !derive(&hide, &hide.views["s"])
            .unwrap()
            .projection
            .contains_key("w")
    );
}

#[test]
fn grid_dimensions_avoid_bubbles() {
    use cadbereit_engine::drawing::Entity;
    let project = Project::empty().eval(SRC).unwrap();
    for id in ["plan0", "plan1"] {
        let d = &project.book.drawings[id];
        let mut dims = vec![];
        for item in &d.items {
            if let Entity::Dimension { a, b, .. } = item.entity {
                dims.push((b - a).len().round() as i32);
                for marker in &d.items {
                    if let Entity::Mark(center, _, h, ref kind) = marker.entity
                        && kind == "axis"
                    {
                        for part in item.entity.expand() {
                            if let Entity::Line(a, b) = part {
                                let u = (b - a).unit();
                                let nearest = a + u * (center - a).dot(u).clamp(0., (b - a).len());
                                assert!(
                                    (center - nearest).len() > 1.65 * h,
                                    "{} {}",
                                    id,
                                    marker.id
                                );
                            }
                        }
                    }
                }
            }
        }
        dims.sort();
        assert_eq!(dims, [2850, 3500, 3600, 4000, 4450, 8100, 11300]);
    }
}
