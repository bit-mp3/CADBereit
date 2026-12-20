//! Read-only selection of top-level CAD entities. Works on the exact DXF
//! stream used by the writer or a bounded user-supplied drawing.
use crate::{
    Error, Result, budget, err,
    lang::{Expr, expression},
    underlay::inspection_pairs,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

mod append;
pub mod reference;
mod revise;
pub use revise::revise;

type Tags<'a> = &'a [(i32, &'a str)];
fn get<'a>(g: &[(i32, &'a str)], k: i32) -> Option<&'a str> {
    g.iter().find(|p| p.0 == k).map(|p| p.1)
}
fn number(g: Tags<'_>, k: i32) -> Option<f64> {
    get(g, k)?.parse::<f64>().ok().filter(|x| x.is_finite())
}
// Group reactors also use 330, inside a 102 section before the actual owner.
fn owner<'a>(g: &[(i32, &'a str)]) -> Option<&'a str> {
    let mut depth = 0usize;
    for &(k, v) in g {
        match k {
            102 if v.starts_with('{') => depth += 1,
            102 if v == "}" => depth = depth.saturating_sub(1),
            330 if depth == 0 => return Some(v),
            _ => (),
        }
    }
    None
}

pub fn is_query(s: &str) -> bool {
    s == "layers"
        || s.starts_with("layers(")
        || s.starts_with("entities(")
        || s.starts_with("classify(")
        || s.starts_with("geometry(")
}

