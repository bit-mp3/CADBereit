use cadbereit_engine::{geom::*, lang::Program, model::Model, views::derive};
const ROOM: &str = include_str!("../../../examples/room.ap");
#[test]
fn seeded_widths() {
    let p = Program::default().apply(ROOM).unwrap();
    let mut seed = 0x5EED_4500u64;
    let mut rnd = |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) % n
    };
    for w in [6014, 6018, 6024, 6034, 6800]
        .into_iter()
        .chain((0..180).map(|i| 4900 + (i * 997) % 3187))
    {
        let (t, b, s) = (100 + rnd(275), 650 + rnd(650), 700 + rnd(500));
        let m = Model::build(
            &p.apply(&format!("set W={w}\nset B={b}\nset T={t}\nset S={s}"))
                .unwrap(),
        )
        .unwrap();
        let outer = (w + 2 * t) * (4000 + 2 * t);
        let ring = outer - w * 4000;
        assert!(
            (m.volume("wall") - (ring * 3000 - t * (b * 2100 + 1500 * 1500)) as f64 / 1e9).abs()
                < 0.0001
        );
        assert_eq!(area(&m.at(1200., "wall")), (ring - (b + 1500) * t) as f64);
        assert_eq!(m.openings["win1"].center().0, w as f64 / 2.);
    }
}
#[test]
fn cut_does_not_depend_on_look() {
    let p = Program::default()
        .apply(ROOM)
        .unwrap()
        .apply("west=section(x=2250,look=\"west\")\neast=section(x=2250,look=\"east\")")
        .unwrap();
    let m = Model::build(&p).unwrap();
    for id in ["west", "east"] {
        assert_eq!(derive(&m, &m.views[id]).unwrap().openings, ["win1"])
    }
}
