//! Display lists and measured quantities for external drawings. The display
//! list keeps INSERT references compact, including the original block base.
use super::*;
use std::f64::consts::{PI, TAU};

fn xy(g: Tags<'_>, k: i32) -> Option<[f64; 2]> {
    Some([number(g, k)?, number(g, k + 10)?])
}
pub(super) fn closed(g: Tags<'_>) -> bool {
    number(g, 70).unwrap_or(0.) as u32 & 1 != 0
}
pub(super) fn planar(g: Tags<'_>) -> bool {
    number(g, 210).unwrap_or(0.) == 0.
        && number(g, 220).unwrap_or(0.) == 0.
        // AutoCAD normalizes extrusion on save, sometimes one ULP below 1.
        && (number(g, 230).unwrap_or(1.).abs() - 1.).abs() <= 4. * f64::EPSILON
}
// Transfer only native, planar X/Y dimensions whose measured value can be
// reconstructed from the extension origins. Never infer it from graphics in *D.
fn sketch_dimension(g: Tags<'_>) -> Option<Value> {
    let optional = |k, default| {
        if get(g, k).is_none() {
            Some(default)
        } else {
            number(g, k)
        }
    };
    if !matches!(get(g, 1).unwrap_or(""), "" | "<>")
        || !planar(g)
        || optional(230, 1.)? != 1.
        || optional(33, 0.)? != optional(34, 0.)?
        || optional(52, 0.)? != 0.
    {
        return None;
    }
    let a = xy(g, 13)?;
    let b = xy(g, 14)?;
    let base = xy(g, 10)?;
    let axis = match get(g, 70)?.parse::<u16>().ok()? & 15 {
        0 => {
            let angle = optional(50, 0.)?.rem_euclid(180.);
            if angle.min(180. - angle) < 1e-8 {
                0
            } else if (angle - 90.).abs() < 1e-8 {
                1
            } else {
                return None;
            }
        }
        1 if a[1] == b[1] => 0,
        1 if a[0] == b[0] => 1,
        _ => return None,
    };
    let length = (a[axis] - b[axis]).abs();
    let actual = super::super::linear_measurement(g)?;
    if length <= 0. || !length.is_finite() || (actual - length).abs() > 1e-8 * length.max(1.) {
        return None;
    }
    Some(json!({"axis":if axis==0 {"x"} else {"y"},"a":a,"b":b,"base":base}))
}
// Approximate the original alignment in the target font. Mirrored, fitted,
// oblique, field-driven and non-planar labels need a richer text model.
fn sketch_text_width(g: Tags<'_>) -> Option<f64> {
    let text = get(g, 1)?;
    let h = number(g, 40)?;
    if !planar(g)
        || number(g, 230).unwrap_or(1.) != 1.
        || number(g, 71).unwrap_or(0.) != 0.
        || number(g, 51).unwrap_or(0.) != 0.
        || number(g, 72).unwrap_or(0.) > 2.
        || h <= 0.
        || text.len() > 512
        || text.trim() != text
        || text.contains("%%")
        || text.contains("%<")
        || text.contains("\\U+")
    {
        return None;
    }
    let width = crate::drawing::width(text, h);
    width.is_finite().then_some(width)
}
fn vertex(g: Tags<'_>) -> Option<[f64; 3]> {
    let b = if get(g, 42).is_some() {
        number(g, 42)?
    } else {
        0.
    };
    Some([number(g, 10)?, number(g, 20)?, b])
}
pub(super) fn vertices(row: &Row<'_>) -> Option<Vec<[f64; 3]>> {
    let g = row.tags;
    let pts = if row.kind == "LWPOLYLINE" {
        let v = g
            .chunk_by(|_, b| b.0 != 10)
            .skip(1)
            .map(vertex)
            .collect::<Option<Vec<_>>>()?;
        if number(g, 90).is_some_and(|count| count != v.len() as f64) {
            return None;
        }
        v
    } else {
        if (number(g, 70).unwrap_or(0.) as u32) & (2 | 4 | 8 | 16 | 64) != 0 {
            return None;
        }
        row.full
            .chunk_by(|_, b| b.0 != 0)
            .filter(|r| r[0] == (0, "VERTEX"))
            .map(vertex)
            .collect::<Option<Vec<_>>>()?
    };
    (pts.len() >= 2).then_some(pts)
}
pub(super) fn arc_angles(g: Tags<'_>) -> Option<(f64, f64)> {
    let a = number(g, 50)?;
    let b = number(g, 51)?;
    let span = (b - a).rem_euclid(360.);
    Some((a, if span == 0. && a != b { 360. } else { span }))
}
/// Length and, for closed curves, unsigned algebraic area in drawing units.
/// Exact circular segments, including negative polyline bulges.
pub(super) fn metrics(row: &Row<'_>) -> (Option<f64>, Option<f64>) {
    let g = row.tags;
    let calc = || -> Option<(f64, Option<f64>)> {
        if row.kind == "LINE" {
            let [x, y] = xy(g, 10)?;
            let [a, b] = xy(g, 11)?;
            return Some((libm::hypot(a - x, b - y), None));
        }
        if !planar(g) {
            return None;
        }
        match row.kind {
            "CIRCLE" | "ARC" => {
                let r = number(g, 40).filter(|n| *n > 0.)?;
                if row.kind == "CIRCLE" {
                    Some((TAU * r, Some(PI * r * r)))
                } else {
                    Some((arc_angles(g)?.1.to_radians() * r, None))
                }
            }
            "LWPOLYLINE" | "POLYLINE" => {
                let mut pts = vertices(row)?;
                let [x0, y0, _] = pts[0];
                if closed(g) {
                    pts.push(pts[0]);
                }
                let mut length = 0.;
                let mut area = 0.;
                for edge in pts.windows(2) {
                    let [x, y, b] = edge[0];
                    let [u, v, _] = edge[1];
                    let d = libm::hypot(u - x, v - y);
                    area += ((x - x0) * (v - y0) - (u - x0) * (y - y0)) * 0.5;
                    if b == 0. {
                        length += d;
                    } else {
                        let theta = 4. * libm::atan(b);
                        length += d * (theta * 0.25 / b) * (1. + b * b);
                        if b.abs() < 1e-4 {
                            area += d * d * b * (1. / 3. + b * b / 15.);
                        } else {
                            let radius = d * (1. + b * b) / (4. * b);
                            area += 0.5 * radius * radius * (theta - libm::sin(theta));
                        }
                    }
                }
                Some((length, closed(g).then_some(area.abs())))
            }
            _ => None,
        }
    };
    match calc() {
        Some((n, a)) if n.is_finite() => (Some(n), a.filter(|v| v.is_finite())),
        _ => (None, None),
    }
}
pub(super) fn length(row: &Row<'_>) -> Option<f64> {
    metrics(row).0
}

