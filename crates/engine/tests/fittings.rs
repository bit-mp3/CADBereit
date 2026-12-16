use cadbereit_engine::project::*;
#[test]
fn duct_assemblies_are_inserts() {
    let p = Project::empty()
        .eval(include_str!("../../../examples/ventilation.ap"))
        .unwrap();
    for v in ["vp", "va"] {
        let b = String::from_utf8(
            p.bytes(
                1,
                "dxf",
                Options {
                    view: Some(v),
                    ..Default::default()
                },
            )
            .unwrap(),
        )
        .unwrap();
        for part in [
            "DUCT_",
            "TEE_",
            "ELBOW_",
            "REDUCER_",
            "AHU_",
            "DIFFUSER_",
            "DAMPER_",
            "SILENCER_",
        ] {
            assert!(b.contains(part), "Missing block {part} on {v}")
        }
        assert!(b.matches("\nINSERT\r\n").count() > 18);
    }
}
