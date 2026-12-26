//! Preflight a working copy of a book in paper millimetres. This is a
//! geometry check, not a substitute for checking the final CAD plot.
use crate::{
    drawing::{Drawing, Entity, Style, arc_steps, font},
    geom::{Bounds, O, P, X, Y},
    layout::Book,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const MAX_REPORT: usize = 64;
const MAX_FINDINGS: usize = 2048;
const MAX_TRIALS: usize = 96;

// All label extents live in the label's rotated coordinate system. Projecting
// a 45 degree string to an axis-aligned box alone gives spurious overlaps.
#[derive(Clone, Copy)]
struct Rect {
    c: P,
    u: P,
    w: f64,
    h: f64,
}
impl Rect {
    fn radius(self, axis: P) -> f64 {
        self.u.dot(axis).abs() * self.w + self.u.cross(axis).abs() * self.h
    }
    fn bounds(self) -> Bounds {
        let d = P(self.radius(X), self.radius(Y));
        Bounds {
            lo: self.c - d,
            hi: self.c + d,
        }
    }
    fn overlaps(self, b: Self) -> bool {
        [self.u, self.u.left(), b.u, b.u.left()]
            .into_iter()
            .all(|n| (self.c - b.c).dot(n).abs() < self.radius(n) + b.radius(n))
    }
    fn hits(self, a: P, b: P, pen: f64) -> bool {
        let mid = (a + b) * 0.5;
        let half = (b - a) * 0.5;
        [self.u, self.u.left(), half.left()].into_iter().all(|n| {
            (mid - self.c).dot(n).abs() <= self.radius(n) + half.dot(n).abs() + pen * n.len()
        })
    }
    fn rim(self, c: P, r: f64, pen: f64) -> bool {
        let d = c - self.c;
        let x = d.dot(self.u).abs();
        let y = d.cross(self.u).abs();
        P((x - self.w).max(0.), (y - self.h).max(0.)).len() <= r + pen
            && P(x + self.w, y + self.h).len() + pen >= r
    }
}

#[derive(Clone, Copy)]
enum Shape {
    Label(Rect),
    Line(P, P, f64),
    Circle(P, f64, f64),
}
struct Part {
    // Index in the original drawing, stable even when an annotation moves.
    source: usize,
    view: usize,
    bounds: Bounds,
    shape: Shape,
    text: String,
    center: P,
}
#[derive(Clone, Copy)]
struct Placement<'a> {
    drawing: &'a Drawing,
    scale: f64,
    offset: P,
    clip: Bounds,
    movable: bool,
}
impl Placement<'_> {
    fn flatten(self, view: usize, style: &Style, out: &mut Vec<Part>) -> Option<()> {
        for (source, item) in self.drawing.items.iter().enumerate() {
            let layer = style.layers.get(&item.layer);
            let pen = layer.map_or(0.1, |l| l.width * 0.5);
            let stamp = layer
                .is_some_and(|l| matches!(l.name.as_str(), "AP-STAMP-DATA" | "AP-STAMP-LABEL"));
            let segment = |a: P, b: P| {
                let mut bounds = Bounds::default();
                bounds.add(a);
                bounds.add(b);
                Part {
                    source,
                    view,
                    bounds: bounds.pad(pen),
                    shape: Shape::Line(a, b, pen),
                    text: String::new(),
                    center: (a + b) * 0.5,
                }
            };
            for e in item.entity.expand_localized(self.drawing.language) {
                match e.map(1. / self.scale, self.offset) {
                    Entity::Text(p, text, h, angle) if !text.trim().is_empty() => {
                        // The portable PDF/PNG renderer embeds DejaVu Sans.
                        // A safe layout must also fit the installed DXF font.
                        let w = crate::dxf::label_half(&text, h, stamp)
                            .max(crate::drawing::width(&text, h) * 0.5);
                        let u = P::polar(angle);
                        // Preserve the vertical space for descenders without
                        // treating every baseline as a descender.
                        let desc = if text
                            .contains([',', 'р', 'у', 'ф', 'ц', 'щ', 'д', 'p', 'q', 'g', 'j', 'y'])
                        {
                            0.24
                        } else {
                            0.04
                        };
                        let rect = Rect {
                            c: p - u.left() * (h * desc * 0.5),
                            u,
                            w,
                            h: h * (0.54 + desc * 0.5),
                        };
                        out.push(Part {
                            source,
                            view,
                            bounds: rect.bounds(),
                            shape: Shape::Label(rect),
                            text,
                            center: p,
                        });
                    }
                    Entity::Line(a, b) => out.push(segment(a, b)),
                    Entity::Poly(points, closed) => {
                        for pair in points.windows(2) {
                            out.push(segment(pair[0], pair[1]))
                        }
                        if closed && points.len() > 2 {
                            out.push(segment(points[points.len() - 1], points[0]))
                        }
                    }
                    Entity::Circle(p, r) => {
                        let extent = P(r + pen, r + pen);
                        out.push(Part {
                            source,
                            view,
                            bounds: Bounds {
                                lo: p - extent,
                                hi: p + extent,
                            },
                            shape: Shape::Circle(p, r, pen),
                            text: String::new(),
                            center: p,
                        });
                    }
                    Entity::Arc(p, r, a, b) => {
                        let mut points = arc_steps(a, b).map(|d| p + P::polar(d) * r);
                        if let Some(mut prev) = points.next() {
                            for q in points {
                                out.push(segment(prev, q));
                                prev = q;
                            }
                        }
                    }
                    _ => {}
                }
                if out.len() > 150_000 {
                    return None;
                }
            }
        }
        Some(())
    }
}