// A hatch may have seed points (10/20) after its boundary paths. Reading
// through those would silently change both the shape and the drawing extents.
fn hatch(g: Tags<'_>) -> Option<Value> {
    let start = g.iter().position(|p| p.0 == 91)?;
    let end = g[start..].iter().position(|p| p.0 == 75)? + start;
    let mut paths = Vec::new();
    for path in g[start..end].chunk_by(|_, b| b.0 != 92).skip(1) {
        let flags = number(path, 92)? as u32;
        if flags & 2 == 0 || number(path, 73)? != 1. {
            return None;
        }
        let v = path
            .chunk_by(|_, b| b.0 != 10)
            .skip(1)
            .map(vertex)
            .collect::<Option<Vec<_>>>()?;
        if v.len() < 2 || number(path, 93)? != v.len() as f64 {
            return None;
        }
        paths.push(v);
    }
    if paths.is_empty()
        || number(g, 91)? != paths.len() as f64
        || number(g, 75)? != 0.
        || number(g, 450) == Some(1.)
    {
        return None;
    }
    // Solid fills and undashed parallel families (including ANSI31).
    let mut lines = Vec::new();
    if number(g, 70)? == 0. {
        for line in g[end..].chunk_by(|_, b| b.0 != 53).skip(1) {
            if number(line, 79)? != 0. || lines.len() == 8 {
                return None;
            }
            lines.push([
                number(line, 53)?,
                number(line, 43)?,
                number(line, 44)?,
                number(line, 45)?,
                number(line, 46)?,
            ]);
        }
        if lines.is_empty() || number(g, 78)? != lines.len() as f64 {
            return None;
        }
    }
    Some(json!(["H", paths, lines]))
}
fn viewport(g: Tags<'_>) -> Option<Value> {
    let flags = number(g, 90).unwrap_or(0.) as u32;
    if number(g, 69) == Some(1.) || number(g, 68) == Some(0.) || flags & 0x20000 != 0 {
        return Some(json!(["Z"]));
    }
    if flags & 0x10007 != 0
        || get(g, 340).is_some()
        || number(g, 16).unwrap_or(0.) != 0.
        || number(g, 26).unwrap_or(0.) != 0.
        || number(g, 36).unwrap_or(1.) <= 0.
    {
        return None;
    }
    let width = number(g, 40).filter(|v| *v > 0.)?;
    let height = number(g, 41).filter(|v| *v > 0.)?;
    let view_height = number(g, 45).filter(|v| *v > 0.)?;
    let zoom = height / view_height;
    if !zoom.is_finite() || !(1e-10..=1e10).contains(&zoom) {
        return None;
    }
    let frozen = g
        .iter()
        .filter_map(|(k, id)| (*k == 331).then_some(*id))
        .collect::<Vec<_>>();
    Some(json!([
        "W",
        xy(g, 10)?,
        width,
        height,
        xy(g, 12)?,
        zoom,
        xy(g, 17).unwrap_or_default(),
        number(g, 51).unwrap_or(0.),
        frozen
    ]))
}
fn paper_settings<'a>(g: Tags<'a>) -> Option<(&'a str, i32, Tags<'a>)> {
    let i = g.iter().position(|p| *p == (100, "AcDbLayout"))?;
    let name = get(&g[i..], 1)?;
    let settings = &g[..i];
    if name.eq_ignore_ascii_case("Model") {
        return None;
    }
    let code = match number(settings, 72)? {
        0. => 1,
        1. => 4,
        _ => return None,
    };
    Some((name, code, settings))
}
pub(super) fn paper_units(doc: &Document<'_>) -> Map<String, i32> {
    doc.pairs
        .chunk_by(|_, b| b.0 != 0)
        .filter(|g| g[0] == (0, "LAYOUT"))
        .filter_map(paper_settings)
        .map(|(name, code, _)| (name.to_lowercase(), code))
        .collect()
}
fn paper(g: Tags<'_>) -> Option<Value> {
    let (name, code, settings) = paper_settings(g)?;
    let [mut w, mut h] = [number(settings, 44)?, number(settings, 45)?];
    if !(1.0..=100_000.).contains(&w) || !(1.0..=100_000.).contains(&h) {
        return None;
    }
    if matches!(number(settings, 73).unwrap_or(0.) as i32, 1 | 3) {
        std::mem::swap(&mut w, &mut h);
    }
    let factor = if code == 1 { 25.4 } else { 1. };
    Some(json!({"name":name,"handle":get(g,5),"units":code,"width":w/factor,"height":h/factor}))
}
fn shape(row: &Row<'_>) -> Option<Value> {
    let g = row.tags;
    let n = |k| number(g, k);
    let at = |k| xy(g, k);
    let p = || at(10);
    if !planar(g) && !matches!(row.kind, "LINE" | "POINT") {
        return None;
    }
    Some(match row.kind {
        "LINE" => json!(["L", p()?, at(11)?]),
        "HATCH" => hatch(g)?,
        "VIEWPORT" => viewport(g)?,
        "LEADER" if n(72).unwrap_or(0.) == 0. => {
            let points = g
                .chunk_by(|_, b| b.0 != 10)
                .skip(1)
                .map(|pair| xy(pair, 10))
                .collect::<Option<Vec<_>>>()?;
            if points.len() < 2 || n(76).is_some_and(|count| count != points.len() as f64) {
                return None;
            }
            json!(["V", points, false])
        }
        "POINT" => json!(["P", p()?]),
        "CIRCLE" => json!(["C", p()?, n(40).filter(|r| *r > 0.)?]),
        "ARC" => {
            let (a, span) = arc_angles(g)?;
            json!(["A", p()?, n(40).filter(|r| *r > 0.)?, a, span])
        }
        "ELLIPSE" => json!([
            "E",
            p()?,
            at(11)?,
            n(40)?,
            n(41).unwrap_or(0.),
            n(42).unwrap_or(TAU)
        ]),
        "LWPOLYLINE" | "POLYLINE" => json!(["V", vertices(row)?, closed(g)]),
        "SOLID" | "TRACE" => json!(["S", p()?, at(11)?, at(13).or_else(|| at(12))?, at(12)?]),
        "3DFACE" => json!(["F", p()?, at(11)?, at(12)?, at(13).or_else(|| at(12))?]),
        "TEXT" | "ATTRIB" | "MTEXT" | "ATTDEF" => {
            if matches!(row.kind, "ATTRIB" | "ATTDEF") && n(70).unwrap_or(0.) as u32 & 1 != 0 {
                return None;
            }
            let mtext = row.kind == "MTEXT";
            let attach = n(71).unwrap_or(1.) as i32;
            let horizontal = if mtext {
                (attach - 1) % 3
            } else {
                n(72).unwrap_or(0.) as i32
            };
            let vertical = if mtext {
                3 - (attach - 1) / 3
            } else {
                n(if row.kind == "TEXT" { 73 } else { 74 }).unwrap_or(0.) as i32
            };
            let pos = if !mtext && (horizontal != 0 || vertical != 0) {
                at(11).or_else(p)?
            } else {
                p()?
            };
            let text = if mtext { row.text.as_str() } else { get(g, 1)? };
            let a = if mtext && n(11).is_some() {
                libm::atan2(n(21)?, n(11)?).to_degrees()
            } else {
                n(50).unwrap_or(0.)
            };
            json!([
                "T",
                pos,
                n(40).filter(|h| *h > 0.)?,
                a,
                text,
                horizontal,
                vertical
            ])
        }
        "INSERT" => {
            if n(70).unwrap_or(1.) != 1. || n(71).unwrap_or(1.) != 1. {
                return None;
            }
            json!([
                "I",
                get(g, 2)?,
                p()?,
                n(41).unwrap_or(1.),
                n(42).unwrap_or(1.),
                n(50).unwrap_or(0.)
            ])
        }
        "DIMENSION" => json!(["I", get(g, 2)?, [0., 0.], 1., 1., 0.]),
        _ => return None,
    })
}

