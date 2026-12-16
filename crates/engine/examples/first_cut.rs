use cadbereit_engine::{dxf::Tags, geom::*};
fn main() {
    let ring = minus(
        &rect(P(-200., -200.), P(6200., 4200.)),
        &rect(O, P(6000., 4000.)),
    );
    let footprint = minus(&ring, &rect(P(1000., -200.), P(1900., 0.)));
    let mut t = Tags::default();
    for (n, v) in [
        (0, "SECTION"),
        (2, "HEADER"),
        (9, "$ACADVER"),
        (1, "AC1032"),
        (9, "$INSUNITS"),
        (70, "4"),
        (0, "ENDSEC"),
        (0, "SECTION"),
        (2, "ENTITIES"),
    ] {
        t.tag(n, v)
    }
    for (i, r) in footprint.iter().flatten().enumerate() {
        t.tag(0, "LWPOLYLINE");
        t.tag(5, format!("{:X}", 4096 + i));
        t.tag(100, "AcDbEntity");
        t.tag(8, "0");
        t.ring(r, true)
    }
    t.tag(0, "ENDSEC");
    t.tag(0, "EOF");
    print!("{}", t.0)
}
