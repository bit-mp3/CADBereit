//! Read-only selection of top-level CAD entities. Works on the exact DXF
//! stream used by the writer or a bounded user-supplied drawing.
use crate::{
    Error, Result, budget, err,
    lang::{Expr, expression},
    underlay::dxf_pairs,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

type Tags<'a> = &'a [(i32, &'a str)];
fn get(g: Tags<'_>, k: i32) -> Option<&str> {
    g.iter().find(|p| p.0 == k).map(|p| p.1)
}
fn number(g: Tags<'_>, k: i32) -> Option<f64> {
    get(g, k)?.parse::<f64>().ok().filter(|x| x.is_finite())
}

pub fn is_query(s: &str) -> bool {
    s == "layers" || s.starts_with("layers(") || s.starts_with("entities(")
}

struct Filter {
    layers: bool,
    offset: usize,
    limit: usize,
    fields: BTreeMap<String, String>,
}
impl Filter {
    fn parse(q: &str, id: Option<&str>, view: Option<&str>) -> Result<Self> {
        let q = if q == "layers" { "layers()" } else { q };
        if q.len() > 4096 {
            return err("LIMIT", "Запрос длиннее 4096 байт");
        }
        let Expr::Call(c) = expression(q)? else {
            return err("QUERY", "Ожидается entities(...) или layers");
        };
        if !matches!(c.op.as_str(), "entities" | "layers") {
            return err("QUERY", "Ожидается entities(...) или layers");
        }
        c.check(
            0,
            0,
            "type layer block layout handle tag text source role view limit offset",
        )?;
        let mut f = Self {
            layers: c.op == "layers",
            offset: 0,
            limit: 25,
            fields: BTreeMap::new(),
        };
        for (key, value) in c.kw {
            if matches!(key.as_str(), "limit" | "offset") {
                let Expr::Num(n) = value else {
                    return err("ARGUMENT", "Нужны целые значения limit и offset");
                };
                if n.fract() != 0.0 || !(0.0..=1_000_000.0).contains(&n) {
                    return err("ARGUMENT", "Недопустимый размер страницы или смещение");
                }
                if key == "limit" {
                    if !(1.0..=100.0).contains(&n) {
                        return err("ARGUMENT", "Размер страницы от 1 до 100");
                    }
                    f.limit = n as usize;
                } else {
                    f.offset = n as usize
                }
            } else {
                let s = value.string()?;
                if s.is_empty() || s.len() > 512 {
                    return err("ARGUMENT", "Нужна непустая строка до 512 байт");
                }
                f.fields.insert(key, s.to_lowercase());
            }
        }
        for (key, scope) in [("source", id), ("view", view)] {
            if let Some(value) = scope
                && f.fields.insert(key.into(), value.to_lowercase()).is_some()
            {
                return err("ARGUMENT", format!("Повторный фильтр {key}"));
            }
        }
        Ok(f)
    }
    fn matches(&self, key: &str, v: &str) -> bool {
        self.fields.get(key).is_none_or(|s| v.to_lowercase() == *s)
    }
    fn contains(&self, v: &str) -> bool {
        self.fields
            .get("text")
            .is_none_or(|s| v.to_lowercase().contains(s))
    }
}

fn linear_measurement(g: Tags<'_>) -> Option<f64> {
    if let Some(value) = number(g, 42).filter(|n| *n >= 0.) {
        return Some(value);
    }
    // Some DWG readers omit the optional cached dimension. Derive only
    // unambiguous XY linear distances. Never parse an override as geometry.
    let kind = get(g, 70)?.parse::<u16>().ok()? & 15;
    if number(g, 210).unwrap_or(0.) != 0.
        || number(g, 220).unwrap_or(0.) != 0.
        || number(g, 230).unwrap_or(1.) != 1.
        || number(g, 33).unwrap_or(0.) != number(g, 34).unwrap_or(0.)
    {
        return None;
    }
    let dx = number(g, 14)? - number(g, 13)?;
    let dy = number(g, 24)? - number(g, 23)?;
    let distance = match kind {
        0 => {
            let angle = number(g, 50).unwrap_or(0.).to_radians();
            (dx * libm::cos(angle) + dy * libm::sin(angle)).abs()
        }
        1 => libm::hypot(dx, dy),
        _ => return None,
    };
    distance.is_finite().then_some(distance)
}

struct Row<'a> {
    kind: &'a str,
    tags: Tags<'a>,
    layer: &'a str,
    layout: &'a str,
    view: &'a str,
    role: &'a str,
    ids: Vec<&'a str>,
    attrs: Vec<(&'a str, &'a str)>,
    text: String,
    block: &'a str,
}
impl<'a> Row<'a> {
    fn new(g: Tags<'a>, layout: &'a str) -> Self {
        let kind = g[0].1;
        let mut data = Self::provenance(g);
        let view = data.next().unwrap_or("");
        let role = data.next().unwrap_or("");
        let text = Self::display(g, kind);
        Self {
            kind,
            tags: g,
            layer: get(g, 8).unwrap_or("0"),
            layout,
            view,
            role,
            ids: data.collect(),
            attrs: vec![],
            text,
            block: if kind == "INSERT" {
                get(g, 2).unwrap_or("")
            } else {
                ""
            },
        }
    }
    fn provenance(g: Tags<'a>) -> impl Iterator<Item = &'a str> {
        g.iter()
            .skip_while(|p| !(p.0 == 1001 && (p.1.eq_ignore_ascii_case("CADBEREIT") || p.1.eq_ignore_ascii_case("ARCHIPIPE"))))
            .skip(1)
            .take_while(|p| p.0 == 1000)
            .map(|p| p.1)
    }
    fn display(g: Tags<'a>, kind: &str) -> String {
        match kind {
            "TEXT" | "ATTDEF" | "DIMENSION" => get(g, 1).unwrap_or("").to_string(),
            "MTEXT" => g
                .iter()
                .filter(|p| matches!(p.0, 1 | 3))
                .map(|p| p.1)
                .collect(),
            _ => String::new(),
        }
    }
    fn matches(&self, f: &Filter) -> bool {
        if !f.matches("type", self.kind)
            || !f.matches("layer", self.layer)
            || !f.matches("layout", self.layout)
            || !f.matches("block", self.block)
            || !f.matches("handle", get(self.tags, 5).unwrap_or(""))
            || !f.matches("role", self.role)
            || (!f.matches("view", self.view)
                && !(self.layout != "Model" && f.matches("view", self.layout)))
            || (f.fields.contains_key("source")
                && !self.ids.iter().any(|id| f.matches("source", id)))
        {
            return false;
        }
        (!f.fields.contains_key("tag") && f.contains(&self.text))
            || self
                .attrs
                .iter()
                .any(|(tag, value)| f.matches("tag", tag) && f.contains(value))
    }
    fn result(&self) -> Value {
        let mut v = json!({"handle":get(self.tags,5),"type":self.kind,"layer":self.layer,"layout":self.layout});
        for (key, s) in [
            ("view", self.view),
            ("role", self.role),
            ("block", self.block),
            ("text", &self.text),
        ] {
            if !s.is_empty() {
                v[key] = json!(s)
            }
        }
        if !self.ids.is_empty() {
            v["sources"] = json!(self.ids)
        }
        if !self.attrs.is_empty() {
            v["attributes"] = json!(
                self.attrs
                    .iter()
                    .map(|(tag, text)| json!({"tag":tag,"text":text}))
                    .collect::<Vec<_>>()
            )
        }
        if matches!(
            self.kind,
            "INSERT" | "TEXT" | "MTEXT" | "POINT" | "CIRCLE" | "ARC" | "LINE"
        ) && let (Some(x), Some(y)) = (number(self.tags, 10), number(self.tags, 20))
        {
            v["point"] = json!([x, y]);
            if self.kind == "LINE"
                && let (Some(x2), Some(y2)) = (number(self.tags, 11), number(self.tags, 21))
            {
                v["end"] = json!([x2, y2]);
                v["length_xy"] = json!(libm::hypot(x2 - x, y2 - y));
            }
        }
        if self.kind == "DIMENSION" {
            v["measurement"] = json!(linear_measurement(self.tags))
        }
        v
    }
}

// Split once and keep borrowed tag slices. The first pass resolves LAYOUT
// records which are usually stored after ENTITIES. Additional sheets can be
// in *Paper_SpaceN block records, not in ENTITIES.
pub fn inspect(raw: &str, q: &str, id: Option<&str>, view: Option<&str>) -> Result<Value> {
    let f = Filter::parse(q, id, view)?;
    if raw.len() > 32 * 1024 * 1024 {
        return err("LIMIT", "Слишком большой чертёж");
    }
    let pairs = dxf_pairs(raw, 1_000_000)?;
    budget::spend(pairs.len() * 2)?;
    let records = || pairs.chunk_by(|_, b| b.0 != 0);
    let mut layouts = BTreeMap::new();
    let mut units = 0;
    let mut has_entities = false;
    for g in records() {
        if g[0] == (0, "LAYOUT") {
            if let Some(i) = g.iter().position(|p| *p == (100, "AcDbLayout"))
                && let (Some(owner), Some(name)) = (get(&g[i..], 330), get(&g[i..], 1))
            {
                layouts.insert(owner, name);
            }
        } else if g[0] == (0, "SECTION") {
            match get(g, 2) {
                Some("HEADER") => {
                    if let Some(p) = g.windows(2).find(|p| p[0] == (9, "$INSUNITS")) {
                        units = p[1].1.parse::<i32>().unwrap_or(0)
                    }
                }
                Some("ENTITIES") => has_entities = true,
                _ => (),
            }
        }
    }
    if !has_entities || !pairs.contains(&(0, "EOF")) {
        return err("DXF_FORMAT", "Нет секции ENTITIES или конца файла");
    }
    let mut section = "";
    let mut space = None;
    let mut total = 0usize;
    let mut hits = Vec::new();
    let mut layers = BTreeMap::<&str, BTreeMap<&str, usize>>::new();
    let mut iter = records().peekable();
    let mut response_bytes = 0;
    while let Some(g) = iter.next() {
        let kind = g[0].1;
        match kind {
            "SECTION" => {
                section = get(g, 2).unwrap_or("");
                space = None;
                continue;
            }
            "ENDSEC" => {
                section = "";
                space = None;
                continue;
            }
            "BLOCK" if section == "BLOCKS" => {
                let name = get(g, 2).unwrap_or("");
                space = get(g, 330)
                    .and_then(|h| layouts.get(h).copied())
                    .or_else(|| {
                        if name.eq_ignore_ascii_case("*Model_Space") {
                            Some("Model")
                        } else if name.to_ascii_uppercase().starts_with("*PAPER_SPACE") {
                            Some(name)
                        } else {
                            None
                        }
                    });
                continue;
            }
            "ENDBLK" => {
                space = None;
                continue;
            }
            "VERTEX" | "SEQEND" | "ATTRIB" | "EOF" => continue,
            _ => (),
        }
        if g[0].0 != 0 || !(section == "ENTITIES" || section == "BLOCKS" && space.is_some()) {
            continue;
        }
        let layout = space
            .or_else(|| get(g, 410))
            .or_else(|| get(g, 330).and_then(|h| layouts.get(h).copied()))
            .unwrap_or(if get(g, 67) == Some("1") {
                "Paper"
            } else {
                "Model"
            });
        let mut row = Row::new(g, layout);
        if kind == "INSERT" {
            while let Some(tags) = iter.next_if(|tags| tags[0] == (0, "ATTRIB")) {
                row.attrs
                    .push((get(tags, 2).unwrap_or(""), get(tags, 1).unwrap_or("")));
            }
            // The DWG adapter may serialize INSERT XDATA after its attributes.
            if let Some(seq) = iter.next_if(|next| next[0] == (0, "SEQEND"))
                && row.view.is_empty()
                && get(seq, 330) == get(g, 5)
            {
                let mut src = Row::provenance(seq);
                row.view = src.next().unwrap_or("");
                row.role = src.next().unwrap_or("");
                row.ids = src.collect();
            }
        }
        if !row.matches(&f) {
            continue;
        }
        total += 1;
        if f.layers {
            *layers
                .entry(row.layer)
                .or_default()
                .entry(kind)
                .or_default() += 1;
        } else if total > f.offset && hits.len() < f.limit && response_bytes < 192 * 1024 {
            let result = row.result();
            let bytes = result.to_string().len();
            if bytes > 256 * 1024 {
                return Err(Error::new("LIMIT", "Слишком много данных одного объекта"));
            }
            response_bytes += bytes;
            hits.push(result);
        }
    }
    let count = if f.layers { layers.len() } else { total };
    if f.layers {
        for (name, types) in layers.into_iter().skip(f.offset).take(f.limit) {
            let row = json!({"name":name,"count":types.values().sum::<usize>(),"types":types});
            if row.to_string().len() > 256 * 1024 {
                return err("LIMIT", "Слишком много типов на слое");
            }
            response_bytes += row.to_string().len();
            hits.push(row);
            if response_bytes >= 192 * 1024 {
                break;
            }
        }
    }
    let end = f.offset + hits.len();
    let mut result = json!({"total":count,"matched_entities":total,"insunits":units,
        "offset":f.offset,"next":(end<count).then_some(end)});
    result[if f.layers { "layers" } else { "entities" }] = json!(hits);
    Ok(result)
}
