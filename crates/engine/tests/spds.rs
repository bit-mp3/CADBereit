use cadbereit_engine::{
    drawing::{Entity, Language, Style},
    geom::P,
    lang::Program,
    project::Project,
    templates,
    underlay::Assets,
};

const PROFILE: &str = include_str!("../../../assets/frames-share.json");

fn project(code: &str, language: Language) -> Project {
    let style = Style {
        language,
        ..Default::default()
    };
    let assets = Assets::from([(templates::KEY.to_string(), PROFILE.to_string())]);
    Project::build_with(Program::default().apply(code).unwrap(), style, assets).unwrap()
}

fn field(p: &Project, sheet: &str, tag: &str) -> Option<(P, String)> {
    p.book.pages[sheet].paper.items.iter().find_map(|i| {
        if let Entity::Mark(at, value, _, key) = &i.entity
            && key == tag
        {
            return Some((*at, value.clone()));
        }
        None
    })
}

#[test]
fn default_sheet_uses_an_editable_form_and_no_false_signatures() {
    let code = r#"
        L=level(z=0)
        r=rect((0,0),(3000,4000))
        w=wall_ring(r,base=L,thickness=200,height=3000)
        p=plan(level=L,cut=1200)
        a=sheet("A3",scale=50,views=[p],title="План")
    "#;
    let p = project(code, Language::Ru);
    let page = &p.book.pages["a"];
    let stamp = p.model.sheets["a"].stamp.as_ref().unwrap();
    assert_eq!(page.form, Some(3));
    assert!(stamp.is_spds());
    assert_eq!(stamp.profile, "gost");
    assert_eq!(stamp.standard, "gost");
    assert_eq!(stamp.format_caption, "Формат А3");
    assert_eq!(stamp.margins_mm, [20., 5., 5., 5.]);
    assert_eq!(stamp.size_mm, [185., 55.]);
    assert_eq!(stamp.fields["number"], "");
    assert_eq!(stamp.fields["total"], "1");
    for tag in [
        "SIGNATURE_1",
        "DATE_1",
        "NAME_1",
        "ORGANIZATION",
        "STAGE",
        "TITLE_LINE2",
    ] {
        assert_eq!(field(&p, "a", tag).unwrap().1, "");
    }
    assert_eq!(
        field(&p, "a", "TITLE").unwrap(),
        (P(330., 15.5), "План".into())
    );
    assert_eq!(field(&p, "a", "INVENTORY").unwrap().0, P(16.5, 17.5));
    assert_eq!(field(&p, "a", "AGREE_2_4").unwrap().0, P(17.5, 150.));
    assert_eq!(
        page.paper
            .items
            .iter()
            .filter(|i| i.role == "stamp_field")
            .count(),
        57
    );
    assert!(
        page.paper.issue_list().is_empty(),
        "{:?}",
        page.paper.issue_list()
    );
    let dxf = String::from_utf8(p.bytes(1, "dxf", Default::default()).unwrap()).unwrap();
    assert!(dxf.contains("AP_STAMP_F3") && dxf.contains("AP_FRAME"));
    let bytes = p.bytes(1, "aproj", Default::default()).unwrap();
    assert_eq!(
        Project::load(std::str::from_utf8(&bytes).unwrap())
            .unwrap()
            .0
            .book,
        p.book
    );
}

#[test]
fn a4_binding_edge_and_sequential_fields() {
    let code = r#"
        job=album("builtin",start="01",code="АР-01",people=[("Инж.","","")])
        a=sheet("A4",scale=50,views=[],title="План",revisions=[("1","1","1","05","")])
        b=sheet("A4",orientation="landscape",scale=50,views=[],title="Разрез")
    "#;
    let p = project(code, Language::Ru);
    assert_eq!(p.book.pages["a"].size, P(210., 297.));
    assert_eq!(p.book.pages["b"].size, P(297., 210.));
    assert_eq!(field(&p, "a", "NUMBER").unwrap().1, "01");
    assert_eq!(field(&p, "a", "TOTAL").unwrap().1, "2");
    assert_eq!(field(&p, "a", "ROLE_1").unwrap().1, "Инж.");
    assert_eq!(field(&p, "a", "REV_1_4").unwrap().1, "05");
    assert_eq!(field(&p, "b", "CODE").unwrap().1, "АР-01");
    assert_eq!(field(&p, "b", "NUMBER").unwrap().1, "02");
    assert_eq!(field(&p, "b", "TOTAL").unwrap().1, "");
    assert_eq!(field(&p, "b", "INVENTORY").unwrap().0, P(17.5, 193.5));
    assert_eq!(field(&p, "b", "AGREE_1_1"), None);
    let continuation = p.eval(r#"fill("job",start="007",total="019")"#).unwrap();
    assert_eq!(field(&continuation, "a", "NUMBER").unwrap().1, "007");
    assert_eq!(field(&continuation, "a", "TOTAL").unwrap().1, "");
    assert_eq!(field(&continuation, "a", "AGREE_1_1"), None);
}

#[test]
fn style_translation_preserves_explicit_locale_and_supplied_content() {
    let p = project(
        r#"
        a=sheet("A3",form=3,scale=50,views=[],title="Floor plan")
        b=sheet("A3",form=3,scale=50,views=[],locale="ru",title="Section")
    "#,
        Language::En,
    );
    assert_eq!(
        p.model.sheets["a"].stamp.as_ref().unwrap().format_caption,
        "Format A3"
    );
    assert_eq!(field(&p, "a", "ROLE_1").unwrap().1, "Drawn");
    assert_eq!(field(&p, "b", "ROLE_1").unwrap().1, "Разраб.");
    assert_eq!(field(&p, "b", "TITLE").unwrap().1, "Section");
    assert!(
        p.book.pages["a"]
            .paper
            .items
            .iter()
            .all(|i| match &i.entity {
                Entity::Text(_, text, ..) | Entity::Mark(_, text, ..) => text.is_ascii(),
                _ => true,
            })
    );
}

#[test]
fn existing_profiles_keep_explicit_paper_options() {
    let p = project(
        r#"
        a=sheet("A3",form=1,scale=50,views=[])
        b=sheet("A3",form=2,scale=50,views=[])
        c=sheet("A3",form=0,scale=50,views=[])
        d=sheet("A3",form=0,scale=50,views=[],profile="gost")
    "#,
        Language::Ru,
    );
    for (id, form) in [("a", 1), ("b", 2), ("c", 0)] {
        let stamp = p.model.sheets[id].stamp.as_ref().unwrap();
        assert_eq!(stamp.form, form);
        assert_eq!(stamp.standard, "iso");
        assert_eq!(stamp.margins_mm, [20., 10., 10., 10.]);
        assert_eq!(field(&p, id, "INVENTORY"), None);
    }
    assert_eq!(field(&p, "c", "TITLE"), None);
    assert_eq!(
        p.model.sheets["d"].stamp.as_ref().unwrap().margins_mm,
        [20., 5., 5., 5.]
    );
}
