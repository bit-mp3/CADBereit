use cadbereit_engine::{drawing::Entity, geom::*, lang::Program, project::Project, underlay};
const HEADER: &str =
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n";
const END: &str = "0\nENDSEC\n0\nEOF\n";
fn block(name: &str, data: &str) -> String {
    format!("0\nBLOCK\n2\n{name}\n{data}0\nENDBLK\n")
}
fn insert(name: &str) -> String {
    format!("0\nINSERT\n2\n{name}\n")
}
fn into_project(data: String, code: &str) -> cadbereit_engine::Result<Project> {
    Project::build_with(
        Program::default().apply(code)?,
        Default::default(),
        [("lib.dxf".into(), data)].into(),
    )
}
fn close(a: P, b: P) {
    assert!((a - b).len() < 1e-8, "{a:?} {b:?}");
}
const LOAD: &str = r#"b=cadblock("lib.dxf",name="A")"#;
#[test]
fn forward_reference_mirrors_and_arc_bulges() {
    let a = block(
        "A",
        &format!(
            "10\n100\n20\n30\n{}10\n130\n20\n35\n41\n-2\n42\n2\n50\n90\n",
            insert("b")
        ),
    );
    let b = block(
        "B",
        "10\n5\n20\n1\n0\nLWPOLYLINE\n62\n5\n90\n3\n10\n5\n20\n1\n42\n1\n10\n15\n20\n1\n10\n15\n20\n6\n",
    );
    let file = format!("{HEADER}{a}{b}{END}");
    let (page, _) = underlay::library(Some(&file), "A", 0).unwrap();
    assert_eq!(page["blocks"][0]["entities"], 2);
    assert_eq!(page["blocks"][0]["complete_geometry"], true);
    let p = into_project(file, LOAD).unwrap();
    let def = &p.model.services.blocks["b"];
    assert_eq!(def.colors, [5, 5]);
    let Entity::Arc(o, r, start, end) = def.parts[0] else {
        panic!("arc")
    };
    close(o, P(30., -5.));
    close(o + P::polar(start) * r, P(30., -15.));
    close(o + P::polar(end) * r, P(30., 5.));
    let Entity::Line(q, t) = def.parts[1] else {
        panic!("line")
    };
    close(q, P(30., -15.));
    close(t, P(20., -15.))
}
#[test]
fn classic_closed_polyline_last_segment_uses_last_bulge_and_original_color() {
    let a = block(
        "A",
        "0\nPOLYLINE\n62\n1\n70\n1\n0\nVERTEX\n10\n0\n20\n0\n0\nVERTEX\n10\n20\n20\n0\n42\n-1\n0\nSEQEND\n",
    );
    let p = into_project(format!("{HEADER}{a}{END}"), LOAD).unwrap();
    let def = &p.model.services.blocks["b"];
    assert_eq!(def.colors, [1, 1]);
    let Entity::Arc(o, r, start, end) = def.parts[1] else {
        panic!("arc")
    };
    close(o, P(10., 0.));
    close(o + P::polar(start) * r, P(0., 0.));
    close(o + P::polar(end) * r, P(20., 0.));
}
#[test]
fn inherited_losses_and_cycle_guard() {
    let a = block("A", &insert("B"));
    let b = block("B", "0\nLINE\n11\n40\n0\nELLIPSE\n");
    let p = into_project(format!("{HEADER}{a}{b}{END}"), LOAD).unwrap();
    assert_eq!(p.model.import_losses["b"]["ELLIPSE"], 1);
    let c = block("B", &insert("A"));
    let result = underlay::library(Some(&format!("{HEADER}{a}{c}{END}")), "", 0);
    assert_eq!(result.err().unwrap().code, "BLOCK_CYCLE");
}
#[test]
fn expansion_is_bounded() {
    let mut f = HEADER.to_string();
    for i in 0..15 {
        f.push_str(&block(
            &i.to_string(),
            &insert(&(i + 1).to_string()).repeat(2),
        ))
    }
    f.push_str(&block("15", "0\nLINE\n11\n1\n"));
    f.push_str(END);
    assert_eq!(
        underlay::library(Some(&f), "", 0).err().unwrap().code,
        "LIMIT"
    );
}
