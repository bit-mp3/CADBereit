//! Small, guarded text-DXF patches. Keep every other byte of the source,
//! including unrecognised records and line endings, then parse the revision.
use super::*;
use std::collections::BTreeSet;

// Permit references to local static definitions only. Dynamic, external,
// anonymous and attributed blocks require their own insertion semantics.
fn simple_block(name: &str, tags: Tags<'_>) -> bool {
    let header = tags.chunk_by(|_, b| b.0 != 0).next().unwrap_or(&[]);
    let lower = name.to_lowercase();
    !name.trim().is_empty()
        && name.len() <= 255
        && !name.starts_with('*')
        && !name.contains(['|', '/', '\\', ':'])
        && !name.contains("..")
        && ![".dxf", ".dwg", ".dwt"].iter().any(|s| lower.ends_with(s))
        && number(header, 70).unwrap_or_default() == 0.
        // ACadSharp also emits the local name in code 1. Never accept
        // a different reference path, even if an XREF flag is missing.
        && get(header, 1).is_none_or(|v| v.is_empty() || v == name)
        && !tags.iter().any(|p| {
            matches!(
                *p,
                (0, "ATTDEF" | "ATTRIB" | "ACAD_PROXY_ENTITY")
                    | (360, _)
                    | (102, "{ACAD_XDICTIONARY")
            )
        })
}

