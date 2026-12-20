//! Add typed model entities without reserializing the source document.
//! Additions update the handle seed and append to ENTITIES. Every linear
//! dimension also needs an anonymous block and its own block record.
use super::*;
use std::collections::BTreeSet;

#[path = "dimensions.rs"]
mod dimensions;

type Point = [f64; 2];
fn invalid() -> Box<Error> {
    Error::new(
        "DXF_PATCH",
        "Invalid new entity or unavailable layer, style or local block",
    )
}
fn format_error() -> Box<Error> {
    Error::new(
        "DXF_APPEND",
        "Additions require a complete DXF 2007+ with one model block record, handle seed and ENTITIES section",
    )
}
fn coord(n: f64) -> bool {
    n.is_finite() && n.abs() <= 1e9
}
fn point(p: &Point) -> bool {
    p.iter().copied().all(coord)
}
fn positive(n: f64) -> bool {
    coord(n) && n > 1e-7
}
fn angle(n: f64) -> bool {
    (0.0..360.).contains(&n)
}
fn text(t: &str) -> bool {
    !t.trim().is_empty()
        && t.encode_utf16().count() <= 255
        && !t.contains("%<")
        && !t.contains(">%")
        && !t.chars().any(|c| c.is_control() || c.len_utf16() != 1)
}
fn segment(a: &Point, b: &Point) -> bool {
    libm::hypot(a[0] - b[0], a[1] - b[1]) > 1e-7
}
fn one() -> f64 {
    1.
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum New {
    Dimension(dimensions::Dimension),
    Line {
        layer: String,
        start: Point,
        end: Point,
    },
    Polyline {
        layer: String,
        points: Vec<Point>,
        closed: bool,
    },
    Circle {
        layer: String,
        center: Point,
        radius: f64,
    },
    Arc {
        layer: String,
        center: Point,
        radius: f64,
        start_degrees: f64,
        end_degrees: f64,
    },
    Text {
        layer: String,
        at: Point,
        height: f64,
        value: String,
        #[serde(default)]
        degrees: f64,
    },
    Insert {
        layer: String,
        at: Point,
        block: String,
        #[serde(default)]
        degrees: f64,
        #[serde(default = "one")]
        factor: f64,
    },
}

struct Stream {
    content: String,
    nl: &'static str,
    vertices: usize,
}
impl Stream {
    fn tag(&mut self, code: i32, value: impl std::fmt::Display) {
        use std::fmt::Write as _;
        let nl = self.nl;
        write!(&mut self.content, "{code:>3}{nl}{value}{nl}").unwrap();
    }
    fn xyz(&mut self, k: i32, p: &Point) {
        self.tag(k, p[0]);
        self.tag(k + 10, p[1]);
        self.tag(k + 20, 0);
    }
    fn entity(
        &mut self,
        item: &New,
        handle: &str,
        db: &Database<'_>,
        seed: &mut u64,
        writer: Option<&mut dimensions::Writer<'_>>,
    ) -> Result<Value> {
        use New::*;
        self.vertices += 1;
        if self.vertices > 8192 {
            return err(
                "LIMIT",
                "At most 8192 new vertices or primitives per revision",
            );
        }
        let (kind, layer, class) = match item {
            Dimension(dim) => {
                return writer
                    .ok_or_else(invalid)?
                    .emit(self, handle, seed, db, dim);
            }
            Line { layer, .. } => ("LINE", layer, "AcDbLine"),
            Polyline { layer, .. } => ("LWPOLYLINE", layer, "AcDbPolyline"),
            Circle { layer, .. } => ("CIRCLE", layer, "AcDbCircle"),
            Arc { layer, .. } => ("ARC", layer, "AcDbCircle"),
            Text { layer, .. } => ("TEXT", layer, "AcDbText"),
            Insert { layer, .. } => ("INSERT", layer, "AcDbBlockReference"),
        };
        if !text(layer) || !db.layers.contains(layer.as_str()) {
            return Err(invalid());
        }
        self.tag(0, kind);
        self.tag(5, handle);
        self.tag(330, db.owner);
        self.tag(100, "AcDbEntity");
        self.tag(8, layer);
        self.tag(100, class);
        let shape = match item {
            Line { start, end, .. } if point(start) && point(end) && segment(start, end) => {
                self.xyz(10, start);
                self.xyz(11, end);
                json!(["L", start, end])
            }
            Polyline { points, closed, .. }
                if (2..=1024).contains(&points.len())
                    && points.iter().all(point)
                    && points.windows(2).all(|p| segment(&p[0], &p[1]))
                    && (!closed
                        || points.len() >= 3 && segment(&points[0], points.last().unwrap())) =>
            {
                self.vertices += points.len() - 1;
                self.tag(90, points.len());
                self.tag(70, u8::from(*closed));
                for p in points {
                    self.tag(10, p[0]);
                    self.tag(20, p[1]);
                }
                json!([
                    "V",
                    points.iter().map(|p| [p[0], p[1], 0.]).collect::<Vec<_>>(),
                    closed
                ])
            }
            Circle { center, radius, .. } if point(center) && positive(*radius) => {
                self.xyz(10, center);
                self.tag(40, radius);
                json!(["C", center, radius])
            }
            Arc {
                center,
                radius,
                start_degrees: a,
                end_degrees: b,
                ..
            } if point(center)
                && positive(*radius)
                && angle(*a)
                && angle(*b)
                && (b - a).abs() > 1e-7
                && 360. - (b - a).abs() > 1e-7 =>
            {
                self.xyz(10, center);
                self.tag(40, radius);
                self.tag(100, "AcDbArc");
                self.tag(50, a);
                self.tag(51, b);
                json!(["A", center, radius, a, (b - a).rem_euclid(360.)])
            }
            Text {
                at,
                height,
                value,
                degrees,
                ..
            } if point(at) && positive(*height) && text(value) && angle(*degrees) => {
                self.xyz(10, at);
                self.tag(40, height);
                self.tag(1, value);
                self.tag(50, degrees);
                self.tag(7, db.style.ok_or_else(invalid)?);
                self.tag(100, "AcDbText");
                json!(["T", at, height, degrees, value, 0, 0])
            }
            Insert {
                at,
                block,
                degrees,
                factor,
                ..
            } if point(at)
                && text(block)
                && angle(*degrees)
                && (1e-6..=1e6).contains(factor)
                && db.blocks.contains(block.as_str()) =>
            {
                self.tag(2, block);
                self.xyz(10, at);
                for k in [41, 42, 43] {
                    self.tag(k, factor);
                }
                self.tag(50, degrees);
                json!(["I", block, at, factor, factor, degrees])
            }
            _ => return Err(invalid()),
        };
        if self.vertices > 8192 {
            return err(
                "LIMIT",
                "At most 8192 new vertices or primitives per revision",
            );
        }
        Ok(json!({"type":kind,"shape":shape,"layer":layer}))
    }
}

struct Database<'a> {
    seed: &'a str,
    owner: &'a str,
    next: u64,
    end: usize,
    layers: BTreeSet<&'a str>,
    blocks: BTreeSet<String>,
    style: Option<&'a str>,
}
fn hex(s: &str) -> Result<u64> {
    u64::from_str_radix(s, 16)
        .ok()
        .filter(|n| *n > 0 && s.len() <= 16 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or_else(format_error)
}
impl<'a> Database<'a> {
    fn read(raw: &'a str, doc: &Document<'a>) -> Result<Self> {
        let mut section = "";
        let mut largest = 0;
        let (mut owner, mut seed, mut end, mut style) = (None, None, None, None);
        let mut layers = BTreeSet::new();
        let mut present = BTreeSet::new();
        let mut handles = BTreeSet::new();
        for g in doc.pairs.chunk_by(|_, b| b.0 != 0) {
            let kind = g[0].1;
            if g[0].0 != 0 {
                continue;
            }
            if kind == "SECTION" {
                if !section.is_empty() {
                    return Err(format_error());
                }
                section = get(g, 2).ok_or_else(format_error)?;
                if section == "HEADER" {
                    let mut version = None;
                    for p in g.windows(2) {
                        match p[0] {
                            (9, "$ACADVER") if p[1].0 == 1 => {
                                version = p[1]
                                    .1
                                    .strip_prefix("AC")
                                    .and_then(|v| v.parse::<u32>().ok());
                            }
                            (9, "$HANDSEED") if p[1].0 == 5 => {
                                if seed.replace(p[1].1).is_some() {
                                    return Err(format_error());
                                }
                            }
                            _ => (),
                        }
                    }
                    if version.unwrap_or(0) < 1021 {
                        return Err(format_error());
                    }
                }
                continue;
            }
            if kind == "ENDSEC" {
                if section == "ENTITIES" {
                    let value = g[0].1.as_ptr() as usize - raw.as_ptr() as usize;
                    let line = raw[..value].rfind('\n').ok_or_else(format_error)?;
                    let start = raw[..line].rfind('\n').map_or(0, |p| p + 1);
                    if raw[start..line].trim() != "0" || end.replace(start).is_some() {
                        return Err(format_error());
                    }
                }
                section = "";
                continue;
            }
            if let Some(h) = get(g, if kind == "DIMSTYLE" { 105 } else { 5 }) {
                let n = hex(h)?;
                if !handles.insert(n) {
                    return Err(format_error());
                }
                largest = largest.max(n);
            }
            if section != "TABLES" {
                continue;
            }
            let name = get(g, 2).unwrap_or_default();
            if kind == "BLOCK_RECORD" && name.eq_ignore_ascii_case("*Model_Space") {
                let h = get(g, 5).ok_or_else(format_error)?;
                if owner.replace(h).is_some() {
                    return Err(format_error());
                }
            }
            if kind == "STYLE"
                && name.eq_ignore_ascii_case("Standard")
                && style.replace(name).is_some()
            {
                return Err(format_error());
            }
            if kind == "LAYER" {
                if !present.insert(name.to_lowercase()) {
                    return Err(format_error());
                }
                if number(g, 70).unwrap_or_default() as u32 & (1 | 4 | 16) == 0
                    && number(g, 62).unwrap_or(7.) >= 0.
                    && !name.contains('|')
                {
                    layers.insert(name);
                }
            }
        }
        let blocks = revise::local_blocks(doc)?;
        let seed = seed.ok_or_else(format_error)?;
        let next = hex(seed)?.max(largest.checked_add(1).ok_or_else(format_error)?);
        let end = end.ok_or_else(format_error)?;
        if seed.as_ptr() as usize >= raw.as_ptr() as usize + end {
            return Err(format_error());
        }
        let owner = owner.ok_or_else(format_error)?;
        if doc.layouts.get(owner).is_some_and(|name| *name != "Model") {
            return Err(format_error());
        }
        Ok(Self {
            owner,
            seed,
            next,
            end,
            layers,
            blocks,
            style,
        })
    }
}

pub(super) fn capabilities(raw: &str, doc: &Document<'_>) -> Value {
    match Database::read(raw, doc) {
        Ok(db) => {
            let style = db
                .style
                .and_then(|name| dimensions::Tables::find(raw, doc, name));
            json!({"model":true,"text":db.style.is_some(),"dimension":style.is_some(),
                "custom_dimension_height":style.as_ref().is_some_and(|s|s.custom_height),
                "dimension_style":style.as_ref().map(|s|s.style),"dimension_format":style.as_ref().map(|s|s.format()),
                "dimension_height":style.map(|s|s.height)})
        }
        Err(_) => json!({"model":false,"text":false,"dimension":false}),
    }
}
pub(super) fn apply(
    raw: &str,
    operations: Vec<Value>,
) -> Result<(String, Vec<String>, Vec<String>)> {
    let doc = Document::parse(raw)?;
    let db = Database::read(raw, &doc)?;
    let mut stream = Stream {
        content: String::new(),
        nl: if raw.contains("\r\n") { "\r\n" } else { "\n" },
        vertices: 0,
    };
    let mut writer = if operations.iter().any(|op| op["op"] == "dimension") {
        let tables = db
            .style
            .and_then(|name| dimensions::Tables::find(raw, &doc, name))
            .ok_or_else(|| {
                Error::new(
                    "DXF_PATCH",
                    "Dimensions require a supported decimal style and complete block tables",
                )
            })?;
        Some(dimensions::Writer::new(tables, stream.nl))
    } else {
        None
    };
    let mut expected = BTreeMap::new();
    let mut ids = vec![];
    let mut seed = db.next;
    for op in operations {
        let handle = format!("{seed:X}");
        seed = seed.checked_add(1).ok_or_else(format_error)?;
        let item: New = serde_json::from_value(op).map_err(|_| invalid())?;
        let expected_item = stream.entity(&item, &handle, &db, &mut seed, writer.as_mut())?;
        expected.insert(handle.clone(), expected_item);
        ids.push(handle);
    }
    let seed_start = db.seed.as_ptr() as usize - raw.as_ptr() as usize;
    let next = format!("{seed:X}");
    let mut spans = vec![
        (seed_start, db.seed.len(), next.as_str()),
        (db.end, 0, stream.content.as_str()),
    ];
    let count;
    if let Some(w) = &writer {
        spans.extend(w.changes());
        let (offset, len, value) = w.count(raw);
        count = value;
        spans.push((offset, len, count.as_str()));
    }
    spans.sort_unstable_by_key(|s| s.0);
    let mut result = String::with_capacity(raw.len() + stream.content.len());
    let mut start = 0;
    for (offset, len, patch) in spans {
        result.push_str(raw.get(start..offset).ok_or_else(format_error)?);
        result.push_str(patch);
        start = offset + len;
    }
    result.push_str(raw.get(start..).ok_or_else(format_error)?);
    if result.len() > 16 * 1024 * 1024 {
        return err("LIMIT", "Revised drawing exceeds 16 MiB");
    }
    let check = Document::parse(&result)?;
    check.walk(|row| {
        let id = get(row.tags, 5).unwrap_or_default();
        if let Some(item) = expected.remove(id) {
            let mut found = row.result();
            reference::geometry(&row, &mut found, true);
            if row.layout != "Model"
                || get(row.tags, 330) != Some(db.owner)
                || found["shape"] != item["shape"]
                || found["layer"] != item["layer"]
                || found["type"] != item["type"]
                || found["linear_dimension"] != item["linear_dimension"]
                || (item["type"] == "DIMENSION" && found["measurement"] != item["measurement"])
            {
                return err("DXF_PATCH", "New entity verification failed");
            }
        }
        Ok(())
    })?;
    if !expected.is_empty() {
        return err("DXF_PATCH", "New entity not found");
    }
    Ok((result, ids, writer.map(|w| w.names).unwrap_or_default()))
}
