//! Flatten supported child inserts within one selectable parent block.
//! Resolve forward references bottom-up. Never recursively expand the file.
use super::*;

pub(super) struct Ref {
    pub slot: usize,
    pub key: String,
    pub layer: String,
    pub handle: String,
    pub color: i16,
    pub point: P,
    pub angle: f64,
    pub scale: f64,
    pub flip: bool,
}
pub(super) type Pending = Map<String, Vec<Ref>>;

pub(super) fn mirror(e: Entity) -> Result<Entity> {
    let reflect = |P(x, y): P| P(-x, y);
    Ok(match e {
        Line(p, q) => Line(reflect(p), reflect(q)),
        Circle(p, r) => Circle(reflect(p), r),
        Arc(p, r, a, b) => Arc(
            reflect(p),
            r,
            (180. - b).rem_euclid(360.),
            (180. - a).rem_euclid(360.),
        ),
        Poly(r, c) => Poly(r.into_iter().map(reflect).collect(), c),
        _ => return err("DXF_FORMAT", "Неподдерживаемая ориентация"),
    })
}
pub(super) fn expand(f: &mut File, mut pending: Pending, mut total: usize) -> Result<()> {
    if pending.is_empty() {
        return Ok(());
    }
    let lookup: Map<_, _> = f
        .blocks
        .keys()
        .map(|name| (name.to_lowercase(), name.clone()))
        .collect();
    for refs in pending.values_mut() {
        for r in refs {
            if !f.blocks.contains_key(&r.key) {
                if let Some(key) = lookup.get(&r.key.to_lowercase()) {
                    r.key.clone_from(key)
                }
            }
        }
    }
    let mut expanded_vertices = 0usize;
    for depth in 0..=12 {
        if pending.is_empty() {
            return Ok(());
        }
        let ready: Vec<String> = pending
            .iter()
            .filter(|(_, r)| {
                r.iter()
                    .all(|i| i.key.is_empty() || !pending.contains_key(&i.key))
            })
            .map(|(key, _)| key.clone())
            .collect();
        if ready.is_empty() {
            return err("BLOCK_CYCLE", "Циклические вхождения в библиотеке DXF");
        }
        for parent in ready {
            let model = parent.is_empty();
            if depth == 12 && !model {
                return err("LIMIT", "Больше 12 уровней вложенных блоков");
            }
            let mut plain = if model {
                std::mem::take(&mut f.items)
            } else {
                std::mem::take(&mut f.blocks.get_mut(&parent).unwrap().1)
            }
            .into_iter();
            let mut out = Vec::new();
            let mut cursor = 0;
            for r in pending.remove(&parent).unwrap() {
                out.extend(plain.by_ref().take(r.slot - cursor));
                cursor = r.slot;
                let Some((base, parts)) = f.blocks.get(&r.key) else {
                    lost(f, &parent, "MISSING_BLOCK");
                    continue;
                };
                if !model && let Some(losses) = f.block_losses.get(&r.key) {
                    crate::budget::spend(losses.len() * 100)?;
                    let losses = losses.clone();
                    let dest = f.block_losses.entry(parent.clone()).or_default();
                    for (code, count) in losses {
                        let prev = dest.entry(code).or_default();
                        *prev = prev.saturating_add(count)
                    }
                }
                if parts.is_empty() || parts.len() > 1024 {
                    lost(f, &parent, "COMPLEX_INSERT");
                    continue;
                }
                total += parts.len();
                if total > 25000 || (!model && out.len() + parts.len() + plain.len() > 1024) {
                    return err("LIMIT", "Слишком много деталей во вложенных блоках");
                }
                let mut symbol = Vec::new();
                let mut colors = Vec::new();
                let mut dropped_text = 0;
                for child in parts {
                    expanded_vertices += match &child.entity {
                        Poly(v, _) => v.len(),
                        _ => 2,
                    };
                    if expanded_vertices > 250_000 {
                        return err("LIMIT", "Слишком много точек во вхождениях");
                    }
                    let mut e = child.entity.map(r.scale, -*base * r.scale);
                    if r.flip {
                        if matches!(e, Text(..)) {
                            dropped_text += 1;
                            continue;
                        }
                        e = mirror(e)?;
                    }
                    let color = if child.color == 0 {
                        r.color
                    } else {
                        child.color
                    };
                    if model {
                        symbol.push(e);
                        colors.push(color)
                    } else {
                        let e = transformed(&e, r.point, r.angle);
                        let bounds = e.bounds();
                        if [bounds.lo.0, bounds.hi.0, bounds.lo.1, bounds.hi.1]
                            .iter()
                            .any(|x| !x.is_finite() || x.abs() > 1e8)
                        {
                            return err("COORDINATE_RANGE", "Координаты вложенного блока");
                        }
                        out.push(SourceItem {
                            color,
                            entity: e,
                            kind: child.kind.clone(),
                            handle: child.handle.clone(),
                            layer: if child.layer == "0" {
                                r.layer.clone()
                            } else {
                                child.layer.clone()
                            },
                        });
                    }
                }
                for _ in 0..dropped_text {
                    lost(f, &parent, "MIRRORED_TEXT")
                }
                if model && !symbol.is_empty() {
                    let name = format!(
                        "REF_{}",
                        r.key
                            .chars()
                            .filter(|c| c.is_alphanumeric() || *c == '_')
                            .take(50)
                            .collect::<String>()
                    );
                    out.push(SourceItem {
                        layer: r.layer,
                        handle: r.handle,
                        kind: "INSERT".into(),
                        color: r.color,
                        entity: Symbol {
                            name,
                            p: r.point,
                            angle: r.angle,
                            parts: symbol,
                            colors,
                            attrs: vec![("SOURCE".into(), r.key)],
                            mark: String::new(),
                            text: r.point,
                            height: 2.5,
                        },
                    })
                }
            }
            out.extend(plain);
            if model {
                f.items = out
            } else {
                f.blocks.get_mut(&parent).unwrap().1 = out
            }
        }
    }
    if !pending.is_empty() {
        return err("LIMIT", "Больше 12 уровней вложенных блоков");
    }
    Ok(())
}

