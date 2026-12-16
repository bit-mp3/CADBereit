use crate::{Error, Result, drawing::*, err, geom::*, model::*, views::*};
use Entity::*;
use serde::Serialize;
use std::collections::BTreeMap as Map;
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Port {
    pub id: String,
    pub center: P,
    pub size: P,
    pub model_center: P,
    pub scale: f64,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Page {
    pub id: String,
    pub size: P,
    pub paper: Drawing,
    pub ports: Vec<Port>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form: Option<u8>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub geometry: Map<String, Geometry>,
    pub drawings: Map<String, Drawing>,
    pub pages: Map<String, Page>,
    pub page_order: Vec<String>,
    pub warnings: Vec<String>,
}
#[derive(Clone)]
pub struct Canvas {
    pub size: P,
    pub items: Vec<Item>,
}
impl Canvas {
    fn add(&mut self, d: &Drawing, s: f64, t: P) {
        for i in &d.items {
            if let Entity::Library(name, p, angle) = &i.entity {
                for (color, part) in &crate::catalog::all()[name] {
                    let layer = match color {
                        1 => "cs_supply",
                        5 => "cs_return",
                        6 => "cs_axis",
                        _ => &i.layer,
                    };
                    let e = crate::services::transformed(part, *p, *angle);
                    self.items.push(Item {
                        entity: e.map(s, t),
                        layer: layer.to_string(),
                        ..i.clone()
                    })
                }
            } else {
                for (n, entity) in i
                    .entity
                    .expand_localized(d.language)
                    .into_iter()
                    .enumerate()
                {
                    let color = if let Entity::Symbol { colors, .. } = &i.entity {
                        colors.get(n).copied()
                    } else {
                        None
                    };
                    let layer = match color {
                        Some(1) => "cs_supply",
                        Some(5) => "cs_return",
                        Some(6) => "cs_axis",
                        _ => &i.layer,
                    };
                    self.items.push(Item {
                        layer: layer.into(),
                        entity: entity.map(s, t),
                        ..i.clone()
                    })
                }
            }
        }
    }
}
impl Book {
    pub fn new(m: &Model, style: &Style) -> Result<Book> {
        style.validate()?;
        let mut book = Self::default();
        let mut right = 0.;
        let mut order: Vec<_> = m
            .view_order
            .iter()
            .map(|id| &m.views[id])
            .filter(|v| !v.id.starts_with('_'))
            .collect();
        order.sort_by_key(|v| v.kind != "plan");
        if order.len() > 32 || m.sheets.len() > 16 {
            return err("LIMIT", "Максимум 32 вида и 16 листов");
        }
        let mut total_items = 0;
        for v in order {
            let scale = m
                .sheets
                .values()
                .find(|p| p.views.contains(&v.id))
                .map_or(50., |p| p.scale);
            let scale = v.detail_scale.unwrap_or(scale);
            let g = derive(m, v)?;
            let mut d = draft(m, v, &g, scale, style)?;
            total_items += d.items.len();
            crate::budget::spend(d.items.len())?;
            if total_items > 40000 || d.items.len() > 12000 {
                return err(
                    "LIMIT",
                    "Больше 12000 сущностей на виде или 40000 в проекте",
                );
            }
            if d.items.is_empty() {
                book.warnings.push(format!("EMPTY_VIEW {}", v.id))
            }
            if !book.drawings.is_empty() {
                d.offset = X * (right + scale * 60. - d.bounds.lo.0)
            }
            right = d.bounds.hi.0 + d.offset.0;
            book.warnings.extend(d.issue_list());
            book.geometry.insert(v.id.clone(), g);
            book.drawings.insert(v.id.clone(), d);
        }
        book.page_order = m.sheet_order.clone();
        for (i, id) in m.sheet_order.iter().enumerate() {
            let sheet = &m.sheets[id];
            let p = page(m, &book, sheet, style, i + 1)?;
            book.warnings.extend(p.paper.issue_list());
            book.pages.insert(sheet.id.clone(), p);
        }
        Ok(book)
    }
    pub fn canvas(&self, view: Option<&str>, crop: Option<Bounds>) -> Result<Canvas> {
        let id = view
            .or_else(|| {
                self.page_order
                    .first()
                    .or_else(|| self.drawings.keys().next())
                    .map(String::as_str)
            })
            .ok_or_else(|| Error::new("VIEW_REQUIRED", "Нет вида"))?;
        let mut c = Canvas {
            size: O,
            items: vec![],
        };
        if let Some(page) = self.pages.get(id) {
            c.size = page.size;
            c.add(&page.paper, 1., O);
            for port in &page.ports {
                let d = &self.drawings[&port.id];
                c.add(
                    d,
                    1. / port.scale,
                    port.center - d.bounds.center() * (1. / port.scale),
                )
            }
            if let Some(b) = crop {
                c.size = b.size();
                for i in &mut c.items {
                    i.entity = i.entity.map(1., -b.lo)
                }
            }
        } else if let Some(d) = self.drawings.get(id) {
            let b = crop.unwrap_or(d.bounds.pad(7. * d.scale));
            c.size = b.size() * (1. / d.scale);
            c.add(d, 1. / d.scale, -b.lo * (1. / d.scale))
        } else {
            return err("UNKNOWN_VIEW", id);
        }
        if c.size.0 < 0.1 || c.size.1 < 0.1 || c.size.0 > 5000. || c.size.1 > 5000. {
            return err("CANVAS_SIZE", "Проверьте границы изображения");
        }
        Ok(c)
    }
}
fn page(m: &Model, book: &Book, s: &Sheet, style: &Style, index: usize) -> Result<Page> {
    let id = &s.id;
    let overflow = || {
        Error::new(
            "SHEET_OVERFLOW",
            format!("Лист {id}, 1:{} не помещается", s.scale),
        )
        .at(id, 1, 1)
        .detail(
            serde_json::json!(s.scale),
            serde_json::json!(s.size),
            "Разделите виды по листам или увеличьте знаменатель масштаба",
        )
    };
    let mut p = Drawing {
        id: id.clone(),
        language: style.language,
        scale: 1.,
        ..Default::default()
    };
    let form = s.stamp.as_ref().map(|t| t.form);
    let spds = s.stamp.as_ref().is_some_and(|t| t.is_spds());
    let (margin, top, right, band) = if let Some(stamp) = &s.stamp {
        stamp.draw(&mut p, s)?
    } else {
        let margin = style.margin;
        let top = s.size.1 - margin;
        let right = s.size.0 - margin;
        let frame = Bounds {
            lo: P(margin, margin),
            hi: P(right, top),
        };
        p.put(id, "sheet", "frame", Poly(frame.ring(), true));
        let band = margin + 24.;
        p.line(id, "sheet", "frame", P(margin, band), P(right, band));
        let x1 = right - 182.;
        let x2 = right - 68.;
        let x3 = right - 30.;
        for x in [x1, x2, x3] {
            p.line(id, "sheet", "frame", P(x, margin), P(x, band))
        }
        let (title, scale, sheet, unit, paper, metres) = match style.language {
            Language::Ru => (
                "НАИМЕНОВАНИЕ",
                "МАСШТАБ",
                "ЛИСТ",
                "Размеры в мм. Отметки в м.",
                "А3   /   Печать 100%",
                " м",
            ),
            Language::En => (
                "DRAWING TITLE",
                "SCALE",
                "SHEET",
                "Dimensions in mm. Levels in m.",
                "A3   /   Print at 100%",
                " m",
            ),
        };
        for (a, b, tag, value, kind) in [
            (x1, x2, title, s.title.clone(), "title"),
            (x2, x3, scale, format!("1:{}", s.scale), "scale"),
            (x3, right, sheet, format!("{index:02}"), "page"),
        ] {
            let h = if kind == "title" {
                style.title * 0.85
            } else {
                style.title * 0.78
            };
            if width(&value, h) > b - a - 4. {
                return Err(overflow());
            }
            p.text(id, "accent", P((a + b) * 0.5, band - 5.8), tag, 2.1);
            p.put(
                id,
                "sheet",
                "field",
                Mark(P((a + b) * 0.5, margin + 8.5), value, h, kind.into()),
            )
        }
        let h = style.text;
        p.put(
            id,
            "accent",
            "field",
            Mark(
                P(margin + 24., margin + 12.),
                style.stamp.clone(),
                3.4,
                "stamp".into(),
            ),
        );
        p.line(
            id,
            "fine",
            "frame",
            P(margin + 49., margin + 5.),
            P(margin + 49., band - 5.),
        );
        let fit = |text: &str, x: f64, h: f64| -> Result<f64> {
            let w = width(text, h);
            if x + w > x1 - 3. {
                return Err(overflow());
            }
            Ok(x + w * 0.5)
        };
        p.text(
            id,
            "text",
            P(fit(unit, margin + 56., h)?, margin + 15.3),
            unit,
            h,
        );
        p.text(
            id,
            "view",
            P(fit(paper, margin + 56., h)?, margin + 8.7),
            paper,
            h,
        );
        // A real scale bar in model metres, independent of the drawing extents.
        let len = if s.scale >= 40. { 2000. } else { 500. };
        let bar = len / s.scale;
        let x = x1 - 13. - bar;
        if x > margin + 56. + width(unit, h) + 12. {
            for i in 0..=2 {
                let z = x + i as f64 * bar * 0.5;
                p.line(id, "accent", "scale", P(z, margin + 8.), P(z, margin + 11.));
                p.text(
                    id,
                    "text",
                    P(z, margin + 15.),
                    format!(
                        "{}{}",
                        style.language.dimension(len * i as f64 / 2000.),
                        if i == 2 { metres } else { "" }
                    ),
                    2.25,
                )
            }
            p.line(
                id,
                "sheet",
                "scale",
                P(x, margin + 9.5),
                P(x + bar, margin + 9.5),
            )
        }
        (margin, top, right, band)
    };
    if s.views.is_empty() {
        if p.bounds.lo.0 < 0.
            || p.bounds.lo.1 < 0.
            || p.bounds.hi.0 > s.size.0
            || p.bounds.hi.1 > s.size.1
        {
            return Err(overflow());
        }
        return Ok(Page {
            id: id.clone(),
            size: s.size,
            paper: p,
            ports: vec![],
            form,
        });
    }
    // Try every contiguous partition, retaining the requested scale of each view.
    // The title-block profile already reserves a binding margin on the left.
    let inset = if spds {
        2.
    } else if form.is_some() {
        5.
    } else {
        7.
    };
    let vertical = if spds { 2. } else { 5. };
    let size = P(right - margin - 2. * inset, top - band - 2. * vertical);
    // Columns that clear the left edge of the title block may use its full height.
    let available = |x: f64| {
        if let Some(stamp) = &s.stamp
            && spds
            && x <= right - stamp.size_mm[0] - inset
        {
            return size.1 + stamp.size_mm[1];
        }
        size.1
    };
    let heading = |key: &str| {
        let v = &m.views[key];
        if matches!(v.kind.as_str(), "schedule" | "detail") || v.title.contains("1:") {
            v.title.clone()
        } else {
            format!("{}  (1:{})", v.title, dim_text(book.drawings[key].scale))
        }
    };
    let n = s.views.len();
    if n > 10 {
        return Err(overflow());
    }
    let mut need = vec![];
    for key in &s.views {
        let Some(d) = book.drawings.get(key) else {
            return err("UNKNOWN_VIEW", key);
        };
        if d.scale != m.views[key].detail_scale.unwrap_or(s.scale) {
            return err(
                "SCALE_CONFLICT",
                "Задайте единый масштаб для повторяющегося вида",
            );
        }
        let b = d.bounds.size() * (1. / d.scale);
        if spds {
            let title = width(&heading(key), 3.5);
            need.push(P(b.0.max(title) + 7., b.1 + 17.))
        } else {
            let title = width(&m.views[key].title, style.title * 0.81) + 25.;
            need.push(P((b.0 + 10.).max(title), b.1 + 23.))
        }
    }
    let mut best = None;
    let mut score = 1e30;
    for mask in 0..(1 << (n - 1)) {
        let mut cols = vec![];
        let mut start = 0;
        for i in 0..n {
            if i == n - 1 || mask & (1 << i) != 0 {
                let w = need[start..=i].iter().map(|q| q.0).fold(0., f64::max);
                let h = need[start..=i].iter().map(|q| q.1).sum::<f64>();
                cols.push((start, i, w, h));
                start = i + 1
            }
        }
        let w = cols.iter().map(|c| c.2).sum::<f64>();
        if w > size.0 || size.1 <= 0. {
            continue;
        }
        let extra = (size.0 - w) / cols.len() as f64;
        let mut edge = margin + inset;
        let mut k = w / size.0;
        for col in &cols {
            edge += col.2 + extra;
            k = k.max(col.3 / available(edge));
        }
        if k > 1. {
            continue;
        }
        if k < score {
            best = Some((cols, w));
            score = k
        }
    }
    let (cols, w) = best.ok_or_else(overflow)?;
    let mut ports = vec![];
    let extra = (size.0 - w) / cols.len() as f64;
    let mut x = margin + inset;
    for (a, b, colw, colh) in cols {
        let cw = colw + extra;
        let mut y = top - vertical;
        let more = (available(x + cw) - colh) / (b - a + 1) as f64;
        for (i, key) in s.views.iter().enumerate().take(b + 1).skip(a) {
            let h = need[i].1 + more;
            let d = &book.drawings[key];
            let center = P(x + cw * 0.5, y - (h + 13.) * 0.5);
            if spds {
                // Keep the title with its view even when a column has spare space.
                let label = heading(key);
                let height = if width(&label, 5.) <= cw - 7. {
                    5.
                } else {
                    3.5
                };
                let top_edge = center.1 + d.bounds.size().1 / (2. * d.scale);
                p.text(key, "sheet", P(center.0, top_edge + 8.), label, height);
            } else {
                let title = &m.views[key].title;
                let line_y = y - 12.;
                p.text(
                    key,
                    "accent",
                    P(x + 8., y - 6.),
                    format!("{:02}", i + 1),
                    3.1,
                );
                let th = style.title * 0.81;
                p.text(
                    key,
                    "sheet",
                    P(x + 18. + width(title, th) * 0.5, y - 6.),
                    title,
                    th,
                );
                p.line(
                    key,
                    "accent",
                    "heading",
                    P(x + 3., line_y),
                    P(x + 13., line_y),
                );
                p.line(
                    key,
                    "fine",
                    "heading",
                    P(x + 13., line_y),
                    P(x + cw - 3., line_y),
                );
            }
            let size = d.bounds.size() * (1. / d.scale) + P(4., 4.);
            ports.push(Port {
                id: key.clone(),
                center,
                size,
                model_center: d.bounds.center() + d.offset,
                scale: d.scale,
            });
            y -= h;
        }
        x += cw;
    }
    if p.bounds.lo.0 < 0.
        || p.bounds.lo.1 < 0.
        || p.bounds.hi.0 > s.size.0
        || p.bounds.hi.1 > s.size.1
    {
        return Err(overflow());
    }
    Ok(Page {
        id: id.clone(),
        size: s.size,
        paper: p,
        ports,
        form,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Program;
    #[test]
    fn a3() {
        let src = include_str!("../../../examples/room.ap");
        let make = |s: &str| {
            Book::new(
                &Model::build(&Program::default().apply(s).unwrap()).unwrap(),
                &Style::default(),
            )
        };
        for w in [6000, 7200] {
            let b = make(&src.replace("param W = 6000", &format!("param W = {w}"))).unwrap();
            assert!(b.warnings.is_empty(), "{:?}", b.warnings);
            let page = &b.pages["sheet1"];
            assert_eq!(page.ports.len(), 3);
            for i in b.canvas(None, None).unwrap().items {
                let bb = i.entity.bounds();
                assert!(
                    if cfg!(feature = "share") {
                        bb.lo.0 >= 0. && bb.lo.1 >= 0. && bb.hi.0 <= 420. && bb.hi.1 <= 297.
                    } else {
                        bb.lo.0 >= 8. && bb.lo.1 >= 8. && bb.hi.0 <= 412. && bb.hi.1 <= 289.
                    },
                    "{:?}",
                    i
                )
            }
        }
        assert_eq!(
            make(&src.replace("scale=50", "scale=20")).unwrap_err().code,
            "SHEET_OVERFLOW"
        )
    }
}
