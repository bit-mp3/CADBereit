mod metrics;
use crate::geom::*;
use metrics::{DRAWING, Font, STAMP};
use std::fmt::{Display, Write};

pub(crate) fn label_half(s: &str, h: f64, stamp: bool) -> f64 {
    let font = if stamp { &STAMP } else { &DRAWING };
    font.label(s, h).1
}

#[derive(Default)]
pub struct Tags(pub String);
impl Tags {
    pub fn tag(&mut self, n: i32, v: impl Display) {
        writeln!(self.0, "{n:>3}\n{v}").unwrap()
    }
    pub fn pt(&mut self, n: i32, p: P) {
        self.tag(n, p.0);
        self.tag(n + 10, p.1)
    }
    pub fn ring(&mut self, r: &[P], closed: bool) {
        self.tag(100, "AcDbPolyline");
        self.tag(90, r.len());
        self.tag(70, closed as i32);
        for &p in r {
            self.pt(10, p)
        }
    }
}

use crate::{Result, drawing::*, err, layout::*};
use Entity::*;
use std::collections::BTreeMap;

enum Label<'a> {
    Plain,
    Attribute(&'a str),
    Definition(&'a str, Language),
}

impl Tags {
    fn xyz(&mut self, n: i32, p: P) {
        self.pt(n, p);
        self.tag(n + 20, 0)
    }
    fn normal(&mut self, n: i32) {
        self.tag(n, 0);
        self.tag(n + 10, 0);
        self.tag(n + 20, 1)
    }
    fn section(&mut self, name: &str) {
        self.tag(0, "SECTION");
        self.tag(2, name)
    }
    fn end(&mut self) {
        self.tag(0, "ENDSEC")
    }
    fn subclass(&mut self, name: &str) {
        self.tag(100, name)
    }
    fn table(&mut self, name: &str, id: &str, count: usize) {
        self.tag(0, "TABLE");
        self.tag(2, name);
        self.tag(5, id);
        self.tag(330, 0);
        self.subclass("AcDbSymbolTable");
        self.tag(70, count);
        if name == "DIMSTYLE" {
            self.subclass("AcDbDimStyleTable");
            self.tag(71, count)
        }
    }
    fn end_table(&mut self) {
        self.tag(0, "ENDTAB")
    }
    fn record(&mut self, ty: &str, sub: &str, name: &str, id: &str, owner: &str) {
        self.tag(0, ty);
        self.tag(if ty == "DIMSTYLE" { 105 } else { 5 }, id);
        self.tag(330, owner);
        self.subclass("AcDbSymbolTableRecord");
        self.subclass(sub);
        self.tag(2, name)
    }
    fn begin(&mut self, ty: &str, id: &str, owner: &str, layer: &str, paper: bool) {
        self.tag(0, ty);
        self.tag(5, id);
        self.tag(330, owner);
        self.subclass("AcDbEntity");
        if paper {
            self.tag(67, 1)
        }
        self.tag(8, layer)
    }
    fn label(&mut self, p: P, s: &str, h: f64, angle: f64, kind: Label<'_>, font: &'static Font) {
        self.subclass("AcDbText");
        // AutoCAD plots group 10 as the start of the baseline before any
        // text edit. Group 11 remains the true middle-center alignment point.
        let axis = P::polar(angle);
        let (style, center) = font.label(s, h);
        let start = p - axis * center - axis.left() * (h * 0.5);
        self.xyz(10, start);
        self.tag(40, h);
        self.tag(1, s);
        self.tag(50, angle);
        self.tag(7, style);
        self.tag(72, 1);
        self.xyz(11, p);
        match kind {
            Label::Plain => {
                self.subclass("AcDbText");
                self.tag(73, 2)
            }
            Label::Definition(tag, _) | Label::Attribute(tag) => {
                if let Label::Definition(_, language) = kind {
                    self.subclass("AcDbAttributeDefinition");
                    let prompt = match (tag, language) {
                        ("VALUE", Language::Ru) => "Значение",
                        ("VALUE", Language::En) => "Value",
                        _ => tag,
                    };
                    self.tag(3, prompt);
                } else {
                    self.subclass("AcDbAttribute");
                }
                self.tag(2, tag);
                self.tag(70, 0);
                self.tag(74, 2)
            }
        }
    }
    fn hatch(&mut self, shape: &Shape, step: f64) {
        self.subclass("AcDbHatch");
        self.xyz(10, O);
        self.normal(210);
        self.tag(2, if step == 0. { "SOLID" } else { "ANSI31" });
        self.tag(70, (step == 0.) as u8);
        self.tag(71, 0);
        self.tag(91, shape.len());
        for (i, r) in shape.iter().enumerate() {
            self.tag(92, if i == 0 { 3 } else { 2 });
            self.tag(72, 0);
            self.tag(73, 1);
            self.tag(93, r.len());
            for &p in r {
                self.pt(10, p)
            }
            self.tag(97, 0)
        }
        self.tag(75, 0);
        self.tag(76, 1);
        if step == 0. {
            self.tag(98, 0);
            return;
        }
        self.tag(52, 0.);
        self.tag(41, step / 3.175);
        self.tag(77, 0);
        self.tag(78, 1);
        self.tag(53, 45.);
        self.tag(43, 0.);
        self.tag(44, 0.);
        self.tag(45, -step / 2f64.sqrt());
        self.tag(46, step / 2f64.sqrt());
        self.tag(79, 0);
        self.tag(98, 0);
    }
    fn hidden(&mut self, p: P, tag: &str, value: &str, def: bool) {
        self.subclass("AcDbText");
        self.xyz(10, p);
        self.tag(40, 2.5);
        self.tag(1, value);
        self.tag(7, "AP");
        self.subclass(if def {
            "AcDbAttributeDefinition"
        } else {
            "AcDbAttribute"
        });
        if def {
            self.tag(3, tag)
        }
        self.tag(2, tag);
        self.tag(70, 1);
    }
    fn source(&mut self, view: &str, item: &Item) {
        self.tag(1001, "CADBEREIT");
        self.tag(1000, view);
        self.tag(1000, &item.role);
        for id in item.id.split(',') {
            self.tag(1000, id)
        }
    }
}
#[derive(Default)]
struct Handles(u64);
impl Handles {
    fn next(&mut self) -> String {
        self.0 += 1;
        format!("{:X}", self.0)
    }
}
struct Block {
    name: String,
    id: String,
    layout: String,
    body: Tags,
}
struct Space {
    block: usize,
    layout_name: String,
    main_viewport: String,
    size: P,
    templates: bool,
}
struct Writer<'a> {
    override_color: i16,
    monochrome: bool,
    style: &'a Style,
    handles: Handles,
    blocks: Vec<Block>,
    symbols: BTreeMap<String, usize>,
    dim_count: usize,
    heights: Vec<f64>,
    spaces: Vec<Space>,
    bbox: Bounds,
}
impl Writer<'_> {
    fn block(&mut self, name: String, layout: String) -> usize {
        let i = self.blocks.len();
        self.blocks.push(Block {
            name,
            id: self.handles.next(),
            layout,
            body: Tags::default(),
        });
        i
    }
    fn space(&mut self, title: &str) -> usize {
        let n = self.spaces.len();
        let name = match n {
            0 => "*Model_Space".to_owned(),
            1 => "*Paper_Space".to_owned(),
            _ => format!("*Paper_Space{}", n - 2),
        };
        let layout = self.handles.next();
        let block = self.block(name, layout);
        self.spaces.push(Space {
            block,
            layout_name: title.into(),
            main_viewport: String::new(),
            size: P(420., 297.),
            templates: false,
        });
        block
    }
    fn viewport(&mut self, space: usize, idx: usize, center: P, size: P, model: P, scale: f64) {
        let id = self.handles.next();
        if idx == 1 {
            self.spaces.last_mut().unwrap().main_viewport = id.clone()
        }
        let b = &mut self.blocks[space];
        let t = &mut b.body;
        // AutoCAD reserves viewport 1 for the sheet and requires it on layer 0.
        let layer = if idx == 1 { "0" } else { "AP-VPORT" };
        t.begin("VIEWPORT", &id, &b.id, layer, true);
        t.subclass("AcDbViewport");
        t.xyz(10, center);
        t.tag(40, size.0);
        t.tag(41, size.1);
        t.tag(68, idx);
        t.tag(69, idx);
        t.pt(12, model);
        t.pt(13, O);
        t.pt(14, P(10., 10.));
        t.pt(15, P(10., 10.));
        t.normal(16);
        t.xyz(17, O);
        t.tag(42, 50.);
        t.tag(45, size.1 * scale);
        t.tag(50, 0.);
        t.tag(51, 0.);
        t.tag(72, 100);
        t.tag(90, if idx == 1 { 557088 } else { 16384 });
        t.tag(281, 0);
        t.xyz(110, O);
        t.xyz(111, X);
        t.xyz(112, Y)
    }
    fn emit(
        &mut self,
        block: usize,
        paper: bool,
        layer: &str,
        e: &Entity,
        info: Option<(&str, &Item)>,
    ) {
        if self.monochrome && matches!(e, Fill(_, color) if !solid_ink(*color)) {
            return;
        }
        let owner = self.blocks[block].id.clone();
        let handle = self.handles.next();
        let mut t = Tags::default();
        let ty = match e {
            Line(..) => "LINE",
            Poly(..) => "LWPOLYLINE",
            Circle(..) => "CIRCLE",
            Arc(..) => "ARC",
            Fill(..) | Hatch(..) => "HATCH",
            Text(..) => "TEXT",
            Dimension { .. } => "DIMENSION",
            Library(..) | Symbol { .. } | Mark(..) => "INSERT",
        };
        t.begin(ty, &handle, &owner, layer, paper);
        if info.is_some_and(|(_, item)| item.role == "level_tip") {
            t.tag(370, 50);
        }
        if self.override_color != 256 {
            if !self.monochrome {
                t.tag(62, self.override_color);
            }
            if self.override_color == 6 {
                t.tag(6, "CS_AXIS");
                t.tag(370, 13)
            }
        }
        let mut tail = Tags::default();
        match e {
            Line(a, b) => {
                t.subclass("AcDbLine");
                t.xyz(10, *a);
                t.xyz(11, *b)
            }
            Poly(r, closed) => t.ring(r, *closed),
            Circle(p, r) => {
                t.subclass("AcDbCircle");
                t.xyz(10, *p);
                t.tag(40, r)
            }
            Arc(p, r, a, b) => {
                t.subclass("AcDbCircle");
                t.xyz(10, *p);
                t.tag(40, r);
                t.subclass("AcDbArc");
                t.tag(50, a.rem_euclid(360.));
                t.tag(51, b.rem_euclid(360.))
            }
            Fill(v, color) => {
                if !self.monochrome {
                    t.tag(420, color);
                }
                t.hatch(&vec![v.clone()], 0.)
            }
            Hatch(r, pitch) => t.hatch(r, *pitch),
            Text(p, s, h, a) => {
                let font = if matches!(layer, "AP-STAMP-DATA" | "AP-STAMP-LABEL") {
                    &STAMP
                } else {
                    &DRAWING
                };
                t.label(*p, s, *h, *a, Label::Plain, font)
            }
            Dimension {
                a,
                b,
                base,
                height,
                vertical,
            } => {
                self.dim_count += 1;
                let name = format!("*D{}", self.dim_count);
                let idx = self.block(name.clone(), "0".into());
                let mut text = O;
                for child in e.expand_localized(self.style.language) {
                    if let Text(p, ..) = &child {
                        text = *p
                    }
                    self.emit(idx, false, "0", &child, None);
                }
                let k = self
                    .heights
                    .iter()
                    .position(|v| v == height)
                    .unwrap_or_else(|| {
                        self.heights.push(*height);
                        self.heights.len() - 1
                    });
                let point = if *vertical {
                    P(base.0, b.1)
                } else {
                    P(b.0, base.1)
                };
                t.subclass("AcDbDimension");
                t.tag(280, 0);
                t.tag(2, name);
                t.tag(3, format!("AP_DIM{k}"));
                t.xyz(10, point);
                t.xyz(11, text);
                t.tag(70, 32);
                t.tag(71, 5);
                t.tag(42, (*b - *a).dot(if *vertical { Y } else { X }).abs());
                t.tag(1, "<>");
                t.subclass("AcDbAlignedDimension");
                t.xyz(13, *a);
                t.xyz(14, *b);
                t.tag(50, if *vertical { 90. } else { 0. });
                t.subclass("AcDbRotatedDimension");
            }
            Library(name, p, angle) => {
                let key = format!("library/{name}");
                if !self.symbols.contains_key(&key) {
                    let idx = self.block(name.clone(), "0".into());
                    self.symbols.insert(key, idx);
                    for (color, part) in &crate::catalog::all()[name] {
                        self.override_color = *color;
                        self.emit(idx, false, "0", part, None);
                    }
                    self.override_color = 256;
                }
                t.subclass("AcDbBlockReference");
                t.tag(2, name);
                t.xyz(10, *p);
                t.tag(50, angle);
            }
            Symbol {
                name,
                p,
                angle,
                parts,
                colors,
                attrs,
                mark,
                text,
                height,
            } => {
                let key = format!(
                    "device/{name}/{height}/{}/{parts:?}/{colors:?}",
                    mark.is_empty()
                );
                let idx = if let Some(&idx) = self.symbols.get(&key) {
                    idx
                } else {
                    let idx = self.block(
                        format!("AP_{}_{}", name, self.symbols.len() + 1),
                        "0".into(),
                    );
                    self.symbols.insert(key, idx);
                    for (n, part) in parts.iter().enumerate() {
                        self.override_color = colors.get(n).copied().unwrap_or(256);
                        self.emit(idx, false, "0", part, None)
                    }
                    self.override_color = 256;
                    let b = &mut self.blocks[idx];
                    b.body
                        .begin("ATTDEF", &self.handles.next(), &b.id, "0", false);
                    if !mark.is_empty() {
                        b.body.label(
                            O,
                            "",
                            *height,
                            0.,
                            Label::Definition("VALUE", self.style.language),
                            &DRAWING,
                        )
                    } else {
                        b.body.hidden(O, "PART", name, true)
                    }
                    for (tag, value) in attrs {
                        b.body
                            .begin("ATTDEF", &self.handles.next(), &b.id, "0", false);
                        b.body.hidden(O, tag, value, true)
                    }
                    idx
                };
                t.subclass("AcDbBlockReference");
                t.tag(66, 1);
                t.tag(2, &self.blocks[idx].name);
                t.xyz(10, *p);
                t.tag(50, angle);
                tail.begin("ATTRIB", &self.handles.next(), &handle, layer, paper);
                if !mark.is_empty() {
                    tail.label(
                        *text,
                        mark,
                        *height,
                        0.,
                        Label::Attribute("VALUE"),
                        &DRAWING,
                    )
                } else {
                    tail.hidden(*p, "PART", name, false)
                }
                for (tag, value) in attrs {
                    tail.begin("ATTRIB", &self.handles.next(), &handle, layer, paper);
                    tail.hidden(*p, tag, value, false)
                }
                tail.begin("SEQEND", &self.handles.next(), &handle, layer, paper);
            }
            Mark(p, s, h, kind) => {
                let key = format!("{kind}/{h}");
                let idx = if let Some(&idx) = self.symbols.get(&key) {
                    idx
                } else {
                    let idx = self.block(
                        format!("AP_{}_{}", kind.to_uppercase(), self.symbols.len() + 1),
                        "0".into(),
                    );
                    self.symbols.insert(key, idx);
                    if matches!(kind.as_str(), "section" | "axis") {
                        self.emit(idx, false, "0", &Circle(O, h * 1.65), None)
                    }
                    let b = &mut self.blocks[idx];
                    b.body
                        .begin("ATTDEF", &self.handles.next(), &b.id, "0", false);
                    b.body.label(
                        O,
                        "",
                        *h,
                        0.,
                        Label::Definition("VALUE", self.style.language),
                        &DRAWING,
                    );
                    idx
                };
                t.subclass("AcDbBlockReference");
                t.tag(66, 1);
                t.tag(2, &self.blocks[idx].name);
                t.xyz(10, *p);
                tail.begin("ATTRIB", &self.handles.next(), &handle, layer, paper);
                tail.label(*p, s, *h, 0., Label::Attribute("VALUE"), &DRAWING);
                tail.begin("SEQEND", &self.handles.next(), &handle, layer, paper);
            }
        }
        if let Some((view, item)) = info {
            t.source(view, item)
        }
        let body = &mut self.blocks[block].body.0;
        body.push_str(&t.0);
        body.push_str(&tail.0)
    }
    // Store frames and title blocks as real paper-space inserts. The definition
    // contains the grid and named ATTDEFs. Only instance ATTRIBs hold project data.
    fn paper_group(&mut self, space: usize, page: &Page, stamp: bool) {
        let prefix = if stamp { "stamp_" } else { "frame_" };
        let group: Vec<_> = page
            .paper
            .items
            .iter()
            .filter(|i| i.role.starts_with(prefix))
            .collect();
        if group.is_empty() {
            return;
        }
        let mut bb = Bounds::default();
        for i in &group {
            if i.role.ends_with("_grid") {
                let bounds = i.entity.bounds();
                bb.add(bounds.lo);
                bb.add(bounds.hi);
            }
        }
        let base = if stamp { bb.lo } else { O };
        let name = if stamp {
            format!("AP_STAMP_F{}", page.form.unwrap())
        } else {
            "AP_FRAME".to_owned()
        };
        let mut signature = name.clone();
        let angle = |tag: &str| {
            if !stamp
                && page.form == Some(3)
                && page.size != P(297., 210.)
                && (matches!(tag, "INVENTORY" | "ARCHIVE_DATE" | "REPLACES")
                    || tag.starts_with("AGREE_"))
            {
                90.
            } else {
                0.
            }
        };
        let mut parts = vec![];
        let mut attributes = vec![];
        for item in &group {
            let layer = self.style.layers[&item.layer].name.clone();
            let e = item.entity.map(1., -base);
            if let Mark(at, value, h, tag) = e {
                // The insertion text height may be fitted to an individual long value.
                write!(signature, "/{tag}:{at:?}:{}", angle(&tag)).unwrap();
                attributes.push((at, value, h, tag, layer));
            } else {
                write!(signature, "/{layer}:{e:?}").unwrap();
                parts.push((layer, e));
            }
        }
        let idx = if let Some(&idx) = self.symbols.get(&signature) {
            idx
        } else {
            let idx = self.block(format!("{name}_{}", self.symbols.len() + 1), "0".to_owned());
            self.symbols.insert(signature, idx);
            for (layer, entity) in parts {
                self.emit(idx, false, &layer, &entity, None)
            }
            let b = &mut self.blocks[idx];
            for (at, _, h, tag, layer) in &attributes {
                b.body
                    .begin("ATTDEF", &self.handles.next(), &b.id, layer, false);
                b.body.label(
                    *at,
                    "",
                    *h,
                    angle(tag),
                    Label::Definition(tag, self.style.language),
                    &STAMP,
                );
            }
            idx
        };
        let block_name = self.blocks[idx].name.clone();
        let handle = self.handles.next();
        let layer = &self.style.layers[&group[0].layer].name;
        let b = &mut self.blocks[space];
        let t = &mut b.body;
        t.begin("INSERT", &handle, &b.id, layer, true);
        t.subclass("AcDbBlockReference");
        if !attributes.is_empty() {
            t.tag(66, 1)
        }
        t.tag(2, block_name);
        t.xyz(10, base);
        t.source(&page.id, group[0]);
        if !attributes.is_empty() {
            for (at, value, h, tag, attr_layer) in attributes {
                t.begin("ATTRIB", &self.handles.next(), &handle, &attr_layer, true);
                t.label(
                    base + at,
                    &value,
                    h,
                    angle(&tag),
                    Label::Attribute(&tag),
                    &STAMP,
                );
            }
            t.begin("SEQEND", &self.handles.next(), &handle, layer, true)
        }
    }
    fn page(&mut self, space: usize, page: &Page) {
        let s = self.spaces.last_mut().unwrap();
        s.size = page.size;
        s.templates = page.form.is_some();
        if page.form.is_none() {
            self.drawing(space, &page.paper, true, O);
            return;
        }
        self.paper_group(space, page, false);
        self.paper_group(space, page, true);
        for item in &page.paper.items {
            if !item.role.starts_with("frame_") && !item.role.starts_with("stamp_") {
                self.emit(
                    space,
                    true,
                    &self.style.layers[&item.layer].name,
                    &item.entity,
                    Some((&page.id, item)),
                );
            }
        }
    }
    fn drawing(&mut self, space: usize, d: &Drawing, paper: bool, offset: P) {
        if !paper {
            self.bbox.add(d.bounds.lo + offset);
            self.bbox.add(d.bounds.hi + offset)
        }
        for item in &d.items {
            self.emit(
                space,
                paper,
                &self.style.layers[&item.layer].name,
                &item.entity.map(1., offset),
                Some((&d.id, item)),
            )
        }
    }

    fn tables(&mut self, t: &mut Tags) {
        t.section("TABLES");
        t.table("VPORT", "8", 1);
        t.record(
            "VPORT",
            "AcDbViewportTableRecord",
            "*Active",
            &self.handles.next(),
            "8",
        );
        t.tag(70, 0);
        t.pt(10, O);
        t.pt(11, P(1., 1.));
        t.pt(12, self.bbox.center());
        t.normal(16);
        t.xyz(17, O);
        let size = self.bbox.size();
        t.tag(40, 1.12 * size.1.max(size.0 / 1.6));
        t.tag(41, 1.6);
        t.tag(42, 50.);
        t.tag(72, 100);
        t.end_table();
        t.table("LTYPE", "2", 6);
        for (name, pat) in [
            ("ByBlock", vec![]),
            ("ByLayer", vec![]),
            // Continuous must be the first ordinary entry in the DWG linetype table.
            ("Continuous", vec![]),
            ("CS_AXIS", vec![56., -12., 12., -12.]),
            ("DASHED", vec![150., -75.]),
            ("CENTER", vec![350., -70., 65., -70.]),
        ] {
            t.record(
                "LTYPE",
                "AcDbLinetypeTableRecord",
                name,
                &self.handles.next(),
                "2",
            );
            t.tag(70, 0);
            t.tag(3, name);
            t.tag(72, 65);
            t.tag(73, pat.len());
            t.tag(40, pat.iter().copied().map(f64::abs).sum::<f64>());
            for dash in pat {
                t.tag(49, dash);
                t.tag(74, 0)
            }
        }
        t.end_table();
        t.table("LAYER", "1", self.style.layers.len() + 2);
        let mut layer = |name: &str, width: f64, line: &str, ink: u32, plot: bool| {
            t.record(
                "LAYER",
                "AcDbLayerTableRecord",
                name,
                &self.handles.next(),
                "1",
            );
            t.tag(70, 0);
            t.tag(62, 7);
            if ink != 0 {
                t.tag(420, ink)
            }
            t.tag(6, line);
            t.tag(290, plot as u8);
            let weight = [
                0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120,
                140, 158, 200, 211,
            ]
            .into_iter()
            .min_by_key(|x| ((*x as f64 - width * 100.).abs() * 1000.) as i64)
            .unwrap();
            t.tag(370, weight);
            t.tag(390, "F")
        };
        layer("0", 0.25, "Continuous", 0, true);
        layer("AP-VPORT", 0.13, "Continuous", 0, false);
        for l in self.style.layers.values() {
            layer(&l.name, l.width, &l.line, l.rgb(), true)
        }
        t.end_table();
        let mut styles = vec![("10", "Standard", None), ("11", "AP", None)];
        for font in [&DRAWING, &STAMP] {
            if font.available() {
                styles.push((font.id, font.name, Some(font)));
            }
        }
        t.table("STYLE", "5", styles.len());
        for (id, name, font) in styles {
            t.record("STYLE", "AcDbTextStyleTableRecord", name, id, "5");
            t.tag(70, 0);
            t.tag(40, 0.);
            t.tag(41, 1.);
            t.tag(50, 0.);
            t.tag(71, 0);
            t.tag(42, 2.5);
            t.tag(3, font.map_or("arial.ttf", |f| f.file));
            t.tag(4, "");
            if let Some(f) = font {
                // AutoCAD uses the ACAD extension for TrueType family and face.
                t.tag(1001, "ACAD");
                t.tag(1000, f.family);
                t.tag(1071, 34 | ((f.italic as u32) << 24));
            }
        }
        t.end_table();
        for (name, id) in [("VIEW", "7"), ("UCS", "6")] {
            t.table(name, id, 0);
            t.end_table()
        }
        t.table("APPID", "3", 2);
        for name in ["ACAD", "CADBEREIT"] {
            t.record(
                "APPID",
                "AcDbRegAppTableRecord",
                name,
                &self.handles.next(),
                "3",
            );
            t.tag(70, 0)
        }
        t.end_table();
        t.table("DIMSTYLE", "4", self.heights.len() + 1);
        for (i, &height) in self.heights.iter().chain([2.5].iter()).enumerate() {
            let name = if i == self.heights.len() {
                "Standard".into()
            } else {
                format!("AP_DIM{i}")
            };
            t.record(
                "DIMSTYLE",
                "AcDbDimStyleTableRecord",
                &name,
                &self.handles.next(),
                "4",
            );
            t.tag(70, 0);
            t.tag(40, 1.);
            t.tag(41, height);
            t.tag(42, height * 0.27);
            t.tag(44, height * 0.54);
            t.tag(140, height);
            t.tag(142, height * 0.65);
            t.tag(144, 1.);
            t.tag(147, height * 0.54);
            t.tag(77, 1);
            t.tag(78, 8);
            t.tag(271, 2);
            t.tag(277, 2);
            t.tag(
                278,
                match self.style.language {
                    Language::Ru => 44,
                    Language::En => 46,
                },
            );
            t.tag(
                340,
                if DRAWING.available() {
                    DRAWING.id
                } else {
                    "11"
                },
            );
            t.tag(371, -2);
            t.tag(372, -2)
        }
        t.end_table();
        t.table("BLOCK_RECORD", "9", self.blocks.len());
        for b in &self.blocks {
            t.record("BLOCK_RECORD", "AcDbBlockTableRecord", &b.name, &b.id, "9");
            t.tag(340, &b.layout);
            t.tag(70, 4);
            t.tag(280, 1);
            t.tag(281, 0)
        }
        t.end_table();
        t.end();
    }
    fn objects(&self, t: &mut Tags) {
        t.section("OBJECTS");
        t.tag(0, "DICTIONARY");
        t.tag(5, "C");
        t.tag(330, 0);
        t.subclass("AcDbDictionary");
        t.tag(281, 1);
        t.tag(3, "ACAD_LAYOUT");
        t.tag(350, "D");
        t.tag(3, "ACAD_PLOTSTYLENAME");
        t.tag(350, "E");
        t.tag(0, "DICTIONARY");
        t.tag(5, "D");
        t.tag(330, "C");
        t.subclass("AcDbDictionary");
        t.tag(281, 1);
        for s in &self.spaces {
            t.tag(3, &s.layout_name);
            t.tag(350, &self.blocks[s.block].layout)
        }
        t.tag(0, "ACDBDICTIONARYWDFLT");
        t.tag(5, "E");
        t.tag(330, "C");
        t.subclass("AcDbDictionary");
        t.tag(281, 1);
        t.tag(3, "Normal");
        t.tag(350, "F");
        t.subclass("AcDbDictionaryWithDefault");
        t.tag(340, "F");
        t.tag(0, "ACDBPLACEHOLDER");
        t.tag(5, "F");
        t.tag(330, "E");
        for (i, s) in self.spaces.iter().enumerate() {
            let b = &self.blocks[s.block];
            t.tag(0, "LAYOUT");
            t.tag(5, &b.layout);
            t.tag(330, "D");
            t.subclass("AcDbPlotSettings");
            t.tag(1, "");
            let media = match (s.size.0.min(s.size.1), s.size.0.max(s.size.1)) {
                (841., 1189.) => "ISO_full_bleed_A0",
                (594., 841.) => "ISO_full_bleed_A1",
                (420., 594.) => "ISO_full_bleed_A2",
                (297., 420.) => "ISO_full_bleed_A3",
                (210., 297.) => "ISO_full_bleed_A4",
                (148., 210.) => "ISO_full_bleed_A5",
                _ => "CADBereit_custom",
            };
            t.tag(4, format!("{media}_({:.2}_x_{:.2}_MM)", s.size.0, s.size.1));
            t.tag(6, "");
            for k in 40..44 {
                t.tag(k, 0.)
            }
            t.tag(44, s.size.0);
            t.tag(45, s.size.1);
            t.tag(142, 1.);
            t.tag(143, 1.);
            t.tag(70, if i == 0 { 1024 } else { 672 });
            t.tag(72, 1);
            t.tag(73, 0);
            t.tag(74, 5);
            t.tag(75, 16);
            t.tag(147, 1.);
            t.subclass("AcDbLayout");
            t.tag(1, &s.layout_name);
            t.tag(70, 1);
            t.tag(71, i);
            t.pt(10, O);
            t.pt(11, s.size);
            t.xyz(12, O);
            t.xyz(14, if i == 0 { self.bbox.lo } else { O });
            t.xyz(15, if i == 0 { self.bbox.hi } else { s.size });
            t.xyz(13, O);
            t.xyz(16, X);
            t.xyz(17, Y);
            t.tag(76, 1);
            t.tag(330, &b.id);
            if !s.main_viewport.is_empty() {
                t.tag(331, &s.main_viewport)
            }
        }
        t.end()
    }
    fn finish(mut self) -> Vec<u8> {
        let mut t = Tags::default();
        self.tables(&mut t);
        t.section("BLOCKS");
        for (i, b) in self.blocks.iter().enumerate() {
            t.begin("BLOCK", &self.handles.next(), &b.id, "0", false);
            t.subclass("AcDbBlockBegin");
            t.tag(2, &b.name);
            t.tag(
                70,
                if b.name.starts_with("*D") {
                    1
                } else if b.name.starts_with("AP_") {
                    2
                } else {
                    0
                },
            );
            t.xyz(10, O);
            t.tag(3, &b.name);
            t.tag(1, "");
            if i != 0 && i != self.spaces[1].block {
                t.0.push_str(&b.body.0)
            }
            t.begin("ENDBLK", &self.handles.next(), &b.id, "0", false);
            t.subclass("AcDbBlockEnd")
        }
        t.end();
        t.section("ENTITIES");
        for s in self.spaces.iter().take(2) {
            t.0.push_str(&self.blocks[s.block].body.0)
        }
        t.end();
        self.objects(&mut t);
        t.tag(0, "EOF");
        let mut h = Tags::default();
        h.section("HEADER");
        for (key, n, v) in [
            ("$ACADVER", 1, "AC1032"),
            ("$DWGCODEPAGE", 3, "ANSI_1252"),
            ("$INSUNITS", 70, "4"),
            ("$MEASUREMENT", 70, "1"),
            ("$LUNITS", 70, "2"),
            (
                "$TILEMODE",
                70,
                if self.spaces.iter().any(|s| s.templates) {
                    "0"
                } else {
                    "1"
                },
            ),
            ("$LWDISPLAY", 290, "1"),
            ("$PSLTSCALE", 70, "0"),
            (
                "$TEXTSTYLE",
                7,
                if DRAWING.available() {
                    DRAWING.name
                } else {
                    "AP"
                },
            ),
            ("$DIMSTYLE", 2, "Standard"),
        ] {
            h.tag(9, key);
            h.tag(n, v)
        }
        h.tag(9, "$EXTMIN");
        h.xyz(10, self.bbox.lo);
        h.tag(9, "$EXTMAX");
        h.xyz(10, self.bbox.hi);
        h.tag(9, "$HANDSEED");
        h.tag(5, self.handles.next());
        h.end();
        h.section("CLASSES");
        h.end();
        h.0.push_str(&t.0);
        h.0.replace('\n', "\r\n").into_bytes()
    }
}
pub fn export(book: &Book, style: &Style, view: Option<&str>) -> Result<Vec<u8>> {
    if book.drawings.is_empty() && book.pages.is_empty() {
        return err("VIEW_REQUIRED", "Нет видов");
    }
    let mut w = Writer {
        override_color: 256,
        monochrome: style.monochrome(),
        style,
        handles: Handles(256),
        blocks: vec![],
        symbols: BTreeMap::new(),
        dim_count: 0,
        heights: vec![],
        spaces: vec![],
        bbox: Bounds::default(),
    };
    let model = w.space("Model");
    if let Some(id) = view
        && let Some(d) = book.drawings.get(id)
    {
        w.drawing(model, d, false, O);
        w.space("Layout1");
        return Ok(w.finish());
    }
    if let Some(id) = view
        && !book.pages.contains_key(id)
    {
        return err("UNKNOWN_VIEW", id);
    }
    for d in book.drawings.values() {
        if view.is_none_or(|id| book.pages[id].ports.iter().any(|p| p.id == d.id)) {
            w.drawing(model, d, false, d.offset)
        }
    }
    if w.bbox.lo.0 > w.bbox.hi.0 {
        w.bbox = Bounds {
            lo: O,
            hi: P(420., 297.),
        };
    }
    for p in book
        .page_order
        .iter()
        .map(|id| &book.pages[id])
        .filter(|p| view.is_none_or(|id| p.id == id))
    {
        let block = w.space(&p.id);
        w.viewport(block, 1, p.size * 0.5, p.size * 1.1, p.size * 0.5, 1.);
        for (i, v) in p.ports.iter().enumerate() {
            w.viewport(block, i + 2, v.center, v.size, v.model_center, v.scale)
        }
        w.page(block, p);
    }
    if w.spaces.len() == 1 {
        w.space("Layout1");
    }
    Ok(w.finish())
}