// Certify the complete reference tree, not just the outer name. Resolve
// leaves first so cycles, missing definitions and chains that exceed the
// viewer's expansion budget can never become available for insertion.
pub(super) fn local_blocks(doc: &Document<'_>) -> Result<BTreeSet<String>> {
    let mut records = BTreeMap::new();
    for tags in doc
        .pairs
        .chunk_by(|_, b| b.0 != 0)
        .filter(|g| g[0] == (0, "BLOCK_RECORD"))
    {
        let name = get(tags, 2).unwrap_or_default().to_uppercase();
        let data = tags.iter().any(|(k, v)| {
            *k == 360
                || *k == 102 && v.starts_with("{ACAD_XDICTIONARY")
                || *k == 1001 && v.to_ascii_uppercase().contains("DYNAMICBLOCK")
        });
        let id = get(tags, 5).filter(|_| !data);
        records.entry(name).and_modify(|v| *v = None).or_insert(id);
    }
    let mut pending = BTreeMap::new();
    let mut names = BTreeSet::new();
    reference::definitions(doc, |key, tags| {
        if !names.insert(key.clone()) {
            return err("DXF_APPEND", "Duplicate block name");
        }
        let name = get(tags, 2).unwrap_or_default();
        let Some(Some(id)) = records.get(&key) else {
            return Ok(());
        };
        let mut parts = tags.chunk_by(|_, b| b.0 != 0);
        let Some(header) = parts.next() else {
            return Ok(());
        };
        if !simple_block(name, tags)
            || get(header, 330).is_some_and(|s| !s.eq_ignore_ascii_case(id))
        {
            return Ok(());
        }
        let mut children = Vec::new();
        let mut count = 0usize;
        for g in parts {
            match g[0].1 {
                "ENDBLK" => break,
                "INSERT" => {
                    if number(g, 66).unwrap_or(0.) != 0.
                        || number(g, 70).unwrap_or(1.) != 1.
                        || number(g, 71).unwrap_or(1.) != 1.
                    {
                        return Ok(());
                    }
                    children.push(get(g, 2).unwrap_or_default().to_uppercase());
                }
                "ACAD_TABLE" | "IMAGE" | "WIPEOUT" | "PDFUNDERLAY" | "DGNUNDERLAY"
                | "DWFUNDERLAY" | "OLE2FRAME" | "MINSERT" => return Ok(()),
                _ => (),
            }
            count += 1;
        }
        if count > 0 {
            pending.insert(key, (name.to_owned(), count, children));
        }
        Ok(())
    })?;
    let mut sizes: BTreeMap<String, usize> = BTreeMap::new();
    let mut result = BTreeSet::new();
    for _ in 0..12 {
        let mut next = Vec::new();
        pending.retain(|key, (name, count, children)| {
            let Some(size) = children
                .iter()
                .try_fold(*count, |n, child| n.checked_add(*sizes.get(child)?))
            else {
                return true;
            };
            if size <= 10000 {
                next.push((key.clone(), size));
                result.insert(name.clone());
            }
            false
        });
        if next.is_empty() {
            break;
        }
        sizes.extend(next);
    }
    Ok(result)
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Edit {
    Move {
        handle: String,
        old: [f64; 2],
        delta: [f64; 2],
    },
    SetText {
        handle: String,
        old: String,
        value: String,
    },
    SetAttribute {
        handle: String,
        tag: String,
        old: String,
        value: String,
    },
    SetRadius {
        handle: String,
        old: f64,
        value: f64,
    },
    SetTextHeight {
        handle: String,
        old: f64,
        value: f64,
    },
    SetLayer {
        handle: String,
        old: String,
        value: String,
    },
    SetLine {
        handle: String,
        old: [[f64; 2]; 2],
        value: [[f64; 2]; 2],
    },
    SetPolyline {
        handle: String,
        old: Vec<[f64; 2]>,
        value: Vec<[f64; 2]>,
        closed: bool,
    },
}
impl Edit {
    fn changes_points(&self) -> bool {
        matches!(
            self,
            Self::SetLine { .. } | Self::SetPolyline { .. } | Self::Move { .. }
        )
    }
    fn handle(&self) -> &str {
        match self {
            Self::Move { handle, .. }
            | Self::SetText { handle, .. }
            | Self::SetAttribute { handle, .. }
            | Self::SetTextHeight { handle, .. }
            | Self::SetLayer { handle, .. }
            | Self::SetLine { handle, .. }
            | Self::SetPolyline { handle, .. }
            | Self::SetRadius { handle, .. } => handle,
        }
    }
    fn replacement<'d>(
        &self,
        row: &Row<'d>,
        verify: bool,
        locked: &BTreeSet<String>,
        destinations: &BTreeSet<&str>,
    ) -> Result<(&'d str, String)> {
        let bad = || {
            Error::new(
                "DXF_PATCH",
                "Unsupported target, repeated tag or missing field",
            )
        };
        let text = |g: Tags<'d>, old: &str, value: &str| -> Result<(&'d str, String)> {
            if value.encode_utf16().count() > 255
                || value.chars().any(|c| c.is_control())
                || [value, old]
                    .iter()
                    .any(|s| s.contains("%<") || s.contains(">%"))
                || g.iter().filter(|(k, _)| *k == 1).count() != 1
                || get(g, 101).is_some()
            {
                return Err(bad());
            }
            let actual = get(g, 1).ok_or_else(bad)?;
            if actual != if verify { value } else { old } {
                return err("SOURCE_CHANGED", "Text does not match the expected value");
            }
            if value == old {
                return err("DXF_PATCH", "No change requested");
            }
            Ok((actual, value.to_owned()))
        };
        match self {
            Self::SetText { old, value, .. } if row.kind == "TEXT" && !value.trim().is_empty() => {
                text(row.tags, old, value)
            }
            Self::SetAttribute {
                tag, old, value, ..
            } if row.kind == "INSERT" && !tag.trim().is_empty() => {
                let mut found = row.full.chunk_by(|_, b| b.0 != 0).filter(|g| {
                    g[0] == (0, "ATTRIB")
                        && get(g, 2).is_some_and(|s| s.to_lowercase() == tag.to_lowercase())
                });
                let g = found.next().ok_or_else(bad)?;
                let layer = get(g, 8).unwrap_or("0");
                if found.next().is_some()
                    || number(g, 70).unwrap_or(0.) as u32 & 2 != 0
                    || locked.contains(&layer.to_lowercase())
                    || layer.contains('|')
                {
                    return Err(bad());
                }
                text(g, old, value)
            }
            Self::SetLayer { old, value, .. } => {
                if !destinations.contains(value.as_str())
                    || old.to_lowercase() == value.to_lowercase()
                    || row.tags.iter().filter(|(k, _)| *k == 8).count() != 1
                    || move_anchor(row).is_none()
                    || row.block.contains('|')
                {
                    return Err(bad());
                }
                let actual = get(row.tags, 8).ok_or_else(bad)?;
                if actual != if verify { value } else { old } {
                    return err("SOURCE_CHANGED", "Layer does not match the expected value");
                }
                Ok((actual, value.clone()))
            }
            Self::SetRadius { old, value, .. } | Self::SetTextHeight { old, value, .. }
                if matches!(
                    (self, row.kind),
                    (Self::SetRadius { .. }, "CIRCLE" | "ARC")
                        | (Self::SetTextHeight { .. }, "TEXT")
                ) =>
            {
                if *value <= 0.
                    || *value > 1e9
                    || old == value
                    || (row.kind == "TEXT"
                        && (move_anchor(row).is_none()
                            || matches!(number(row.tags, 72), Some(3. | 5.))))
                    || row.tags.iter().filter(|(k, _)| *k == 40).count() != 1
                {
                    return Err(bad());
                }
                if number(row.tags, 40) != Some(if verify { *value } else { *old }) {
                    return err("SOURCE_CHANGED", "Size does not match the expected value");
                }
                Ok((get(row.tags, 40).ok_or_else(bad)?, value.to_string()))
            }
            _ => Err(bad()),
        }
    }
}

