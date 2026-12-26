//! Device-independent page, with font outlines for raster rendering.
use crate::{Error, Result, drawing::*, err, geom::*, layout::Canvas};
use Entity::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::collections::BTreeMap;
use std::fmt::Write;
use tiny_skia as sk;
#[derive(Clone)]
enum Op {
    Path(Ring, bool, bool),
    Label(P, String, f64, f64),
}
struct Stroke {
    rgb: u32,
    w: f64,
    op: Op,
}
fn flatten(c: &Canvas, style: &Style) -> Result<Vec<Stroke>> {
    let mut result = vec![];
    let mono = style.monochrome();
    for item in &c.items {
        crate::budget::spend(5)?;
        let l = &style.layers[&item.layer];
        let rgb = if let Fill(_, color) = &item.entity {
            if mono && !solid_ink(*color) {
                continue;
            }
            if mono { 0 } else { *color }
        } else {
            l.rgb()
        };
        let mut push = |op| {
            result.push(Stroke {
                rgb,
                w: if item.role == "level_tip" {
                    0.5
                } else {
                    l.width
                },
                op,
            })
        };
        match &item.entity {
            Fill(p, _) => push(Op::Path(p.clone(), true, true)),
            Text(p, s, h, a) => push(Op::Label(*p, s.clone(), *h, *a)),
            Circle(p, r) => push(Op::Path(
                (0..96)
                    .map(|i| *p + P::polar(i as f64 * 3.75) * *r)
                    .collect(),
                true,
                false,
            )),
            Arc(p, r, a, b) => push(Op::Path(
                arc_steps(*a, *b).map(|t| *p + P::polar(t) * *r).collect(),
                false,
                false,
            )),
            Hatch(shape, pitch) => {
                let region = vec![shape.clone()];
                let u = P::polar(45.);
                let n = u.left();
                let mut b = Bounds::default();
                for &p in shape.iter().flatten() {
                    b.add(P(p.dot(u), p.dot(n)))
                }
                if b.size().1 / pitch > 12000. {
                    return err("LIMIT", "Плотность штриховки");
                }
                crate::budget::spend(
                    ((b.size().1 / pitch) as usize + 1)
                        * shape.iter().map(|r| r.len()).sum::<usize>(),
                )?;
                for i in (b.lo.1 / pitch).ceil() as i32..=(b.hi.1 / pitch).floor() as i32 {
                    let p = n * (i as f64 * pitch);
                    for [a, b] in slice(&region, p, u) {
                        push(Op::Path(vec![p + u * a, p + u * b], false, false))
                    }
                }
            }
            e => {
                let (p, close) = match e {
                    Line(a, b) => (vec![*a, *b], false),
                    Poly(r, k) => (r.clone(), *k),
                    _ => unreachable!(),
                };
                if l.line == "Continuous" {
                    push(Op::Path(p, close, false))
                } else {
                    let pat = if l.line == "CENTER" {
                        [7., 1.4, 1.3, 1.4]
                    } else {
                        [3., 1.5, 3., 1.5]
                    };
                    for (a, b) in edges(&p).take(if close { p.len() } else { p.len() - 1 }) {
                        let len = (b - a).len();
                        if len > 1e4 {
                            return err("LIMIT", "Слишком длинная ось");
                        }
                        let mut t: f64 = 0.;
                        let mut i = 0;
                        while t < len {
                            let end = (t + pat[i % 4]).min(len);
                            if i % 2 == 0 {
                                push(Op::Path(
                                    vec![a + (b - a) * (t / len), a + (b - a) * (end / len)],
                                    false,
                                    false,
                                ))
                            }
                            t = end;
                            i += 1;
                        }
                    }
                }
            }
        }
        if result.len() > 120000 {
            return err("LIMIT", "Слишком много примитивов печати");
        }
    }
    Ok(result)
}
fn baseline(p: P, s: &str, h: f64, a: f64) -> P {
    let u = P::polar(a);
    p - u * (width(s, h) * 0.5) - u.left() * (h * 0.5)
}
fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
pub fn svg(c: &Canvas, style: &Style) -> Result<Vec<u8>> {
    let P(w, h) = c.size;
    let mut s = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}"><style>@font-face{{font-family:AP;src:url(data:font/ttf;base64,{})}}text{{font-family:AP, sans-serif;font-kerning:none}}</style><rect width="100%" height="100%" fill="white"/>"#,
        STANDARD.encode(FONT)
    );
    for cmd in flatten(c, style)? {
        let color = format!("#{:06x}", cmd.rgb);
        match cmd.op {
            Op::Label(p, t, height, a) => {
                let P(x, y) = baseline(p, &t, height, a);
                writeln!(s,r#"<text transform="translate({x:.5}, {:.5}) rotate({:.5})" fill="{color}" font-size="{:.5}">{}</text>"#,h-y,-a,height*font().units_per_em()as f64/cap(),xml(&t)).unwrap()
            }
            Op::Path(v, close, fill) => {
                write!(
                    s,
                    r#"<path stroke="{color}" fill="{}" stroke-width="{}" d="M"#,
                    if fill { &color } else { "none" },
                    cmd.w
                )
                .unwrap();
                for P(x, y) in v {
                    write!(s, "{x:.5},{:.5} ", h - y).unwrap()
                }
                writeln!(s, "{}\"/>", if close { "Z" } else { "" }).unwrap()
            }
        }
    }
    s.push_str("</svg>");
    Ok(s.into_bytes())
}
struct Outline<'a> {
    pb: &'a mut sk::PathBuilder,
    base: P,
    u: P,
    v: P,
}
impl Outline<'_> {
    fn xy(&self, x: f32, y: f32) -> (f32, f32) {
        let p = self.base + self.u * x as f64 + self.v * y as f64;
        (p.0 as f32, p.1 as f32)
    }
}
impl ttf_parser::OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.xy(x, y);
        self.pb.move_to(x, y)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.xy(x, y);
        self.pb.line_to(x, y)
    }
    fn quad_to(&mut self, x: f32, y: f32, a: f32, b: f32) {
        let (x, y) = self.xy(x, y);
        let (a, b) = self.xy(a, b);
        self.pb.quad_to(x, y, a, b)
    }
    fn curve_to(&mut self, x: f32, y: f32, a: f32, b: f32, c: f32, d: f32) {
        let (x, y) = self.xy(x, y);
        let (a, b) = self.xy(a, b);
        let (c, d) = self.xy(c, d);
        self.pb.cubic_to(x, y, a, b, c, d)
    }
    fn close(&mut self) {
        self.pb.close()
    }
}
pub fn png(c: &Canvas, style: &Style, long: u32) -> Result<Vec<u8>> {
    let scale = long as f64 / c.size.0.max(c.size.1);
    let (w, h) = (
        (c.size.0 * scale).round() as u32,
        (c.size.1 * scale).round() as u32,
    );
    if w == 0 || h == 0 || w as u64 * h as u64 > 16_000_000 || long > 6000 {
        return err(
            "RASTER_LIMIT",
            "Максимум 16 Мп и 6000 px по длинной стороне",
        );
    }
    let mut im =
        sk::Pixmap::new(w, h).ok_or_else(|| Error::new("RASTER_LIMIT", "Нет памяти для растра"))?;
    im.fill(sk::Color::WHITE);
    let tr = |p: P| P(p.0 * scale, h as f64 - p.1 * scale);
    let f = font();
    for cmd in flatten(c, style)? {
        crate::budget::spend(2)?;
        let mut pb = sk::PathBuilder::new();
        let mut paint = sk::Paint::default();
        let col = cmd.rgb;
        paint.set_color_rgba8((col >> 16) as u8, (col >> 8) as u8, col as u8, 255);
        paint.anti_alias = true;
        let fill = match cmd.op {
            Op::Path(v, close, fill) => {
                for (i, p) in v.into_iter().enumerate() {
                    let P(x, y) = tr(p);
                    if i == 0 {
                        pb.move_to(x as f32, y as f32)
                    } else {
                        pb.line_to(x as f32, y as f32)
                    }
                }
                if close {
                    pb.close()
                }
                fill
            }
            Op::Label(p, t, height, a) => {
                let u = P::polar(-a) * (height / cap() * scale);
                let mut o = Outline {
                    pb: &mut pb,
                    base: tr(baseline(p, &t, height, a)),
                    u,
                    v: -u.left(),
                };
                for ch in t.chars() {
                    let g = f.glyph_index(ch).unwrap_or_default();
                    f.outline_glyph(g, &mut o);
                    o.base = o.base + u * f.glyph_hor_advance(g).unwrap_or_default() as f64;
                }
                true
            }
        };
        if let Some(path) = pb.finish() {
            if fill {
                im.fill_path(
                    &path,
                    &paint,
                    sk::FillRule::Winding,
                    sk::Transform::identity(),
                    None,
                )
            } else {
                let stroke = sk::Stroke {
                    width: (cmd.w * scale).max(0.7) as f32,
                    ..Default::default()
                };
                im.stroke_path(&path, &paint, &stroke, sk::Transform::identity(), None)
            }
        }
    }
    im.encode_png()
        .map_err(|e| Error::new("PNG", e.to_string()))
}

