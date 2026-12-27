//! Opt-in tools for producing and checking the plotted output of a model.
//! Never forward client file names to AutoCAD. Only the generated DXF crosses stdin.
use base64::{Engine, engine::general_purpose::STANDARD};
use cadbereit_engine::{Error, Result, err};
use serde_json::{Value as V, json};
use std::io::Write;
use std::process::Stdio;

pub fn extend(list: &mut V, plot: bool, en: bool) {
    let items = list.as_array_mut().unwrap();
    let mut draw = items.iter().find(|t| t["name"] == "eval").unwrap().clone();
    draw["name"] = json!("draw");
    draw["description"] = json!(if en {
        "Build or revise one model with code or source. Returns the layout check. Use export for files."
    } else {
        "Построить проект по code или source, проверить компоновку. Выдача файлов через export."
    });
    items.push(draw);
    let export = items.iter_mut().find(|t| t["name"] == "export").unwrap();
    let fields = &mut export["inputSchema"]["properties"];
    fields["expect_rev"] = json!({"type":"integer","minimum":0});
    fields["strict_layout"] = json!({"type":"boolean","description":if en {"Block output on unresolved layout issues."}else{"Не записывать файлы при незакрытых ошибках компоновки."}});
    if plot {
        fields["plot_frame"] = json!({"type":"array","minItems":3,"maxItems":3,"items":{"type":"number"},"description":"A3 model window [center_x_mm, center_y_mm, model_mm_per_paper_mm]. Optional."});
        fields["proof"] = json!({"type":"boolean","description":if en {"Plot one generated model view with AutoCAD. PDF and DWG come from the same controlled run. Refuse unverified output."}else{"Печать одного вида модели в AutoCAD. PDF и DWG из одного прогона. Остановить выпуск при ошибках."}});
    }
    let base = export["inputSchema"]["properties"].clone();
    for (name, ru, eng) in [
        (
            "check",
            "Найти пересечения текста, линий и границ листов. Координаты в мм.",
            "Check text, line and page conflicts in mm.",
        ),
        (
            "autofix",
            "Пробное исправление подписей на копии. export повторяет исправление автоматически.",
            "Try moving labels on an output copy. Export reapplies fixes automatically.",
        ),
        (
            "preview",
            "Посмотреть исправленный лист или часть вида в PNG без записи на диск.",
            "Preview the corrected sheet or a crop as PNG in memory.",
        ),
    ] {
        let mut props = json!({"expect_rev":{"type":"integer","minimum":0}});
        let mut required = vec![];
        if !base["project"].is_null() {
            props["project"] = base["project"].clone();
            required.push("project");
        }
        if name == "preview" {
            props["issue"] = json!({"type":"integer","minimum":0,"maximum":63,"description":"Zero-based index from check. Show the original conflict without repairs, view or crop."});
            for key in ["view", "crop", "pixels"] {
                props[key] = base[key].clone();
            }
        }
        items.push(json!({"name":name,"description":if en{eng}else{ru},"inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false}}));
    }
    items.push(crate::batch::schema(plot, en));
    if plot {
        items.push(crate::revision::review_schema(en));
    }
}
pub struct Plot {
    pub report: V,
    pub dwg: Vec<u8>,
    pub pdf: Vec<u8>,
}
pub fn plot(dxf: &[u8], frame: Option<[f64; 3]>) -> Result<Plot> {
    let io = |e: std::io::Error| Error::new("PLOT_FAILED", e.to_string());
    let mut cmd = crate::cad::command("proof_stdio.py")?;
    if let Some(frame) = frame {
        if frame.iter().any(|v| !v.is_finite() || v.abs() > 1e8) || frame[2] <= 0.0 {
            return err("ARGUMENT", "Invalid plot frame");
        }
        cmd.args(frame.map(|n| n.to_string()));
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(io)?;
    let sent = child.stdin.take().unwrap().write_all(dxf);
    let result = child.wait_with_output().map_err(io)?;
    sent.map_err(io)?;
    if !result.status.success() || result.stdout.len() > 48 * 1024 * 1024 {
        return err(
            "PLOT_FAILED",
            "AutoCAD proof helper unavailable or output too large",
        );
    }
    let v: V = serde_json::from_slice(&result.stdout)
        .map_err(|_| Error::new("PLOT_FAILED", "Missing AutoCAD report"))?;
    let report = &v["report"];
    if report["status"] != "plotted"
        || report["audit"] != 0
        || report["units"] != "mm"
        || report["colored_pixels"] != 0
        || report["substitutions"] != 0
        || report["missing_label_regions"] != json!([])
    {
        return err("PLOT_REVIEW", report.to_string());
    }
    let unpack = |field: &str| {
        STANDARD
            .decode(v[field].as_str().unwrap_or_default())
            .map_err(|_| Error::new("PLOT_FAILED", "Invalid plot stream"))
    };
    let dwg = unpack("dwg")?;
    let pdf = unpack("pdf")?;
    if !dwg.starts_with(b"AC10") || !pdf.starts_with(b"%PDF-") {
        return err("PLOT_FAILED", "Missing DWG or PDF");
    }
    Ok(Plot {
        report: report.clone(),
        dwg,
        pdf,
    })
}
