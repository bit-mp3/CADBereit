//! Physical quantities for verify(). The underlying expression language keeps
//! unannotated numbers. Geometry properties carry dimensions in checks.
//! Internally Length is in project units, Area in m². A plain numeric bound
//! uses the unit printed on the check. A typed bound is converted like its LHS.
use crate::{
    Error, Result, err,
    lang::{Expr, Program},
    model::Model,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Raw,
    Length,
    Area,
    Ratio,
    Count,
    AirSpeed,
    AirVolumeRate,
}
use Kind::*;
#[derive(Clone, Copy)]
struct Value(f64, Kind);

fn mismatch() -> Box<Error> {
    Error::new("UNIT_MISMATCH", "Единицы не согласованы с видом измерения")
}

impl Model {
    pub(crate) fn quantity(&self, p: &Program, e: &Expr, unit: &str, bound: bool) -> Result<f64> {
        let Value(v, k) = self.quantity_inner(p, e, &mut BTreeMap::new(), 0)?;
        let (expected, scale) = match unit {
            "mm" => (Length, self.unit),
            "m" => (Length, self.unit / 1000.),
            "cm" => (Length, self.unit / 10.),
            "in" => (Length, self.unit / 25.4),
            "mm2" => (Area, 1e6),
            "m2" => (Area, 1.),
            "pcs" => (Count, 1.),
            "m/s" => (AirSpeed, 1.),
            "m3/h" => (AirVolumeRate, 1.),
            "m/m" | "ratio" => (Ratio, 1.),
            _ => return Err(mismatch()),
        };
        if k == Raw && bound {
            return Ok(v);
        }
        if k != Raw && k != expected {
            return Err(mismatch());
        }
        Ok(v * scale)
    }
    fn quantity_inner(
        &self,
        p: &Program,
        e: &Expr,
        cache: &mut BTreeMap<String, Value>,
        depth: usize,
    ) -> Result<Value> {
        use Expr::*;
        if depth > 64 {
            return err("LIMIT", "Слишком глубокая цепочка вычисления величин");
        }
        crate::budget::spend(1)?;
        let result = match e {
            Num(n) => Value(*n, Raw),
            Ref(name) if self.numbers.contains_key(name) => {
                if let Some(q) = cache.get(name) {
                    return Ok(*q);
                }
                let val = self.quantity_inner(p, &p.defs[name].expr, cache, depth + 1)?;
                cache.insert(name.to_string(), val);
                val
            }
            Ref(name) => {
                let v = self.num(e)?;
                Value(
                    v,
                    match name.rsplit_once('.').map(|x| x.1) {
                        Some("area") => Area,
                        Some("slope" | "scale") => Ratio,
                        Some("risers") => Count,
                        Some("velocity_ms") => AirSpeed,
                        Some("flow_m3h") => AirVolumeRate,
                        _ => Length,
                    },
                )
            }
            Bin(op, a, b) => {
                let Value(x, l) = self.quantity_inner(p, a, cache, depth + 1)?;
                let Value(y, r) = self.quantity_inner(p, b, cache, depth + 1)?;
                let sq = (self.unit / 1000.).powi(2);
                match op {
                    '+' | '-' => {
                        if l != Raw && r != Raw && l != r {
                            return Err(mismatch());
                        }
                        Value(
                            if *op == '+' { x + y } else { x - y },
                            if l == Raw { r } else { l },
                        )
                    }
                    '*' => match (l, r) {
                        (Length, Length) => Value(x * y * sq, Area),
                        (Raw, _) | (Count | Ratio, Length | Area | AirSpeed | AirVolumeRate) => {
                            Value(x * y, r)
                        }
                        (_, Raw | Count | Ratio) => Value(x * y, l),
                        _ => return Err(mismatch()),
                    },
                    '/' if y == 0. => return err("DIV_ZERO", "Деление на ноль"),
                    '/' => match (l, r) {
                        (_, Raw) => Value(x / y, l),
                        _ if l == r => Value(x / y, Ratio),
                        (_, Ratio | Count) => Value(x / y, l),
                        (Area, Length) => Value(x / y / sq, Length),
                        _ => return Err(mismatch()),
                    },
                    _ => return Err(mismatch()),
                }
            }
            _ => return err("TYPE", "Ожидалось число"),
        };
        if result.0.is_finite() && result.0.abs() <= 1e12 {
            Ok(result)
        } else {
            err("NUMBER_RANGE", "Число вне допустимого диапазона")
        }
    }
}