pub(super) struct Path {
    pub layer: String,
    pub handle: String,
    pub color: i16,
    pub closed: bool,
    pub mirrored: bool,
    pub points: Vec<(P, f64)>,
}

/// DXF group 42 stores tan(included angle / 4) at the segment's first vertex.
/// Splitting a curved path yields native lines and circular arcs, even when the
/// sweep is greater than 180 degrees or belongs to the closing segment.
pub(super) fn segments(f: &mut File, block: &str, v: Vec<(P, f64)>, closed: bool) -> Vec<Entity> {
    if v.len() < 2 {
        lost(f, block, "EMPTY_POLYLINE");
        return vec![];
    }
    let count = if closed { v.len() } else { v.len() - 1 };
    if v[..count].iter().all(|(_, b)| *b == 0.) {
        return vec![Poly(v.into_iter().map(|(p, _)| p).collect(), closed)];
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let (p, b) = v[i];
        let q = v[(i + 1) % v.len()].0;
        let delta = q - p;
        if delta.len() < EPS {
            lost(f, block, "ZERO_LINE");
            continue;
        }
        if b == 0. {
            out.push(Line(p, q));
            continue;
        }
        let center = (p + q) * 0.5 + delta.left() * ((b.recip() - b) * 0.25);
        let radius = (p - center).len();
        if !radius.is_finite() || radius > 1e8 || center.0.abs() > 1e8 || center.1.abs() > 1e8 {
            lost(f, block, "ARC_RANGE");
            continue;
        }
        let mut a = (p - center).angle().rem_euclid(360.);
        let mut z = (q - center).angle().rem_euclid(360.);
        if b < 0. {
            std::mem::swap(&mut a, &mut z)
        }
        out.push(Arc(center, radius, a, z));
    }
    out
}
