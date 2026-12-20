use crate::{Error, Result, drawing::*, err, geom::*, lang::*, model::*, positive};
use serde::Serialize;
use serde_json::json;
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Axis {
    pub id: String,
    pub axis: String,
    pub label: String,
    pub offset: f64,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Flight {
    pub id: String,
    pub start: P,
    pub end: P,
    pub level: String,
    pub top: String,
    pub width: f64,
    pub risers: usize,
    pub rise_mm: f64,
    pub tread_mm: f64,
}
impl Model {
    pub(crate) fn building(&mut self, d: &Definition, c: &Call) -> Result<()> {
        let id = d.id.clone();
        if c.op == "axis" {
            c.check(0, 0, "x y label")?;
            let (axis, e) = match (c.kw.get("x"), c.kw.get("y")) {
                (Some(e), None) => ("x", e),
                (None, Some(e)) => ("y", e),
                _ => return err("AXIS", "Нужна координата x или y"),
            };
            let offset = self.mm(e)?;
            self.axes.insert(
                id.clone(),
                Axis {
                    axis: axis.into(),
                    label: c.text("label", &id)?,
                    offset,
                    id,
                },
            );
            return Ok(());
        }
        let (level, z0) = self.level(c, "base")?;
        let mm = |k: &str| self.mm(c.get(k)?);
        let pos = |k: &str| positive(mm(k)?, k);
        match c.op.as_str() {
            "wall" => {
                c.check(2, 2, "base height thickness material")?;
                let a = self.point(c.arg(0)?)?;
                let b = self.point(c.arg(1)?)?;
                positive((b - a).len(), "length")?;
                let thickness = pos("thickness")?;
                let top = z0 + pos("height")?;
                let n = (b - a).unit().left() * thickness;
                let (a, b) = (a - n * 0.5, b - n * 0.5);
                self.hosts.insert(
                    id.clone(),
                    Host {
                        id,
                        level,
                        base: z0,
                        top,
                        thickness,
                        n,
                        a,
                        b,
                        footprint: band(a, b, n),
                        material: c.text("material", "partition")?,
                    },
                );
            }
            "column" => {
                c.check(0, 0, "base height at size material")?;
                let p = self.point(c.get("at")?)?;
                let k = self.point(c.get("size")?)? * 0.5;
                positive(k.0, "width")?;
                positive(k.1, "depth")?;
                self.solids.push(Solid {
                    id,
                    kind: "column".into(),
                    material: c.text("material", "concrete")?,
                    region: rect(p - k, p + k),
                    z0,
                    z1: z0 + pos("height")?,
                });
            }
            "stair" => {
                c.check(2, 2, "base top width max_riser material")?;
                let (top, z1) = self.level(c, "top")?;
                let width = pos("width")?;
                let delta = positive(z1 - z0, "flight.height")?;
                let max = pos("max_riser")?;
                let risers = (delta / max).ceil() as usize;
                if !(2..=128).contains(&risers) {
                    return err("RISERS", "Число подступенков от 2 до 128");
                }
                let start = self.point(c.arg(0)?)?;
                let end = self.point(c.arg(1)?)?;
                let len = positive((end - start).len(), "flight.length")?;
                let rise_mm = delta / risers as f64;
                let tread_mm = len / risers as f64;
                let u = (end - start).unit();
                let n = u.left() * width;
                for k in 0..risers {
                    let p = start + u * (k as f64 * tread_mm) - n * 0.5;
                    let tip = z0 + (k + 1) as f64 * rise_mm;
                    self.solids.push(Solid {
                        id: id.clone(),
                        kind: "stair".into(),
                        material: c.text("material", "concrete")?,
                        region: band(p, p + u * tread_mm, n),
                        z0: (tip - 2. * rise_mm).max(z0),
                        z1: tip,
                    })
                }
                self.flights.insert(
                    id.clone(),
                    Flight {
                        id,
                        start,
                        end,
                        level,
                        top,
                        width,
                        risers,
                        rise_mm,
                        tread_mm,
                    },
                );
            }
            _ => unreachable!(),
        }
        Ok(())
    }
    pub(crate) fn auto_room(&mut self, d: &Definition, c: &Call) -> Result<()> {
        c.check(0, 0, "at level name number holes label")?;
        let (level, z) = self.level(c, "level")?;
        let seed = self.point(c.get("at")?)?;
        // The full host footprint closes doors. The connected component of the
        // complement containing the seed is the bounded room, including islands.
        let mut walls = vec![];
        for h in self.hosts.values().filter(|h| h.level == level) {
            walls.extend(h.footprint.clone())
        }
        if walls.is_empty() {
            return err("NO_WALLS", "Нет стен на уровне");
        }
        let border = bounds(&walls).pad(1000.);
        for s in &self.solids {
            if s.kind == "column" && s.active(z) {
                walls.extend(s.region.clone())
            }
        }
        let spaces = minus(&vec![vec![border.ring()]], &union(&walls));
        let Some(region) = spaces
            .into_iter()
            .map(|s| vec![s])
            .find(|r| inside(r, seed))
        else {
            return err("ROOM_SEED", "Точка лежит в стене или вне контура");
        };
        if bounds(&region).lo == border.lo {
            let mut gaps = vec![];
            for h in self.hosts.values().filter(|h| h.level == level) {
                for q in [h.a + h.n * 0.5, h.b + h.n * 0.5] {
                    if !self.hosts.values().any(|k| {
                        k.level == level
                            && k.id != h.id
                            && bounds(&k.footprint).pad(0.1).contains(q)
                    }) {
                        gaps.push(q)
                    }
                }
            }
            return Err(
                Error::new("OPEN_ROOM", "Область связана с внешним пространством").detail(
                    json!({"seed":seed,"free_ends":gaps}),
                    json!("closed"),
                    "Проверьте свободные торцы и стыки стен",
                ),
            );
        }
        let region = self.holes(c, region)?;
        let id = d.id.clone();
        let label =
            c.kw.get("label")
                .map(|e| self.point(e))
                .transpose()?
                .unwrap_or(seed);
        self.rooms.insert(
            id.clone(),
            Room {
                id: id.clone(),
                area_m2: area(&region) / 1e6,
                level,
                source: "walls".into(),
                region,
                label,
                name: c.text("name", &id)?,
                number: c.text("number", "")?,
            },
        );
        Ok(())
    }
    pub(crate) fn facade(&self, v: &mut View, c: &Call) -> Result<()> {
        c.check(0, 0, "look title mark depth")?;
        let b = bounds(&self.solids.iter().flat_map(|s| s.region.clone()).collect());
        if self.solids.is_empty() {
            return err("EMPTY_BUILDING", "Для фасада нужен объём");
        }
        v.look = c.text("look", "north")?;
        v.title = c.text(
            "title",
            if self.language == crate::drawing::Language::En {
                "Elevation"
            } else {
                "Фасад"
            },
        )?;
        (v.u, v.origin) = match v.look.as_str() {
            "north" => (X, Y * (b.lo.1 - 1.)),
            "south" => (-X, Y * (b.hi.1 + 1.)),
            "west" => (Y, X * (b.hi.0 + 1.)),
            "east" => (-Y, X * (b.lo.0 - 1.)),
            _ => return err("SECTION_DIRECTION", "north, south, east или west"),
        };
        v.depth =
            c.kw.get("depth")
                .map(|e| self.mm(e))
                .transpose()?
                .unwrap_or(1e8);
        positive(v.depth, "facade.depth")?;
        Ok(())
    }
}
pub fn plan_details(d: &mut Drawing, m: &Model, v: &View, b: Bounds, h: f64) {
    let s = d.scale;
    if v.has("grid", "all") && b.lo.0 < b.hi.0 {
        let chain = v.has("dimensions", "grid");
        let overall = v.has("dimensions", "overall");
        let openings = v.has("dimensions", "openings");
        let bottom = if openings && chain { 32. } else { 22. };
        if chain {
            for vertical in [false, true] {
                let mut axes: Vec<_> = m
                    .axes
                    .values()
                    .filter(|ax| ax.axis == if vertical { "y" } else { "x" })
                    .collect();
                axes.sort_by(|l, r| l.offset.total_cmp(&r.offset));
                for pair in axes.windows(2) {
                    if (pair[1].offset - pair[0].offset).abs() < EPS {
                        continue;
                    }
                    let point = |v: f64| if vertical { P(b.lo.0, v) } else { P(v, b.lo.1) };
                    let a = point(pair[0].offset);
                    let last = point(pair[1].offset);
                    let base = if vertical {
                        a - X * (6.5 * s)
                    } else {
                        a - Y * ((bottom - 11.) * s)
                    };
                    d.put(
                        &format!("{},{}", pair[0].id, pair[1].id),
                        "dim",
                        "dimension",
                        Entity::Dimension {
                            a,
                            b: last,
                            base,
                            height: h,
                            vertical,
                        },
                    );
                }
            }
        }
        for axis in m.axes.values() {
            let left = crate::drawing::spds_view(m, v);
            let (a, end, u) = if axis.axis == "x" {
                (P(axis.offset, b.lo.1), P(axis.offset, b.hi.1), -Y)
            } else {
                if left {
                    (P(b.lo.0, axis.offset), P(b.hi.0, axis.offset), -X)
                } else {
                    (P(b.hi.0, axis.offset), P(b.lo.0, axis.offset), X)
                }
            };
            let x_axis = axis.axis == "x";
            let outer = if x_axis && overall {
                bottom + 9.5
            } else if x_axis && chain {
                bottom - 1.
            } else if !x_axis && left && (chain || overall || openings) {
                23.
            } else if !x_axis && openings {
                22.
            } else {
                12.
            };
            let q = a + u * (s * outer);
            let stop = q - u * (1.65 * h);
            if x_axis && overall {
                // Break the centreline at the outside dimension string.
                d.line(
                    &axis.id,
                    "grid",
                    "axis",
                    end - u * (4. * s),
                    if chain {
                        a
                    } else {
                        a + u * ((bottom - 6.) * s)
                    },
                );
                if chain {
                    d.line(
                        &axis.id,
                        "grid",
                        "axis",
                        a + u * ((bottom - 9.) * s),
                        a + u * ((bottom - 6.) * s),
                    )
                }
                d.line(&axis.id, "grid", "axis", a + u * ((bottom + 1.5) * s), stop);
            } else {
                d.line(&axis.id, "grid", "axis", end - u * (4. * s), stop);
            }
            d.put(
                &axis.id,
                "text",
                "mark",
                Entity::Mark(q, axis.label.clone(), h, "axis".into()),
            )
        }
    }
    for f in m
        .flights
        .values()
        .filter(|f| f.level == v.level || f.top == v.level)
    {
        let dir = (f.end - f.start).unit();
        let n = dir.left() * (f.width * 0.5);
        for k in 0..=f.risers {
            let p = f.start + dir * (k as f64 * f.tread_mm);
            d.line(&f.id, "view", "stair", p - n, p + n);
        }
        for k in [-1., 1.] {
            d.line(&f.id, "wall", "stair", f.start + n * k, f.end + n * k)
        }
        let a = f.start + dir * 100.;
        let p = f.end - dir * 120.;
        d.line(&f.id, "accent", "stair", a, p);
        d.put(&f.id, "accent", "stair", Entity::Circle(a, s * 0.7));
        for k in [-1., 1.] {
            d.line(
                &f.id,
                "accent",
                "stair",
                p,
                p - dir * 230. + dir.left() * (k * 120.),
            )
        }
    }
}
