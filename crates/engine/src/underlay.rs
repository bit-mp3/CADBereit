//! Bounded reader for a deliberately small, documented subset of text DXF.
//! Input bytes come from the caller. Never follow xrefs, URLs or fonts.
use crate::{
    Error, Result,
    drawing::*,
    err,
    geom::*,
    lang::*,
    model::Model,
    positive,
    services::{BlockDef, Point3, transformed},
};
use Entity::*;
mod parts;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap as Map;
pub type Assets = Map<String, String>;
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct SourceItem {
    pub handle: String,
    pub color: i16,
    pub layer: String,
    pub kind: String,
    pub entity: Entity,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Underlay {
    pub id: String,
    pub path: String,
    pub scale: f64,
    pub losses: Map<String, usize>,
    pub filtered: usize,
    pub items: Vec<SourceItem>,
}
#[derive(Default)]
pub(crate) struct File {
    block_losses: Map<String, Map<String, usize>>,
    units: i32,
    blocks: Map<String, (P, Vec<SourceItem>)>,
    items: Vec<SourceItem>,
    losses: Map<String, usize>,
    filtered: usize,
}
type Pair<'a> = (i32, &'a str);
fn val<'a>(g: &'a [Pair], k: i32) -> Option<&'a str> {
    g.iter().find(|t| t.0 == k).map(|p| p.1)
}
fn number(t: &str) -> Result<f64> {
    t.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && x.abs() <= 1e8)
        .ok_or_else(|| Error::new("DXF_NUMBER", "Ожидалось конечное число"))
}
fn n(g: &[Pair], k: i32, d: f64) -> Result<f64> {
    val(g, k).map(number).transpose().map(|x| x.unwrap_or(d))
}
fn point(g: &[Pair], i: i32) -> Result<P> {
    Ok(P(n(g, i, 0.)?, n(g, i + 10, 0.)?))
}
fn lost(f: &mut File, block: &str, name: &str) {
    if !block.is_empty() {
        *f.block_losses
            .entry(block.into())
            .or_default()
            .entry(name.into())
            .or_default() += 1;
    }
    *f.losses.entry(name.into()).or_default() += 1
}
fn parse(raw: &str, layers: &[&str]) -> Result<File> {
    if raw.len() > 4 * 1024 * 1024 {
        return err("LIMIT", "Подложка больше 4 МиБ");
    }
    let pairs = dxf_pairs(raw, 250_000)?;
    parse_tags(pairs, layers)
}

pub(crate) fn dxf_pairs(raw: &str, max_pairs: usize) -> Result<Vec<Pair<'_>>> {
    read_pairs(raw, max_pairs, false)
}

