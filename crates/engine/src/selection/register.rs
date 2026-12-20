//! Attribute register for a single drawing, across any number of layouts.
//! This is an edit proposal only. The AutoCAD side checks the digest and old values.
use super::*;

fn invalid(line: usize, why: &str) -> Box<Error> {
    Error::new("ATTRIBUTE_REGISTER", format!("CSV row {line}: {why}"))
}
fn split(line: &str, sep: char, n: usize) -> Result<Vec<String>> {
    let mut fields = Vec::new();
    let mut chars = line.chars().peekable();
    loop {
        if fields.len() >= 64 {
            return Err(invalid(n, "at most 64 columns"));
        }
        let quoted = chars.next_if_eq(&'"').is_some();
        let mut field = String::new();
        loop {
            match chars.peek() {
                Some('"') if quoted => {
                    chars.next();
                    if chars.next_if_eq(&'"').is_none() {
                        break;
                    }
                    field.push('"');
                }
                Some('"') => return Err(invalid(n, "unexpected quote")),
                Some(c) if c.is_control() => return Err(invalid(n, "control character")),
                Some(c) if !quoted && *c == sep => break,
                Some(_) => field.push(chars.next().unwrap()),
                None if quoted => return Err(invalid(n, "unclosed quote or multiline cell")),
                None => break,
            }
        }
        fields.push(field);
        match chars.next() {
            None => break,
            Some(c) if c == sep => (),
            _ => return Err(invalid(n, "expected separator after closing quote")),
        }
    }
    Ok(fields)
}

pub(super) fn plan(path: &str, csv: &str, raw: &str) -> Result<Value> {
    let mut lines = csv.trim_start_matches('\u{feff}').lines().enumerate();
    let (_, head) = lines.next().ok_or_else(|| invalid(1, "no header"))?;
    let sep = if head.contains(';') { ';' } else { ',' };
    let names: Vec<_> = split(head, sep, 1)?
        .into_iter()
        .map(|s| s.trim().to_uppercase())
        .collect();
    let handle = names.get(3).is_some_and(|s| s == "HANDLE");
    let first_tag = if handle { 4 } else { 3 };
    if names.len() <= first_tag
        || names[..3] != ["DRAWING", "LAYOUT", "BLOCK"]
        || names.iter().any(|name| name.is_empty() || name.len() > 255)
        || names.iter().collect::<Set<_>>().len() != names.len()
    {
        return Err(invalid(
            1,
            "use DRAWING,LAYOUT,BLOCK[,HANDLE],TAG1,... with unique headings",
        ));
    }
    let doc = Document::parse(raw)?;
    let locked = doc
        .pairs
        .chunk_by(|_, p| p.0 != 0)
        .filter(|g| g[0] == (0, "LAYER") && number(g, 70).unwrap_or(0.) as u32 & 4 != 0)
        .filter_map(|g| get(g, 2).map(str::to_lowercase))
        .collect::<Set<_>>();
    let protected = |name: &str| name.contains('|') || locked.contains(&name.to_lowercase());
    let mut blocks = Map::<(String, String), Vec<Row<'_>>>::new();
    let mut seen = Set::new();
    doc.walk(|row| {
        if let Some(h) = get(row.tags, 5)
            && !seen.insert(h.to_ascii_uppercase())
        {
            return err("REFERENCE_HANDLE", "Duplicate entity handle");
        }
        if row.kind == "INSERT" {
            blocks
                .entry((row.layout.to_lowercase(), row.block.to_lowercase()))
                .or_default()
                .push(row);
        }
        Ok(())
    })?;
    let mut operations = Vec::new();
    let mut targets = Set::new();
    let mut skipped = 0;
    let mut unchanged = 0;
    let path = path.replace('\\', "/");
    for (i, line) in lines {
        let n = i + 1;
        if line.trim().is_empty() {
            continue;
        }
        let cells = split(line, sep, n)?;
        if cells.len() != names.len() {
            return Err(invalid(n, "wrong number of columns"));
        }
        if cells[..3].iter().any(|s| s.trim().is_empty()) {
            return Err(invalid(n, "missing drawing, layout or block"));
        }
        // Match the supplied relative path, never resolve a path from the CSV.
        if cells[0].replace('\\', "/") != path {
            skipped += 1;
            continue;
        }
        let key = (cells[1].to_lowercase(), cells[2].to_lowercase());
        let pool = blocks
            .get(&key)
            .ok_or_else(|| invalid(n, "no such block on layout"))?;
        budget::spend(pool.len())?;
        let mut matches = pool.iter().filter(|row| {
            !handle
                || cells[3].is_empty()
                || get(row.tags, 5).is_some_and(|h| h.eq_ignore_ascii_case(&cells[3]))
        });
        let block = matches
            .next()
            .ok_or_else(|| invalid(n, "handle not found"))?;
        if matches.next().is_some() {
            return Err(invalid(n, "ambiguous block, supply HANDLE"));
        }
        let h = get(block.tags, 5).unwrap_or("");
        if h.is_empty()
            || h.len() > 16
            || !h.bytes().all(|b| b.is_ascii_hexdigit())
            || u64::from_str_radix(h, 16).unwrap_or(0) == 0
            || !targets.insert(h)
        {
            return Err(invalid(n, "missing, invalid or repeated handle"));
        }
        for (tag, value) in names.iter().zip(&cells).skip(first_tag) {
            if value.is_empty() {
                continue;
            } // never erase a stamp by omission
            budget::spend(block.full.len())?;
            let mut found = block.full.chunk_by(|_, p| p.0 != 0).filter(|g| {
                g[0] == (0, "ATTRIB") && get(g, 2).is_some_and(|k| k.to_uppercase() == *tag)
            });
            let Some(attr) = found.next() else {
                return Err(invalid(n, "attribute not found"));
            };
            let tag = get(attr, 2).unwrap_or("");
            let old = get(attr, 1).unwrap_or("");
            if found.next().is_some() {
                return Err(invalid(n, "ambiguous attribute"));
            }
            if [value.as_str(), old]
                .iter()
                .any(|s| s.encode_utf16().count() > 4096 || s.contains("%<") || s.contains(">%"))
            {
                return Err(invalid(n, "unsafe field or text exceeds 4096 characters"));
            }
            // Studio prefixes potential spreadsheet formulas with a quote
            // when exporting a register. Ignore only the exact escaped copy
            // of the current value. Never strip a quote from new input.
            if value == old
                || value.strip_prefix('\'') == Some(old)
                    && old.trim_start().starts_with(['=', '+', '-', '@'])
            {
                unchanged += 1;
                continue;
            }
            if protected(block.layer)
                || protected(get(attr, 8).unwrap_or("0"))
                || number(attr, 70).unwrap_or(0.) as u32 & 2 != 0
            {
                return Err(invalid(n, "attribute is constant, locked or external"));
            }
            if operations.len() >= 256 {
                return err("LIMIT", "At most 256 changes in one register proposal");
            }
            operations
                .push(json!({"op":"set_attribute","handle":h,"tag":tag,"old":old,"value":value}));
        }
    }
    if targets.is_empty() {
        return Err(invalid(1, "no rows for this relative drawing path"));
    }
    let mut value = json!({"matched_blocks":targets.len(),"other_rows":skipped,"unchanged":unchanged,
        "change_count":operations.len(),"insunits":doc.units});
    if !operations.is_empty() {
        value["proposal"] =
            json!({"operations":operations,"requires":["check_text_fit","dry_run"]});
    }
    Ok(value)
}