pub(in crate::selection) fn geometry(row: &Row<'_>, value: &mut Value, full: bool) {
    let (len, area) = metrics(row);
    if let Some(len) = len {
        value["length_xy"] = json!(len);
    }
    if let Some(area) = area {
        value["area_xy"] = json!(area);
    }
    if full {
        value["shape"] = shape(row).unwrap_or(Value::Null);
        if value.get("handle").is_some() && row.tags.iter().filter(|(k, _)| *k == 8).count() != 1 {
            value["implicit_layer"] = json!(true);
        }
        if value.get("handle").is_some()
            && !value["shape"].is_null()
            && let Some(p) = crate::selection::revise::move_anchor(row)
        {
            value["move_anchor"] = json!(p);
        }
        let g = row.tags;
        // The editor displays XY. Keep the hidden geometry for read-back
        // checks and for adapters that require both 3D endpoints.
        if row.kind == "LINE" {
            let z = [
                number(g, 30).unwrap_or_default(),
                number(g, 31).unwrap_or_default(),
            ];
            if z != [0., 0.] {
                value["line_z"] = json!(z);
            }
        }
        if row.kind == "LWPOLYLINE" {
            if let Some(elevation) = number(g, 38).filter(|n| *n != 0.) {
                value["elevation"] = json!(elevation);
            }
            if let Some(width) = number(g, 43).filter(|n| *n != 0.) {
                value["constant_width"] = json!(width);
            }
            let widths = g
                .chunk_by(|_, b| b.0 != 10)
                .skip(1)
                .map(|v| {
                    [
                        number(v, 40).unwrap_or_default(),
                        number(v, 41).unwrap_or_default(),
                    ]
                })
                .collect::<Vec<_>>();
            if widths.iter().any(|w| *w != [0., 0.]) {
                value["vertex_widths"] = json!(widths);
            }
        }
        if matches!(row.kind, "CIRCLE" | "ARC" | "INSERT" | "TEXT")
            && let Some(z) = number(g, 30).filter(|v| *v != 0.)
        {
            value["elevation"] = json!(z);
        }
        if matches!(row.kind, "LINE" | "LWPOLYLINE" | "ARC" | "CIRCLE" | "TEXT")
            && let Some(thickness) = number(g, 39).filter(|n| *n != 0.)
        {
            value["thickness"] = json!(thickness);
        }
        if row.kind == "DIMENSION"
            && let Some(data) = sketch_dimension(g)
        {
            value["linear_dimension"] = data;
        }
        if row.kind == "TEXT"
            && let Some(width) = sketch_text_width(g)
        {
            value["text_width"] = json!(width);
        }
        if let Some(color) = number(g, 62) {
            value["aci"] = json!(color as i32);
        }
        if let Some(rgb) = number(g, 420) {
            value["rgb"] = json!(rgb as u32);
        }
        if let Some(ltype) = get(g, 6) {
            value["line_type"] = json!(ltype);
        }
        if let Some(weight) = number(g, 370).filter(|w| *w >= 0.) {
            value["weight"] = json!(weight);
        }
        if number(g, 60) == Some(1.) {
            value["hidden"] = json!(true);
        }
        if number(g, 230) == Some(-1.) && !matches!(row.kind, "LINE" | "POINT" | "ELLIPSE") {
            value["mirror_x"] = json!(true);
        }
        if row.kind == "INSERT" && !row.attrs.is_empty() {
            let mut labels = Vec::new();
            for (index, att) in row
                .full
                .chunk_by(|_, b| b.0 != 0)
                .filter(|g| g[0] == (0, "ATTRIB"))
                .enumerate()
            {
                let layer = get(att, 8).unwrap_or("0");
                if let Some(item) = value.get_mut("attributes").and_then(|a| a.get_mut(index)) {
                    item["layer"] = json!(layer);
                    item["constant"] = json!(number(att, 70).unwrap_or(0.) as u32 & 2 != 0);
                }
                if let Some(Value::Array(mut label)) = shape(&Row::new(att, row.layout)) {
                    label.push(json!(get(att, 2).unwrap_or("")));
                    label.push(json!(layer));
                    labels.push(Value::Array(label));
                }
            }
            value["labels"] = json!(labels);
        }
    }
}

