//! Sequential, model-independent plotting. A receipt is published after both
//! files. A restart can reuse a matching, intact pair but never replace one.
use crate::revision::sha;
use crate::{fs::Root, quality, session::Session};
use cadbereit_engine::{Error, Result, budget, err, preflight, project::Options};
use serde::Deserialize;
use serde_json::{Value as V, json};
use std::{collections::BTreeSet, time::Instant};

const MAX_JOBS: usize = 32;
const MAX_FILE: usize = 16 * 1024 * 1024;
const MAX_SECONDS: u64 = 100;
pub const PROFILE: &str = "quality.3";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Job {
    id: String,
    source: String,
    view: Option<String>,
    plot_frame: Option<[f64; 3]>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    jobs: Vec<Job>,
    out: Option<String>,
    #[serde(default)]
    proof: bool,
}

pub fn schema(plot: bool, en: bool) -> V {
    let mut props = json!({"jobs":{"type":"array","minItems":1,"maxItems":MAX_JOBS,
    "items":{"type":"object","additionalProperties":false,"required":["id","source"],"properties":{
        "id":{"type":"string","pattern":"^[a-zA-Z0-9_-]{1,48}$"},
        "source":{"type":"string","maxLength":1024,"description":"Relative .ap or .aproj path"},
        "view":{"type":"string","maxLength":128,"description":"Model view ID, required for multiple views"},
        "plot_frame":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3}
    }}}});
    if plot {
        props["proof"] = json!({"type":"boolean","default":false,"description":"Run AutoCAD on trusted models. Requires out."});
        props["out"] = json!({"type":"string","minLength":1,"maxLength":800,"description":"Relative output directory"});
    }
    let text = if en {
        "Preflight .ap or .aproj files without opening projects. For AutoCAD use proof=true and out when available. Repeat identical jobs to resume. Inspect status and results."
    } else {
        "Проверка серии .ap или .aproj без открытия проектов. Для печати в AutoCAD укажите proof=true и out, если доступны. Повторите тот же запрос для продолжения. Проверьте status и results."
    };
    json!({"name":"batch","description":text,"inputSchema":{"type":"object","additionalProperties":false,"properties":props,"required":["jobs"]}})
}
fn paths(dir: &str, key: &str, id: &str) -> [String; 3] {
    ["dwg", "pdf", "json"].map(|ext| format!("{dir}/{id}-{}.{ext}", &key[..20]))
}
fn cached(root: &Root, files: &[String; 3], key: &str, input: &str) -> Result<bool> {
    if !root.exists(&files[2])? {
        return Ok(false);
    }
    let receipt: V = serde_json::from_slice(&root.read_bytes(&files[2], 65536)?).map_err(|_| {
        Error::new(
            "RECEIPT_INVALID",
            "Invalid plot receipt. Choose another output directory",
        )
    })?;
    if receipt["key"] != key
        || receipt["profile"] != PROFILE
        || receipt["status"] != "model_plot_checked"
        || receipt["sha256"]["dxf"] != input
        || receipt["audit"] != 0
        || receipt["colored_pixels"] != 0
        || receipt["substitutions"] != 0
    {
        return err("RECEIPT_INVALID", "Receipt does not match the current plot");
    }
    for (n, ext) in ["dwg", "pdf"].iter().enumerate() {
        let bytes = root.read_bytes(&files[n], MAX_FILE).map_err(|_| {
            Error::new(
                "PAIR_INCOMPLETE",
                format!("Missing or inaccessible {ext}. Use a new output directory"),
            )
        })?;
        if receipt["sha256"][*ext] != sha(&bytes)
            || !(if n == 0 {
                bytes.starts_with(b"AC10")
            } else {
                bytes.starts_with(b"%PDF-")
            })
        {
            return err(
                "OUTPUT_CHANGED",
                format!("Modified {ext}. Choose another output directory"),
            );
        }
    }
    Ok(true)
}
fn one(s: &Session, job: &Job, dir: Option<&str>, started: Instant) -> Result<V> {
    let _guard = budget::Guard::request();
    let (mut model, rev) = s.load(&job.source, None, Some(true))?;
    let view = match &job.view {
        Some(id) if model.book.drawings.contains_key(id) => id.clone(),
        None if model.book.drawings.len() == 1 => {
            model.book.drawings.keys().next().unwrap().clone()
        }
        _ => return err("PROOF_SCOPE", "Select exactly one model view per job"),
    };
    let layout = preflight::run(&mut model.book, &model.style, true);
    let mut row = json!({"status":"draft","view":view,"checked":layout["checked"],"fixed":layout["fixed"],"issue_count":layout["issue_count"]});
    if !model.ready() || layout["ok"] != true || layout["complete"] != true {
        row["code"] = json!(if !model.ready() {
            "REVIEW_REQUIRED"
        } else {
            "LAYOUT_REVIEW"
        });
        row["issues"] = json!(
            layout["issues"]
                .as_array()
                .into_iter()
                .flatten()
                .take(3)
                .collect::<Vec<_>>()
        );
        row["pending"] = json!(model.reviews.iter().filter(|r| r.needs_review()).count());
        return Ok(row);
    }
    let Some(dir) = dir else {
        row["status"] = json!("layout_only");
        return Ok(row);
    };
    let dxf = model.bytes(
        rev,
        "dxf",
        Options {
            view: job.view.as_deref(),
            ..Default::default()
        },
    )?;
    drop(model);
    drop(_guard);
    if dxf.len() > 32 * 1024 * 1024 {
        return err("LIMIT", "Model DXF over 32 MiB");
    }
    let input = sha(&dxf);
    let key = sha(json!([
        PROFILE,
        env!("CARGO_PKG_VERSION"),
        view,
        input,
        job.plot_frame
    ])
    .to_string()
    .as_bytes());
    let files = paths(dir, &key, &job.id);
    let mut root = s.root.fresh()?;
    if cached(&root, &files, &key, &input)? {
        row["status"] = json!("reused");
        row["files"] = json!(files);
        return Ok(row);
    }
    // A previous interrupted write or a user file must not be overwritten.
    if root.exists(&files[0])? || root.exists(&files[1])? {
        return err(
            "PAIR_INCOMPLETE",
            "Existing files without a receipt. Use a new output directory or job ID",
        );
    }
    root.preflight(&files, true)?;
    if started.elapsed().as_secs() >= MAX_SECONDS {
        return Ok(json!({"status":"deferred"}));
    }
    let plot = quality::plot(&dxf, job.plot_frame)?;
    let dwg = sha(&plot.dwg);
    let pdf = sha(&plot.pdf);
    if plot.report["sha256"] != input
        || plot.report["files"]["dwg"] != dwg
        || plot.report["files"]["pdf"] != pdf
    {
        return err("PLOT_FAILED", "Plot helper hash mismatch");
    }
    let ticket = json!({"profile":PROFILE,"key":key,"status":"model_plot_checked","view":view,
        "frame":plot.report["frame"],"sha256":{"dwg":dwg,"pdf":pdf,"dxf":input},
        "audit":plot.report["audit"],"autocad":plot.report["autocad"],"dimensions":plot.report["dimensions"].as_object().map(|m|m.len()),
        "colored_pixels":plot.report["colored_pixels"],"substitutions":plot.report["substitutions"],"label_regions":plot.report["label_regions"]});
    root.publish(&files[0], &plot.dwg)?;
    root.publish(&files[1], &plot.pdf)?;
    root.publish(&files[2], ticket.to_string().as_bytes())?;
    if !cached(&root, &files, &key, &input)? {
        return err("PAIR_INCOMPLETE", "Receipt missing after publication");
    }
    row["status"] = json!("plotted");
    row["files"] = json!(files);
    Ok(row)
}
pub fn run(s: &Session, args: V, plot_enabled: bool) -> Result<V> {
    let req: Request =
        serde_json::from_value(args).map_err(|e| Error::new("ARGUMENT", e.to_string()))?;
    if req.jobs.is_empty()
        || req.jobs.len() > MAX_JOBS
        || req.proof != req.out.is_some()
        || (req.proof && !plot_enabled)
    {
        return err(
            "ARGUMENT",
            "Use 1..32 jobs. For printing enable --autocad and pass proof=true with out",
        );
    }
    if let Some(dir) = &req.out {
        if dir.is_empty() || dir.len() > 800 || dir.ends_with(['/', '\\']) {
            return err("ARGUMENT", "Invalid destination");
        }
        s.root.exists(&format!("{dir}/probe.json"))?;
    }
    let mut ids = BTreeSet::new();
    for job in &req.jobs {
        if job.id.is_empty()
            || job.id.len() > 48
            || !job
                .id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            || !ids.insert(job.id.to_ascii_lowercase())
            || job
                .view
                .as_ref()
                .is_some_and(|id| id.is_empty() || id.len() > 128)
            || job
                .plot_frame
                .is_some_and(|f| f[2] <= 0. || f.iter().any(|v| !v.is_finite() || v.abs() > 1e8))
        {
            return err("ARGUMENT", "Invalid or duplicate job ID, view or frame");
        }
        s.root.exists(&job.source)?;
    }
    let started = Instant::now();
    let mut rows = Vec::new();
    let mut failed = 0;
    let mut reused = 0;
    let mut deferred = 0;
    let mut plotted = 0;
    for job in &req.jobs {
        let mut row = if started.elapsed().as_secs() >= MAX_SECONDS {
            json!({"status":"deferred"})
        } else {
            one(s,job,req.out.as_deref(),started).unwrap_or_else(|e|{
                let mut row=json!({"status":"failed","code":e.code,"message":e.message.chars().take(320).collect::<String>()});
                if e.code=="PLOT_REVIEW" && let Ok(v)=serde_json::from_str::<V>(&e.message) {
                    row["message"]=json!(v["error"].as_str().unwrap_or("Review plot quality before release").chars().take(320).collect::<String>());
                    for field in ["frame","colored_pixels","substitutions","missing_label_regions"]{
                        if let Some(value)=v.get(field){row[field]=value.clone();}
                    }
                }
                row
            })
        };
        match row["status"].as_str() {
            Some("reused") => reused += 1,
            Some("plotted") => plotted += 1,
            Some("deferred") => deferred += 1,
            Some("layout_only") => (),
            _ => failed += 1,
        }
        row["id"] = json!(job.id);
        rows.push(row);
    }
    let status = if failed > 0 {
        "needs_attention"
    } else if deferred > 0 {
        "partial"
    } else if req.proof {
        "complete"
    } else {
        "layout_only"
    };
    Ok(
        json!({"status":status,"complete":failed==0&&deferred==0,"proof":req.proof,"plotted":plotted,"reused":reused,"failed":failed,"deferred":deferred,"results":rows,"elapsed_ms":started.elapsed().as_millis()}),
    )
}