// Edit only XY fields, keeping the original tag order and spelling of
// unchanged values. A bulge, width or vertex ID stays with its start point.
fn reshape<'a>(
    row: &Row<'a>,
    old: &[[f64; 2]],
    next: &[[f64; 2]],
    closed: bool,
    verify: bool,
) -> Result<Vec<(&'a str, String)>> {
    let bad = || {
        Error::new(
            "DXF_PATCH",
            "Invalid vertex count, coordinates or zero-length edge",
        )
    };
    if !(2..=1024).contains(&next.len())
        || old.len() != next.len()
        || old == next
        || next
            .iter()
            .flatten()
            .any(|v| !v.is_finite() || v.abs() > 1e9)
        || next
            .iter()
            .zip(next.iter().cycle().skip(1))
            .take(next.len() - usize::from(!closed))
            .any(|(a, b)| libm::hypot(a[0] - b[0], a[1] - b[1]) <= 1e-7)
        || move_anchor(row).is_none()
    {
        return Err(bad());
    }
    if row.kind == "LWPOLYLINE"
        && (number(row.tags, 70).unwrap_or_default() as u32 & 1 != 0) != closed
    {
        return err("SOURCE_CHANGED", "Polyline closure changed");
    }
    let mut changes = vec![];
    let mut counts = [0usize; 2];
    for &(k, raw) in row.tags {
        let axis = match k {
            10 | 20 => usize::from(k == 20),
            11 | 21 if row.kind == "LINE" => usize::from(k == 21),
            _ => continue,
        };
        let i = counts[axis];
        if i >= old.len()
            || raw.parse::<f64>().ok() != Some(if verify { next[i][axis] } else { old[i][axis] })
        {
            return err("SOURCE_CHANGED", "Entity vertices changed");
        }
        if old[i][axis] != next[i][axis] {
            changes.push((raw, next[i][axis].to_string()));
        }
        counts[axis] += 1;
    }
    if counts != [old.len(); 2] {
        return err("SOURCE_CHANGED", "Entity vertex count changed");
    }
    Ok(changes)
}

