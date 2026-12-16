//! Manual checks are distinct from numerical criteria. A non-cryptographic
//! version stamp detects an obsolete decision after edits to the target drawing.
//! It is not a signature and does not establish that a person reviewed it.
use crate::{
    Error, Result, budget,
    drawing::Style,
    err,
    lang::{Definition, Expr, Program},
    layout::Book,
    project::Project,
};
use serde::Serialize;
use std::{collections::BTreeMap, fmt::Write};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Review {
    pub id: String,
    pub source: String,
    pub item: String,
    pub target: String,
    pub status: String,
    pub note: String,
    pub stamp: String,
}
impl Review {
    pub fn needs_review(&self) -> bool {
        matches!(self.status.as_str(), "pending" | "stale")
    }
    fn make(
        d: &Definition,
        book: &Book,
        style: &Style,
        cache: &mut BTreeMap<String, u64>,
    ) -> Result<Self> {
        let Expr::Call(c) = &d.expr else {
            return err("ARGUMENT", "Ожидается review()");
        };
        c.check(1, 1, "target source status note stamp")?;
        let source = c.get("source")?.string()?.trim();
        let item = c.arg(0)?.string()?.trim();
        let note = c.text("note", "")?;
        let target = c.get("target")?.reference()?;
        let mut status = c.text("status", "pending")?;
        let given = c.text("stamp", "")?;
        if item.is_empty() || source.is_empty() {
            return err("SOURCE_REQUIRED", "Укажите пункт и его источник");
        }
        if !matches!(
            status.as_str(),
            "pending" | "checked" | "assumption" | "excluded"
        ) {
            return err(
                "REVIEW_STATUS",
                "Допустимы pending, checked, assumption и excluded",
            );
        }
        if status != "pending" && note.trim().is_empty() {
            return err("REVIEW_NOTE", "Опишите, что именно проверено или принято");
        }
        if !book.pages.contains_key(target) && !book.drawings.contains_key(target) {
            return err("REVIEW_TARGET", "Нужен существующий вид или лист");
        }
        let seed = if let Some(seed) = cache.get(target) {
            *seed
        } else {
            let canvas = book.canvas(Some(target), None)?;
            // A normalized sheet can be visually identical after translating
            // every anchor or changing real lengths together with the scale.
            // Include view-local coordinates, but ignore unrelated packing in
            // Model Space so an edit to another sheet doesn't invalidate this.
            let ids: Vec<&str> = if let Some(page) = book.pages.get(target) {
                page.ports.iter().map(|p| p.id.as_str()).collect()
            } else {
                vec![target]
            };
            let local: Vec<_> = ids
                .iter()
                .map(|id| {
                    let d = &book.drawings[*id];
                    (&d.id, d.scale, d.bounds, &d.items)
                })
                .collect();
            let raw = serde_json::to_vec(&(target, style, canvas.size, &canvas.items, local))
                .map_err(|e| Error::new("REVIEW", e.to_string()))?;
            budget::spend(raw.len() / 8 + 1)?;
            let hash = hash(0xcbf29ce484222325, &raw);
            cache.insert(target.into(), hash);
            hash
        };
        let stamp = format!(
            "{:016x}",
            hash(hash(hash(seed, item.as_bytes()), &[0]), source.as_bytes())
        );
        if status == "checked" {
            if given.len() != 16 || !given.bytes().all(|v| v.is_ascii_hexdigit()) {
                return err(
                    "REVIEW_STAMP",
                    "Запросите inspect с query=checks, проверьте вид и укажите stamp",
                );
            }
            if stamp != given {
                status = "stale".into()
            }
        } else if !given.is_empty() {
            return err("REVIEW_STAMP", "stamp используется с checked");
        }
        Ok(Self {
            id: d.id.clone(),
            item: item.into(),
            status,
            note,
            source: source.into(),
            target: target.into(),
            stamp,
        })
    }
}
fn hash(mut state: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        state = (state ^ *b as u64).wrapping_mul(0x100000001b3)
    }
    state
}
pub fn collect(p: &Program, b: &Book, s: &Style) -> Result<Vec<Review>> {
    let mut keys = BTreeMap::new();
    p.order
        .iter()
        .map(|k| &p.defs[k])
        .filter(|d| d.kind() == "review")
        .map(|d| Review::make(d, b, s, &mut keys).map_err(|e| d.error(e)))
        .collect()
}
fn text(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '|' => out.push_str("&#124;"),
            '*' | '_' | '[' | ']' | '\\' | '\u{60}' | '!' | '#' => {
                out.push('\\');
                out.push(c)
            }
            '\u{2013}' | '\u{2014}' => out.push('-'),
            x if x.is_control() => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}
