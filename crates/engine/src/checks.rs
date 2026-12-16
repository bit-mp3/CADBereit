//! Trace numerical commitments to the supplied brief, independently of layout.
use crate::{Error, Result, err, geom::*, lang::*, model::Model};
use serde::Serialize;
use serde_json::json;
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Check {
    pub id: String,
    pub source: String,
    pub unit: String,
    pub actual: f64,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub tolerance: f64,
    pub passed: bool,
}
impl Model {
    pub(crate) fn verify(&mut self, p: &Program, d: &Definition, c: &Call) -> Result<()> {
        c.check(1, 1, "equals min max tolerance unit source")?;
        let unit = c.get("unit")?.string()?.to_string();
        let actual = if let Expr::Call(q) = c.arg(0)? {
            if unit != "pcs" {
                return err("MEASURE", "Для количества задайте unit=pcs");
            }
            match q.op.as_str() {
                "count" => {
                    if !q.kw.contains_key("type")
                        && !q.kw.contains_key("block")
                        && !q.kw.contains_key("name")
                    {
                        return err("MEASURE", "Укажите тип или блок для count");
                    }
                    self.matching(p, q)?.len() as f64
                }
                "clashes" => {
                    q.check(0, 0, "system")?;
                    let system = q.text("system", "")?;
                    if !system.is_empty()
                        && !self.services.devices.values().any(|a| a.system == system)
                    {
                        return err("UNKNOWN_SYSTEM", system);
                    }
                    self.clashes
                        .iter()
                        .filter(|o| system.is_empty() || o.system == system)
                        .count() as f64
                }
                "components" | "open_ends" => {
                    q.check(0, 0, "system")?;
                    let net = self.services.network(q.get("system")?.string()?)?;
                    if q.op == "components" {
                        net.components.len() as f64
                    } else {
                        net.open_ends.len() as f64
                    }
                }
                _ => {
                    return err(
                        "MEASURE",
                        "Ожидается count, open_ends, components или числовое выражение",
                    );
                }
            }
        } else {
            self.quantity(p, c.arg(0)?, &unit, false)?
        };
        let read = |k: &str| {
            c.kw.get(k)
                .map(|e| self.quantity(p, e, &unit, true))
                .transpose()
        };
        let equals = read("equals")?;
        let min = read("min")?;
        let max = read("max")?;
        if equals.is_some() == (min.is_some() || max.is_some()) {
            return err("ARGUMENT", "Задайте equals либо диапазон min/max");
        }
        let (min, max) = (equals.or(min), equals.or(max));
        let tolerance = read("tolerance")?.unwrap_or(0.000001);
        if tolerance < 0. || min.zip(max).is_some_and(|(a, b)| a > b) {
            return err("RANGE", "Недопустимый диапазон");
        }
        let passed = min.is_none_or(|a| actual >= a - tolerance)
            && max.is_none_or(|b| actual <= b + tolerance);
        let source = c.get("source")?.string()?.to_string();
        if source.trim().is_empty() {
            return err("SOURCE_REQUIRED", "Укажите источник условия");
        }
        let check = Check {
            id: d.id.clone(),
            source,
            unit,
            actual,
            min,
            max,
            tolerance,
            passed,
        };
        self.checks.push(check);
        Ok(())
    }
    pub(crate) fn measured(&self, id: &str, key: &str) -> Option<f64> {
        let value = if let Some(h) = self.hosts.get(id) {
            match key {
                "thickness" => h.thickness,
                "height" => h.top - h.base,
                "length" => (h.b - h.a).len(),
                _ => return None,
            }
        } else if let Some(o) = self.openings.get(id) {
            match key {
                "width" => o.width,
                "height" => o.height,
                _ => return None,
            }
        } else if let Some(r) = self.services.routes.get(id) {
            match key {
                "diameter" if r.round => r.width,
                "width" => r.width,
                "height" => r.height,
                "drop" => r.drop_mm,
                "length" => r.length_mm,
                "slope" => return r.slope,
                "flow_m3h" => return r.air.as_ref().map(|a| a.flow_m3h),
                "velocity_ms" => return r.air.as_ref().map(|a| a.velocity_ms),
                _ => return None,
            }
        } else if let Some(r) = self.contours.get(id) {
            let b = bounds(r);
            match key {
                "width" => b.size().0,
                "depth" => b.size().1,
                "area" => return Some(area(r) / 1e6),
                _ => return None,
            }
        } else if let Some(v) = self.views.get(id) {
            if key != "scale" {
                return None;
            }
            return Some(v.detail_scale.unwrap_or_else(|| {
                self.sheets
                    .values()
                    .find(|s| s.views.contains(&v.id))
                    .map_or(50., |s| s.scale)
            }));
        } else if let Some(s) = self.sheets.get(id) {
            match key {
                "scale" => return Some(s.scale),
                _ => return None,
            }
        } else if let Some(b) = self.services.blocks.get(id) {
            match key {
                "width" => b.size.0,
                "depth" => b.size.1,
                "height" => b.size.2,
                _ => return None,
            }
        } else if let Some(f) = self.flights.get(id) {
            match key {
                "risers" => return Some(f.risers as f64),
                "rise" => f.rise_mm,
                _ => return None,
            }
        } else {
            return None;
        };
        Some(value / self.unit)
    }
    pub(crate) fn enforce(&self, p: &Program) -> Result<()> {
        if let Some(check) = self.checks.iter().find(|c| !c.passed) {
            return Err(p.defs[&check.id].error(
                Error::new(
                    "REQUIREMENT_FAILED",
                    format!("Не выполнено условие {}", check.source),
                )
                .detail(
                    json!(check.actual),
                    json!({"min":check.min,"max":check.max,"unit":check.unit}),
                    "Сверьте параметр с указанным пунктом задания",
                ),
            ));
        }
        Ok(())
    }
}

