//! Read-only analysis of a drawing or an explicit set of project-relative files.
//! The caller owns all file access. No embedded paths in CAD data are opened.
use super::{Document, Profile, Row, Tags, get, number, valid_category};
use crate::{
    Error, Result, budget, err,
    lang::{Call, Expr, expression},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap as Map, BTreeSet as Set};

#[path = "assemblies.rs"]
mod assemblies;
#[path = "audit.rs"]
mod audit;
#[path = "compare.rs"]
mod compare;
pub use compare::change_index;
#[path = "groups.rs"]
mod groups;
#[path = "scene.rs"]
mod scene;
#[path = "trace.rs"]
pub mod trace;
pub use scene::build as drawing_scene;
pub(super) use scene::geometry;
use scene::length;
#[path = "register.rs"]
mod register;

pub enum Source {
    Drawing,
    Manifest,
    Profile,
    Register,
}

pub fn accepts(query: &str) -> bool {
    matches!(query, "inventory" | "groups" | "audit" | "editable")
        || [
            "audit(",
            "editable(",
            "inventory(",
            "compare(",
            "assemblies(",
            "attributes(",
            "groups(",
        ]
        .iter()
        .any(|op| query.starts_with(op))
}

pub fn run(
    path: &str,
    query: &str,
    mut load: impl FnMut(&str, Source) -> Result<String>,
) -> Result<Value> {
    if query.len() > 4096 {
        return err("LIMIT", "Reference query exceeds 4096 bytes");
    }
    let Expr::Call(call) = expression(match query {
        "inventory" => "inventory()",
        "groups" => "groups()",
        "audit" => "audit()",
        "editable" => "editable()",
        _ => query,
    })?
    else {
        return err("QUERY", "Expected a reference query");
    };
    let page = Page::new(&call)?;
    let rule_file = call.kw.get("profile").map(Expr::string).transpose()?;
    if rule_file.is_some() && !matches!(call.op.as_str(), "assemblies" | "inventory" | "groups") {
        return err("ARGUMENT", "This query does not accept a profile");
    }
    let profile = rule_file
        .map(|file| Profile::parse(&load(file, Source::Profile)?))
        .transpose()?;
    let result = match call.op.as_str() {
        "editable" => {
            call.check(0, 0, "type limit offset")?;
            let filter = call
                .kw
                .get("type")
                .map(Expr::string)
                .transpose()?
                .unwrap_or("all");
            if !matches!(filter, "block" | "layer" | "all") {
                return err("ARGUMENT", "Use type=block or type=layer");
            }
            let raw = load(path, Source::Drawing)?;
            let scene = drawing_scene(&raw)?;
            let native = path.to_ascii_lowercase().ends_with(".dwg");
            let mut rows = Vec::new();
            if filter != "block" {
                for l in scene["layers"].as_array().unwrap() {
                    if l["locked"] == true
                        || l["off"] == true
                        || l["implicit"] == true
                        || l["name"]
                            .as_str()
                            .is_none_or(|s| s.trim().is_empty() || s.contains('|'))
                    {
                        continue;
                    }
                    rows.push(
                        json!({"type":"layer","name":l["name"],"aci":l["aci"],"plot":l["plot"]}),
                    );
                }
            }
            if filter != "layer" {
                for b in scene["blocks"].as_array().unwrap() {
                    if b["insertable"] != true {
                        continue;
                    }
                    rows.push(json!({"type":"block","name":b["name"],"base":b["base"],"members":b["items"].as_array().unwrap().len()}));
                }
            }
            let mut result = json!({"insunits":scene["insunits"],"new_entities_space":"Model","requires_autocad":native,
                "additions":if native{json!({"model":true,"text":true,"dimension":true,"custom_dimension_height":true})}else{scene["additions"].clone()}});
            page.put(&mut result, "items", rows.len(), rows.into_iter())?;
            result
        }
        "audit" => {
            call.check(0, 0, "layout offset limit")?;
            let layout = call.kw.get("layout").map(Expr::string).transpose()?;
            if layout.is_some_and(|s| s.trim().is_empty()) {
                return err("ARGUMENT", "Empty layout");
            }
            let raw = load(path, Source::Drawing)?;
            audit::check(&Document::parse(&raw)?, layout, page)?
        }
        "inventory" => {
            call.check(0, 0, "profile layout type category min_files limit offset")?;
            let paths = if path.to_ascii_lowercase().ends_with(".json") {
                let manifest: Manifest = serde_json::from_str(&load(path, Source::Manifest)?)
                    .map_err(|e| Error::new("REFERENCE_SET", e.to_string()))?;
                manifest.paths()?
            } else {
                vec![path.to_owned()]
            };
            inventory(&call, profile.as_ref(), page, paths, |file| {
                load(file, Source::Drawing)
            })?
        }
        "assemblies" => {
            call.check(0, 0, "profile anchor members radius handle at limit offset")?;
            let profile = profile
                .as_ref()
                .ok_or_else(|| Error::new("ARGUMENT", "assemblies requires profile"))?;
            assemblies::analyze(&call, profile, page, &load(path, Source::Drawing)?)?
        }
        "groups" => {
            call.check(0, 0, "name handle profile category limit offset")?;
            groups::report(&call, profile.as_ref(), page, &load(path, Source::Drawing)?)?
        }
        "attributes" => {
            call.check(0, 0, "csv alias")?;
            // Studio only knows the local display name. An alias matches the
            // DRAWING cell, never a path that the native process may open.
            let alias = call.kw.get("alias").map(Expr::string).transpose()?;
            if let Some(name) = alias
                && (name.is_empty()
                    || name.len() > 1024
                    || name.contains(['\\', '/', ':'])
                    || name.chars().any(char::is_control)
                    || !name.rsplit_once('.').is_some_and(|(_, ext)| {
                        path.rsplit_once('.')
                            .is_some_and(|(_, p)| ext.eq_ignore_ascii_case(p))
                    }))
            {
                return err(
                    "ARGUMENT",
                    "Use a file name with the original extension for alias",
                );
            }
            let csv = load(call.get("csv")?.string()?, Source::Register)?;
            let mut plan =
                register::plan(alias.unwrap_or(path), &csv, &load(path, Source::Drawing)?)?;
            if let Some(name) = alias {
                plan["register_alias"] = json!(name);
            }
            plan
        }
        "compare" => {
            call.check(0, 0, "other limit offset")?;
            let other = call.get("other")?.string()?;
            compare::analyze(
                &load(path, Source::Drawing)?,
                &load(other, Source::Drawing)?,
                other,
                page,
            )?
        }
        _ => return err("QUERY", "Unknown reference query"),
    };
    budget::spend(1)?;
    if result.to_string().len() > 448 * 1024 {
        return err(
            "LIMIT",
            "Reference response too large. Reduce the page or set size.",
        );
    }
    Ok(result)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    drawings: Vec<String>,
}
impl Manifest {
    fn paths(self) -> Result<Vec<String>> {
        if self.version != 1 || !(1..=16).contains(&self.drawings.len()) {
            return err("REFERENCE_SET", "Use version 1 and 1 to 16 drawings");
        }
        let mut keys = Set::new();
        for path in &self.drawings {
            let normalized = path.replace('\\', "/").to_lowercase();
            let key = normalized
                .split('/')
                .filter(|s| !matches!(*s, "" | "."))
                .collect::<Vec<_>>()
                .join("/");
            if !keys.insert(key) {
                return err("REFERENCE_SET", "Duplicate drawing in set");
            }
        }
        Ok(self.drawings)
    }
}

