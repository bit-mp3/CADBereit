use cadbereit_engine::{drawing::Style, lang::Program, layout::Book, model::Model, render};
fn main() {
    let dir = std::env::args().nth(1).expect("Output directory");
    let style = Style::default();
    for w in [6000, 7200] {
        let p = Program::default()
            .apply(include_str!("../../../examples/room.ap"))
            .unwrap()
            .apply(&format!("set W={w}"))
            .unwrap();
        let m = Model::build(&p).unwrap();
        let book = Book::new(&m, &style).unwrap();
        let c = book.canvas(None, None).unwrap();
        for (ext, data) in [
            ("dxf", cadbereit_engine::dxf::export(&book, &style, None)),
            ("pdf", render::pdf(&c, &style)),
            ("png", render::png(&c, &style, 1960)),
            ("svg", render::svg(&c, &style)),
        ] {
            let path = format!("{dir}/room-{w}.{ext}");
            std::fs::write(path, data.unwrap()).unwrap();
        }
    }
}