impl Model {
    pub fn matching(&self, program: &Program, c: &Call) -> Result<Vec<String>> {
        c.check(0, 0, "type level mark name host system block sheet")?;
        let sheet =
            c.kw.get("sheet")
                .map(Expr::reference)
                .transpose()?
                .map(|id| {
                    self.sheets
                        .get(id)
                        .ok_or_else(|| Error::new("UNKNOWN_SHEET", id))
                })
                .transpose()?;
        let system = c.text("system", "")?;
        let block =
            c.kw.get("block")
                .map(Expr::reference)
                .transpose()?
                .unwrap_or("");
        if !block.is_empty() && !self.services.blocks.contains_key(block) {
            return err("BLOCK_REQUIRED", block);
        }
        let ty = c.text("type", "")?;
        let mark = c.text("mark", "")?;
        let name = c.text("name", "")?;
        let level =
            c.kw.get("level")
                .map(Expr::reference)
                .transpose()?
                .unwrap_or("");
        let host =
            c.kw.get("host")
                .map(Expr::reference)
                .transpose()?
                .unwrap_or("");
        let mut ids = vec![];
        for (id, d) in &program.defs {
            if c.op == "count" && id.starts_with('_') {
                continue;
            }
            if sheet.is_some_and(|s| !s.views.contains(id)) {
                continue;
            }
            if !ty.is_empty() && d.kind() != ty {
                continue;
            }
            if !name.is_empty() && id != &name {
                continue;
            }
            if !block.is_empty()
                && !self
                    .services
                    .devices
                    .get(id)
                    .is_some_and(|b| b.block == block)
            {
                continue;
            }
            if !system.is_empty()
                && !self
                    .services
                    .devices
                    .get(id)
                    .is_some_and(|b| b.system == system)
                && !self
                    .services
                    .routes
                    .get(id)
                    .is_some_and(|r| r.system == system)
            {
                continue;
            }
            let get = |k: &str| d.expr.call().and_then(|c| c.kw.get(k));
            if !mark.is_empty() && !get("mark").is_some_and(|e| e.string().ok() == Some(&mark)) {
                continue;
            }
            if !host.is_empty() && !self.openings.get(id).is_some_and(|o| o.host == host) {
                continue;
            }
            if !level.is_empty()
                && !self.openings.get(id).is_some_and(|o| o.level == level)
                && !get("level")
                    .or(get("base"))
                    .is_some_and(|e| e.reference().ok() == Some(level))
            {
                continue;
            }
            ids.push(id.clone())
        }
        Ok(ids)
    }
}