// Type0 / Identity-H maps glyph IDs directly. ToUnicode preserves search,
// copy and extraction even on a host without the packaged font.
fn stream(data: &[u8], extra: &str) -> Vec<u8> {
    use std::io::Write;
    let mut enc = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
    enc.write_all(data).unwrap();
    let z = enc.finish().unwrap();
    let mut out = format!(
        "<< /Length {} /Filter /FlateDecode {extra} >>\nstream\n",
        z.len()
    )
    .into_bytes();
    out.extend(z);
    out.extend(b"\nendstream");
    out
}
pub fn pdf(c: &Canvas, style: &Style) -> Result<Vec<u8>> {
    pdf_book(std::slice::from_ref(c), style)
}
pub fn pdf_book(pages: &[Canvas], style: &Style) -> Result<Vec<u8>> {
    const PT: f64 = 72. / 25.4;
    let f = font();
    let mut chars = BTreeMap::new();
    let mut contents = vec![];
    let mut kids = String::new();
    for (index, c) in pages.iter().enumerate() {
        let mut code = String::new();
        for cmd in flatten(c, style)? {
            let col = cmd.rgb;
            let rgb = format!(
                "{:.4} {:.4} {:.4}",
                (col >> 16) as f64 / 255.,
                ((col >> 8) & 255) as f64 / 255.,
                (col & 255) as f64 / 255.
            );
            match cmd.op {
                Op::Label(p, t, height, a) => {
                    let P(x, y) = baseline(p, &t, height, a) * PT;
                    let P(u, v) = P::polar(a);
                    write!(
                        code,
                        "{rgb} rg BT /AP {:.6} Tf {u:.8} {v:.8} {:.8} {u:.8} {x:.5} {y:.5} Tm <",
                        height * PT * f.units_per_em() as f64 / cap(),
                        -v
                    )
                    .unwrap();
                    for ch in t.chars() {
                        let g = f.glyph_index(ch).unwrap_or_default();
                        write!(code, "{:04X}", g.0).unwrap();
                        chars.insert(
                            g.0,
                            (
                                ch,
                                f.glyph_hor_advance(g).unwrap_or_default() as f64 * 1000.
                                    / f.units_per_em() as f64,
                            ),
                        );
                    }
                    code.push_str("> Tj ET\n")
                }
                Op::Path(v, close, fill) => {
                    writeln!(code, "{rgb} RG {rgb} rg {:.6} w", cmd.w * PT).unwrap();
                    for (i, p) in v.iter().enumerate() {
                        writeln!(
                            code,
                            "{:.6} {:.6} {}",
                            p.0 * PT,
                            p.1 * PT,
                            if i == 0 { "m" } else { "l" }
                        )
                        .unwrap()
                    }
                    if close {
                        code.push_str("h ")
                    }
                    code.push_str(if fill { "f\n" } else { "S\n" });
                }
            }
        }
        let page = if index == 0 { 3 } else { 10 + (index - 1) * 2 };
        write!(kids, "{page} 0 R ").unwrap();
        contents.push((format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.6} {:.6}] /Resources << /Font << /AP 5 0 R >> >> /Contents {} 0 R >>",c.size.0*PT,c.size.1*PT,page+1).into_bytes(),stream(code.as_bytes(),"")));
    }
    let mut widths = String::new();
    let mut unicode = String::from(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /AP-Unicode def /CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    for batch in chars.into_iter().collect::<Vec<_>>().chunks(96) {
        writeln!(unicode, "{} beginbfchar", batch.len()).unwrap();
        for &(g, (ch, advance)) in batch {
            write!(widths, "{g} [{advance:.4}] ").unwrap();
            write!(unicode, "<{g:04X}> <").unwrap();
            for cp in ch.encode_utf16(&mut [0; 2]) {
                write!(unicode, "{cp:04X}").unwrap()
            }
            unicode.push_str(">\n")
        }
        unicode.push_str("endbfchar\n")
    }
    unicode.push_str("endcmap CMapName currentdict /CMap defineresource pop end end\n");
    let mut iter = contents.into_iter();
    let Some((first, data)) = iter.next() else {
        return err("VIEW_REQUIRED", "Нет страниц");
    };
    let mut objects=vec![
        b"<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /PrintScaling /None >> >>".to_vec(),
        format!("<< /Type /Pages /Count {} /Kids [{kids}] >>",pages.len()).into_bytes(),
        first,data,
        b"<< /Type /Font /Subtype /Type0 /BaseFont /DejaVuSans /Encoding /Identity-H /DescendantFonts [6 0 R] /ToUnicode 9 0 R >>".to_vec(),
        format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /DejaVuSans /FontDescriptor 7 0 R /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /CIDToGIDMap /Identity /W [{widths}] >>").into_bytes(),
        b"<< /Type /FontDescriptor /FontName /DejaVuSans /Flags 32 /FontBBox [-1021 -463 1794 1233] /ItalicAngle 0 /Ascent 928 /Descent -236 /CapHeight 729 /StemV 80 /FontFile2 8 0 R >>".to_vec(),
        stream(FONT,&format!("/Length1 {}",FONT.len())),stream(unicode.as_bytes(),"")
    ];
    for (page, data) in iter {
        objects.push(page);
        objects.push(data)
    }
    let mut pdf = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let n = objects.len() + 1;
    let mut index = format!("xref\n0 {n}\n0000000000 65535 f \n");
    for (i, data) in objects.into_iter().enumerate() {
        writeln!(index, "{:010} 00000 n ", pdf.len()).unwrap();
        pdf.extend(format!("{} 0 obj\n", i + 1).bytes());
        pdf.extend(data);
        pdf.extend(b"\nendobj\n")
    }
    pdf.extend(
        format!(
            "{index}trailer\n<< /Size {n} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            pdf.len()
        )
        .bytes(),
    );
    Ok(pdf)
}