fn integer(call: &Call, key: &str, default: usize, min: usize, max: usize) -> Result<usize> {
    let Some(value) = call.kw.get(key) else {
        return Ok(default);
    };
    if let Expr::Num(n) = value
        && n.fract() == 0.
        && (min as f64..=max as f64).contains(n)
    {
        return Ok(*n as usize);
    }
    err(
        "ARGUMENT",
        format!("{key} must be an integer in {min}..{max}"),
    )
}

#[derive(Clone, Copy)]
struct Page {
    offset: usize,
    limit: usize,
}
impl Page {
    fn new(call: &Call) -> Result<Self> {
        Ok(Self {
            offset: integer(call, "offset", 0, 0, 1_000_000)?,
            limit: integer(call, "limit", 25, 1, 100)?,
        })
    }
    fn put(
        self,
        result: &mut Value,
        key: &str,
        total: usize,
        items: impl Iterator<Item = Value>,
    ) -> Result<()> {
        let mut rows = Vec::new();
        let mut bytes = 0;
        for row in items.skip(self.offset).take(self.limit) {
            let size = row.to_string().len();
            if size > 256 * 1024 {
                return err("LIMIT", "A single row exceeds the response limit");
            }
            if bytes + size > 256 * 1024 {
                break;
            }
            bytes += size;
            rows.push(row);
        }
        let end = self.offset + rows.len();
        result["total"] = json!(total);
        result["offset"] = json!(self.offset);
        result["next"] = json!((end < total).then_some(end));
        result[key] = Value::Array(rows);
        Ok(())
    }
}

