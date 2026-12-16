//! Schedules are views too: their text is computed from the same model.
use crate::{Result, drawing::*, err, geom::*, model::*};
use Entity::*;
use serde::Serialize;
use std::collections::BTreeMap as Map;

#[derive(Clone, Debug, Serialize)]
pub struct Table {
    pub columns: [String; 3],
    pub rows: Vec<[String; 3]>,
    pub units: String,
}
pub fn table(m: &Model, v: &View) -> Result<Table> {
    let sys = |s: &str| v.has("systems", s);
    let mut rows = vec![];
    let (columns, units) = match v.mark.as_str() {
        "blocks" => {
            let mut ids = Map::new();
            for a in m
                .services
                .devices
                .values()
                .filter(|x| sys(&x.system) && !x.id.starts_with('_'))
            {
                *ids.entry(&a.block).or_insert(0usize) += 1;
            }
            for (id, count) in ids {
                let b = &m.services.blocks[id];
                let key =
                    b.imported
                        .as_deref()
                        .unwrap_or(if b.size.2 == 0. { &b.symbol } else { &b.id });
                rows.push([
                    key.replace('_', " "),
                    format!("{}×{}", dim_text(b.size.0), dim_text(b.size.1)),
                    count.to_string(),
                ]);
            }
            (
                ["Наименование", "Размер", "Кол."],
                "Размеры на плане, мм. Количество, шт.",
            )
        }
        "equipment" => {
            for a in m
                .services
                .devices
                .values()
                .filter(|a| sys(&a.system) && !a.id.starts_with('_'))
            {
                let b = &m.services.blocks[&a.block];
                let kind = match b.symbol.as_str() {
                    "diffuser" => "Диффузор",
                    "ahu" => "Приточная установка",
                    "damper" => "Клапан",
                    "silencer" => "Шумоглушитель",
                    "drain" => "Трап",
                    "riser" => "Стояк",
                    "fan" => "Вентилятор",
                    "valve" => "Вентиль",
                    _ => &b.id,
                };
                rows.push([
                    a.mark.clone(),
                    kind.into(),
                    format!("{}×{}", dim_text(b.size.0), dim_text(b.size.1)),
                ]);
            }
            rows.sort();
            (
                ["Марка", "Наименование", "Габарит"],
                "Габариты на плане, мм",
            )
        }
        "airflow" => {
            let names = m.services.airflow_names();
            for r in m
                .services
                .routes
                .values()
                .filter(|r| r.kind == "duct" && sys(&r.system) && !r.id.starts_with('_'))
            {
                let (flow, speed) = match &r.air {
                    None => ("нет данных".to_owned(), "нет данных".to_owned()),
                    Some(a) => (
                        format!("{:.3}", a.flow_m3h)
                            .trim_end_matches('0')
                            .trim_end_matches('.')
                            .replace('.', ","),
                        if a.velocity_ms < 0.005 {
                            "<0,005".to_owned()
                        } else {
                            format!("{:.2}", a.velocity_ms).replace('.', ",")
                        },
                    ),
                };
                let name = &names[r.id.as_str()];
                rows.push([format!("{}   {}", name, r.size_label()), flow, speed]);
            }
            (
                ["Участок и сечение", "Расход, м³/ч", "Скорость, м/с"],
                "Сечения в мм. Скорости по заданным расходам.",
            )
        }
        "ducts" => {
            let mut draft = Drawing {
                scale: 1.,
                ..Default::default()
            };
            let routes: Vec<_> = m
                .services
                .routes
                .values()
                .filter(|r| sys(&r.system) && !r.id.starts_with('_'))
                .collect();
            crate::hvac::assemble(&mut draft, &routes, false)?;
            let mut counts = Map::<(String, String), usize>::new();
            for item in draft.items {
                let Symbol { attrs, .. } = item.entity else {
                    continue;
                };
                let fields: Map<_, _> = attrs.into_iter().collect();
                let ty = fields.get("TYPE").map(String::as_str).unwrap_or("RISER");
                let name = match ty {
                    "DUCT" => "Участок",
                    "TEE" => "Тройник",
                    "ELBOW" => "Отвод 90°",
                    "REDUCER" => "Переход",
                    "RISER" => "Стояк",
                    _ => "Отвод",
                };
                let size = m.services.routes[&item.id].size_label();
                *counts.entry((name.into(), size)).or_default() += 1;
            }
            for ((k, s), n) in counts {
                rows.push([k, s, n.to_string()])
            }
            (
                ["Элемент", "Основное сечение", "Шт."],
                "Сечение воздуховода, мм",
            )
        }
        "pipes" => {
            for r in m
                .services
                .routes
                .values()
                .filter(|r| r.kind == "pipe" && sys(&r.system) && !r.id.starts_with('_'))
            {
                rows.push([
                    r.system.clone(),
                    r.size_label(),
                    dim_text(r.length_mm / 1000.),
                ]);
            }
            (
                ["Система", "Диаметр и уклон", "Длина"],
                "Диаметр в мм. Длина в м.",
            )
        }
        "rooms" => {
            for r in m.rooms.values().filter(|x| !x.id.starts_with('_')) {
                rows.push([
                    r.number.clone(),
                    r.name.clone(),
                    format!("{:.2}", r.area_m2).replace('.', ","),
                ]);
            }
            rows.sort();
            (["Номер", "Помещение", "Площадь"], "Площадь в м²")
        }
        "openings" => {
            for o in m.openings.values() {
                rows.push([
                    o.mark.clone(),
                    format!("{}×{}", dim_text(o.width), dim_text(o.height)),
                    dim_text(o.sill),
                ]);
            }
            rows.sort();
            (
                ["Марка", "Ширина × высота", "Низ"],
                "Размеры от уровня этажа, мм",
            )
        }
        _ => return err("SCHEDULE", "Неизвестный вид ведомости"),
    };
    Ok(Table {
        columns: columns.map(str::to_string),
        rows,
        units: units.into(),
    })
}
pub fn draw(m: &Model, v: &View, mut d: Drawing, style: &Style) -> Result<Drawing> {
    let table = table(m, v)?;
    let s = d.scale;
    let h = style.text * s;
    let id = &v.id;
    let step = 4.75 * h;
    let spds = crate::drawing::spds_view(m, v);
    let mut widths = if spds {
        [22. * s, 48. * s, 24. * s]
    } else {
        [29. * s, 55. * s, 31. * s]
    };
    let mut rows = vec![table.columns];
    rows.extend(table.rows);
    for row in &rows {
        for (k, text) in row.iter().enumerate() {
            widths[k] = widths[k].max(width(text, h) + 6.5 * s)
        }
    }
    let end = widths.iter().sum::<f64>();
    let mut y = 0.;
    for (i, row) in rows.iter().enumerate() {
        let mut x = 0.;
        let layer = if spds {
            "sheet"
        } else if i == 0 {
            "accent"
        } else {
            "text"
        };
        d.line(
            id,
            if spds && i <= 1 {
                "sheet"
            } else if i == 0 {
                "accent"
            } else {
                "fine"
            },
            "table",
            P(0., y),
            P(end, y),
        );
        for (k, text) in row.iter().enumerate() {
            let tx = if spds {
                x + widths[k] * 0.5
            } else if (k == 1 && v.mark != "airflow") || (v.mark == "airflow" && k == 0) {
                x + width(text, h) * 0.5 + 3. * s
            } else {
                x + widths[k] * 0.5
            };
            d.text(id, layer, P(tx, y - step * 0.5), text, h);
            x += widths[k];
        }
        y -= step;
    }
    if spds {
        let mut x = 0.;
        for w in widths.into_iter().chain([0.]) {
            d.line(
                id,
                if x == 0. || w == 0. { "sheet" } else { "fine" },
                "table",
                P(x, 0.),
                P(x, y),
            );
            x += w;
        }
    }
    d.line(
        id,
        if spds { "sheet" } else { "accent" },
        "table",
        P(0., y),
        P(end, y),
    );
    d.text(
        id,
        "view",
        P(width(&table.units, h * 0.9) * 0.5, y - 7. * s),
        table.units,
        h * 0.9,
    );
    Ok(d)
}