// Only rewrite known XY pairs. Codes 11/21 may be direction vectors
// (MTEXT, ELLIPSE), a second point (LINE) or a text alignment reference.
// The untouched Z coordinate, bulges, text style, XDATA and definition all
// remain in the source byte stream.
pub(super) fn move_anchor(row: &Row<'_>) -> Option<[f64; 2]> {
    if !matches!(
        row.kind,
        "LINE"
            | "CIRCLE"
            | "ARC"
            | "POINT"
            | "MTEXT"
            | "TEXT"
            | "INSERT"
            | "ELLIPSE"
            | "LWPOLYLINE"
    ) || row.full.iter().any(|(k, _)| matches!(k, 101 | 102 | 360))
        || row.layer.contains('|')
    {
        return None;
    }
    let start = [number(row.tags, 10)?, number(row.tags, 20)?];
    // Validate the same coordinate layout as the writer, without allocating a patch.
    translate(row, start, [0., 0.], true, &BTreeSet::new()).ok()?;
    Some(start)
}

fn translate<'a>(
    row: &Row<'a>,
    old: [f64; 2],
    delta: [f64; 2],
    verify: bool,
    locked: &BTreeSet<String>,
) -> Result<Vec<(&'a str, String)>> {
    let bad = || Error::new("DXF_PATCH", "Unsupported or ambiguous 2D translation");
    if !verify && delta == [0., 0.]
        || delta
            .iter()
            .chain(&old)
            .any(|n| !n.is_finite() || n.abs() > 1e9)
    {
        return Err(bad());
    }
    let mut changes = vec![];
    let mut first = true;
    for rec in row.full.chunk_by(|_, b| b.0 != 0) {
        let kind = rec[0].1;
        if kind == "SEQEND" {
            continue;
        }
        let layer = get(rec, 8).unwrap_or("0");
        if locked.contains(&layer.to_lowercase())
            || layer.contains('|')
            || rec.iter().any(|(k, _)| matches!(k, 101 | 102 | 360))
            || [210, 220, 230].iter().any(|&k| {
                get(rec, k).is_some() && number(rec, k) != Some(if k == 230 { 1. } else { 0. })
            })
        {
            return Err(bad());
        }
        let mut pairs = 1;
        match kind {
            "INSERT"
                if first
                    && !get(rec, 2).unwrap_or("").contains('|')
                    && [70, 71].iter().all(|&k| number(rec, k).unwrap_or(1.) == 1.) => {}
            "ATTRIB" if row.kind == "INSERT" && !first => {
                if number(rec, 72).unwrap_or_default() != 0.
                    || number(rec, 74).unwrap_or_default() != 0.
                {
                    pairs = 2;
                }
            }
            "TEXT" if first => {
                if number(rec, 72).unwrap_or_default() != 0.
                    || number(rec, 73).unwrap_or_default() != 0.
                {
                    pairs = 2;
                }
            }
            "LINE" if first => pairs = 2,
            "CIRCLE" | "ARC" | "POINT" | "MTEXT" | "ELLIPSE" if first => {}
            "LWPOLYLINE" if first => {
                let count = rec.iter().filter(|(k, _)| *k == 10).count();
                if !(2..=16384).contains(&count)
                    || number(rec, 90) != Some(count as f64)
                    || !rec
                        .iter()
                        .filter(|(k, _)| matches!(k, 10 | 20))
                        .enumerate()
                        .all(|(i, (k, _))| *k == if i % 2 == 0 { 10 } else { 20 })
                {
                    return Err(bad());
                }
                pairs = count;
            }
            _ => return Err(bad()),
        }
        let mut counts = [0usize; 2];
        for &(code, raw) in rec {
            let axis = match code {
                10 | 20 => usize::from(code == 20),
                11 | 21 if pairs == 2 && kind != "LWPOLYLINE" => usize::from(code == 21),
                _ => continue,
            };
            if kind != "LWPOLYLINE" && counts[axis] != usize::from(code == 11 || code == 21) {
                return Err(bad());
            }
            let n = raw
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && v.abs() <= 1e9)
                .ok_or_else(bad)?;
            let shift = delta[axis];
            if first && counts[axis] == 0 && n != if verify { old[axis] + shift } else { old[axis] }
            {
                return err(
                    "SOURCE_CHANGED",
                    "Move anchor no longer matches the original drawing",
                );
            }
            if shift != 0. {
                let next = if verify { n } else { n + shift };
                if next.abs() > 1e9 || !verify && next == n {
                    return Err(bad());
                }
                changes.push((raw, next.to_string()));
            }
            counts[axis] += 1;
        }
        if counts != [pairs, pairs] {
            return Err(bad());
        }
        first = false;
    }
    if !verify && changes.is_empty() {
        return Err(bad());
    }
    Ok(changes)
}

