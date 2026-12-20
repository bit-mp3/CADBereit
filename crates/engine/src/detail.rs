//! Optional drawing geometry for details, annotation, and reference symbols.
//! Only insert() creates a physical device. place() also works on a legend.
use crate::{Error, Result, drawing::*, err, geom::*, lang::*, model::*, positive};
use Entity::*;
use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Graphic {
    ids: String,
    layer: String,
    item: Part,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
enum Part {
    Shape(Entity),
    Pattern(Region, f64),
    Note(P, String, Option<f64>, f64),
    Leader(P, P, String, Option<f64>, bool),
    Symbol(String, P, f64),
}
impl Model {
    fn detail_point(&self, e: &Expr, plan: bool) -> Result<P> {
        if plan
            && let Expr::Ref(name) = e
            && let Some(p) = self.services.anchor(name)
        {
            return Ok(p.xy());
        }
        self.point(e)
    }

    pub(crate) fn primitive(&self, c: &Call, plan: bool, embedded: bool) -> Result<Entity> {
        let point = |i| self.detail_point(c.arg(i)?, plan);
        let keys = if embedded { "" } else { "layer" };
        Ok(match c.op.as_str() {
            "line" => {
                c.check(2, 2, keys)?;
                let (a, b) = (point(0)?, point(1)?);
                positive(checked_span(a, b), "line")?;
                Line(a, b)
            }
            "circle" => {
                c.check(2, 2, keys)?;
                Circle(point(0)?, positive(self.mm(c.arg(1)?)?, "radius")?)
            }
            "arc" => {
                c.check(4, 4, keys)?;
                let (a, b) = (
                    self.num(c.arg(2)?)?.rem_euclid(360.),
                    self.num(c.arg(3)?)?.rem_euclid(360.),
                );
                if (b - a).abs() < 1e-8 {
                    return err("ARC", "Для полной окружности задайте circle");
                }
                Arc(point(0)?, positive(self.mm(c.arg(1)?)?, "radius")?, a, b)
            }
            "polyline" => {
                c.check(1, 1, if embedded { "closed" } else { "layer closed" })?;
                let mut pts = c
                    .arg(0)?
                    .list()?
                    .iter()
                    .map(|e| self.detail_point(e, plan))
                    .collect::<Result<Vec<_>>>()?;
                let mut closed = match c.text("closed", "no")?.as_str() {
                    "yes" => true,
                    "no" => false,
                    _ => return err("ARGUMENT", "closed принимает yes или no"),
                };
                if pts.len() > 1 && (pts[0] - pts[pts.len() - 1]).len() < EPS {
                    pts.pop();
                    closed = true;
                }
                if pts.len() < if closed { 3 } else { 2 }
                    || pts.len() > 1024
                    || pts.windows(2).any(|p| checked_span(p[0], p[1]) < 0.001)
                {
                    return err("POLYLINE", "Требуются различные вершины, до 1024 точек");
                }
                Poly(pts, closed)
            }
            _ => {
                return err(
                    "PRIMITIVE",
                    "Для графики блока допустимы line, polyline, arc и circle",
                );
            }
        })
    }

    pub(crate) fn annotation(&self, v: &View, c: &Call) -> Result<Option<Graphic>> {
        let plan = v.kind == "plan";
        let point = |k| self.detail_point(c.get(k)?, plan);
        let rotation = || {
            c.kw.get("rotation")
                .map(|e| self.num(e))
                .transpose()
                .map(|a| a.unwrap_or(0.).rem_euclid(360.))
        };
        let (default, item) = match c.op.as_str() {
            "line" | "polyline" | "arc" | "circle" => {
                ("view", Part::Shape(self.primitive(c, plan, false)?))
            }
            "hatch" => {
                c.check(1, 1, "holes pitch layer")?;
                let r = self.holes(c, self.contour(c.arg(0)?)?)?;
                let step =
                    c.kw.get("pitch")
                        .map(|e| self.num(e))
                        .transpose()?
                        .unwrap_or(1.6);
                if !(0.3..=30.).contains(&step) {
                    return err("HATCH", "Шаг на бумаге от 0,3 до 30 мм");
                }
                ("hatch", Part::Pattern(r, step))
            }
            "note" | "leader" => {
                let text = c.arg(0)?.string()?.trim().to_string();
                if text.is_empty() || text.chars().count() > 220 {
                    return err("TEXT", "Укажите от 1 до 220 знаков");
                }
                let h = c.kw.get("height").map(|e| self.num(e)).transpose()?;
                if h.is_some_and(|x| !(1.5..=20.).contains(&x)) {
                    return err("TEXT", "Высота текста на бумаге от 1,5 до 20 мм");
                }
                let at = point("at")?;
                if c.op == "note" {
                    c.check(1, 1, "at height rotation layer")?;
                    ("text", Part::Note(at, text, h, rotation()?))
                } else {
                    c.check(1, 1, "at from height side layer")?;
                    let from = point("from")?;
                    positive((at - from).len(), "leader")?;
                    let left = match c
                        .text("side", if at.0 < from.0 { "left" } else { "right" })?
                        .as_str()
                    {
                        "right" => false,
                        "left" => true,
                        _ => return err("ARGUMENT", "Сторона выноски left или right"),
                    };
                    ("text", Part::Leader(from, at, text, h, left))
                }
            }
            "place" => {
                c.check(1, 1, "at layer rotation")?;
                let id = c.arg(0)?.reference()?;
                if !self.services.blocks.contains_key(id) {
                    return err("UNKNOWN_BLOCK", id);
                }
                ("object", Part::Symbol(id.into(), point("at")?, rotation()?))
            }
            _ => return Ok(None),
        };
        let mut refs = std::collections::BTreeSet::new();
        for e in c.args.iter().chain(c.kw.values()) {
            e.refs(&mut refs)
        }
        refs.insert(v.id.clone());
        Ok(Some(Graphic {
            ids: refs.into_iter().collect::<Vec<_>>().join(","),
            layer: c.text("layer", default)?,
            item,
        }))
    }
}

pub fn draw(d: &mut Drawing, m: &Model, v: &View, style: &Style) -> Result<()> {
    for g in v.graphics.iter().rev() {
        let id = g.ids.as_str();
        let k = g.layer.as_str();
        let layer = if style.layers.contains_key(k) {
            k
        } else {
            style
                .layers
                .iter()
                .find(|(_, l)| l.name == k)
                .map(|(key, _)| key.as_str())
                .ok_or_else(|| {
                    Error::new("STYLE_LAYER", format!("В профиле нет слоя {k}")).at(&v.id, 1, 1)
                })?
        };
        match &g.item {
            Part::Shape(e) => d.put(id, layer, "detail", e.clone()),
            Part::Pattern(region, pitch) => {
                for r in region {
                    d.put(id, layer, "pattern", Hatch(r.clone(), pitch * d.scale))
                }
            }
            Part::Note(p, s, h, a) => d.put(
                id,
                layer,
                "note",
                Text(*p, s.clone(), h.unwrap_or(style.text) * d.scale, *a),
            ),
            Part::Leader(from, at, s, h, left) => {
                let h = h.unwrap_or(style.text) * d.scale;
                let w = width(s, h) + h;
                let sign = if *left { -1. } else { 1. };
                let end = *at + X * (w * sign);
                d.line(id, layer, "leader", *from, *at);
                d.line(id, layer, "leader", *at, end);
                let u = (*at - *from).unit() * h * 0.85;
                for side in [-1., 1.] {
                    d.line(
                        id,
                        layer,
                        "arrow",
                        *from,
                        *from + u + u.left() * (side * 0.18),
                    );
                }
                d.put(
                    id,
                    layer,
                    "note",
                    Text((*at + end) * 0.5 + Y * (1.15 * h), s.clone(), h, 0.),
                );
            }
            Part::Symbol(name, p, angle) => {
                let b = &m.services.blocks[name];
                let e = if b.size.2 == 0. {
                    Library(b.symbol.clone(), *p, *angle)
                } else {
                    let mut attrs = vec![("BLOCK".into(), b.id.clone())];
                    if let Some(key) = &b.imported {
                        attrs.push(("SOURCE".into(), key.clone()))
                    }
                    Symbol {
                        name: format!("KEY_{}", b.id),
                        p: *p,
                        angle: *angle,
                        parts: b.parts.clone(),
                        colors: b.colors.clone(),
                        attrs,
                        mark: String::new(),
                        text: *p,
                        height: style.text * d.scale,
                    }
                };
                d.put(id, layer, "reference", e);
            }
        }
    }
    Ok(())
}