#[derive(Default)]
struct Group {
    names: (String, String),
    quantities: Map<i32, (f64, f64, usize, usize)>,
    count: usize,
    counts: Map<usize, usize>,
    example: Option<String>,
    tags: Set<String>,
}
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Selector {
    layer: String,
    kind: String,
    block: String,
    category: String,
}
fn inventory(
    call: &Call,
    profile: Option<&Profile>,
    page: Page,
    paths: Vec<String>,
    mut load: impl FnMut(&str) -> Result<String>,
) -> Result<Value> {
    let layout = call.text("layout", "Model")?;
    let kind = call.text("type", "")?;
    let category = call.text("category", "")?;
    if layout.trim().is_empty()
        || (call.kw.contains_key("category") && (profile.is_none() || !valid_category(&category)))
    {
        return err(
            "ARGUMENT",
            "Specify a layout and use category with a profile",
        );
    }
    let min = integer(call, "min_files", 1, 1, paths.len())?;
    let mut groups = Map::<Selector, Group>::new();
    let mut counts = Map::<&str, usize>::new();
    let mut reports = Vec::new();
    let mut matched = 0;
    let mut bytes = 0;
    let target = layout.to_lowercase();
    for (i, path) in paths.iter().enumerate() {
        budget::spend(1)?;
        let raw = load(path)?;
        bytes += raw.len();
        if bytes > 64 * 1024 * 1024 {
            return err("LIMIT", "Decoded drawing set exceeds 64 MiB");
        }
        let doc = Document::parse(&raw)?;
        let space_units = if target == "model" {
            doc.units
        } else {
            scene::paper_units(&doc).get(&target).copied().unwrap_or(0)
        };
        let mut file_counts = Map::<&str, usize>::new();
        let mut selected = 0;
        let mut in_layout = 0;
        doc.walk(|row| {
            if row.layout.to_lowercase() != target {
                return Ok(());
            }
            in_layout += 1;
            if !kind.is_empty() && !row.kind.eq_ignore_ascii_case(&kind) {
                return Ok(());
            }
            let cat = if let Some(profile) = profile {
                budget::spend(profile.rules.len())?;
                let role = profile.classify(&row);
                *counts.entry(role).or_default() += 1;
                *file_counts.entry(role).or_default() += 1;
                role
            } else {
                ""
            };
            if !category.is_empty() && cat != category {
                return Ok(());
            }
            if [row.kind, row.layer, row.block]
                .iter()
                .any(|s| s.len() > 512)
            {
                return err("LIMIT", "Entity name is too long for a reference selector");
            }
            let key = Selector {
                layer: row.layer.to_lowercase(),
                kind: row.kind.into(),
                block: row.block.to_lowercase(),
                category: cat.into(),
            };
            let group = groups.entry(key).or_default();
            if group.count == 0 {
                group.names = (row.layer.into(), row.block.into());
                group.example = get(row.tags, 5).map(str::to_owned);
            }
            let (len, area) = scene::metrics(&row);
            let q = group.quantities.entry(space_units).or_default();
            if let Some(len) = len {
                q.0 += len;
                q.2 += 1;
            }
            if let Some(area) = area {
                q.1 += area;
                q.3 += 1;
            }
            group.count += 1;
            *group.counts.entry(i).or_default() += 1;
            for (tag, _) in row.attrs {
                if !tag.is_empty() {
                    group.tags.insert(tag.to_string());
                }
            }
            if groups.len() > 25000 {
                return err("LIMIT", "Too many distinct selectors");
            }
            selected += 1;
            Ok(())
        })?;
        matched += selected;
        reports.push(
            json!({"drawing":path,"insunits":doc.units,"layout_units":space_units,"layout_entities":in_layout,
            "matched":selected,"category_counts":file_counts}),
        );
    }
    let mut groups: Vec<_> = groups
        .into_iter()
        .filter(|(_, group)| group.counts.len() >= min)
        .collect();
    groups.sort_by(|(a, x), (b, y)| {
        (y.counts.len(), y.count)
            .cmp(&(x.counts.len(), x.count))
            .then_with(|| a.cmp(b))
    });
    let mut result = json!({"layout":layout,"drawings":reports,"matched_entities":matched,
        "category_counts":counts,"min_files":min,"scope":"top_level"});
    page.put(
        &mut result,
        "groups",
        groups.len(),
        groups.into_iter().map(|(key, g)| {
            let mut selector = json!({"layer":g.names.0,"type":key.kind});
            if !key.block.is_empty() {
                selector["block"] = json!(g.names.1);
            }
            let mut row = json!({"selector":selector, "count":g.count,"file_count":g.counts.len(),
            "by_file":g.counts,"example_handle":g.example, "attribute_tags":g.tags});
            row["quantities"]=json!(g.quantities.into_iter().filter(|(_,q)|q.2+q.3>0).map(|(unit,q)|
                json!({"insunits":unit,"length_xy":q.0,"area_xy":q.1,"length_count":q.2,"area_count":q.3})).collect::<Vec<_>>());
            if !key.category.is_empty() {
                row["category"] = json!(key.category);
            }
            row
        }),
    )?;
    Ok(result)
}