fn collect(
    raw: &str,
    edits: &BTreeMap<String, Vec<Edit>>,
    verify: bool,
) -> Result<BTreeMap<usize, (usize, String)>> {
    let doc = Document::parse(raw)?;
    let legacy = doc
        .pairs
        .windows(2)
        .find(|p| p[0] == (9, "$ACADVER") && p[1].0 == 1)
        .and_then(|p| p[1].1.strip_prefix("AC"))
        .and_then(|v| v.parse::<u32>().ok())
        .is_some_and(|version| version < 1021);
    let mut found = BTreeSet::new();
    let mut spans = BTreeMap::new();
    let mut locked = BTreeSet::new();
    let mut destinations = BTreeSet::new();
    let mut layer_names = BTreeSet::new();
    let mut ambiguous = BTreeSet::new();
    for g in doc
        .pairs
        .chunk_by(|_, b| b.0 != 0)
        .filter(|g| g[0] == (0, "LAYER"))
    {
        let Some(name) = get(g, 2) else { continue };
        let flags = number(g, 70).unwrap_or(0.) as u32;
        if !layer_names.insert(name.to_lowercase()) {
            ambiguous.insert(name.to_lowercase());
        }
        if flags & (4 | 16) != 0 {
            locked.insert(name.to_lowercase());
        } else if flags & 1 == 0
            && number(g, 62).unwrap_or(7.) >= 0.
            && !name.trim().is_empty()
            && !name.contains('|')
            && !name.chars().any(|c| c.is_control())
        {
            destinations.insert(name);
        }
    }
    destinations.retain(|name| !ambiguous.contains(&name.to_lowercase()));
    doc.walk(|row| {
        let Some(h) = get(row.tags, 5) else {
            return Ok(());
        };
        let key = h.to_ascii_uppercase();
        let Some(actions) = edits.get(&key) else {
            return Ok(());
        };
        if !found.insert(key)
            || locked.contains(&row.layer.to_lowercase())
            || row.layer.contains('|')
        {
            return err(
                "DXF_PATCH",
                "Duplicate handle, locked layer or external reference",
            );
        }
        budget::spend(row.full.len() * actions.len())?;
        for action in actions {
            let fields = match action {
                Edit::Move { old, delta, .. } => translate(&row, *old, *delta, verify, &locked)?,
                Edit::SetLine {old,value,..} if row.kind == "LINE" => reshape(&row,old,value,false,verify)?,
                Edit::SetPolyline {old,value,closed,..} if row.kind == "LWPOLYLINE" => reshape(&row,old,value,*closed,verify)?,
                _ => vec![action.replacement(&row, verify, &locked, &destinations)?],
            };
            if spans.len() + fields.len() > 65536 {
                return err("LIMIT", "Too many edited DXF fields");
            }
            for (field, value) in fields {
                if legacy && !value.is_ascii() {
                    return err("DXF_ENCODING","Non-ASCII edits require DXF 2007 or later. Resave the file as UTF-8 DXF first.");
                }
                // Each parsed field is a borrowed substring of the original stream.
                let i = (field.as_ptr() as usize).checked_sub(raw.as_ptr() as usize);
                let Some(i) =
                    i.filter(|&p| p <= raw.len() && raw.get(p..p + field.len()) == Some(field))
                else {
                    return err("DXF_PATCH", "Invalid source span");
                };
                if spans.insert(i, (field.len(), value)).is_some() {
                    return err("DXF_PATCH", "Repeated edit of the same field");
                }
            }
        }
        Ok(())
    })?;
    if found.len() != edits.len() {
        return err("SOURCE_CHANGED", "A requested entity is missing");
    }
    Ok(spans)
}

