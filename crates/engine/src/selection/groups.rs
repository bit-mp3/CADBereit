//! Native AutoCAD group membership is authoritative, even if another anchor
//! is closer. A GROUP is not a BLOCK and stores references, not geometry.
use super::*;

pub(super) struct Group {
    pub id: String,
    pub name: String,
    pub members: Set<String>,
}
pub(super) fn read(doc: &Document<'_>) -> Result<Vec<Group>> {
    let mut names = Map::new();
    let mut groups = Vec::new();
    let mut section = false;
    let mut seen = Set::new();
    for g in doc.pairs.chunk_by(|_, b| b.0 != 0) {
        match g[0] {
            (0, "SECTION") => section = get(g, 2) == Some("OBJECTS"),
            (0, "ENDSEC") => section = false,
            (0, "DICTIONARY") if section => {
                for w in g.windows(2) {
                    if w[0].0 == 3 && matches!(w[1].0, 350 | 360) {
                        names.insert(w[1].1.to_ascii_uppercase(), w[0].1);
                    }
                }
            }
            (0, "GROUP") if section => {
                let id = get(g, 5).unwrap_or("").to_ascii_uppercase();
                if id.is_empty() || id.len() > 16 || !seen.insert(id.clone()) {
                    return err("REFERENCE_GROUP", "Missing or duplicate group handle");
                }
                let mut members = Set::new();
                for &(_, h) in g.iter().filter(|(k, _)| *k == 340) {
                    if h.len() > 16
                        || !h.bytes().all(|b| b.is_ascii_hexdigit())
                        || h.is_empty()
                        || !members.insert(h.to_ascii_uppercase())
                    {
                        return err("REFERENCE_GROUP", "Invalid or duplicate group member");
                    }
                }
                groups.push(Group {
                    id,
                    name: String::new(),
                    members,
                });
            }
            _ => (),
        }
    }
    for group in &mut groups {
        if let Some(name) = names.get(&group.id) {
            if name.len() > 512 {
                return err("LIMIT", "Group name is too long");
            }
            group.name = name.to_string();
        }
    }
    groups.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
    Ok(groups)
}

pub(super) fn report(
    call: &Call,
    profile: Option<&Profile>,
    page: Page,
    raw: &str,
) -> Result<Value> {
    let doc = Document::parse(raw)?;
    let name = call.text("name", "")?.to_lowercase();
    let handle = call.text("handle", "")?.to_ascii_uppercase();
    let category = call.text("category", "")?;
    if call.kw.contains_key("category") && (profile.is_none() || !valid_category(&category)) {
        return err("ARGUMENT", "Use category with a profile");
    }
    let detailed = !name.is_empty() || !handle.is_empty();
    let mut groups = read(&doc)?;
    let all = groups.len();
    groups.retain(|g| {
        (name.is_empty() || g.name.to_lowercase() == name)
            && (handle.is_empty() || g.members.contains(&handle))
    });
    let mut rows = Map::new();
    doc.walk(|row| {
        let Some(h) = get(row.tags, 5) else {
            return Ok(());
        };
        let cat = if let Some(profile) = profile {
            budget::spend(profile.rules.len())?;
            profile.classify(&row)
        } else {
            ""
        };
        let len = length(&row);
        if rows
            .insert(h.to_ascii_uppercase(), (row, cat, len))
            .is_some()
        {
            return err("REFERENCE_HANDLE", "Duplicate entity handle");
        }
        Ok(())
    })?;
    if !category.is_empty() {
        groups.retain(|g| {
            g.members
                .iter()
                .any(|h| rows.get(h).is_some_and(|(_, cat, _)| *cat == category))
        });
    }
    let mut result = json!({"insunits":doc.units,"all_groups":all,"scope":"native_groups"});
    if detailed
        && groups
            .iter()
            .skip(page.offset)
            .take(page.limit)
            .any(|g| g.members.len() > 2048)
    {
        return err("LIMIT", "Too many members in one detailed group");
    }
    page.put(&mut result,"groups",groups.len(),groups.into_iter().map(|g|{
        let mut counts=Map::<&str,usize>::new();
        let mut lengths=Map::<&str,f64>::new();
        let mut missing=Vec::new();
        let mut members=Vec::new();
        for h in &g.members {
            if let Some((row,cat,len))=rows.get(h) {
                let key=if cat.is_empty(){row.kind}else{cat};
                *counts.entry(key).or_default()+=1;
                if let Some(n)=len {*lengths.entry(key).or_default()+=n;}
                if detailed {
                    let mut m=json!({"handle":h,"layout":row.layout,"type":row.kind,"layer":row.layer});
                    if !cat.is_empty(){m["category"]=json!(cat);}
                    if !row.block.is_empty(){m["block"]=json!(row.block);}
                    if let Some(n)=len {m["length_xy"]=json!(n);}
                    members.push(m);
                }
            } else {missing.push(h);}
        }
        let mut value=json!({"name":g.name,"group_handle":g.id,"count":g.members.len(),
            "counts":counts,"missing":missing,"length_xy":lengths});
        if detailed {value["members"]=json!(members);}
        value
    }))?;
    Ok(result)
}