#[derive(Eq, PartialEq, Ord, PartialOrd, Clone, Copy)]
struct Hit {
    label: usize,
    other: Option<usize>,
    code: &'static str,
}
struct Scan {
    parts: Vec<Part>,
    hits: BTreeSet<Hit>,
    labels: usize,
}
fn scan(views: &[Placement], style: &Style) -> Option<Scan> {
    let mut parts = Vec::new();
    for (index, view) in views.iter().enumerate() {
        view.flatten(index, style, &mut parts)?
    }
    crate::budget::spend(parts.len()).ok()?;
    // A dense plan can contain many thousands of overlapping strokes.
    // Only compare a stroke with labels, never with every other stroke.
    let mut active_labels = Vec::<usize>::new();
    let mut strokes = Vec::<usize>::new();
    let mut hits = BTreeSet::new();
    let mut order: Vec<_> = (0..parts.len()).collect();
    order.sort_unstable_by(|&a, &b| {
        parts[a]
            .bounds
            .lo
            .0
            .total_cmp(&parts[b].bounds.lo.0)
            .then(a.cmp(&b))
    });
    let mut labels = 0;
    let mut work = 0;
    for i in order {
        let current = &parts[i];
        let is_text = matches!(current.shape, Shape::Label(_));
        if is_text {
            labels += 1;
            let clip = views[current.view].clip;
            if !clip.contains(current.bounds.lo) || !clip.contains(current.bounds.hi) {
                hits.insert(Hit {
                    label: i,
                    other: None,
                    code: "TEXT_CLIPPED",
                });
            }
            if current
                .text
                .chars()
                .any(|c| font().glyph_index(c).is_none())
            {
                hits.insert(Hit {
                    label: i,
                    other: None,
                    code: "MISSING_GLYPH",
                });
            }
        }
        work += active_labels.len();
        if is_text {
            work += strokes.len();
            strokes.retain(|&j| parts[j].bounds.hi.0 >= current.bounds.lo.0);
        }
        if work > 25_000_000 {
            return None;
        }
        active_labels.retain(|&j| parts[j].bounds.hi.0 >= current.bounds.lo.0);
        let others = if is_text { strokes.as_slice() } else { &[] };
        for &j in active_labels.iter().chain(others) {
            if !current.bounds.intersects(parts[j].bounds) {
                continue;
            }
            let (label, other) = if is_text { (i, j) } else { (j, i) };
            let Shape::Label(rect) = parts[label].shape else {
                continue;
            };
            let code = match parts[other].shape {
                Shape::Label(b) if rect.overlaps(b) => "LABEL_OVERLAP",
                Shape::Line(a, b, p) if rect.hits(a, b, p) => "TEXT_LINE",
                Shape::Circle(c, r, p) if rect.rim(c, r, p) => "TEXT_LINE",
                _ => continue,
            };
            let (label, other) = if code == "LABEL_OVERLAP" && label > other {
                (other, label)
            } else {
                (label, other)
            };
            hits.insert(Hit {
                label,
                other: Some(other),
                code,
            });
            if hits.len() >= MAX_FINDINGS {
                return None;
            }
        }
        if is_text {
            active_labels.push(i);
        } else {
            strokes.push(i);
        }
    }
    crate::budget::spend(work).ok()?;
    Some(Scan {
        parts,
        hits,
        labels,
    })
}