// Attribute checks and revision comparisons need literal spaces. Existing
// geometry and asset imports keep their previous trimming behaviour.
pub(crate) fn inspection_pairs(raw: &str, max_pairs: usize) -> Result<Vec<Pair<'_>>> {
    read_pairs(raw, max_pairs, true)
}
fn read_pairs(raw: &str, max_pairs: usize, keep_text: bool) -> Result<Vec<Pair<'_>>> {
    let mut it = raw.trim_start_matches('\u{feff}').lines();
    let mut pairs = vec![];
    let mut text_record = false;
    while let Some(k) = it.next() {
        if k.trim().is_empty() {
            continue;
        }
        let k = k
            .trim()
            .parse::<i32>()
            .map_err(|_| Error::new("DXF_FORMAT", "Ожидался текстовый DXF"))?;
        let v = it
            .next()
            .ok_or_else(|| Error::new("DXF_FORMAT", "Незавершённая пара"))?;
        let v = if keep_text && text_record && matches!(k, 1 | 3) {
            v
        } else {
            v.trim()
        };
        if k == 0 {
            text_record = matches!(v, "TEXT" | "MTEXT" | "ATTRIB" | "ATTDEF" | "DIMENSION");
        }
        if v.len() > 16384 || v.chars().any(|c| c.is_control()) || pairs.len() >= max_pairs {
            return err("LIMIT", "Размер или символы DXF");
        }
        pairs.push((k, v));
    }
    Ok(pairs)
}
fn parse_tags(pairs: Vec<Pair<'_>>, layers: &[&str]) -> Result<File> {
    let mut f = File::default();
    let mut section = "";
    let mut block = "";
    let mut i = 0;
    let mut line: Option<parts::Path> = None;
    let mut pending = parts::Pending::new();
    let mut total = 0usize;
    while i < pairs.len() {
        let start = i;
        i += 1;
        if pairs[start].0 != 0 {
            continue;
        }
        while i < pairs.len() && pairs[i].0 != 0 {
            i += 1
        }
        let kind = pairs[start].1;
        let tags = &pairs[start + 1..i];
        match kind {
            "SECTION" => {
                section = val(tags, 2).unwrap_or("");
                if section == "HEADER" {
                    for v in tags.windows(2) {
                        if v[0] == (9, "$INSUNITS") {
                            f.units = v[1].1.parse().unwrap_or(0)
                        }
                    }
                }
                continue;
            }
            "ENDSEC" => {
                section = "";
                block = "";
                continue;
            }
            "BLOCK" if section == "BLOCKS" => {
                block = val(tags, 2).unwrap_or("");
                if block.is_empty() || block.len() > 240 || f.blocks.contains_key(block) {
                    return err("DXF_FORMAT", "Пустое или повторное имя блока");
                }
                f.blocks
                    .insert(block.to_owned(), (point(tags, 10)?, vec![]));
                continue;
            }
            "ENDBLK" => {
                block = "";
                continue;
            }
            _ => (),
        }
        if !(section == "ENTITIES"
            || (section == "BLOCKS" && !block.is_empty() && !block.starts_with("*Paper_Space")))
        {
            continue;
        }
        if n(tags, 67, 0.)? == 1. {
            continue;
        }
        let mut layer = val(tags, 8).unwrap_or("0").to_string();
        let mut handle = val(tags, 5).unwrap_or("?").to_string();
        if kind.len() > 96 || layer.len() > 200 || handle.len() > 96 || block.len() > 240 {
            return err("DXF_FORMAT", "Длинное имя");
        }
        if block.is_empty()
            && !layers.is_empty()
            && !layers.contains(&layer.as_str())
            && kind != "VERTEX"
            && kind != "SEQEND"
        {
            f.filtered += 1;
            continue;
        }
        let mut name = kind;
        let mut mirrored = false;
        if matches!(
            kind,
            "CIRCLE" | "ARC" | "INSERT" | "LWPOLYLINE" | "TEXT" | "POLYLINE"
        ) {
            let (nx, ny, nz) = (n(tags, 210, 0.)?, n(tags, 220, 0.)?, n(tags, 230, 1.)?);
            // OCS for a negative Z normal has world X negated and world Y
            // unchanged. A tilted plane would make a circle an ellipse.
            mirrored = nz < 0.;
            if nx.abs() > 1e-12
                || ny.abs() > 1e-12
                || (nz.abs() - 1.).abs() > 1e-12
                || (mirrored && kind == "TEXT")
            {
                if kind == "POLYLINE" {
                    line = None;
                }
                lost(&mut f, block, "UNSUPPORTED_OCS");
                continue;
            }
        }
        if matches!(kind, "LWPOLYLINE" | "POLYLINE" | "VERTEX")
            && tags.iter().any(|(code, x)| {
                matches!(code, 40 | 41 | 43) && number(x).is_ok_and(|v| v.abs() > EPS)
            })
        {
            lost(&mut f, block, "POLYLINE_WIDTH");
        }
        if kind == "POLYLINE" && (n(tags, 70, 0.)? as i32) & (2 | 4 | 8 | 16 | 64) != 0 {
            line = None;
            lost(&mut f, block, "COMPLEX_POLYLINE");
            continue;
        }
        if matches!(
            kind,
            "LINE" | "CIRCLE" | "ARC" | "INSERT" | "LWPOLYLINE" | "TEXT" | "POLYLINE"
        ) && (n(tags, 30, 0.)?.abs() > EPS
            || n(tags, 31, 0.)?.abs() > EPS
            || n(tags, 38, 0.)?.abs() > EPS
            || n(tags, 39, 0.)?.abs() > EPS)
        {
            lost(&mut f, block, "Z_PROJECTED");
        }
        let mut color = val(tags, 62)
            .and_then(|v| v.parse::<i16>().ok())
            .filter(|v| (0..=256).contains(v))
            .unwrap_or(256);
        let mut extra = Vec::new().into_iter();
        let e = match kind {
            "LINE" => {
                let (a, b) = (point(tags, 10)?, point(tags, 11)?);
                if (a - b).len() < EPS {
                    lost(&mut f, block, "ZERO_LINE");
                    continue;
                }
                Line(a, b)
            }
            "CIRCLE" => Circle(point(tags, 10)?, positive(n(tags, 40, 0.)?, "radius")?),
            "ARC" => Arc(
                point(tags, 10)?,
                positive(n(tags, 40, 0.)?, "radius")?,
                n(tags, 50, 0.)?,
                n(tags, 51, 0.)?,
            ),
            "TEXT" => {
                let s = val(tags, 1).unwrap_or("");
                if s.len() > 256 {
                    lost(&mut f, block, "LONG_TEXT");
                    continue;
                }
                let h = positive(n(tags, 40, 1.)?, "height")?;
                let a = n(tags, 50, 0.)?;
                let p = if n(tags, 72, 0.)? == 1. {
                    point(tags, 11)?
                } else {
                    point(tags, 10)?
                        + P::polar(a) * (width(s, h) * 0.5)
                        + P::polar(a).left() * (h * 0.5)
                };
                Text(p, s.into(), h, a)
            }
            "POLYLINE" => {
                line = Some(parts::Path {
                    layer,
                    handle,
                    color,
                    closed: (n(tags, 70, 0.)? as i32) & 1 != 0,
                    mirrored,
                    points: vec![],
                });
                continue;
            }
            "VERTEX" => {
                if let Some(path) = &mut line {
                    path.points.push((point(tags, 10)?, n(tags, 42, 0.)?));
                }
                continue;
            }
            "SEQEND" => {
                let Some(path) = line.take() else { continue };
                layer = path.layer;
                handle = path.handle;
                name = "POLYLINE";
                color = path.color;
                mirrored = path.mirrored;
                extra = parts::segments(&mut f, block, path.points, path.closed).into_iter();
                let Some(first) = extra.next() else { continue };
                first
            }
            "LWPOLYLINE" => {
                let mut pts = vec![];
                let mut x = None;
                for (k, v) in tags {
                    match k {
                        10 => x = Some(number(v)?),
                        20 if x.is_some() => pts.push((P(x.take().unwrap(), number(v)?), 0.)),
                        42 => {
                            if let Some((_, b)) = pts.last_mut() {
                                *b = number(v)?
                            }
                        }
                        _ => (),
                    }
                }
                extra = parts::segments(&mut f, block, pts, (n(tags, 70, 0.)? as i32) & 1 != 0)
                    .into_iter();
                let Some(first) = extra.next() else { continue };
                first
            }
            "INSERT" => {
                let key = val(tags, 2).unwrap_or("");
                let sx = n(tags, 41, 1.)?;
                let sy = n(tags, 42, 1.)?;
                if key.is_empty()
                    || key.len() > 240
                    || sx.abs() < 1e-8
                    || sx.abs() > 1000.
                    || (sx.abs() - sy.abs()).abs() > 1e-10 * sx.abs().max(sy.abs())
                    || n(tags, 70, 1.)? != 1.
                    || n(tags, 71, 1.)? != 1.
                {
                    lost(&mut f, block, "COMPLEX_INSERT");
                    continue;
                }
                total += 1;
                if total > 25000 {
                    return err("LIMIT", "Слишком много объектов DXF");
                }
                let slot = if block.is_empty() {
                    f.items.len()
                } else {
                    f.blocks[block].1.len()
                };
                let mut p = point(tags, 10)?;
                let mut a = n(tags, 50, 0.)?;
                if mirrored {
                    p.0 = -p.0;
                    a = -a;
                }
                if sy < 0. {
                    a += 180.;
                }
                pending
                    .entry(block.to_owned())
                    .or_default()
                    .push(parts::Ref {
                        key: key.into(),
                        slot,
                        handle,
                        layer,
                        color,
                        point: p,
                        angle: a,
                        scale: sx.abs(),
                        flip: (sx < 0.) ^ (sy < 0.) ^ mirrored,
                    });
                continue;
            }
            _ => {
                lost(&mut f, block, kind);
                continue;
            }
        };
        for part in std::iter::once(e).chain(extra) {
            total += 1;
            if total > 25000 {
                return err("LIMIT", "Слишком много объектов DXF");
            }
            let item = SourceItem {
                color,
                handle: handle.clone(),
                layer: layer.clone(),
                kind: name.into(),
                entity: if mirrored { parts::mirror(part)? } else { part },
            };
            if block.is_empty() {
                f.items.push(item)
            } else {
                f.blocks.get_mut(block).unwrap().1.push(item)
            }
        }
    }
    if pairs.last() != Some(&(0, "EOF")) {
        return err("DXF_FORMAT", "Нет конца файла DXF");
    }
    parts::expand(&mut f, pending, total)?;
    Ok(f)
}
pub(crate) fn read(
    m: &mut Model,
    d: &Definition,
    c: &Call,
    assets: &Assets,
    libraries: &mut Map<String, File>,
) -> Result<()> {
    let id = d.id.clone();
    if c.op == "cadblock" {
        c.check(1, 1, "name units scale port")?
    } else {
        c.check(1, 1, "layers units scale offset rotation")?
    }
    let path = c.arg(0)?.string()?;
    let data = assets
        .get(path)
        .ok_or_else(|| Error::new("ASSET_REQUIRED", path))?;
    let mut layers = vec![];
    if let Some(list) = c.kw.get("layers") {
        for e in list.list()? {
            layers.push(e.string()?)
        }
    }
    let mut single;
    let f = if c.op == "cadblock" {
        if !libraries.contains_key(path) {
            crate::budget::spend(data.len() / 2 + 1)?;
            libraries.insert(path.to_string(), parse(data, &[])?);
        }
        libraries.get_mut(path).unwrap()
    } else {
        crate::budget::spend(data.len() / 2 + 1)?;
        single = parse(data, &layers)?;
        &mut single
    };
    let scale = c.kw.get("scale").map(|e| m.num(e)).transpose()?;
    let factor = match c.text("units", "auto")?.as_str() {
        "mm" => 1.,
        "cm" => 10.,
        "m" => 1000.,
        "in" => 25.4,
        "ft" => 304.8,
        "auto" => match f.units {
            1 => 25.4,
            2 => 304.8,
            4 => 1.,
            5 => 10.,
            6 => 1000.,
            _ if scale.is_some() => 1.,
            _ => return err("UNIT_UNKNOWN", "Задайте units или scale для подложки"),
        },
        _ => return err("UNIT_UNKNOWN", "mm, cm, m, in или ft"),
    };
    let k = positive(scale.unwrap_or(1.) * factor, "scale")?;
    if k > 100000. {
        return err("SCALE", "Слишком большой множитель DXF");
    }
    if c.op == "cadblock" {
        let name = c.get("name")?.string()?;
        if let Some(losses) = f.block_losses.get(name) {
            m.import_losses.insert(id.clone(), losses.clone());
        }
        let (p, v) = f
            .blocks
            .get(name)
            .ok_or_else(|| Error::new("UNKNOWN_BLOCK", name))?;
        if v.is_empty() || v.len() > 1024 {
            return err("COMPLEX_INSERT", "Ожидалось не более 1024 примитивов");
        }
        let mut bb = Bounds::default();
        let parts = v
            .iter()
            .map(|item| {
                let e = item.entity.map(k, -*p * k);
                let b = e.bounds();
                bb.add(b.lo);
                bb.add(b.hi);
                e
            })
            .collect();
        let port =
            c.kw.get("port")
                .map(|e| m.triple(e))
                .transpose()?
                .unwrap_or(Point3(0., 0., 0.));
        m.services.blocks.insert(
            id.clone(),
            BlockDef {
                id,
                symbol: "external".into(),
                imported: Some(name.into()),
                colors: v.iter().map(|i| i.color).collect(),
                size: Point3(bb.size().0, bb.size().1, 1.),
                port,
                parts,
            },
        );
        return Ok(());
    }
    let offset =
        c.kw.get("offset")
            .map(|e| m.point(e))
            .transpose()?
            .unwrap_or(O);
    let angle =
        c.kw.get("rotation")
            .map(|e| m.num(e))
            .transpose()?
            .unwrap_or(0.);
    let mut items = std::mem::take(&mut f.items);
    for item in &mut items {
        let e = item.entity.map(k, O);
        item.entity = if let Symbol {
            name,
            p,
            angle: a,
            parts,
            colors,
            attrs,
            mark,
            text: _,
            height,
        } = e
        {
            let p = offset + P::polar(angle) * p.0 + P::polar(angle).left() * p.1;
            Symbol {
                name,
                p,
                angle: a + angle,
                parts,
                colors,
                attrs,
                mark,
                text: p,
                height,
            }
        } else {
            transformed(&e, offset, angle)
        };
        let b = item.entity.bounds();
        if [b.hi.0, b.hi.1, b.lo.0, b.lo.1]
            .iter()
            .any(|x| x.abs() > 1e8)
        {
            return err("COORDINATE_RANGE", path);
        }
    }
    m.underlays.insert(
        id.clone(),
        Underlay {
            id,
            path: path.into(),
            scale: k,
            filtered: f.filtered,
            losses: std::mem::take(&mut f.losses),
            items,
        },
    );
    Ok(())
}
impl Underlay {
    pub fn summary(&self) -> Value {
        json!({"id":self.id,"source":self.path,"scale_mm":self.scale,"entities":self.items.len(),"filtered":self.filtered,"losses":self.losses})
    }
    pub fn inspect(&self, q: &str) -> Result<Value> {
        if q.is_empty() || q == "losses" {
            return Ok(self.summary());
        }
        if q == "candidates" {
            let mut matches = vec![];
            let lines: Vec<_> = self
                .items
                .iter()
                .filter_map(|x| match x.entity {
                    Line(a, b) => Some((&x.handle, a, b)),
                    _ => None,
                })
                .collect();
            if lines.len() > 1500 {
                return err("LIMIT", "Уточните слои подложки");
            }
            for (i, &(h, a, b)) in lines.iter().enumerate() {
                let u = (b - a).unit();
                for &(k, c, d) in &lines[..i] {
                    if (d - c).unit().cross(u).abs() > 1e-5 {
                        continue;
                    }
                    let distance = (c - a).cross(u).abs();
                    let (s, t) = ((c - a).dot(u), (d - a).dot(u));
                    let run = s.max(t).min((b - a).len()) - s.min(t).max(0.);
                    if (50.0..=600.).contains(&distance) && run > 500. {
                        matches.push(
                            json!({"handles":[h,k],"thickness_mm":distance,"overlap_mm":run}),
                        );
                        if matches.len() >= 512 {
                            return err("LIMIT", "Слишком много пар. Отфильтруйте слои");
                        }
                    }
                }
            }
            let mut freq = Map::<String, usize>::new();
            for pair in &matches {
                for k in pair["handles"].as_array().unwrap() {
                    *freq.entry(k.as_str().unwrap().into()).or_default() += 1
                }
            }
            return Ok(
                json!({"candidates":matches,"ambiguous":freq.into_iter().filter(|(_,count)|*count>1).map(|(key,_)|key).collect::<Vec<_>>(),"requires_review":true}),
            );
        }
        let Expr::Call(c) = expression(q)? else {
            return err("QUERY", "find(layer=...,type=...,box=...)");
        };
        if c.op != "find" {
            return err("QUERY", "Ожидался find");
        }
        c.check(0, 0, "layer type box")?;
        let layer = c.text("layer", "")?;
        let ty = c.text("type", "")?;
        let mut bb = None;
        if let Some(v) = c.kw.get("box") {
            let [a, b, x, y] = v.list()? else {
                return err("QUERY", "box=(x0,y0,x1,y1)");
            };
            let num = |e: &Expr| e.number(&|_| err("TYPE", "Нужны числа"));
            bb = Some(
                Bounds {
                    lo: P(num(a)?, num(b)?),
                    hi: P(num(x)?, num(y)?),
                }
                .pad(EPS),
            )
        }
        let found: Vec<_> = self
            .items
            .iter()
            .filter(|e| {
                (layer.is_empty() || layer == e.layer)
                    && (ty.is_empty() || ty == e.kind)
                    && bb.is_none_or(|b| b.intersects(e.entity.bounds()))
            })
            .collect();
        Ok(json!({"count":found.len(),"items":found.iter().take(80).collect::<Vec<_>>()}))
    }
}

