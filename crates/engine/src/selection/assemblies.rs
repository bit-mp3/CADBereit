//! Group repeatable plan details around a user-designated block category.
//! A nearest anchor is a drafting hypothesis, never a connectivity proof.
use super::*;

#[derive(Clone)]
struct Part {
    handle: String,
    category: String,
    layer: String,
    block: String,
    start: [f64; 2],
    end: Option<[f64; 2]>,
    rotation: f64,
    scale: [f64; 3],
}
fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    libm::hypot(a[0] - b[0], a[1] - b[1])
}
fn delta(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn scalar(expr: &Expr) -> Result<f64> {
    expr.number(&|_| err("ARGUMENT", "Use only numeric coordinates"))
}
fn xy(expr: &Expr) -> Result<[f64; 2]> {
    let [x, y] = expr.list()? else {
        return err("ARGUMENT", "Use at=[x,y]");
    };
    Ok([scalar(x)?, scalar(y)?])
}
fn role(expr: &Expr) -> Result<&str> {
    let name = expr.string()?;
    if !valid_category(name) || matches!(name, "ambiguous" | "unclassified") {
        return err("ARGUMENT", "Use a named category from the profile");
    }
    Ok(name)
}
impl Part {
    fn from(row: &Row<'_>, category: &str) -> Option<Self> {
        let n = |k| number(row.tags, k);
        let optional = |k, f| {
            if get(row.tags, k).is_some() {
                n(k)
            } else {
                Some(f)
            }
        };
        let handle = get(row.tags, 5)?;
        if handle.len() > 16
            || u64::from_str_radix(handle, 16).ok()? == 0
            || !handle.bytes().all(|b| b.is_ascii_hexdigit())
            || optional(210, 0.)? != 0.
            || optional(220, 0.)? != 0.
            || optional(230, 1.)? != 1.
            || optional(30, 0.)?.abs() > 1e-6
        {
            return None;
        }
        let start = [n(10)?, n(20)?];
        let end = match row.kind {
            "INSERT"
                if !row.block.is_empty() && optional(70, 1.)? == 1. && optional(71, 1.)? == 1. =>
            {
                None
            }
            "LINE" if optional(31, 0.)?.abs() <= 1e-6 => Some([n(11)?, n(21)?]),
            _ => return None,
        };
        if start
            .iter()
            .chain(end.iter().flatten())
            .any(|n| n.abs() > 1e12)
            || end == Some(start)
        {
            return None;
        }
        let scale = [optional(41, 1.)?, optional(42, 1.)?, optional(43, 1.)?];
        if scale.contains(&0.) {
            return None;
        }
        Some(Self {
            handle: handle.to_ascii_uppercase(),
            category: category.into(),
            layer: row.layer.into(),
            block: row.block.into(),
            start,
            end,
            rotation: optional(50, 0.)?,
            scale,
        })
    }
    fn center(&self) -> [f64; 2] {
        self.end.map_or(self.start, |p| {
            [(p[0] + self.start[0]) / 2., (p[1] + self.start[1]) / 2.]
        })
    }
    fn relative(&self, origin: [f64; 2]) -> Value {
        let mut v = json!({"handle":self.handle,"category":self.category,"layer":self.layer,
            "offset":delta(self.start,origin)});
        if let Some(end) = self.end {
            v["type"] = json!("LINE");
            v["end_offset"] = json!(delta(end, origin));
        } else {
            v["type"] = json!("INSERT");
            v["block"] = json!(self.block);
            v["rotation_deg"] = json!(self.rotation);
            v["scale"] = json!(self.scale);
        }
        v
    }
}
struct Assembly {
    base: Part,
    parts: Vec<Part>,
    counts: Map<String, usize>,
    native: Option<usize>,
}
impl Assembly {
    fn new(base: Part) -> Self {
        let counts = Map::from([(base.category.clone(), 1)]);
        Self {
            base,
            parts: Vec::new(),
            counts,
            native: None,
        }
    }
    fn items(&self) -> impl Iterator<Item = &Part> {
        std::iter::once(&self.base).chain(&self.parts)
    }
}

pub(super) fn analyze(call: &Call, profile: &Profile, page: Page, raw: &str) -> Result<Value> {
    let doc = Document::parse(raw)?;
    if doc.units != 4 {
        return err("UNITS", "Assembly extraction requires INSUNITS=4 (mm)");
    }
    let anchor = role(call.get("anchor")?)?;
    let fields = call.get("members")?.list()?;
    let members = fields.iter().map(role).collect::<Result<Set<_>>>()?;
    let radius = scalar(call.get("radius")?)?;
    if members.is_empty()
        || members.len() != fields.len()
        || members.contains(anchor)
        || radius <= 0.
        || radius > 1_000_000.
    {
        return err(
            "ARGUMENT",
            "Use distinct anchor and member categories and a positive radius in mm",
        );
    }
    for name in members.iter().copied().chain([anchor]) {
        if !profile.rules.iter().any(|r| r.category == name) {
            return err("REFERENCE_PROFILE", format!("Unknown category {name}"));
        }
    }
    let handle = call.kw.get("handle").map(Expr::string).transpose()?;
    let at = call.kw.get("at").map(xy).transpose()?;
    if at.is_some() && (handle.is_none() || page.offset != 0) {
        return err(
            "ARGUMENT",
            "Choose one anchor handle and offset=0 for a copy proposal",
        );
    }
    let mut groups = Vec::new();
    let mut parts = Vec::new();
    let mut rejected = Map::<&str, usize>::new();
    let mut examples = Vec::new();
    let mut seen = Set::new();
    let mut reject = |why: &'static str, h: &str| {
        *rejected.entry(why).or_default() += 1;
        if examples.len() < 12 {
            examples.push(json!({"reason":why,"handle":h}));
        }
    };
    doc.walk(|row| {
        if !row.layout.eq_ignore_ascii_case("Model") {
            return Ok(());
        }
        budget::spend(profile.rules.len())?;
        let cat = profile.classify(&row);
        if cat == "ambiguous" {
            reject("ambiguous_rule", get(row.tags, 5).unwrap_or(""));
            return Ok(());
        }
        if cat != anchor && !members.contains(cat) {
            return Ok(());
        }
        let Some(part) = Part::from(&row, cat) else {
            reject("unsupported", get(row.tags, 5).unwrap_or(""));
            return Ok(());
        };
        if !seen.insert(part.handle.clone()) {
            return err("REFERENCE_HANDLE", "Duplicate member handle");
        }
        if cat == anchor {
            if part.end.is_some() {
                return err("ARGUMENT", "Anchors must be block references");
            }
            groups.push(Assembly::new(part));
        } else {
            parts.push(part);
        }
        if groups.len() > 2048 || parts.len() > 25000 {
            return err("LIMIT", "Too many assembly candidates");
        }
        Ok(())
    })?;
    if groups.is_empty() {
        return err("REFERENCE_ANCHOR", "No usable anchor blocks in Model");
    }
    let native = groups::read(&doc)?;
    let mut membership = Map::<&str, Vec<usize>>::new();
    for (i, g) in native.iter().enumerate() {
        for h in &g.members {
            membership.entry(h).or_default().push(i);
        }
    }
    let mut native_owner = Map::new();
    for (i, group) in groups.iter_mut().enumerate() {
        if let Some(matches) = membership.get(group.base.handle.as_str()) {
            if matches.len() != 1 || native_owner.insert(matches[0], i).is_some() {
                return err(
                    "REFERENCE_GROUP",
                    "An anchor belongs to several groups or shares its group with another anchor",
                );
            }
            group.native = Some(matches[0]);
            for h in &native[matches[0]].members {
                if !seen.contains(h) {
                    reject("unselected_group_member", h);
                }
            }
        }
    }
    for part in parts {
        if let Some(matches) = membership.get(part.handle.as_str()) {
            if matches.len() != 1 {
                reject("multiple_groups", &part.handle);
                continue;
            }
            if let Some(&i) = native_owner.get(&matches[0]) {
                let group = &mut groups[i];
                *group.counts.entry(part.category.clone()).or_default() += 1;
                group.parts.push(part);
            } else {
                reject("other_group", &part.handle);
            }
            continue;
        }
        budget::spend(groups.len())?;
        let center = part.center();
        let mut nearest = None;
        let mut best = f64::INFINITY;
        let mut second = f64::INFINITY;
        for (i, group) in groups.iter().enumerate() {
            let d = dist(center, group.base.start);
            if d < best {
                second = best;
                best = d;
                nearest = Some(i);
            } else if d < second {
                second = d;
            }
        }
        if nearest.is_none() {
            reject("not_in_anchor_group", &part.handle);
            continue;
        }
        if best > radius {
            reject("outside_radius", &part.handle);
            continue;
        }
        if second - best <= 0.01 {
            reject("equidistant", &part.handle);
            continue;
        }
        let group = &mut groups[nearest.unwrap()];
        if group.native.is_some() {
            reject("not_in_anchor_group", &part.handle);
            continue;
        }
        if let Some(end) = part.end
            && (dist(part.start, group.base.start) > radius || dist(end, group.base.start) > radius)
        {
            reject("line_outside_radius", &part.handle);
            continue;
        }
        *group.counts.entry(part.category.clone()).or_default() += 1;
        group.parts.push(part);
    }
    groups.sort_by(|a, b| a.base.handle.cmp(&b.base.handle));
    let mut types = Map::new();
    let mut assigned = 0usize;
    for group in &groups {
        *types.entry(&group.counts).or_insert(0usize) += 1;
        assigned += 1 + group.parts.len();
    }
    let variants: Vec<_> = types
        .into_iter()
        .map(|(counts, n)| json!({"counts":counts,"occurrences":n}))
        .collect();
    let chosen: Vec<_> = groups
        .iter()
        .filter(|g| handle.is_none_or(|h| g.base.handle.eq_ignore_ascii_case(h)))
        .collect();
    if chosen.is_empty() {
        return err("REFERENCE_ANCHOR", "No matching anchor handle");
    }
    let method = if native_owner.len() == groups.len() {
        "native_groups"
    } else if native_owner.is_empty() {
        "nearest_anchor_xy"
    } else {
        "mixed"
    };
    let mut result = json!({"insunits":4,"layout":"Model","radius_mm":radius,
        "method":method,"native_anchors":native_owner.len(),"connectivity_verified":false,
        "anchors":groups.len(),"assigned_entities":assigned,"variants":variants,
        "excluded_counts":rejected,"excluded_examples":examples});
    if let Some(at) = at {
        let group = chosen[0];
        let shift = delta(at, group.base.start);
        if !rejected.is_empty() || group.parts.is_empty() || group.parts.len() >= 256 {
            return err(
                "REFERENCE_INCOMPLETE",
                "Resolve exclusions and select 2 to 256 entities before copying",
            );
        }
        if groups.iter().any(|g| dist(at, g.base.start) <= 0.01) {
            return err("REFERENCE_OVERLAP", "Target already contains an anchor");
        }
        let ops = group
            .items()
            .map(|p| json!({"op":"copy","handle":p.handle,"delta":shift}))
            .collect::<Vec<_>>();
        result["proposal"] = json!({"at":at,"operations":ops,"clearance_checked":false,
            "requires":["review_members","check_clearance","scan_source","dry_run"]});
    }
    page.put(
        &mut result,
        "assemblies",
        chosen.len(),
        chosen.into_iter().map(|group| {
            let mut value = json!({"handle":group.base.handle,"origin":group.base.start,
            "counts":group.counts,"entities":1+group.parts.len()});
            if let Some(index) = group.native {
                value["group"] = json!(native[index].name);
                value["group_handle"] = json!(native[index].id);
            }
            if handle.is_some() {
                value["parts"] = json!(
                    group
                        .items()
                        .map(|p| p.relative(group.base.start))
                        .collect::<Vec<_>>()
                );
            }
            value
        }),
    )?;
    Ok(result)
}