fn mm(v: f64) -> f64 {
    (v * 100.).round() / 100.
}
fn xy(p: P) -> [f64; 2] {
    [mm(p.0), mm(p.1)]
}

// A free note may move. A level may only move as a unit with its shelf and
// the upper end of its stem. Never detach a leader, edit a block, displace
// a dimension, move a room group or edit user geometry.
fn adjust(d: &mut Drawing, index: usize, delta: P) -> bool {
    let item = &d.items[index];
    let Entity::Text(p, _, _, _) = &item.entity else {
        return false;
    };
    let next = *p + delta;
    if item.role == "note" {
        if index > 0 && d.items[index - 1].id == item.id && d.items[index - 1].role == "arrow" {
            return false;
        }
    } else if item.layer == "level" && index >= 2 && delta.0 == 0. {
        let stem = &d.items[index - 2];
        let shelf = &d.items[index - 1];
        if stem.role != "level_stem"
            || shelf.role != "level_shelf"
            || stem.id != item.id
            || shelf.id != item.id
        {
            return false;
        }
        let (Entity::Line(a, b), Entity::Line(c, e)) = (&stem.entity, &shelf.entity) else {
            return false;
        };
        // Keep the shelf clear of the two 1.6 mm diagonal arrow strokes.
        if *b != *c || b.1 + delta.1 < a.1 + 2. * d.scale {
            return false;
        }
        let (stem, shelf) = (
            Entity::Line(*a, *b + delta),
            Entity::Line(*c + delta, *e + delta),
        );
        d.items[index - 2].entity = stem;
        d.items[index - 1].entity = shelf;
    } else {
        return false;
    }
    if let Entity::Text(p, ..) = &mut d.items[index].entity {
        *p = next
    }
    true
}

fn placements<'a>(
    book: &'a Book,
    sheet: &str,
    counts: &BTreeMap<String, usize>,
) -> Vec<Placement<'a>> {
    if let Some(page) = book.pages.get(sheet) {
        let mut v = vec![Placement {
            drawing: &page.paper,
            scale: 1.,
            offset: O,
            clip: Bounds {
                lo: O,
                hi: page.size,
            },
            movable: false,
        }];
        for port in &page.ports {
            let d = &book.drawings[&port.id];
            let half = port.size * 0.5;
            let lo = port.center - half;
            let hi = port.center + half;
            v.push(Placement {
                drawing: d,
                scale: port.scale,
                offset: port.center - d.bounds.center() * (1. / port.scale),
                clip: Bounds {
                    lo: P(lo.0.max(0.), lo.1.max(0.)),
                    hi: P(hi.0.min(page.size.0), hi.1.min(page.size.1)),
                },
                movable: counts[&port.id] == 1,
            });
        }
        v
    } else {
        let d = &book.drawings[sheet];
        let b = d.bounds.pad(7. * d.scale);
        vec![Placement {
            drawing: d,
            scale: d.scale,
            offset: -b.lo * (1. / d.scale),
            clip: Bounds {
                lo: O,
                hi: b.size() * (1. / d.scale),
            },
            movable: true,
        }]
    }
}

