#![cfg(feature = "share")]

use cadbereit_engine::{drawing::Entity, geom::P, project::Project};
use std::collections::BTreeMap;

const ROOM: &str = include_str!("../../../examples/room.ap");

fn axes(p: &Project, view: &str) -> BTreeMap<String, P> {
    p.book.drawings[view]
        .items
        .iter()
        .filter_map(|i| match &i.entity {
            Entity::Mark(at, label, _, kind) if kind == "axis" => Some((label.clone(), *at)),
            _ => None,
        })
        .collect()
}

#[test]
fn shell_grid_moves_with_walls_and_follows_section_direction() {
    for w in [6000, 7200] {
        let p = Project::empty()
            .eval(ROOM)
            .unwrap()
            .eval(&format!("set W={w}"))
            .unwrap();
        let a = axes(&p, "p1");
        assert_eq!(a.len(), 4);
        assert_eq!(a["1"].0, -100.);
        assert_eq!(a["2"].0, w as f64 + 100.);
        assert!(a["1"].1 < -1300. && a["1"].1 == a["2"].1);
        assert_eq!(a["А"].1, -100.);
        assert_eq!(a["Б"].1, 4100.);
        assert!(a["А"].0 < -850. && a["А"].0 == a["Б"].0);
        let b = axes(&p, "a1");
        assert_eq!(b["А"].0, a["А"].1);
        assert_eq!(b["Б"].0, a["Б"].1);
    }
    let off = ROOM.replace("cut=1200)", "cut=1200) | grid(\"none\")");
    let p = Project::empty().eval(&off).unwrap();
    assert!(axes(&p, "p1").is_empty());
    assert_eq!(axes(&p, "b1").len(), 2);
}

#[test]
fn workshop_viewports_do_not_cross_the_stamp_or_other_views() {
    let p = Project::empty()
        .eval(include_str!("../../../agents/share/workshop.ap"))
        .unwrap();
    for page in p.book.pages.values() {
        assert_eq!(page.form, Some(3));
        for (i, v) in page.ports.iter().enumerate() {
            let lo = v.center - v.size * 0.5;
            let hi = v.center + v.size * 0.5;
            assert!(lo.0 >= 20. && lo.1 >= 5. && hi.0 <= 415. && hi.1 <= 292.);
            assert!(hi.0 <= 230. || lo.1 >= 60.);
            for other in &page.ports[..i] {
                let delta = other.center - v.center;
                let half = (v.size + other.size) * 0.5;
                assert!(delta.0.abs() >= half.0 || delta.1.abs() >= half.1);
            }
        }
    }
}
