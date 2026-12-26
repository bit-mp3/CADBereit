use cadbereit_engine::{
    drawing::{Entity, Language, Style},
    lang::Program,
    project::Project,
};

const ROOM: &str = include_str!("../../../examples/room.ap");
const ENGLISH: &str = include_str!("../../../examples/room-en.ap");
const STYLE: &str = include_str!("../../../styles/en-arch.json");
const REVIEW: &str = r#"r=review("Door swing",source="Brief",target=sheet1)"#;

fn english() -> Project {
    let style: Style = serde_json::from_str(STYLE).unwrap();
    Project::build(Program::default().apply(ENGLISH).unwrap(), style).unwrap()
}

fn labels(project: &Project) -> Vec<String> {
    project
        .book
        .canvas(Some("sheet1"), None)
        .unwrap()
        .items
        .into_iter()
        .filter_map(|item| match item.entity {
            Entity::Text(_, text, ..) => Some(text),
            _ => None,
        })
        .collect()
}

fn export(project: &Project, format: &str) -> String {
    String::from_utf8(project.bytes(1, format, Default::default()).unwrap()).unwrap()
}

#[test]
fn russian_sheet_compatibility() {
    let project = Project::empty().eval(&format!("{ROOM}\n{REVIEW}")).unwrap();
    let mut style = serde_json::to_value(Style::default()).unwrap();
    assert!(style.get("language").is_none());
    // Monochrome sheet with a single sill edge and both XDATA sources.
    assert_eq!(project.reviews[0].stamp, "d11171367cb76004");
    style["language"] = "ru".into();
    let explicit = Project::build(
        project.program.clone(),
        serde_json::from_value(style.clone()).unwrap(),
    )
    .unwrap();
    for kind in ["aproj", "dxf"] {
        assert_eq!(export(&project, kind), export(&explicit, kind));
    }
    let dxf = export(&project, "dxf");
    assert!(dxf.contains("24,00 м²") && dxf.contains("Значение"));
    assert!(dxf.contains("278\r\n44\r\n"));
    style["language"] = "unknown".into();
    assert!(serde_json::from_value::<Style>(style).is_err());
}

#[test]
fn english_annotations_persist_in_the_saved_project() {
    let original = english();
    let (project, _) = Project::load(&export(&original, "aproj")).unwrap();
    assert_eq!(project.style.language, Language::En);
    assert_eq!(project.model.rooms["room1"].area_m2, 24.0);
    assert_eq!(project.model.sheets["sheet1"].views, ["p1", "a1", "b1"]);
    assert_eq!(project.book, original.book);
    let text = labels(&project);
    let dxf = export(&project, "dxf");
    let paper: &[&str] = &[
        "Floor plan  (1:50)",
        "Section A-A  (1:50)",
        "Section B-B  (1:50)",
        "Format A3",
        "Sheet",
        "Sheets",
        "Stage",
        "Approval",
        "A",
        "B",
    ];
    for expected in [
        "Office",
        "D-01",
        "W-01",
        "Plan and sections",
        "24.00 m²",
        "±0.000",
        "+3.200",
        "−0.200",
    ]
    .into_iter()
    .chain(paper.iter().copied())
    {
        assert!(
            text.iter().any(|label| label == expected),
            "{expected} in {text:?}"
        );
        assert!(
            dxf.lines().any(|line| line == expected),
            "{expected} in DXF"
        );
    }
    assert!(!dxf.chars().any(|c| ('\u{0400}'..='\u{04ff}').contains(&c)));
    assert!(dxf.contains("Value") && dxf.contains("278\r\n46\r\n"));
    assert!(text.iter().all(|label| !label.contains(',')));
    let updated = project.eval("set W=7200").unwrap();
    assert!(labels(&updated).iter().any(|label| label == "28.80 m²"));
}

#[test]
fn english_schedule_text_and_numbers_survive_a_round_trip() {
    let project = english()
        .eval(
            r#"
rooms = schedule("rooms")
openings = schedule("openings")
tables = sheet("A3",scale=50,views=[rooms,openings],title="Schedules")
"#,
        )
        .unwrap();
    let (project, _) = Project::load(&export(&project, "aproj")).unwrap();
    let rooms =
        cadbereit_engine::schedule::table(&project.model, &project.model.views["rooms"]).unwrap();
    assert_eq!(rooms.columns, ["No.", "Room", "Area"]);
    assert_eq!(rooms.rows[0], ["101", "Office", "24.00"]);
    let dxf = export(&project, "dxf");
    for label in [
        "Opening schedule",
        "Room schedule",
        "Floor area in m²",
        "Sill",
        "Width × height",
    ] {
        assert!(dxf.lines().any(|line| line == label), "Missing {label}");
    }
    assert!(!dxf.chars().any(|c| ('\u{0400}'..='\u{04ff}').contains(&c)));
}

#[test]
fn number_only_room_labels_do_not_print_a_name_or_area() {
    let program = ENGLISH.replace(
        "labels(\"rooms\", \"openings\")",
        "labels(\"room_numbers\")",
    );
    let project = Project::empty().eval(&program).unwrap();
    let text = labels(&project);
    assert!(text.iter().any(|label| label == "101"));
    assert!(
        text.iter()
            .all(|label| label != "Office" && !label.contains('²'))
    );
}

#[test]
fn fractional_dimensions_follow_the_explicit_style_only() {
    let english = english().eval("set W=6000.5").unwrap();
    let default = Project::empty()
        .eval(ENGLISH)
        .unwrap()
        .eval("set W=6000.5")
        .unwrap();
    for (project, dimension) in [(&english, "6000.5"), (&default, "6000,5")] {
        assert!(labels(project).iter().any(|label| label == dimension));
        assert!(export(project, "dxf").lines().any(|line| line == dimension));
    }
    assert_eq!(default.style.language, Language::Ru);
    assert_eq!(default.model.rooms["room1"].name, "Office");
}