fn repair(
    views: &[Placement],
    style: &Style,
    scan0: &Scan,
    trials: &mut usize,
) -> Option<(Drawing, Value)> {
    let mut tried = BTreeSet::new();
    for hit in &scan0.hits {
        if hit.code == "MISSING_GLYPH" {
            continue;
        }
        for pos in [Some(hit.label), hit.other].into_iter().flatten() {
            if !tried.insert(pos) {
                continue;
            }
            let part = &scan0.parts[pos];
            let place = views[part.view];
            if !place.movable || !matches!(part.shape, Shape::Label(_)) {
                continue;
            }
            let item = &place.drawing.items[part.source];
            let Entity::Text(_, _, height, angle) = item.entity else {
                continue;
            };
            if item.role != "note" && item.layer != "level" {
                continue;
            }
            if *trials >= MAX_TRIALS {
                return None;
            }
            let mut changed = place.drawing.clone();
            for step in [0.6, 1.55, 2.4, 3.2] {
                for side in [1., -1.] {
                    if *trials >= MAX_TRIALS {
                        return None;
                    }
                    let delta = P::polar(angle).left() * (height * step * side);
                    for i in part.source.saturating_sub(2)..=part.source {
                        changed.items[i]
                            .entity
                            .clone_from(&place.drawing.items[i].entity);
                    }
                    if !adjust(&mut changed, part.source, delta) {
                        continue;
                    }
                    *trials += 1;
                    let mut candidate = views.to_vec();
                    candidate[part.view].drawing = &changed;
                    let result = scan(&candidate, style)?;
                    if !result.hits.contains(hit) && result.hits.is_subset(&scan0.hits) {
                        return Some((
                            changed,
                            json!({"view":place.drawing.id,"id":item.id,"item":part.source,
                            "from":xy(part.center),"to":xy(part.center+delta*(1./place.scale))}),
                        ));
                    }
                }
            }
        }
    }
    None
}

/// Run on the copy used for plotting. The source project and its editable
/// geometry remain unchanged. A pass here covers geometric checks only.
pub fn run(book: &mut Book, style: &Style, autofix: bool) -> Value {
    let mut counts = BTreeMap::new();
    for page in book.pages.values() {
        for port in &page.ports {
            *counts.entry(port.id.clone()).or_insert(0) += 1;
        }
    }
    let mut sheets: Vec<_> = book.pages.keys().cloned().collect();
    sheets.extend(
        book.drawings
            .keys()
            .filter(|k| !counts.contains_key(*k))
            .cloned(),
    );
    let mut complete = !sheets.is_empty();
    let mut issues = vec![];
    let mut fixes = vec![];
    let mut checked = 0;
    let mut issue_count = 0;
    let mut trials = 0;
    let mut checked_sheets = vec![];
    for sheet in sheets {
        loop {
            let views = placements(book, &sheet, &counts);
            let Some(result) = scan(&views, style) else {
                complete = false;
                issue_count += 1;
                if issues.len() < MAX_REPORT {
                    issues.push(json!({"sheet":sheet,"code":"PREFLIGHT_LIMIT"}));
                }
                break;
            };
            if autofix
                && fixes.len() < MAX_REPORT
                && trials < MAX_TRIALS
                && let Some((changed, mut fix)) = repair(&views, style, &result, &mut trials)
            {
                fix["sheet"] = json!(sheet);
                fixes.push(fix);
                book.drawings.insert(changed.id.clone(), changed);
                continue;
            }
            checked += result.labels;
            checked_sheets.push(
                json!({"sheet":sheet,"checked":result.labels,"issue_count":result.hits.len()}),
            );
            issue_count += result.hits.len();
            for h in result.hits.iter().take(MAX_REPORT - issues.len()) {
                let part = &result.parts[h.label];
                let d = views[part.view].drawing;
                let obj = &d.items[part.source];
                let mut v = json!({"sheet":sheet,"view":d.id,"id":obj.id,"item":part.source,"code":h.code,
                    "x":mm(part.center.0),"y":mm(part.center.1),"text":part.text.chars().take(80).collect::<String>()});
                if let Some(j) = h.other {
                    let other = &result.parts[j];
                    let drawing = views[other.view].drawing;
                    v["other"] = json!(drawing.items[other.source].id);
                    v["other_item"] = json!(other.source);
                    v["other_view"] = json!(drawing.id);
                }
                issues.push(v);
            }
            break;
        }
    }
    json!({"ok":complete&&issue_count==0,"complete":complete,"checked":checked,"sheets":checked_sheets,
        "issue_count":issue_count,"issues":issues,"fixed":fixes.len(),"fixes":fixes,
        "truncated":issues.len()<issue_count})
}
