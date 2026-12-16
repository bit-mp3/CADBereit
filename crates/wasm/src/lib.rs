//! Safe buffer ownership: the host can fill the reserved input, and must
//! copy the output before reusing this single-threaded instance.
use cadbereit_engine::{Error, Result, err, lang::Program, project::*};
use serde_json::{Value, json};
use std::cell::RefCell;
thread_local! {
    static INPUT:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
    static OUTPUT:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
}
#[unsafe(no_mangle)]
pub extern "C" fn reserve(n: usize) -> *mut u8 {
    if n > 16 * 1024 * 1024 {
        return std::ptr::null_mut();
    }
    INPUT.with_borrow_mut(|b| {
        b.resize(n, 0);
        b.as_mut_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn output_ptr() -> *const u8 {
    OUTPUT.with_borrow(|b| b.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn output_len() -> usize {
    OUTPUT.with_borrow(|b| b.len())
}
fn compute(raw: &[u8], op: u8) -> Result<Vec<u8>> {
    let v: Value = serde_json::from_slice(raw).map_err(|e| Error::new("REQUEST", e.to_string()))?;
    let Some(code) = v["code"].as_str() else {
        return err("ARGUMENT", "code");
    };
    let assets = if let Some(a) = v.get("assets") {
        serde_json::from_value(a.clone()).map_err(|_| Error::new("ARGUMENT", "assets"))?
    } else {
        Default::default()
    };
    let style = if let Some(a) = v.get("style") {
        serde_json::from_value(a.clone()).map_err(|_| Error::new("ARGUMENT", "style"))?
    } else {
        Default::default()
    };
    let mut p = Project::build_with(Program::default().apply(code)?, style, assets)?;
    let mut rev = 1;
    if let Some(edit) = v["edit"].as_str() {
        p = p.eval(edit)?;
        rev = 2
    }
    match op {
        0 => Ok(p.report(rev).to_string().into_bytes()),
        1 => Ok(json!({"valid":p.ready(),"warnings":p.book.warnings})
            .to_string()
            .into_bytes()),
        _ => p.bytes(
            rev,
            v["format"].as_str().unwrap_or("dxf"),
            Options {
                view: v["view"].as_str(),
                pixels: v["pixels"].as_u64().and_then(|n| n.try_into().ok()),
                ..Default::default()
            },
        ),
    }
}
fn run(op: u8) -> i32 {
    let _budget = cadbereit_engine::budget::Guard::request();
    let r = INPUT.with_borrow(|s| compute(s, op));
    let bad = r.is_err();
    OUTPUT.with_borrow_mut(|o| {
        *o = r.unwrap_or_else(|e| json!({"valid":false,"error":e}).to_string().into_bytes())
    });
    bad as i32
}
#[unsafe(no_mangle)]
pub extern "C" fn calculate() -> i32 {
    run(0)
}
#[unsafe(no_mangle)]
pub extern "C" fn validate() -> i32 {
    run(1)
}
#[unsafe(no_mangle)]
pub extern "C" fn export_bytes() -> i32 {
    run(2)
}