/// A non-mutating catalogue view. Return numbers in original drawing units.
/// The symbol sheet fits each block independently. Never infer units or ports.
pub fn library(
    raw: Option<&str>,
    query: &str,
    offset: usize,
) -> Result<(Value, crate::layout::Canvas)> {
    use crate::layout::Canvas;
    const PAGE: usize = 12;
    let search = query.trim().to_lowercase();
    if search.len() > 256 {
        return err("LIMIT", "Фильтр блоков длиннее 256 байт");
    }
    let built_in = raw.is_none();
    let mut f = if let Some(source) = raw {
        crate::budget::spend(source.len() / 2 + 1)?;
        parse(source, &[])?
    } else {
        let mut f = File {
            units: 4,
            ..Default::default()
        };
        for (name, entities) in crate::catalog::all() {
            let parts = entities
                .iter()
                .map(|(color, e)| SourceItem {
                    handle: String::new(),
                    color: *color,
                    kind: String::new(),
                    layer: match color {
                        1 => "cs_supply",
                        5 => "cs_return",
                        6 => "cs_axis",
                        _ => "cs_vent",
                    }
                    .into(),
                    entity: e.clone(),
                })
                .collect();
            f.blocks.insert(name.clone(), (O, parts));
        }
        f
    };
    f.blocks
        .retain(|name, _| !name.starts_with('*') && !name.is_empty());
    let units = match f.units {
        4 => Some("mm"),
        5 => Some("cm"),
        6 => Some("m"),
        1 => Some("in"),
        2 => Some("ft"),
        _ => None,
    };
    let names: Vec<_> = f
        .blocks
        .keys()
        .filter(|name| name.to_lowercase().contains(&search))
        .collect();
    let count = names.len();
    let len = count.saturating_sub(offset).min(PAGE);
    let next = (offset.saturating_add(PAGE) < count).then(|| offset + PAGE);
    let cols = len.clamp(1, 3);
    let rows = len.max(1).div_ceil(cols);
    let page = P(106. * cols as f64 + 10., 74. * rows as f64 + 23.);
    let mut draw = Drawing::default();
    let mut blocks = Vec::new();
    let header = if built_in {
        crate::catalog::LABEL
    } else {
        "Библиотека блоков"
    };
    draw.text(
        "head",
        "text",
        P(5. + width(header, 3.8) * 0.5, page.1 - 7.5),
        header,
        3.8,
    );
    let position = if len == 0 {
        format!("0 / {count}")
    } else {
        format!("{} - {}  /  {count}", offset + 1, offset + len)
    };
    draw.text(
        "page",
        "accent",
        P(page.0 - 6. - width(&position, 2.7) * 0.5, page.1 - 7.5),
        position,
        2.7,
    );
    if len == 0 {
        draw.text("empty", "ref", page * 0.5, "Нет подходящих блоков", 2.9);
    }
    for (index, name) in names.into_iter().skip(offset).take(PAGE).enumerate() {
        let (base, parts) = &f.blocks[name];
        let mut bb = Bounds::default();
        for p in parts {
            let b = p.entity.bounds();
            bb.add(b.lo);
            bb.add(b.hi);
        }
        let losses = f.block_losses.get(name).cloned().unwrap_or_default();
        let size = if parts.is_empty() { O } else { bb.size() };
        let usable = !parts.is_empty() && parts.len() <= 1024 && size.0.max(size.1) > EPS;
        let number = offset + index + 1;
        blocks.push(json!({"index":number,"name":name,"entities":parts.len(),"base":base,
            "size":size,"losses":losses,"usable":usable,"complete_geometry":usable && losses.is_empty()}));
        let p = P(
            58. + (index % cols) as f64 * 106.,
            page.1 - 53. - (index / cols) as f64 * 74.,
        );
        let frame = Bounds {
            lo: p - P(51., 35.),
            hi: p + P(51., 35.),
        };
        draw.put(name, "fine", "frame", Poly(frame.ring(), true));
        let label = name.replace('_', " ");
        let mut label = format!("{number:02}   {label}");
        let mut trunc = false;
        while width(&label, 2.45) > 94. {
            label.pop();
            trunc = true;
        }
        if trunc {
            label.push('…')
        }
        draw.text(name, "accent", p + Y * 28.5, label, 2.45);
        if usable {
            let scale = (89. / size.0.max(EPS)).min(40. / size.1.max(EPS));
            let t = p - bb.center() * scale;
            for part in parts {
                let layer = match part.color {
                    1 => "cs_supply",
                    5 => "cs_return",
                    6 => "cs_axis",
                    _ => "cs_vent",
                };
                draw.put(name, layer, "block", part.entity.map(scale, t))
            }
        } else {
            draw.text(name, "pipe_note", p, "Нет доступной геометрии", 2.2);
        }
        let label = format!(
            "{} × {} {}   /   {} эл.{}",
            dim_text(size.0),
            dim_text(size.1),
            units.unwrap_or("ед."),
            parts.len(),
            if losses.is_empty() {
                ""
            } else {
                "   /   потери"
            }
        );
        draw.text(
            name,
            if losses.is_empty() {
                "text"
            } else {
                "pipe_note"
            },
            p - Y * 28.,
            label,
            2.25,
        );
    }
    Ok((
        json!({"units":units,"insunits":f.units,"total":f.blocks.len(),"count":count,
        "blocks":blocks,"next":next,"offset":offset,"losses":f.losses}),
        Canvas {
            size: page,
            items: draw.items,
        },
    ))
}