fn display(row: &Row<'_>, top: bool) -> Value {
    let mut value = if top {
        row.result()
    } else {
        json!({"layer":row.layer,"type":row.kind})
    };
    geometry(row, &mut value, true);
    if matches!(row.kind, "TEXT" | "MTEXT" | "ATTDEF") {
        value["text_style"] = json!(get(row.tags, 7).unwrap_or("Standard"));
    }
    value
}

// Keep only filenames. Never open a font path taken from a drawing.
fn text_styles(tags: Tags<'_>) -> Vec<Value> {
    let basename = |s: &str| s.rsplit(['/', '\\']).next().unwrap_or("").to_string();
    tags.chunk_by(|_, b| b.0 != 0)
        .filter(|g| g[0] == (0, "STYLE"))
        .filter_map(|g| {
            let name = get(g, 2)?;
            if name.is_empty() {
                return None;
            }
            Some(json!({"name":name, "font":basename(get(g,3).unwrap_or("")),
                "bigfont":basename(get(g,4).unwrap_or(""))}))
        })
        .collect()
}

/// JSON for the optional local viewer. Keep file size and expansion bounded.
/// Source paths, xrefs and fonts are never resolved by the viewer.
pub fn build(raw: &str) -> Result<Value> {
    let doc = Document::parse(raw)?;
    let mut layers = Map::new();
    let papers = doc
        .pairs
        .chunk_by(|_, b| b.0 != 0)
        .filter(|g| g[0] == (0, "LAYOUT"))
        .filter_map(paper)
        .collect::<Vec<_>>();
    let mut layouts = doc.layouts.values().copied().collect::<Set<_>>();
    let mut entities = Vec::new();
    let mut blocks = Vec::new();
    let mut bytes = 0;
    let mut size = |value: &Value| -> Result<()> {
        bytes += value.to_string().len();
        if bytes > 32 * 1024 * 1024 {
            return err("LIMIT", "Scene exceeds 32 MiB");
        }
        budget::spend(1)
    };
    for g in doc
        .pairs
        .chunk_by(|_, b| b.0 != 0)
        .filter(|g| g[0] == (0, "LAYER"))
    {
        let Some(name) = get(g, 2) else { continue };
        let index = number(g, 62).unwrap_or(7.);
        let flags = number(g, 70).unwrap_or(0.) as u32;
        layers.insert(
            name,
            json!({"name":name,"handle":get(g,5),"aci":index.abs() as i32,
            "weight":number(g,370).filter(|v|*v>=0.),"plot":number(g,290)!=Some(0.),
            "off":index<0. || flags&1!=0,"locked":flags&(4|16)!=0,
            "rgb":number(g,420).map(|v|v as u32),"line_type":get(g,6)}),
        );
    }
    let local = crate::selection::revise::local_blocks(&doc).unwrap_or_default();
    definitions(&doc, |_, tags| {
        let mut records = tags.chunk_by(|_, b| b.0 != 0).peekable();
        let header = records.next().unwrap();
        let mut offset = header.len();
        let mut items = Vec::new();
        while let Some(g) = records.next() {
            let start = offset;
            offset += g.len();
            if matches!(g[0].1, "ENDBLK" | "VERTEX" | "SEQEND" | "ATTRIB") {
                continue;
            }
            if g[0].1 == "ATTDEF" && (number(g, 70).unwrap_or(0.) as u32) & 2 == 0 {
                continue;
            }
            let mut row = Row::new(g, "");
            if row.kind == "POLYLINE" || row.kind == "INSERT" {
                while let Some(g) =
                    records.next_if(|next| matches!(next[0].1, "VERTEX" | "ATTRIB" | "SEQEND"))
                {
                    offset += g.len();
                    if g[0].1 == "ATTRIB" {
                        row.attrs
                            .push((get(g, 2).unwrap_or(""), get(g, 1).unwrap_or("")));
                    }
                    if g[0].1 == "SEQEND" {
                        break;
                    }
                }
            }
            row.full = &tags[start..offset];
            let item = display(&row, false);
            size(&item)?;
            items.push(item);
        }
        let name = get(header, 2).unwrap_or("");
        let insertable = local.contains(name) && !items.is_empty();
        blocks.push(json!({"name":name,"base":xy(header,10).unwrap_or_default(),"items":items,"insertable":insertable}));
        Ok(())
    })?;
    doc.walk(|row| {
        layouts.insert(row.layout);
        layers
            .entry(row.layer)
            .or_insert_with(|| json!({"name":row.layer,"aci":7,"implicit":true}));
        let item = display(&row, true);
        size(&item)?;
        entities.push(item);
        Ok(())
    })?;
    let groups = groups::read(&doc)?
        .into_iter()
        .map(|g| json!({"name":g.name,"handle":g.id,"members":g.members}))
        .collect::<Vec<_>>();
    let review = audit::check(
        &doc,
        None,
        Page {
            offset: 0,
            limit: 256,
        },
    )?;
    let result = json!({"format":"CADBereit.scene.1","insunits":doc.units,"layouts":layouts,"papers":papers,"paper_units":paper_units(&doc),"review":review,
        "text_styles":text_styles(&doc.pairs),
        "additions":crate::selection::append::capabilities(raw,&doc),
        "layers":layers.into_values().collect::<Vec<_>>(),"blocks":blocks,"entities":entities,"groups":groups});
    if result.to_string().len() > 34 * 1024 * 1024 {
        return err("LIMIT", "Scene metadata exceeds limit");
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_style_inventory_does_not_expose_paths() {
        let tags = [
            (0, "STYLE"),
            (2, "A"),
            (3, r"C:\private\arial.ttf"),
            (4, "dir/extra.shx"),
            (0, "TEXT"),
            (7, "A"),
            (3, "not a font"),
        ];
        assert_eq!(
            text_styles(&tags),
            vec![json!({"name":"A","font":"arial.ttf","bigfont":"extra.shx"})]
        );
    }

    #[test]
    fn transfer_uses_measured_axis_and_extension_origins_only() {
        let tags = [
            (70, "32"),
            (13, "1"),
            (23, "2"),
            (14, "12"),
            (24, "8"),
            (10, "12"),
            (20, "20"),
            (1, "<>"),
        ];
        let data = sketch_dimension(&tags).unwrap();
        assert_eq!(
            data,
            json!({"axis":"x","a":[1.,2.],"b":[12.,8.],"base":[12.,20.]})
        );
        for extra in [
            (50, "33"),
            (52, "12"),
            (42, "999"),
            (33, "1"),
            (230, "-1"),
            (50, "bad"),
        ] {
            let mut invalid = tags.to_vec();
            invalid.push(extra);
            assert!(sketch_dimension(&invalid).is_none());
        }
        let mut rotated = tags.to_vec();
        rotated.extend([(50, "-90"), (42, "6")]);
        assert_eq!(sketch_dimension(&rotated).unwrap()["axis"], "y");
        let mut special = tags;
        special[7] = (1, "25");
        assert!(sketch_dimension(&special).is_none());
        special[7] = (1, " ");
        assert!(sketch_dimension(&special).is_none());
        special[7] = (1, "");
        special[0] = (70, "33");
        assert!(sketch_dimension(&special).is_none());
        special[3] = (14, "1");
        assert_eq!(sketch_dimension(&special).unwrap()["axis"], "y");
        special[0] = (70, "36");
        assert!(sketch_dimension(&special).is_none());
    }

    #[test]
    fn transfer_skips_special_text() {
        let tags = [(1, "A-1"), (40, "5")];
        assert!(sketch_text_width(&tags).unwrap() > 0.);
        for extra in [(71, "2"), (71, "4"), (72, "3"), (51, "10"), (210, "0.1")] {
            let mut invalid = tags.to_vec();
            invalid.push(extra);
            assert!(sketch_text_width(&invalid).is_none());
        }
        assert!(sketch_text_width(&[(1, "%<name>%"), (40, "3.5")]).is_none());
    }
}