pub(super) fn definitions<'d>(
    doc: &'d Document<'_>,
    mut visit: impl FnMut(String, Tags<'d>) -> Result<()>,
) -> Result<()> {
    let mut in_blocks = false;
    let mut start = None;
    let mut pos = 0;
    for g in doc.pairs.chunk_by(|_, b| b.0 != 0) {
        match g[0] {
            (0, "SECTION") => in_blocks = get(g, 2) == Some("BLOCKS"),
            (0, "ENDSEC") => in_blocks = false,
            (0, "BLOCK") if in_blocks => {
                if start.is_some() {
                    return err("DXF_FORMAT", "Nested BLOCK header");
                }
                let name = get(g, 2).unwrap_or("");
                let upper = name.to_uppercase();
                if !upper.starts_with("*PAPER_SPACE")
                    && upper != "*MODEL_SPACE"
                    && !super::owner(g).is_some_and(|h| doc.layouts.contains_key(h))
                {
                    if name.is_empty() || name.len() > 512 {
                        return err("DXF_FORMAT", "Invalid block name");
                    }
                    start = Some((pos, upper));
                }
            }
            (0, "ENDBLK") if in_blocks => {
                if let Some((first, name)) = start.take() {
                    visit(name, &doc.pairs[first..pos + g.len()])?;
                }
            }
            _ => (),
        }
        pos += g.len();
    }
    if start.is_some() {
        return err("DXF_FORMAT", "Incomplete block definition");
    }
    Ok(())
}
