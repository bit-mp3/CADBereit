#![forbid(unsafe_code)]
pub mod dxf;
pub mod geom;
use serde::Serialize;
use serde_json::{Value, json};
pub type Result<T> = std::result::Result<T, Box<Error>>;
#[derive(Debug, Clone, Serialize)]
pub struct Error {
    pub code: String,
    pub message: String,
    pub object: String,
    pub line: usize,
    pub column: usize,
    pub actual: Value,
    pub range: Value,
    pub hint: String,
}
impl Error {
    pub fn new(code: &str, msg: impl Into<String>) -> Box<Self> {
        Box::new(Self {
            code: code.into(),
            message: msg.into(),
            object: String::new(),
            line: 1,
            column: 1,
            actual: Value::Null,
            range: Value::Null,
            hint: String::new(),
        })
    }
    pub fn at(mut self: Box<Self>, id: &str, line: usize, column: usize) -> Box<Self> {
        self.object = id.into();
        self.line = line;
        self.column = column;
        self
    }
    pub fn detail(
        mut self: Box<Self>,
        actual: Value,
        range: Value,
        hint: impl Into<String>,
    ) -> Box<Self> {
        self.actual = actual;
        self.range = range;
        self.hint = hint.into();
        self
    }
}
pub fn err<T>(code: &str, msg: impl Into<String>) -> Result<T> {
    Err(Error::new(code, msg))
}
pub fn positive(v: f64, field: &str) -> Result<f64> {
    if v >= 0.001 && v <= 1e8 {
        Ok(v)
    } else {
        Err(
            Error::new("OUT_OF_RANGE", format!("{field} вне диапазона")).detail(
                json!(v),
                json!([0.001, 1e8]),
                "Проверьте размер и единицы",
            ),
        )
    }
}
pub mod budget;
pub mod building;
pub mod catalog;
pub mod checks;
pub mod coordination;
pub mod detail;
pub mod drawing;
pub mod hvac;
pub mod lang;
pub mod layout;
pub mod model;
pub mod plumbing;
pub mod preflight;
pub mod project;
mod quantity;
pub mod render;
pub mod review;
pub mod schedule;
pub mod selection;
pub mod services;
pub mod templates;
pub mod tgv;
pub mod underlay;
pub mod views;
