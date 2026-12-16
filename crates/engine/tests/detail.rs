use cadbereit_engine::{drawing::Entity, project::*};
const BASIC: &str = r#"param W=1200
b=block("custom",size=(W,450,900),geometry=[polyline([(-W/2,0),(W/2,0),(W/2,450),(-W/2,450)],closed="yes"),arc((0,0),220,0,180),circle((0,200),12)])
a=insert(b,at=(0,0,0),mark="",system="АИ")
p=detail(title="Узел") | place(b,at=(0,0)) | note("Опора",at=(0,650)) | line((-800,-10),(800,-10)) | leader("Крепление",from=(0,200),at=(700,570)) | measure("x", (-W/2,0), (W/2,0), at=-240)
t=schedule("blocks",system="АИ")
s=sheet("A3",scale=20,views=[p,t])
v=verify(count(block=b),equals=1,unit="pcs",source="План")"#;
#[test]
fn edit_detail_and_skip_legend_in_quantities() {
    let p = Project::empty().eval(BASIC).unwrap();
    let q = p.eval("set W=1400").unwrap();
    let mixed = Project::empty()
        .eval(&BASIC.replace("detail(title=", "detail(scale=15,title="))
        .unwrap();
    let ports = &mixed.book.pages["s"].ports;
    assert_eq!(
        ports.iter().map(|p| p.scale).collect::<Vec<_>>(),
        [15., 20.]
    );
    assert!(
        matches!(&mixed.book.drawings["p"].items[0].entity,Entity::Dimension{height,..} if *height==37.5)
    );
    assert_eq!(q.report(1)["schedules"]["t"]["rows"][0][2], "1");
    assert_eq!(q.report(1)["views"]["p"]["dimensions"][0]["mm"], 1400.0);
    assert!(q.book.drawings["p"].items.iter().any(
        |e| matches!(&e.entity,Entity::Symbol{parts,..} if matches!(parts[1],Entity::Arc(..)))
    ));
    assert_ne!(
        p.bytes(1, "dxf", Default::default()).unwrap(),
        q.bytes(2, "dxf", Default::default()).unwrap()
    );
    assert!(q.eval("axon=axonometry(system=\"АИ\")").is_ok());
}
#[test]
fn primitives_and_invalid_geometry() {
    let p=Project::empty().eval("r=rect((0,0),(2000,1100))\nh=rect((200,200),(400,400))\np=detail()|hatch(r,holes=[h])|arc((0,0),900,270,90)|circle((0,0),30)").unwrap();
    for bad in [
        "line((0,0),(0,0))",
        "circle((0,0),-1)",
        "arc((0,0),5,0,360)",
        r#"note("x",at=(0,0),layer="Unknown")"#,
        "polyline([(1,2)])",
    ] {
        assert!(p.eval(&format!("p=detail()|{bad}")).is_err(), "{bad}");
    }
}
