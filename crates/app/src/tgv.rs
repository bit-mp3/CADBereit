//! No active CAD session is required. DWG is decoded by the existing isolated
//! adapter, identified by digest, and never written back to the source file.
use crate::{
    dwg::Adapter,
    fs::{Root, extension},
    revision::sha,
};
use cadbereit_engine::{Error, Result, err};
use serde::Deserialize;
use serde_json::{Value, json};
pub const USAGE: &str =
    "cadbereit check-tgv DRAWING.dxf|DRAWING.dwg [--source-sha256 HEX] [--inlet-curve JSON]";
const MIB: usize = 1024 * 1024;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    drawing: String,
    source_sha256: Option<String>,
    inlet_curve: Option<Vec<[f64; 2]>>,
}
pub fn schema(en: bool) -> Value {
    json!({"name":"verify_tgv","description":if en{
        "Read an annotated service-plan DXF or DWG and compare the actual walls, doors, loads, pipework, exhaust and network against its embedded schedule. Unknown files return unverified. A plotted sheet alone is insufficient."
    }else{
        "Сверить план ТГВ в DXF или DWG с расчётом внутри файла. Проверяет стены, двери, площади, отопление, вытяжку, теплотрассы и масштабы. Без разметки CADBereit вернёт unverified. При дефиците тяги выпуск не подтверждается."
    },"annotations":{"readOnlyHint":true,"openWorldHint":false},
    "inputSchema":{"type":"object","additionalProperties":false,"required":["drawing"],"properties":{
        "drawing":{"type":"string","minLength":1,"maxLength":1024},
        "inlet_curve":{"type":"array","minItems":2,"maxItems":128,
        "description":if en{"Inlet catalogue points [m3/h per valve, Pa], increasing flow. No extrapolation."}else{"Характеристика клапана [м³/ч на клапан, Па], по возрастанию расхода. Без экстраполяции."},
        "items":{"type":"array","minItems":2,"maxItems":2,"items":{"type":"number","minimum":0,"maximum":1000000}}},
        "source_sha256":{"type":"string","pattern":"^[a-fA-F0-9]{64}$"}}}})
}
pub fn run(root: &Root, adapter: Option<&Adapter>, args: Value) -> Result<Value> {
    let q: Request = serde_json::from_value(args).map_err(|_| Error::new("ARGUMENT", USAGE))?;
    let dwg = match extension(&q.drawing).as_str() {
        "dwg" => true,
        "dxf" => false,
        _ => return err("ARGUMENT", USAGE),
    };
    let bound = if dwg { 8 * MIB } else { 16 * MIB };
    let raw = root.read_bytes(&q.drawing, bound)?;
    let digest = sha(&raw);
    if q.source_sha256
        .is_some_and(|s| !s.eq_ignore_ascii_case(&digest))
    {
        return err("SOURCE_CHANGED", "Drawing checksum differs");
    }
    let decoded;
    let text = if dwg {
        let (data, hash) = adapter
            .ok_or_else(|| Error::new("DWG_BACKEND_UNAVAILABLE", "Use --dwg or --auto-dwg"))?
            .inspect(&raw)?;
        if hash != digest {
            return err("SOURCE_CHANGED", "DWG decoder checksum differs");
        }
        decoded = data;
        decoded.as_str()
    } else {
        std::str::from_utf8(&raw).map_err(|_| Error::new("FORMAT", "Use UTF-8 DXF"))?
    };
    let mut report = cadbereit_engine::tgv::verify_with_curve(text, q.inlet_curve.as_deref())?;
    if sha(&root.read_bytes(&q.drawing, bound)?) != digest {
        return err("SOURCE_CHANGED", "Input changed during verification");
    }
    report["source_sha256"] = json!(digest);
    report["drawing"] = json!(q.drawing);
    report["committed"] = json!(false);
    Ok(report)
}
pub fn cli(mut args: impl Iterator<Item = String>) -> Result<bool> {
    let arg = || Error::new("ARGUMENT", USAGE);
    let name = args.next().ok_or_else(arg)?;
    let mut request = json!({"drawing":name});
    while let Some(opt) = args.next() {
        let value = args.next().ok_or_else(arg)?;
        match opt.as_str() {
            "--source-sha256" if request.get("source_sha256").is_none() => {
                request["source_sha256"] = json!(value)
            }
            "--inlet-curve" if request.get("inlet_curve").is_none() => {
                let points: Vec<[f64; 2]> = serde_json::from_str(&value).map_err(|_| arg())?;
                request["inlet_curve"] = json!(points);
            }
            _ => return Err(arg()),
        }
    }
    let root = Root::open(".")?;
    let a = if extension(&name) == "dwg" {
        Some(Adapter::locate()?)
    } else {
        None
    };
    let out = run(&root, a.as_ref(), request)?;
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
    Ok(out["releasable"] == true)
}