pub fn revise(raw: &str, input: &str) -> Result<(String, Value)> {
    let data: Value = serde_json::from_str(input.trim_start_matches('\u{feff}'))
        .map_err(|e| Error::new("DXF_PATCH", e.to_string()))?;
    let list = if data.is_array() {
        data
    } else {
        data["proposal"]["operations"].clone()
    };
    let operations: Vec<Value> =
        serde_json::from_value(list).map_err(|e| Error::new("DXF_PATCH", e.to_string()))?;
    if !(1..=256).contains(&operations.len()) {
        return err("DXF_PATCH", "Use 1 to 256 operations");
    }
    let mut edits = BTreeMap::<String, Vec<Edit>>::new();
    let mut additions = vec![];
    for operation in operations {
        if matches!(
            operation["op"].as_str(),
            Some("line" | "polyline" | "circle" | "arc" | "text" | "insert" | "dimension")
        ) {
            additions.push(operation);
            continue;
        }
        let edit: Edit = serde_json::from_value(operation)
            .map_err(|e| Error::new("DXF_PATCH", e.to_string()))?;
        let handle = edit.handle();
        if handle.len() > 16
            || !handle.bytes().all(|b| b.is_ascii_hexdigit())
            || u64::from_str_radix(handle, 16).unwrap_or(0) == 0
        {
            return err("DXF_PATCH", "Invalid handle");
        }
        let existing = edits.entry(handle.to_ascii_uppercase()).or_default();
        if edit.changes_points() && existing.iter().any(Edit::changes_points) {
            return err("DXF_PATCH", "Use one final coordinate edit per entity");
        }
        existing.push(edit);
    }
    let changes = collect(raw, &edits, false)?;
    let mut output = String::with_capacity(raw.len());
    let mut start = 0;
    for (&at, (len, replacement)) in &changes {
        if at < start {
            return err("DXF_PATCH", "Overlapping edits");
        }
        output.push_str(&raw[start..at]);
        output.push_str(replacement);
        start = at + len;
    }
    output.push_str(&raw[start..]);
    let mut added = vec![];
    let mut definitions = vec![];
    if !additions.is_empty() {
        (output, added, definitions) = append::apply(&output, additions)?;
    }
    if output.len() > 16 * 1024 * 1024 {
        return err("LIMIT", "Revised drawing exceeds 16 MiB");
    }
    let actual = collect(&output, &edits, true)?;
    if !actual
        .values()
        .map(|(_, v)| v)
        .eq(changes.values().map(|(_, v)| v))
    {
        return err("DXF_PATCH", "DXF field verification failed");
    }
    let report = reference::change_index(raw, &output)?;
    let keys = report["changes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["handle"].as_str())
        .collect::<BTreeSet<_>>();
    let blocks = report["changes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["change"] == "added")
        .filter_map(|r| r["definition"].as_str())
        .collect::<BTreeSet<_>>();
    if report["partial"] != false
        || report["total"] != edits.len() + added.len() + definitions.len()
        || blocks != definitions.iter().map(String::as_str).collect()
        || keys
            != edits
                .keys()
                .chain(added.iter())
                .map(String::as_str)
                .collect()
    {
        return err("DXF_PATCH", "Failed independent revision check");
    }
    let mut verified = json!({"fields":changes.len(),"handles":keys});
    if !added.is_empty() {
        verified["created"] = json!(added);
    }
    if !definitions.is_empty() {
        verified["created_definitions"] = json!(definitions);
    }
    Ok((output, verified))
}
