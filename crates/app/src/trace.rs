//! Project-contained, read-only survey. Handles both external DWGs and DXFs.
//! A baseline can have its own layer names and selection coordinates.
use crate::{
    dwg::Adapter,
    fs::{Root, extension},
    revision::sha,
};
use cadbereit_engine::{Error, Result, budget, err, selection::reference::trace};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    drawing: String,
    source_sha256: Option<String>,
    layers: Option<Vec<String>>,
    window: Option<[f64; 4]>,
    mm_per_unit: Option<f64>,
}
fn schema_fields(en: bool) -> Value {
    json!({
        "drawing":{"type":"string","minLength":1,"maxLength":1024},
        "source_sha256":{"type":"string","pattern":"^[a-fA-F0-9]{64}$"},
        "layers":{"type":"array","minItems":1,"maxItems":32,"uniqueItems":true,
            "items":{"type":"string","minLength":1,"maxLength":255},
            "description":if en{"Exact layer names. Omit for inferred services. Choose section=layers to discover custom names."}
            else{"Точные имена слоёв. По умолчанию распознаются инженерные сети. Все доступные имена даёт section=layers."}},
        "window":{"type":"array","minItems":4,"maxItems":4,"items":{"type":"number"},
            "description":if en{"Only complete entities inside [xmin,ymin,xmax,ymax] in drawing units."}
            else{"Объекты целиком внутри [xmin,ymin,xmax,ymax] в единицах чертежа."}},
        "mm_per_unit":{"type":"number","minimum":0.000001,"maximum":1000000}
    })
}
pub fn schema(en: bool) -> Value {
    let mut fields = schema_fields(en);
    fields["baseline"] = json!({"type":"object","properties":schema_fields(en),"additionalProperties":false,"required":["drawing"]});
    fields["section"] =
        json!({"type":"string","enum":["summary","issues","routes","crossings","ends","layers"]});
    fields["offset"] = json!({"type":"integer","minimum":0,"maximum":100000});
    fields["gap_mm"] = json!({"type":"number","minimum":0,"maximum":500,"default":5});
    fields["min_pitch_mm"] = json!({"type":"number","minimum":0,"maximum":10000,"default":0});
    json!({"name":"trace_dwg","annotations":{"readOnlyHint":true,"openWorldHint":false},
        "description":if en{"Measure foreign DWG or DXF model routes without tags or AutoCAD. True arcs, XY crossings, heights, overlaps, gaps, taps. Page by next. Compare metrics against baseline. Use both source_sha256 hashes for exact XDATA restoration. Check proposals with revise dry_run."}
          else{"Обмер трасс обычного DWG или DXF без меток и без AutoCAD. Дуги, высоты, пересечения, наложения, разрывы и близкие врезки. Листайте через next. baseline сравнивает два плана. Для восстановления с XDATA укажите оба source_sha256. Проверьте предложение через revise с dry_run."},
        "inputSchema":{"type":"object","additionalProperties":false,"required":["drawing"],"properties":fields}})
}
fn bad() -> Box<Error> {
    Error::new("ARGUMENT", "Check trace_dwg input and layer filters")
}
fn bound(name: &str) -> Result<usize> {
    match extension(name).as_str() {
        "dwg" => Ok(8 << 20),
        "dxf" => Ok(16 << 20),
        _ => Err(bad()),
    }
}
fn read(
    root: &Root,
    adapter: Option<&Adapter>,
    f: &File,
    mut o: trace::Options,
    pinned_reference: Option<&str>,
) -> Result<(Value, String)> {
    if f.drawing.is_empty()
        || f.drawing.len() > 4096
        || f.layers.as_ref().is_some_and(|s| s.is_empty())
    {
        return Err(bad());
    }
    o.layers = f.layers.clone().unwrap_or_default();
    o.window = f.window;
    o.mm_per_unit = f.mm_per_unit;
    let bytes = root.read_bytes(&f.drawing, bound(&f.drawing)?)?;
    let hash = sha(&bytes);
    if f.source_sha256
        .as_ref()
        .is_some_and(|s| !s.eq_ignore_ascii_case(&hash))
    {
        return err("SOURCE_CHANGED", "Survey the new revision first");
    }
    let s = if extension(&f.drawing) == "dwg" {
        let (raw, digest) = adapter
            .ok_or_else(|| Error::new("DWG_BACKEND_UNAVAILABLE", "Use --dwg or --auto-dwg"))?
            .inspect(&bytes)?;
        if digest != hash {
            return err("SOURCE_CHANGED", "DWG decoder checksum differs");
        }
        raw
    } else {
        String::from_utf8(bytes).map_err(|_| Error::new("FORMAT", "Use UTF-8 DXF"))?
    };
    let mut v = trace::run(&s, &o, pinned_reference)?;
    v["source_sha256"] = json!(hash);
    v["drawing"] = json!(f.drawing);
    v["committed"] = json!(false);
    Ok((v, s))
}
fn verify(root: &Root, file: &Value) -> Result<()> {
    let path = file["drawing"].as_str().ok_or_else(bad)?;
    if sha(&root.read_bytes(path, bound(path)?)?) != file["source_sha256"] {
        return err("SOURCE_CHANGED", "Survey the new revision first");
    }
    Ok(())
}
pub fn run(root: &Root, adapter: Option<&Adapter>, mut args: Value) -> Result<Value> {
    let _budget = budget::Guard::request();
    let map = args.as_object_mut().ok_or_else(bad)?;
    let baseline = map
        .remove("baseline")
        .map(serde_json::from_value::<File>)
        .transpose()
        .map_err(|_| bad())?;
    let mut file = json!({});
    for k in [
        "drawing",
        "source_sha256",
        "layers",
        "window",
        "mm_per_unit",
    ] {
        if let Some(v) = map.remove(k) {
            file[k] = v;
        }
    }
    let file: File = serde_json::from_value(file).map_err(|_| bad())?;
    let o: trace::Options = serde_json::from_value(args).map_err(|_| bad())?;
    let options = trace::Options {
        gap_mm: o.gap_mm,
        min_pitch_mm: o.min_pitch_mm,
        ..Default::default()
    };
    if baseline.is_some() && o.section == "layers" {
        return Err(bad());
    }
    let other = if let Some(b) = baseline {
        let pinned = b.source_sha256.is_some()
            && file.source_sha256.is_some()
            && b.layers == file.layers
            && b.window == file.window
            && b.mm_per_unit == file.mm_per_unit;
        let (info, s) = read(root, adapter, &b, options, None)?;
        let exact = pinned
            && info["findings"] == json!({})
            && info["unsupported_on_selected_layers"] == 0
            && info["missing_layers"] == json!([])
            && info["empty_layers"] == json!([]);
        Some((info, exact.then_some(s)))
    } else {
        None
    };
    let (mut report, _) = read(
        root,
        adapter,
        &file,
        o,
        other.as_ref().and_then(|v| v.1.as_deref()),
    )?;
    if let Some((mut other, _)) = other {
        let mut delta = json!({});
        let comparable = [&report, &other].iter().all(|v| {
            v["metrics"]["routes"].as_u64().unwrap_or_default() > 0
                && v["missing_layers"].as_array().is_some_and(|s| s.is_empty())
                && v["unsupported_on_selected_layers"] == 0
                && v["empty_layers"].as_array().is_some_and(|s| s.is_empty())
        });
        if comparable {
            for key in [
                "routes",
                "arcs",
                "length_m",
                "crossings_xy",
                "same_layer_crossings",
                "overlap_mm",
                "unmatched_ends",
            ] {
                let a = report["metrics"][key].as_f64().ok_or_else(bad)?;
                let b = other["metrics"][key].as_f64().ok_or_else(bad)?;
                delta[key] = json!(a - b);
            }
        }
        verify(root, &other)?;
        other.as_object_mut().unwrap().retain(|k, _| {
            matches!(
                k.as_str(),
                "drawing"
                    | "source_sha256"
                    | "metrics"
                    | "findings"
                    | "missing_layers"
                    | "empty_layers"
                    | "unsupported_on_selected_layers"
                    | "window_excluded"
                    | "mm_per_unit"
                    | "automatic_layers"
                    | "unexpanded_inserts_in_model"
                    | "layers"
            )
        });
        report["baseline"] = other;
        report["difference"] = if comparable { delta } else { Value::Null };
        report["comparison"] = json!(if comparable {
            "drawing minus baseline for selected routes only"
        } else {
            "incomplete selection, missing or unsupported routes"
        });
    }
    verify(root, &report)?;
    Ok(report)
}
