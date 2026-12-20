use cadbereit_engine::{drawing::Entity, project::Project, selection::reference};

#[test]
fn one_sill_is_one_edge_with_both_sources() {
    let source = r#"
units("mm")
param W=6400
level0=level(z=0)
r=rect((0,0),(W,4200))
w=wall_ring(r,side="outside",thickness=180,base=level0,height=3000)
opening=window(w.north,center_x=W/2,width=1800,height=1500,sill=900)
p=plan(level=level0,cut=1200)
"#;
    let initial = Project::empty().eval(source).unwrap();
    for p in [initial.clone(), initial.eval("set W=5200").unwrap()] {
        let o = &p.model.openings["opening"];
        let lines = p.book.drawings["p"]
            .items
            .iter()
            .filter(|item| {
                item.layer == "view"
                    && matches!(item.entity,Entity::Line(a,b) if (a==o.a&&b==o.b)||(a==o.b&&b==o.a))
            })
            .collect::<Vec<_>>();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].role, "sill");
        assert!(lines[0].id.split(',').any(|s| s == "opening"));
        assert!(lines[0].id.split(',').any(|s| s == "w.north"));
    }
}

#[test]
fn review_scopes_exact_duplicates_and_skips_vertical_lines() {
    let raw = "0\nSECTION\n2\nENTITIES\n\
        0\nLINE\n5\n10\n8\nCUT\n10\n0\n20\n1\n11\n2\n21\n1\n\
        0\nLINE\n5\n11\n8\ncut\n10\n2\n20\n1\n11\n-0\n21\n1\n\
        0\nLINE\n5\n12\n8\nOther\n10\n2\n20\n1\n11\n0\n21\n1\n\
        0\nLINE\n5\n13\n8\nCUT\n10\n2\n20\n1\n11\n0\n21\n1\n410\nPage\n\
        0\nLINE\n5\n14\n10\n0\n20\n0\n30\n2\n11\n0\n21\n0\n31\n8\n\
        0\nLINE\n5\n15\n10\n1\n20\n0\n11\n1\n21\n0\n\
        0\nCIRCLE\n5\n16\n10\n2\n20\n6\n40\n0\n\
        0\nINSERT\n5\n17\n2\nMissing\n10\n30\n20\n12\n41\n0\n\
        0\nTEXT\n5\n18\n1\n  \n0\nENDSEC\n0\nEOF\n";
    let query = |q| reference::run("in.dxf", q, |_, _| Ok(raw.into())).unwrap();
    let result = query("audit(limit=2)");
    assert_eq!(result["total"], 6);
    assert_eq!(result["counts"]["coincident"], 1);
    assert_eq!(result["counts"]["zero_length"], 1);
    assert_eq!(result["findings"][0]["related_index"], 0);
    assert_eq!(result["next"], 2);
    assert_eq!(
        query("audit(offset=2)")["findings"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(query("audit(layout=\"page\")")["total"], 0);
    assert_eq!(
        query("audit")["findings"],
        reference::drawing_scene(raw).unwrap()["review"]["findings"]
    );
}
