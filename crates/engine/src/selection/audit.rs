//! Drawing review is a read-only list of findings for a person to check.
//! An overlap may be intentional. Never turn a finding into an erase action.
use super::*;

#[derive(Eq, PartialEq, Ord, PartialOrd)]
enum Geometry {
    Line([u64; 3], [u64; 3]),
    Circle([u64; 3], u64),
}
fn bits(n: f64) -> u64 {
    if n == 0. { 0 } else { n.to_bits() }
}
fn coord(g: Tags<'_>, k: i32) -> Option<[u64; 3]> {
    let z = if get(g, k + 20).is_some() {
        number(g, k + 20)?
    } else {
        0.
    };
    Some([bits(number(g, k)?), bits(number(g, k + 10)?), bits(z)])
}
fn geometry(row: &Row<'_>) -> Option<Geometry> {
    let g = row.tags;
    match row.kind {
        "LINE" => {
            let a = coord(g, 10)?;
            let b = coord(g, 11)?;
            Some(Geometry::Line(a.min(b), a.max(b)))
        }
        "CIRCLE"
            if number(g, 210).unwrap_or(0.) == 0.
                && number(g, 220).unwrap_or(0.) == 0.
                && number(g, 230).unwrap_or(1.) == 1. =>
        {
            let r = number(g, 40).filter(|v| *v > 0.)?;
            Some(Geometry::Circle(coord(g, 10)?, bits(r)))
        }
        _ => None,
    }
}
fn handle<'a>(g: Tags<'a>) -> Option<&'a str> {
    let h = get(g, 5)?;
    (h.len() <= 16
        && h.bytes().all(|b| b.is_ascii_hexdigit())
        && u64::from_str_radix(h, 16).unwrap_or(0) > 0)
        .then_some(h)
}
pub(super) fn check(doc: &Document<'_>, layout: Option<&str>, page: Page) -> Result<Value> {
    let mut names = Set::new();
    definitions(doc, |name, _| {
        names.insert(name);
        Ok(())
    })?;
    let mut total = 0usize;
    let mut checked = 0;
    let mut counts = Map::<&'static str, usize>::new();
    let mut entries = Vec::new();
    let mut ids = Map::new();
    let mut seen = Map::new();
    let mut index = 0usize;
    let target = layout.map(str::to_lowercase);
    doc.walk(|row| {
        let i = index;
        index += 1;
        let h = handle(row.tags);
        let duplicate_id = h.and_then(|id| ids.insert(id.to_ascii_uppercase(), i));
        if target
            .as_ref()
            .is_some_and(|s| *s != row.layout.to_lowercase())
        {
            return Ok(());
        }
        checked += 1;
        let mut flag = |rule: &'static str, other: Option<usize>| {
            *counts.entry(rule).or_default() += 1;
            if total >= page.offset && entries.len() < page.limit {
                entries.push(
                    json!({"rule":rule,"handle":h,"index":i,"related_index":other,
                    "layout":row.layout,"type":row.kind,"layer":row.layer}),
                );
            }
            total += 1;
        };
        if h.is_none() {
            flag("invalid_handle", None);
        }
        if duplicate_id.is_some() {
            flag("duplicate_handle", duplicate_id);
        }
        let g = row.tags;
        match row.kind {
            "LINE" if coord(g, 10).is_none() || coord(g, 11).is_none() => {
                flag("invalid_geometry", None)
            }
            "CIRCLE" | "ARC" if number(g, 40).is_none_or(|v| v <= 0.) => {
                flag("invalid_radius", None)
            }
            "ARC" | "LWPOLYLINE" | "POLYLINE" if length(&row) == Some(0.) => {
                flag("zero_length", None)
            }
            "TEXT" | "MTEXT" if row.text.trim().is_empty() => flag("empty_text", None),
            "DIMENSION" if get(g, 1).is_some_and(|s| !s.is_empty() && !s.contains("<>")) => {
                flag("dimension_override", None);
            }
            "INSERT" => {
                if !names.contains(&row.block.to_uppercase()) {
                    flag("missing_block", None);
                }
                if (41..=43).any(|k| number(g, k) == Some(0.)) {
                    flag("zero_scale", None);
                }
                let mut tags = Set::new();
                if row
                    .attrs
                    .iter()
                    .any(|(tag, _)| tag.trim().is_empty() || !tags.insert(tag.to_uppercase()))
                {
                    flag("invalid_tag", None);
                }
            }
            _ => {}
        }
        if let Some(key) = geometry(&row) {
            if matches!(key,Geometry::Line(a,b) if a==b) {
                flag("zero_length", None);
            }
            let first = seen
                .entry((row.layout.to_lowercase(), row.layer.to_lowercase(), key))
                .or_insert(i);
            if *first != i {
                flag("coincident", Some(*first));
            }
        }
        budget::spend(row.full.len() + 1)
    })?;
    let mut result = json!({"checked_entities":checked,"insunits":doc.units,"unitless":doc.units==0,
        "scope":"top_level","counts":counts,"automatic_repairs":false});
    Page {
        offset: 0,
        limit: page.limit,
    }
    .put(&mut result, "findings", entries.len(), entries.into_iter())?;
    let next = page.offset + result["findings"].as_array().map_or(0, Vec::len);
    result["total"] = json!(total);
    result["offset"] = json!(page.offset);
    result["next"] = json!((next < total).then_some(next));
    Ok(result)
}