fn number(x: f64) -> String {
    let s = format!("{x:.8}");
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
impl Project {
    pub fn ready(&self) -> bool {
        self.model.checks.iter().all(|v| v.passed) && !self.reviews.iter().any(Review::needs_review)
    }
    pub fn checklist(&self, rev: u64) -> String {
        let mut out = format!(
            "# Проверка задания\n\nРевизия {rev}. {}.\n\n",
            if self.ready() {
                "Все заданные проверки пройдены"
            } else {
                "Есть незакрытые пункты"
            }
        );
        out.push_str("Перечень относится к условиям, внесённым в проект. Выбор требований и визуальные оценки выполняет автор проверки. Расчёт не подтверждает полноту исходного задания или соответствие нормативам.\n");
        if !self.reviews.is_empty() {
            out.push_str("\n## Просмотр листов и решения\n\n| Пункт | Лист или вид | Требование | Статус | Основание |\n|---|---|---|---|---|\n");
            for r in &self.reviews {
                let desc = match r.status.as_str() {
                    "pending" => "Проверить",
                    "stale" => "Повторить",
                    "assumption" => "Допущение",
                    "excluded" => "Вне задания",
                    _ => "Сверено визуально",
                };
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {} | {} |",
                    text(&r.source),
                    text(&r.target),
                    text(&r.item),
                    desc,
                    text(&r.note)
                );
            }
        }
        if !self.model.checks.is_empty() {
            let c = &self.model.checks;
            let _ = writeln!(
                out,
                "\n## Вычисляемые условия\n\nВыполнено {} из {}.\n",
                c.iter().filter(|x| x.passed).count(),
                c.len()
            );
            out.push_str("| ID | Источник и условие | Требуется | Получено | Ед. | Результат |\n|---|---|---:|---:|---|---|\n");
            for x in c {
                let target = match (x.min, x.max) {
                    (Some(a), Some(b)) if a == b => number(a),
                    (Some(a), Some(b)) => format!("{} ... {}", number(a), number(b)),
                    (Some(a), _) => format!("≥ {}", number(a)),
                    (_, Some(b)) => format!("≤ {}", number(b)),
                    _ => String::new(),
                };
                let unit = match x.unit.as_str() {
                    "pcs" => "шт.",
                    "mm" => "мм",
                    "m2" => "м²",
                    "m/s" => "м/с",
                    "m3/h" => "м³/ч",
                    "m" => "м",
                    "m/m" => "м/м",
                    "ratio" => "знаменатель",
                    _ => x.unit.as_str(),
                };
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {} | {} | {} |",
                    text(&x.id),
                    text(&x.source),
                    target,
                    number(x.actual),
                    text(unit),
                    if x.passed { "Да" } else { "Нет" }
                );
            }
        }
        if !self.model.crossings.is_empty() {
            out.push_str("\n## Пересечения осей трасс со стенами\n\nГеометрические пересечения требуют отдельной проработки проходок. Отверстия в этих точках автоматически не создаются.\n\n");
            for x in &self.model.crossings {
                let p = x.xyz_mm;
                let _ = writeln!(
                    out,
                    "- {}. Участок {} пересекает {} в точке ({}, {}, {}) мм. Путь оси внутри стены {} мм.",
                    text(&x.system),
                    text(&x.route),
                    text(&x.wall),
                    number(p.0),
                    number(p.1),
                    number(p.2),
                    number(x.path_in_wall_mm)
                );
            }
        }
        if !self.book.warnings.is_empty() {
            out.push_str("\n## Предупреждения\n\n");
            for w in &self.book.warnings {
                let _ = writeln!(out, "- {}", text(w));
            }
        }
        out
    }
}
