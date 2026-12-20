//! Structural revision comparison. Compare entity chains by handle and
//! ordinary block definitions by name. No spatial matching between projects.
use super::*;

struct Entry<'a> {
    layout: &'a str,
    tags: Tags<'a>,
}
impl Entry<'_> {
    fn summary(&self) -> Value {
        if self.tags[0].1 == "BLOCK" {
            return json!({"definition":get(self.tags,2),"records":self.tags.iter().filter(|(k,_)|*k==0).count()});
        }
        let mut v = json!({"layout":self.layout,"type":self.tags[0].1,
            "layer":get(self.tags,8).unwrap_or("0")});
        if self.tags[0].1 == "INSERT" {
            v["block"] = json!(get(self.tags, 2));
        }
        if let (Some(x), Some(y)) = (number(self.tags, 10), number(self.tags, 20)) {
            v["point"] = json!([x, y]);
        }
        v
    }
}
#[derive(Default)]
struct Index<'a> {
    values: Map<String, Entry<'a>>,
    conflicts: Set<String>,
    unkeyed: usize,
}
impl<'a> Index<'a> {
    fn add(&mut self, key: String, entry: Entry<'a>) {
        if self.values.insert(key.clone(), entry).is_some() {
            self.conflicts.insert(key);
        }
    }
    fn build(doc: &'a Document<'_>) -> Result<Self> {
        let mut index = Self::default();
        doc.walk(|row| {
            let h = get(row.tags, 5).unwrap_or("");
            if h.len() > 16
                || !h.bytes().all(|b| b.is_ascii_hexdigit())
                || u64::from_str_radix(h, 16).unwrap_or(0) == 0
            {
                index.unkeyed += 1;
            } else {
                index.add(
                    h.to_ascii_uppercase(),
                    Entry {
                        layout: row.layout,
                        tags: row.full,
                    },
                );
            }
            Ok(())
        })?;
        definitions(doc, |name, tags| {
            index.add(format!("block:{name}"), Entry { layout: "", tags });
            Ok(())
        })?;
        Ok(index)
    }
}
fn same(code: i32, a: &str, b: &str) -> bool {
    a == b
        || (matches!(code,10..=59|110..=149|210..=239|460..=469|1010..=1059)
            && matches!((a.parse::<f64>(),b.parse::<f64>()),(Ok(x),Ok(y)) if x.is_finite() && x==y))
}
fn different(a: &Entry<'_>, b: &Entry<'_>) -> Option<Value> {
    let mut codes = Set::new();
    for (&(ka, va), &(kb, vb)) in a.tags.iter().zip(b.tags) {
        if ka != kb || !same(ka, va, vb) {
            codes.insert(ka);
            codes.insert(kb);
        }
    }
    if a.tags.len() != b.tags.len() {
        let n = a.tags.len().min(b.tags.len());
        codes.extend(a.tags[n..].iter().chain(&b.tags[n..]).map(|(k, _)| *k));
    }
    if codes.is_empty() && a.layout == b.layout {
        return None;
    }
    Some(
        json!({"layout_changed":a.layout!=b.layout,"changed_codes":codes.into_iter().take(32).collect::<Vec<_>>(),
        "before":a.summary(),"after":b.summary()}),
    )
}

pub(super) fn analyze(old: &str, new: &str, other: &str, page: Page) -> Result<Value> {
    records(old, new, other, page, false)
}
pub fn change_index(old: &str, new: &str) -> Result<Value> {
    records(
        old,
        new,
        "",
        Page {
            offset: 0,
            limit: 100_000,
        },
        true,
    )
}
fn records(old: &str, new: &str, other: &str, page: Page, compact: bool) -> Result<Value> {
    let left = Document::parse(old)?;
    let right = Document::parse(new)?;
    let a = Index::build(&left)?;
    let b = Index::build(&right)?;
    let mut entities = [0usize; 4];
    let mut blocks = [0usize; 4];
    let mut changes = Vec::new();
    let mut total = 0;
    let keys: Set<_> = a.values.keys().chain(b.values.keys()).collect();
    let conflicts: Set<_> = a.conflicts.union(&b.conflicts).collect();
    let mut bytes = 0;
    let mut page_full = false;
    for key in keys {
        if conflicts.contains(&key) {
            continue;
        }
        budget::spend(1)?;
        let definition = key.starts_with("block:");
        let counts = if definition {
            &mut blocks
        } else {
            &mut entities
        };
        let on_page = total >= page.offset && !page_full && changes.len() < page.limit;
        let (kind, mut record) = match (a.values.get(key), b.values.get(key)) {
            (None, Some(next)) => {
                counts[0] += 1;
                (
                    "added",
                    if on_page {
                        json!({"after":next.summary()})
                    } else {
                        Value::Null
                    },
                )
            }
            (Some(prev), None) => {
                counts[1] += 1;
                (
                    "removed",
                    if on_page {
                        json!({"before":prev.summary()})
                    } else {
                        Value::Null
                    },
                )
            }
            (Some(prev), Some(next)) => {
                let Some(detail) = different(prev, next) else {
                    counts[3] += 1;
                    continue;
                };
                counts[2] += 1;
                ("modified", detail)
            }
            _ => unreachable!(),
        };
        total += 1;
        if on_page {
            if compact {
                record = json!({});
            }
            record["change"] = json!(kind);
            if let Some(name) = key.strip_prefix("block:") {
                record["definition"] = json!(name);
            } else {
                record["handle"] = json!(key);
            }
            let size = record.to_string().len();
            if size > 256 * 1024 {
                return err("LIMIT", "Change record too large");
            }
            if bytes + size > if compact { 8 * 1024 * 1024 } else { 256 * 1024 } {
                page_full = true;
            } else {
                bytes += size;
                changes.push(record);
            }
        }
    }
    let report =
        |c: [usize; 4]| json!({"added":c[0],"removed":c[1],"modified":c[2],"unchanged":c[3]});
    let end = page.offset + changes.len();
    let units_changed = left.units != right.units;
    let partial = !conflicts.is_empty() || a.unkeyed + b.unkeyed > 0;
    Ok(
        json!({"other":other,"scope":"top_level_entities_and_block_definitions",
        "identity":"handle_and_definition_name","insunits":[left.units,right.units],
        "units_changed":units_changed,"entities":report(entities),"definitions":report(blocks),
        "unkeyed":[a.unkeyed,b.unkeyed],"ambiguous_count":conflicts.len(),
        "ambiguous_examples":conflicts.iter().take(10).collect::<Vec<_>>(),
        "partial":partial,"no_detected_changes":!partial && total==0 && !units_changed,
        "total":total,"offset":page.offset,"next":(end<total).then_some(end),"changes":changes}),
    )
}
