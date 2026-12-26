use cadbereit_engine::{
    drawing::{Entity, Style},
    geom::P,
    layout::Book,
    preflight::run,
    project::Project,
};
fn example(code: &str) -> Book {
    Project::empty()
        .eval(&format!(
            r#"v=detail(title="Test",scale=1)
    | polyline([(0,0),(160,0),(160,90),(0,90)],closed="yes")
    {code}
p=sheet("A3",scale=1,views=[v],title="Test")
"#
        ))
        .unwrap()
        .book
}
#[test]
fn report_and_repair_only_the_export_copy() {
    let source = example(r#"| note("A",at=(90,30)) | note("B",at=(90,30))"#);
    let mut work = source.clone();
    let style = Style::default();
    let report = run(&mut work, &style, false);
    assert_eq!(report["issue_count"], 1, "{report}");
    assert_eq!(report["issues"][0]["sheet"], "p");
    assert_eq!(report["issues"][0]["code"], "LABEL_OVERLAP");
    assert_eq!(source, work);
    let result = run(&mut work, &style, true);
    assert_eq!(result["ok"], true, "{result}");
    assert_eq!(result["fixed"], 1);
    assert_eq!(source.pages, work.pages);
    assert_eq!(source.geometry, work.geometry);
    let stable = work.clone();
    assert_eq!(run(&mut work, &style, true)["fixed"], 0);
    assert_eq!(stable, work);
}
#[test]
fn rotated_labels_do_not_use_aabb_alone() {
    let mut b = example(
        r#"| note("LONG TEXT",at=(50,50),rotation=45)
                         | note("LONG TEXT",at=(46,54),rotation=45)"#,
    );
    let result = run(&mut b, &Style::default(), false);
    assert_eq!(result["ok"], true, "{result}");
}
#[test]
fn detect_crossed_text_and_do_not_displace_a_dimension() {
    let mut b = example(r#"| measure("x",(20,20),(140,20),at=40) | line((80,35),(80,48))"#);
    let original = b.clone();
    let result = run(&mut b, &Style::default(), true);
    assert_eq!(result["ok"], false, "{result}");
    assert!(
        result["issues"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["code"] == "TEXT_LINE" && i["text"] == "120"),
        "{result}"
    );
    assert_eq!(original, b);
}
#[test]
fn inspect_paper_extents_and_protect_locked_labels() {
    let mut b = example(r#"| note("Title",at=(40,40))"#);
    let page = b.pages.get_mut("p").unwrap();
    page.paper.put(
        "stamp",
        "text",
        "field",
        Entity::Text(P(1., 90.), "LONG TITLE".into(), 3., 0.),
    );
    let before = b.clone();
    let result = run(&mut b, &Style::default(), true);
    assert!(
        result["issues"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["code"] == "TEXT_CLIPPED" && i["id"] == "stamp"),
        "{result}"
    );
    assert_eq!(before, b);
    assert_eq!(
        run(&mut Book::default(), &Style::default(), false)["ok"],
        false
    );
}
#[test]
fn shelf_moves_with_the_label_and_tip_stays_put() {
    let mut b = example("");
    let d = b.drawings.get_mut("v").unwrap();
    let tip = P(100., 40.);
    let shelf = P(100., 43.3);
    d.line("foot", "level", "level_tip", tip, P(98.4, 41.6));
    d.line("foot", "level", "level_tip", tip, P(101.6, 41.6));
    d.line("foot", "level", "level_stem", tip, shelf);
    d.line("foot", "level", "level_shelf", shelf, P(120., 43.3));
    d.text("foot", "level", P(110., 46.), "+2,100", 2.5);
    d.line("wall", "cut", "cut", P(103., 46.), P(116., 46.));
    let before = d.items.clone();
    let report = run(&mut b, &Style::default(), true);
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["fixed"], 1);
    let items = &b.drawings["v"].items;
    for (old, new) in before.iter().zip(items) {
        if old.role == "level_stem" {
            assert!(matches!(new.entity,Entity::Line(a,b) if a==tip && b.1>shelf.1));
        } else if matches!(old.role.as_str(), "level_shelf" | "label") {
            assert_ne!(old, new);
        } else {
            assert_eq!(old, new);
        }
    }
}
#[test]
fn preserve_leader_text_when_no_safe_route_is_known() {
    let mut b = example(r#"| leader("X",from=(35,35),at=(65,50))"#);
    let d = b.drawings.get_mut("v").unwrap();
    let p = d
        .items
        .iter()
        .find_map(|it| {
            if let Entity::Text(c, ..) = it.entity {
                Some(c)
            } else {
                None
            }
        })
        .unwrap();
    d.line(
        "obstacle",
        "cut",
        "cut",
        P(p.0 - 10., p.1),
        P(p.0 + 10., p.1),
    );
    let before = b.clone();
    let result = run(&mut b, &Style::default(), true);
    assert_eq!(result["ok"], false);
    assert_eq!(b, before);
}
#[test]
#[ignore = "Set CADBEREIT_PREFLIGHT_FIXTURES to the folder containing CB01.ap through CB05.ap"]
fn compare_five() {
    let root = std::path::PathBuf::from(std::env::var("CADBEREIT_PREFLIGHT_FIXTURES").unwrap());
    let mut failed = 0;
    for i in 1..=5 {
        let text = std::fs::read_to_string(root.join(format!("CB0{i}.ap"))).unwrap();
        let mut p = Project::empty().eval(&text.replace('\r', "")).unwrap();
        let result = run(&mut p.book, &p.style, true);
        println!("CB0{i} {result}");
        failed += usize::from(result["ok"] != true);
    }
    assert_eq!(failed, 0);
}
