use cadbereit_engine::{
    drawing::{Entity, Style},
    geom::P,
    lang::Program,
    project::Project,
};

const SECTION: &str = r#"
L=level(z=0)
r=rect((0,0),(8400,4800))
w=wall_ring(r,side="outside",thickness=200,base=L,height=3000)
lo=slab(outer(w),z0=-200,z1=0)
hi=slab(outer(w),z0=3000,z1=3200)
entry=door(w.south,center_x=2000,width=900,height=2100,sill=0)
gl=window(w.north,center_x=2000,width=1800,height=1500,sill=900)
v=section(x=2000,look="west",mark="1-1",depth=0) | elevations("all")
page=sheet("A3",scale=50,views=[v],title="Разрез 1-1")
"#;

fn export(p: &Project, format: &str) -> String {
    String::from_utf8(p.bytes(1, format, Default::default()).unwrap())
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn section_heads_stay_on_their_marks() {
    for (look, scale, door) in [("west", 50, 2100), ("east", 50, 2300), ("west", 100, 2300)] {
        let p = Project::empty()
            .eval(
                &SECTION
                    .replace("west", look)
                    .replace("height=2100", &format!("height={door}"))
                    .replace("scale=50", &format!("scale={scale}")),
            )
            .unwrap();
        let d = &p.book.drawings["v"];
        let marks: Vec<_> = d.items.iter().filter(|i| i.layer == "level").collect();
        assert_eq!(marks.len(), 7 * 6);
        for (z, group) in [-200, 0, 900, door, 2400, 3000, 3200]
            .into_iter()
            .zip(marks.chunks_exact(6))
        {
            let line = |idx: usize| match group[idx].entity {
                Entity::Line(a, b) => (a, b),
                _ => panic!("missing edge"),
            };
            let (a, b) = line(0);
            let (tip, l) = line(1);
            let (tip2, r) = line(2);
            let (foot, post) = line(3);
            let (joint, end) = line(4);
            let Entity::Text(label, value, ..) = &group[5].entity else {
                panic!("missing label")
            };
            assert_eq!(tip.1, f64::from(z));
            assert_eq!(tip, tip2);
            assert_eq!(tip, foot);
            assert_eq!(tip.0, post.0);
            assert_eq!(a.1, tip.1);
            assert_eq!(b.1, tip.1);
            assert_eq!(joint, post);
            assert_eq!(joint.1, end.1);
            let k = 1.6 * f64::from(scale);
            assert_eq!(l - tip, P(-k, k));
            assert_eq!(r - tip, P(k, k));
            assert_eq!(*value, cadbereit_engine::drawing::elevation(z.into()));
            assert!((label.0 - (joint.0 + end.0) * 0.5).abs() < 1e-6);
            if look == "west" && scale == 50 {
                assert_eq!(tip.0 < 0., [-200, 2100, 3200].contains(&z));
            }
            if look == "east" && z == door {
                assert!(tip.0 > 0.);
            }
        }
        let dxf = export(&p, "dxf");
        assert!(dxf.matches("\n370\n50\n").count() >= 14);
        assert!(d.issue_list().is_empty(), "{:?}", d.issue_list());
    }
}

#[test]
fn monochrome_is_default_but_explicit_colours_survive() {
    let source = include_str!("../../../examples/workshop.ap");
    let program = Program::default().apply(source).unwrap();
    let p = Project::build(program.clone(), Style::default()).unwrap();
    assert!(p.style.layers.values().all(|l| l.rgb() == 0));
    let dxf = export(&p, "dxf");
    let lines: Vec<_> = dxf.lines().collect();
    assert!(!lines.chunks_exact(2).any(|pair| pair[0].trim() == "420"));
    let mut color = Style::default();
    color.layers.get_mut("wall").unwrap().ink = "092F73".into();
    let p = Project::build(program, color).unwrap();
    assert!(export(&p, "dxf").contains(&format!("\n420\n{}\n", 0x092F73)));
}

#[test]
fn middle_grid_extension_clears_the_door_chain_without_resizing() {
    let (model, _) = SECTION.split_once("v=section").unwrap();
    let mut p = Project::empty()
        .eval(&format!(
            r#"{model}
other=door(w.south,center_x=6400,width=900,height=2100,sill=0)
g1=axis(x=-100,label="1")
g2=axis(x=4200,label="2")
g3=axis(x=8500,label="3")
g4=axis(y=-100,label="А")
g5=axis(y=4900,label="Б")
v=plan(level=L,cut=1200) | grid("all") | dimensions("overall","grid","openings")
page=sheet("A3",scale=50,views=[v],title="План")
"#
        ))
        .unwrap();
    let dims: Vec<_> = p.book.drawings["v"]
        .items
        .iter()
        .filter_map(|i| {
            if let Entity::Dimension {
                a,
                b,
                vertical: false,
                ..
            } = i.entity
            {
                Some((b.0 - a.0).abs())
            } else {
                None
            }
        })
        .collect();
    assert_eq!(dims.iter().filter(|&&w| w == 4300.).count(), 2);
    assert_eq!(dims.iter().filter(|&&w| w == 3500.).count(), 1);
    let report = cadbereit_engine::preflight::run(&mut p.book, &p.style, false);
    assert_eq!(report["ok"], true, "{report}");
}