struct Filter {
    layers: bool,
    geometry: bool,
    offset: usize,
    limit: usize,
    fields: BTreeMap<String, String>,
    profile_path: Option<String>,
    category: Option<String>,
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
        if !matches!(
            c.op.as_str(),
            "entities" | "layers" | "classify" | "geometry"
        ) {
            return err("QUERY", "Ожидается entities(...) или layers");
        }
        let classify = c.op == "classify";
        c.check(0, 0, if classify {
            "profile category type layer block layout handle tag text source role view limit offset"
        } else {
            "type layer block layout handle tag text source role view limit offset"
        })?;
        let mut f = Self {
            layers: c.op == "layers",
            geometry: c.op == "geometry",
            offset: 0,
            limit: 25,
            fields: BTreeMap::new(),
            profile_path: None,
            category: None,
        };
        for (key, value) in c.kw {
            if key == "profile" {
                let path = value.string()?;
                if path.is_empty() || path.len() > 512 {
                    return err("ARGUMENT", "Нужен путь к профилю");
                }
                f.profile_path = Some(path.to_owned());
            } else if key == "category" {
                let name = value.string()?.to_lowercase();
                if !valid_category(&name) {
                    return err("ARGUMENT", "Invalid category");
                }
                f.category = Some(name);
            } else if matches!(key.as_str(), "limit" | "offset") {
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
        if classify {
            if f.profile_path.is_none() {
                return err("ARGUMENT", "classify требует profile");
            }
            f.fields
                .entry("layout".into())
                .or_insert_with(|| "model".into());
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

pub fn profile_path(query: &str) -> Result<Option<String>> {
    if !query.starts_with("classify(") {
        return Ok(None);
    }
    Ok(Filter::parse(query, None, None)?.profile_path)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    version: u8,
    rules: Vec<ProfileRule>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileRule {
    category: String,
    layer: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    block: Option<String>,
}

fn valid_category(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

impl Profile {
    fn parse(raw: &str) -> Result<Self> {
        let mut profile: Self = serde_json::from_str(raw).map_err(|e| {
            Error::new(
                "REFERENCE_PROFILE",
                format!("Invalid reference profile: {e}"),
            )
        })?;
        if profile.version != 1 || !(1..=128).contains(&profile.rules.len()) {
            return err(
                "REFERENCE_PROFILE",
                "Use profile version 1 and 1 to 128 rules",
            );
        }
        for rule in &mut profile.rules {
            if !valid_category(&rule.category)
                || matches!(rule.category.as_str(), "unclassified" | "ambiguous")
                || (rule.layer.is_none() && rule.block.is_none())
            {
                return err(
                    "REFERENCE_PROFILE",
                    "A rule needs a category and a layer or block matcher",
                );
            }
            for value in [&mut rule.layer, &mut rule.kind, &mut rule.block]
                .into_iter()
                .flatten()
            {
                if value.is_empty() || value.len() > 512 {
                    return err("REFERENCE_PROFILE", "A matcher must contain 1 to 512 bytes");
                }
                *value = value.to_lowercase();
            }
        }
        Ok(profile)
    }

    fn classify<'a>(&'a self, row: &Row<'_>) -> &'a str {
        let layer = row.layer.to_lowercase();
        let kind = row.kind.to_lowercase();
        let block = row.block.to_lowercase();
        let mut rank = 0;
        let mut category = "unclassified";
        for rule in &self.rules {
            let selectors = [
                (&rule.layer, &layer),
                (&rule.kind, &kind),
                (&rule.block, &block),
            ];
            if !selectors
                .iter()
                .all(|(value, actual)| value.as_ref().is_none_or(|v| v == *actual))
            {
                continue;
            }
            let specificity = selectors
                .iter()
                .filter(|(value, _)| value.is_some())
                .count();
            if specificity > rank {
                rank = specificity;
                category = &rule.category;
            } else if specificity == rank && category != rule.category {
                category = "ambiguous";
            }
        }
        category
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
    // The full record also contains the ATTRIB / VERTEX chain and SEQEND.
    full: Tags<'a>,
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
            full: g,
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
            .skip_while(|p| {
                !(p.0 == 1001
                    && (p.1.eq_ignore_ascii_case("CADBEREIT")
                        || p.1.eq_ignore_ascii_case("ARCHIPIPE")))
            })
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
        if self.kind == "INSERT" {
            v["rotation_deg"] = json!(number(self.tags, 50).unwrap_or(0.));
            v["scale"] = json!([41, 42, 43].map(|n| number(self.tags, n).unwrap_or(1.)));
            v["normal"] = json!(
                [210, 220, 230].map(|n| number(self.tags, n).unwrap_or(if n == 230 {
                    1.
                } else {
                    0.
                }))
            );
        }
        if matches!(self.kind, "CIRCLE" | "ARC") {
            v["radius"] = json!(number(self.tags, 40));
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
    inspect_with_profile(raw, q, id, view, None)
}

pub fn inspect_classified(
    raw: &str,
    q: &str,
    id: Option<&str>,
    view: Option<&str>,
    profile: &str,
) -> Result<Value> {
    let profile = Profile::parse(profile)?;
    inspect_with_profile(raw, q, id, view, Some(&profile))
}

fn inspect_with_profile(
    raw: &str,
    q: &str,
    id: Option<&str>,
    view: Option<&str>,
    profile: Option<&Profile>,
) -> Result<Value> {
    let f = Filter::parse(q, id, view)?;
    if f.profile_path.is_some() != profile.is_some() {
        return err(
            "QUERY",
            "classify is available for external DWG and DXF files",
        );
    }
    let doc = Document::parse(raw)?;
    let mut categories = BTreeMap::<&str, usize>::new();
    let units = doc.units;
    let mut total = 0usize;
    let mut hits = Vec::new();
    let mut layers = BTreeMap::<&str, BTreeMap<&str, usize>>::new();
    let mut response_bytes = 0;
    doc.walk(|row| {
        if !row.matches(&f) {
            return Ok(());
        }
        let category = if let Some(profile) = profile {
            budget::spend(profile.rules.len())?;
            let category = profile.classify(&row);
            *categories.entry(category).or_default() += 1;
            if f.category
                .as_deref()
                .is_some_and(|wanted| wanted != category)
            {
                return Ok(());
            }
            Some(category)
        } else {
            None
        };
        total += 1;
        if f.layers {
            *layers
                .entry(row.layer)
                .or_default()
                .entry(row.kind)
                .or_default() += 1;
        } else if total > f.offset && hits.len() < f.limit && response_bytes < 192 * 1024 {
            let mut result = row.result();
            reference::geometry(&row, &mut result, f.geometry);
            if let Some(category) = category {
                result["category"] = json!(category);
            }
            let bytes = result.to_string().len();
            if bytes > 256 * 1024 {
                return Err(Error::new("LIMIT", "Слишком много данных одного объекта"));
            }
            response_bytes += bytes;
            hits.push(result);
        }
        Ok(())
    })?;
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
    if profile.is_some() {
        result["category_counts"] = json!(categories);
    }
    Ok(result)
}

struct Document<'a> {
    pairs: Vec<(i32, &'a str)>,
    layouts: BTreeMap<&'a str, &'a str>,
    units: i32,
}
impl<'a> Document<'a> {
    fn parse(raw: &'a str) -> Result<Self> {
        if raw.len() > 32 * 1024 * 1024 {
            return err("LIMIT", "Слишком большой чертёж");
        }
        let pairs = inspection_pairs(raw, 1_000_000)?;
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
                    if name.len() > 512 || owner.len() > 64 {
                        return err("LIMIT", "Layout name or handle too long");
                    }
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
        Ok(Self {
            pairs,
            layouts,
            units,
        })
    }
    fn walk<'d>(&'d self, mut visit: impl FnMut(Row<'d>) -> Result<()>) -> Result<()> {
        let layouts = &self.layouts;
        let mut section = "";
        let mut space = None;
        let mut iter = self.pairs.chunk_by(|_, b| b.0 != 0).peekable();
        let mut index = 0;
        let mut expanded_names = 0;
        while let Some(g) = iter.next() {
            let start = index;
            index += g.len();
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
                    if name.len() > 512 {
                        return err("LIMIT", "Block name too long");
                    }
                    space = owner(g).and_then(|h| layouts.get(h).copied()).or_else(|| {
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
                .or_else(|| owner(g).and_then(|h| layouts.get(h).copied()))
                .unwrap_or(if get(g, 67) == Some("1") {
                    "Paper"
                } else {
                    "Model"
                });
            expanded_names += layout.len();
            if expanded_names > 8 * 1024 * 1024
                || layout.len() > 512
                || kind.len() > 96
                || get(g, 8).is_some_and(|s| s.len() > 512)
                || (kind == "INSERT" && get(g, 2).is_some_and(|s| s.len() > 512))
            {
                return err("LIMIT", "Layout or entity label budget exceeded");
            }
            let mut row = Row::new(g, layout);
            if kind == "INSERT" {
                while let Some(tags) = iter.next_if(|tags| tags[0] == (0, "ATTRIB")) {
                    index += tags.len();
                    row.attrs
                        .push((get(tags, 2).unwrap_or(""), get(tags, 1).unwrap_or("")));
                }
                // The DWG adapter may serialize INSERT XDATA after its attributes.
                if let Some(seq) = iter.next_if(|next| next[0] == (0, "SEQEND")) {
                    index += seq.len();
                    if row.view.is_empty() && owner(seq) == get(g, 5) {
                        let mut src = Row::provenance(seq);
                        row.view = src.next().unwrap_or("");
                        row.role = src.next().unwrap_or("");
                        row.ids = src.collect();
                    }
                }
            } else if kind == "POLYLINE" {
                while let Some(tags) = iter.next_if(|tags| tags[0] == (0, "VERTEX")) {
                    index += tags.len();
                }
                if let Some(seq) = iter.next_if(|tags| tags[0] == (0, "SEQEND")) {
                    index += seq.len();
                }
            }
            row.full = &self.pairs[start..index];
            visit(row)?;
        }
        Ok(())
    }
}
