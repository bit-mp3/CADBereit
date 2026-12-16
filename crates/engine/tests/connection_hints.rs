use cadbereit_engine::project::Project;
use serde_json::{Value, json};

fn network(code: &str) -> Value {
    Project::empty()
        .eval(code)
        .unwrap()
        .inspect(None, None, Some("network:P1"), false)
        .unwrap()
}

#[test]
fn diagnose_gap_and_height_without_joining() {
    let code = r#"
r1=duct([(-1000,-10,20),(-15,-10,20)],size=(300,200),system="P1")
r2=duct([(15,30,-30),(1200,30,-30)],size=(300,200),system="P1")
r3=duct([(1200,30,270),(2200,30,270)],size=(300,200),system="P1")
"#;
    let q = network(code);
    assert_eq!(q["components"], json!([["r1"], ["r2"], ["r3"]]));
    assert_eq!(q["open_ends"].as_array().unwrap().len(), 6);
    assert_eq!(q["total_axis_mm"], 3170.);
    assert_eq!(
        q["connection_hints"],
        json!([
            {"kind":"gap","a":{"route":"r1","xyz_mm":[-15.,-10.,20.]},
             "b":{"route":"r2","xyz_mm":[15.,30.,-30.]},"xy_mm":50.,"dz_mm":-50.},
            {"kind":"height","a":{"route":"r2","xyz_mm":[1200.,30.,-30.]},
             "b":{"route":"r3","xyz_mm":[1200.,30.,270.]},"xy_mm":0.,"dz_mm":300.}
        ])
    );
    assert_eq!(q["connection_hints_truncated"], false);
    assert_eq!(q["connection_hints"], network(code)["connection_hints"]);
}

#[test]
fn exclude_out_of_range_connected_mixed_and_occupied_endpoints() {
    let q = network(
        r#"
p=pipe([(0,0,0),(500,0,0)],diameter=50,system="P1")
q=pipe([(500,0,0),(10,0,0)],diameter=50,system="P1")
r=pipe([(60.001,0,0),(1000,0,0)],diameter=50,system="P1")
s=pipe([(1001,0,50.001),(2000,0,0)],diameter=50,system="P1")
t=pipe([(2001,0,0),(3000,0,0)],diameter=50,system="P2")
u=duct([(2002,0,0),(4000,0,0)],diameter=50,system="P1")
d=block("drain",size=(400,400,200))
f=insert(d,at=(2003,0,0),system="P1")
v=pipe([f.port,(5000,0,0)],diameter=50,system="P1")
"#,
    );
    assert_eq!(q["connection_hints"], json!([]));
    assert_eq!(q["connection_hints_truncated"], false);
}

#[test]
fn cap_dense_hint_output_preserving_network() {
    let code: String = (0..16)
        .map(|i| format!("p{i}=pipe([(0,{i},0),(1000,{i},0)],diameter=1,system=\"P1\")\n"))
        .collect();
    let q = network(&code);
    assert_eq!(q["connection_hints"].as_array().unwrap().len(), 100);
    assert_eq!(q["connection_hints_truncated"], true);
    assert_eq!(q["open_ends"].as_array().unwrap().len(), 32);
    assert_eq!(q["components"].as_array().unwrap().len(), 16);
}
