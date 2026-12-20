//! Native XY dimensions for an existing text DXF. Write both the editable
//! DIMENSION and its separate anonymous display block. Do not edit any
//! existing block graphics, text or style.
use super::*;
use crate::{drawing::Entity, geom::P};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Dimension {
    layer: String,
    axis: String,
    start: Point,
    end: Point,
    at: Point,
    #[serde(default, deserialize_with = "read_height")]
    height: Option<f64>,
}
fn read_height<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> std::result::Result<Option<f64>, D::Error> {
    f64::deserialize(input).map(Some)
}

pub(super) struct Tables<'a> {
    record_table: &'a str,
    record_count: &'a str,
    records: usize,
    record_at: usize,
    blocks_at: usize,
    number: usize,
    pub(super) style: &'a str,
    pub(super) height: f64,
    pub(super) custom_height: bool,
    scale: f64,
    precision: usize,
    decimal: char,
    trim: bool,
    suppress_leading: bool,
    text_style: &'a str,
}
fn offset(raw: &str, name: &str) -> Option<usize> {
    let value = (name.as_ptr() as usize).checked_sub(raw.as_ptr() as usize)?;
    let line = raw.get(..value)?.rfind('\n')?;
    let pos = raw[..line].rfind('\n').map_or(0, |p| p + 1);
    (raw[pos..line].trim() == "0").then_some(pos)
}
fn take_handle(seed: &mut u64) -> Result<String> {
    let key = format!("{seed:X}");
    *seed = seed.checked_add(1).ok_or_else(format_error)?;
    Ok(key)
}
impl<'a> Tables<'a> {
    pub(super) fn find(raw: &'a str, doc: &Document<'a>, text_style: &'a str) -> Option<Self> {
        let mut section = "";
        let mut table = "";
        let mut current = "";
        let (mut owner, mut count, mut end, mut insert) = (None, None, None, None);
        let mut dimstyles = Vec::new();
        let mut custom_height = false;
        let mut text_styles = BTreeMap::new();
        let mut records = 0;
        let mut max_number = 0usize;
        for g in doc.pairs.chunk_by(|_, b| b.0 != 0) {
            let name = get(g, 2).unwrap_or_default();
            match g[0] {
                (0, "SECTION") => {
                    section = name;
                    if section == "HEADER" {
                        current = g
                            .windows(2)
                            .find(|p| p[0] == (9, "$DIMSTYLE") && p[1].0 == 2)
                            .map(|p| p[1].1)
                            .unwrap_or_default();
                    }
                }
                (0, "ENDSEC") => {
                    if section == "BLOCKS" && insert.replace(offset(raw, g[0].1)?).is_some() {
                        return None;
                    }
                    section = "";
                }
                (0, "TABLE") if section == "TABLES" => {
                    table = name;
                    if table == "BLOCK_RECORD" {
                        if owner.replace(get(g, 5)?).is_some() {
                            return None;
                        }
                        count = get(g, 70);
                    }
                }
                (0, "ENDTAB") if section == "TABLES" => {
                    if table == "BLOCK_RECORD" {
                        end = offset(raw, g[0].1);
                    }
                    table = "";
                }
                (0, "BLOCK_RECORD") if table == "BLOCK_RECORD" => {
                    records += 1;
                    if let Some(n) = name
                        .to_ascii_uppercase()
                        .strip_prefix("*D")
                        .and_then(|v| v.parse::<usize>().ok())
                    {
                        max_number = max_number.max(n);
                    }
                }
                (0, "DIMSTYLE") if table == "DIMSTYLE" => dimstyles.push(g),
                (0, "APPID") if table == "APPID" && name.eq_ignore_ascii_case("ACAD") => {
                    custom_height = true
                }
                (0, "STYLE") if table == "STYLE" => {
                    text_styles.insert(get(g, 5)?, name);
                }
                _ => (),
            }
        }
        let current = if current.is_empty() {
            "Standard"
        } else {
            current
        };
        let mut applicable = dimstyles
            .iter()
            .filter(|g| get(g, 2).is_some_and(|s| s.eq_ignore_ascii_case(current)));
        // A metric ezdxf file may refer to ISO-25 in the header while
        // defining only Standard. Use that single real style explicitly.
        // Never silently switch away from a present but unsupported style.
        let style = applicable.next().or_else(|| {
            if let [only] = dimstyles.as_slice()
                && get(only, 2)?.eq_ignore_ascii_case("Standard")
            {
                Some(only)
            } else {
                None
            }
        })?;
        if applicable.next().is_some() {
            return None;
        }
        let n = |k, default| number(style, k).unwrap_or(default);
        let scale = n(40, 1.);
        let height = n(140, 2.5) * scale;
        let precision = n(271, 2.);
        let style_name = get(style, 2)?;
        // Non-decimal, dual-unit, tolerance and prefixed dimensions need
        // a native formatter. Do not invent a misleading cached label.
        if !positive(height)
            || !positive(scale)
            || !(0.0..=8.).contains(&precision)
            || precision.fract() != 0.
            || !text(style_name)
            || style_name.contains('|')
            || n(277, 2.) != 2.
            || n(144, 1.) != 1.
            || n(45, 0.) != 0.
            || n(170, 0.) != 0.
            || n(71, 0.) != 0.
            || n(72, 0.) != 0.
            || !matches!(get(style, 3), None | Some("" | "<>"))
            || !matches!(n(278, 46.), 44. | 46.)
            || max_number > 999_999_000
            || records == 0
            || records > 32500
        {
            return None;
        }
        let text_style = get(style, 340)
            .and_then(|k| text_styles.get(k).copied())
            .unwrap_or(text_style);
        if !text(text_style) || text_style.contains('|') {
            return None;
        }
        let count = count?;
        count.parse::<u16>().ok()?;
        Some(Self {
            record_table: owner?,
            record_count: count,
            records,
            record_at: end?,
            blocks_at: insert?,
            number: max_number,
            style: style_name,
            height,
            custom_height,
            scale,
            precision: precision as usize,
            decimal: if n(278, 46.) == 44. { ',' } else { '.' },
            trim: n(78, 8.) as i32 & 8 != 0,
            suppress_leading: n(78, 8.) as i32 & 4 != 0,
            text_style,
        })
    }
    pub(super) fn format(&self) -> Value {
        json!({"precision":self.precision,"decimal":self.decimal,"trim":self.trim,"suppress_leading":self.suppress_leading})
    }
    fn label(&self, measurement: f64) -> String {
        let scale = 10_u64.pow(self.precision as u32) as f64;
        let rounded = (measurement * scale).round() / scale;
        let mut value = format!("{rounded:.prec$}", prec = self.precision);
        if self.trim && self.precision != 0 {
            value = value
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string();
        }
        if self.suppress_leading && value.starts_with("0.") {
            value.remove(0);
        }
        if self.decimal == ',' {
            value = value.replace('.', ",");
        }
        value
    }
}
pub(super) struct Writer<'a> {
    tables: Tables<'a>,
    records: Stream,
    blocks: Stream,
    pub(super) names: Vec<String>,
}
fn prefix(s: &mut Stream, kind: &str, id: &str, owner: &str, layer: &str, class: &str) {
    s.tag(0, kind);
    s.tag(5, id);
    s.tag(330, owner);
    s.tag(100, "AcDbEntity");
    s.tag(8, layer);
    s.tag(100, class);
}
impl<'a> Writer<'a> {
    pub(super) fn new(tables: Tables<'a>, nl: &'static str) -> Self {
        let stream = || Stream {
            content: String::new(),
            nl,
            vertices: 0,
        };
        Self {
            tables,
            records: stream(),
            blocks: stream(),
            names: vec![],
        }
    }
    pub(super) fn emit(
        &mut self,
        stream: &mut Stream,
        handle: &str,
        seed: &mut u64,
        db: &Database<'_>,
        dim: &Dimension,
    ) -> Result<Value> {
        let Dimension {
            layer,
            start,
            end,
            axis,
            at,
            height,
        } = dim;
        if height.is_some_and(|h| {
            !self.tables.custom_height || !positive(h) || !positive(h / self.tables.scale)
        }) {
            return Err(invalid());
        }
        let (a, b) = (*start, *end);
        let vertical = match axis.as_str() {
            "x" => false,
            "y" => true,
            _ => return Err(invalid()),
        };
        let i = usize::from(vertical);
        let j = 1 - i;
        let measure = (b[i] - a[i]).abs();
        if !db.layers.contains(layer.as_str())
            || !text(layer)
            || !point(&a)
            || !point(&b)
            || !point(at)
            || !positive(measure)
            || (at[j] - a[j]).abs() <= 1e-7
            || (at[j] - b[j]).abs() <= 1e-7
        {
            return Err(invalid());
        }
        let mut base = b;
        base[j] = at[j];
        self.tables.number += 1;
        let name = format!("*D{}", self.tables.number);
        self.names.push(name.clone());
        let record = take_handle(seed)?;
        let t = &mut self.records;
        t.tag(0, "BLOCK_RECORD");
        t.tag(5, &record);
        t.tag(330, self.tables.record_table);
        t.tag(100, "AcDbSymbolTableRecord");
        t.tag(100, "AcDbBlockTableRecord");
        t.tag(2, &name);
        t.tag(340, 0);
        t.tag(70, 0);
        t.tag(280, 1);
        t.tag(281, 0);
        let parts = Entity::Dimension {
            a: P(a[0], a[1]),
            b: P(b[0], b[1]),
            base: P(base[0], base[1]),
            height: height.unwrap_or(self.tables.height),
            vertical,
        }
        .expand();
        let t = &mut self.blocks;
        prefix(
            t,
            "BLOCK",
            &take_handle(seed)?,
            &record,
            "0",
            "AcDbBlockBegin",
        );
        t.tag(2, &name);
        t.tag(70, 1);
        t.xyz(10, &[0., 0.]);
        t.tag(3, &name);
        t.tag(1, "");
        let mut label = None;
        for part in parts {
            let child = take_handle(seed)?;
            match part {
                Entity::Line(p, q) => {
                    prefix(t, "LINE", &child, &record, "0", "AcDbLine");
                    t.xyz(10, &[p.0, p.1]);
                    t.xyz(11, &[q.0, q.1]);
                }
                Entity::Text(p, _, h, rot) => {
                    prefix(t, "TEXT", &child, &record, "0", "AcDbText");
                    let center = [p.0, p.1];
                    label = Some(center);
                    t.xyz(10, &center);
                    t.tag(40, h);
                    t.tag(1, self.tables.label(measure));
                    t.tag(50, rot);
                    t.tag(7, self.tables.text_style);
                    t.tag(72, 1);
                    t.xyz(11, &center);
                    t.tag(100, "AcDbText");
                    t.tag(73, 2);
                }
                _ => return Err(invalid()),
            }
        }
        prefix(
            t,
            "ENDBLK",
            &take_handle(seed)?,
            &record,
            "0",
            "AcDbBlockEnd",
        );
        prefix(
            stream,
            "DIMENSION",
            handle,
            db.owner,
            layer,
            "AcDbDimension",
        );
        stream.tag(280, 0);
        stream.tag(2, &name);
        stream.tag(3, self.tables.style);
        stream.xyz(10, &base);
        stream.xyz(11, &label.ok_or_else(invalid)?);
        stream.tag(70, 32);
        stream.tag(71, 5);
        stream.tag(42, measure);
        stream.tag(1, "<>");
        stream.tag(100, "AcDbAlignedDimension");
        stream.xyz(13, &a);
        stream.xyz(14, &b);
        stream.tag(50, if vertical { 90. } else { 0. });
        stream.tag(100, "AcDbRotatedDimension");
        if let Some(h) = height {
            // Local DIMTXT override. Keep the table, current style and
            // unrelated dimensions untouched when AutoCAD regenerates.
            stream.tag(1001, "ACAD");
            stream.tag(1000, "DSTYLE");
            stream.tag(1002, "{");
            stream.tag(1070, 140);
            stream.tag(1040, *h / self.tables.scale);
            stream.tag(1002, "}");
        }
        Ok(
            json!({"type":"DIMENSION","shape":["I",name,[0.,0.],1.,1.,0.],"layer":layer,
            "linear_dimension":{"a":a,"b":b,"axis":axis,"base":base},"measurement":measure}),
        )
    }
    pub(super) fn changes(&self) -> [(usize, usize, &str); 2] {
        [
            (self.tables.record_at, 0, &self.records.content),
            (self.tables.blocks_at, 0, &self.blocks.content),
        ]
    }
    pub(super) fn count(&self, raw: &str) -> (usize, usize, String) {
        let s = self.tables.record_count;
        (
            s.as_ptr() as usize - raw.as_ptr() as usize,
            s.len(),
            (self.tables.records + self.names.len()).to_string(),
        )
    }
}
