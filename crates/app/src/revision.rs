//! Copy-only revisions shared by the CLI and the model-independent MCP tool.
use crate::fs::{Root, extension};
use cadbereit_engine::{Error, Result, budget, err, selection};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, thread};

const MIB: usize = 1024 * 1024;

// ACadSharp can omit code 8 for layer 0 in its intermediate DXF.
// The native DWG writer edits the real layer via entget, so this DXF
// span restriction must not disable moving a DWG entity to another layer.
pub fn native_layers(value: &mut Value) {
    if let Some(items) = value["entities"].as_array_mut() {
        for item in items {
            if let Some(obj) = item.as_object_mut() {
                obj.remove("implicit_layer");
            }
        }
    }
}

pub fn sha(data: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut result = String::with_capacity(64);
    for byte in Sha256::digest(data) {
        write!(&mut result, "{byte:02x}").unwrap();
    }
    result
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub drawing: String,
    pub operations: Vec<Value>,
    pub source_sha256: Option<String>,
    pub out: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub trusted: bool,
}

fn invalid() -> Box<Error> {
    Error::new(
        "ARGUMENT",
        "Use drawing, operations, source_sha256 and either dry_run=true or a new output path",
    )
}

pub fn mcp(root: &Root, args: Value, autocad: bool) -> Result<Value> {
    let request: Request = serde_json::from_value(args).map_err(|_| invalid())?;
    if request.source_sha256.is_none() {
        return Err(invalid());
    }
    run(root, request, autocad)
}

pub fn cli(root: &Root, mut request: Request, patch: &str, autocad: bool) -> Result<Value> {
    if extension(patch) != "json" {
        return Err(invalid());
    }
    let changes = root.read(patch, MIB)?;
    let mut list: Value = serde_json::from_str(changes.trim_start_matches('\u{feff}'))
        .map_err(|e| Error::new("DXF_PATCH", e.to_string()))?;
    if !list.is_array() {
        if list["drawing"] != request.drawing || list["committed"] != false {
            return err(
                "DXF_PATCH",
                "A register report must refer to the unmodified source drawing",
            );
        }
        if let Some(value) = list.get("source_sha256") {
            let hash = value.as_str().ok_or_else(invalid)?;
            if request
                .source_sha256
                .as_deref()
                .is_some_and(|s| !s.eq_ignore_ascii_case(hash))
            {
                return err(
                    "SOURCE_CHANGED",
                    "Patch hash and command line hash disagree",
                );
            }
            request.source_sha256 = Some(hash.into());
        }
        list = list
            .pointer_mut("/proposal/operations")
            .filter(|ops| ops.is_array())
            .ok_or_else(|| Error::new("DXF_PATCH", "Missing proposal.operations array"))?
            .take();
    }
    request.operations = serde_json::from_value(list)
        .map_err(|_| Error::new("DXF_PATCH", "Expected an array of operations"))?;
    run(root, request, autocad)
}

fn run(root: &Root, q: Request, autocad: bool) -> Result<Value> {
    let _budget = budget::Guard::request();
    let ext = extension(&q.drawing);
    let dwg = ext == "dwg";
    if (!dwg && (ext != "dxf" || q.trusted))
        || q.dry_run == q.out.is_some()
        || q.out.as_ref().is_some_and(|s| extension(s) != ext)
        || q.source_sha256
            .as_ref()
            .is_some_and(|s| s.len() != 64 || !s.bytes().all(|c| c.is_ascii_hexdigit()))
    {
        return Err(invalid());
    }
    if dwg && !(autocad && q.trusted && q.source_sha256.is_some()) {
        return err(
            "CORE_DISABLED",
            "DWG revisions require --autocad, a matching source_sha256 and trusted=true",
        );
    }
    if !(1..=256).contains(&q.operations.len()) {
        return err("LIMIT", "Use 1 to 256 operations");
    }
    // A fresh capability has no previously published names. Even a file
    // created earlier by this same MCP session cannot be replaced.
    let mut output = root.fresh()?;
    if let Some(path) = &q.out {
        output.preflight(std::slice::from_ref(path), dwg)?;
    }
    let limit = if dwg { 8 * MIB } else { 16 * MIB };
    let raw = root.read_bytes(&q.drawing, limit)?;
    let digest = sha(&raw);
    if q.source_sha256
        .as_ref()
        .is_some_and(|s| !s.eq_ignore_ascii_case(&digest))
    {
        return err(
            "SOURCE_CHANGED",
            "Drawing SHA-256 differs from the inspected source",
        );
    }
    let (result, report) = if dwg {
        if !raw.starts_with(b"AC10") {
            return err("FORMAT", "Expected a DWG");
        }
        let request = json!({"trusted":true,"operations":q.operations,"source_sha256":digest});
        native(&raw, &request)?
    } else {
        let text = std::str::from_utf8(&raw)
            .map_err(|_| Error::new("ENCODING", "Expected a UTF-8 text DXF"))?;
        let (revised, report) = selection::revise(text, &Value::Array(q.operations).to_string())?;
        (revised.into_bytes(), report)
    };
    if root.read_bytes(&q.drawing, limit)? != raw {
        return err(
            "SOURCE_CHANGED",
            "The drawing changed while verifying the revision",
        );
    }
    if let Some(path) = &q.out {
        output.publish(path, &result)?;
    }
    Ok(
        json!({"committed":!q.dry_run,"path":q.out,"drawing":q.drawing,"source_sha256":digest,
        "result_sha256":sha(&result),"verified":report}),
    )
}

// The signed AutoCAD lookup, typed allowlist, native save and second-process
// AUDIT are shared with Studio. No drawing or output paths enter Node.
pub(crate) fn native(raw: &[u8], request: &Value) -> Result<(Vec<u8>, Value)> {
    let unavailable = || {
        Error::new(
            "CORE_DISABLED",
            "Use the full Windows package with AutoCAD Core Console and .NET 8",
        )
    };
    let io = |e: std::io::Error| Error::new("CORE_RUN", e.to_string());
    let exe = env::current_exe().map_err(|_| unavailable())?;
    let dir = exe.parent().ok_or_else(unavailable)?;
    let host = dir.join("studio/node.exe");
    let module = dir
        .parent()
        .and_then(|d| d.parent())
        .ok_or_else(unavailable)?
        .join("studio/revise.mjs");
    if !cfg!(windows)
        || !host.is_file()
        || !module.is_file()
        || !dir.join("dwg/CADBereitDwg.dll").is_file()
    {
        return Err(unavailable());
    }
    let scan = matches!(request["mode"].as_str(), Some("scan" | "understand"));
    let proof = request["mode"] == "proof";
    let repair = request["mode"] == "repair";
    let cap = if proof { 64 * MIB } else { 8 * MIB };
    let request = request.to_string();
    if request.len() > MIB {
        return err("LIMIT", "Core request exceeds 1 MiB");
    }
    let mut command = Command::new(host);
    command
        .current_dir(dir)
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH")
        .arg(module)
        .arg(exe.as_os_str())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn().map_err(io)?;
    let mut input = child.stdin.take().unwrap();
    let out = child.stdout.take().unwrap();
    let diag = child.stderr.take().unwrap();
    let mut data = vec![];
    thread::scope(|scope| -> Result<()> {
        let write = scope.spawn(move || -> std::io::Result<()> {
            input.write_all(&(raw.len() as u32).to_le_bytes())?;
            input.write_all(raw)?;
            input.write_all(request.as_bytes())
        });
        let read = scope.spawn(|| out.take((cap + MIB + 5) as u64).read_to_end(&mut data));
        let diagnostic = scope.spawn(move || -> std::io::Result<Vec<u8>> {
            let mut message = vec![];
            diag.take(8192).read_to_end(&mut message)?;
            Ok(message)
        });
        let t = Instant::now();
        let status = loop {
            if let Some(s) = child.try_wait().map_err(io)? {
                break s;
            }
            if t.elapsed() > Duration::from_secs(if repair { 1100 } else { 460 }) {
                let _ = child.kill();
                let _ = child.wait();
                return err("TIMEOUT", "AutoCAD revision timed out");
            }
            thread::sleep(Duration::from_millis(12));
        };
        let written = write.join().unwrap();
        read.join().unwrap().map_err(io)?;
        let message = diagnostic.join().unwrap().map_err(io)?;
        if !status.success() {
            let message = String::from_utf8_lossy(&message);
            let code = match message.trim() {
                "CORE_STALE" => "SOURCE_CHANGED",
                "CORE_PATCH" => "CORE_PATCH",
                "CORE_DIMSTYLE" => "CORE_DIMSTYLE",
                "CORE_AUDIT" => {
                    return err(
                        "CORE_AUDIT",
                        crate::tr(
                            "AutoCAD обнаружил ошибки базы DWG. Выполните review_dwg в режиме scan, затем repair_database в новый файл. Проверьте копию и печать перед повторной правкой.",
                            "AutoCAD found database errors. Run review_dwg in scan mode, then repair_database to a new file. Check the copy and plot before retrying.",
                        ),
                    );
                }
                "CORE_IDENTITY" => "CORE_IDENTITY",
                "CORE_LIMIT" => "LIMIT",
                "CORE_VERIFY" => "CORE_VERIFY",
                "CORE_DISABLED" => "CORE_DISABLED",
                "CORE_PAPER" => {
                    return err(
                        "CORE_PAPER",
                        "Select 1 to 6 existing metric A0 to A4 paper layouts",
                    );
                }
                "CORE_RENDER" => {
                    return err(
                        "CORE_RENDER",
                        "Set CADBEREIT_PDFTOPPM to an absolute path to pdftoppm.exe",
                    );
                }
                "CORE_PLOT" => {
                    return err(
                        "CORE_PLOT",
                        "Check the requested layout, media and CADBEREIT_PLOT_LANG (ru/en)",
                    );
                }
                _ => "CORE_RUN",
            };
            return err(
                code,
                "AutoCAD did not produce a verified DWG. No output published.",
            );
        }
        written.map_err(io)?;
        Ok(())
    })?;
    let bad = || Error::new("CORE_VERIFY", "Invalid AutoCAD response");
    let n = u32::from_le_bytes(data.get(..4).ok_or_else(bad)?.try_into().unwrap()) as usize;
    if n > MIB
        || data.len() <= n + 4
        || data.len() > n + 4 + cap
        || (!proof && !data[n + 4..].starts_with(b"AC10"))
    {
        return Err(bad());
    }
    let report: Value = serde_json::from_slice(&data[4..n + 4]).map_err(|_| bad())?;
    if (scan && data[n + 4..] != *raw)
        || (!scan && !proof && report["audit_errors"] != 0)
        || (proof && report["source_sha256"] != sha(raw))
        || report["sha256"] != sha(&data[n + 4..])
    {
        return Err(bad());
    }
    Ok((data.split_off(n + 4), report))
}

pub fn review_schema(en: bool) -> Value {
    let description = if en {
        "Scan a trusted DWG in AutoCAD. Use the scan hash and new DWG path. repair checks the database, adjusts justified TEXT alignment points to keep measured baselines and optionally moves free model notes on free_layers. repair_database and fix_labels are separate actions. Compare with proof_dwg."
    } else {
        "Сначала scan в AutoCAD. Для исправления нужны хеш и новый DWG. repair проверяет базу, корректирует точки выравнивания TEXT для сохранения положения текста и обрабатывает свободные примечания на free_layers. Отдельно доступны repair_database и fix_labels. Сравните печать через proof_dwg."
    };
    json!({"name":"review_dwg","description":description,
    "annotations":{"destructiveHint":false,"openWorldHint":false},
    "inputSchema":{"type":"object","additionalProperties":false,
      "required":["drawing","trusted"],"properties":{
        "drawing":{"type":"string","pattern":"\\.[dD][wW][gG]$"},
        "trusted":{"type":"boolean","const":true},
        "mode":{"type":"string","enum":["scan","repair_database","fix_labels","repair"],"default":"scan"},
        "source_sha256":{"type":"string","pattern":"^[a-fA-F0-9]{64}$"},
        "out":{"type":"string"},
        "offset":{"type":"integer","minimum":0,"maximum":100000},
        "free_layers":{"type":"array","maxItems":16,"items":{"type":"string","minLength":1,"maxLength":255}}
      }}})
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    drawing: String,
    trusted: bool,
    mode: Option<String>,
    source_sha256: Option<String>,
    out: Option<String>,
    #[serde(default)]
    offset: usize,
    #[serde(default)]
    free_layers: Vec<String>,
}

pub fn review(root: &Root, args: Value) -> Result<Value> {
    let _budget = budget::Guard::request();
    let bad = || {
        Error::new(
            "ARGUMENT",
            "Use a trusted DWG. Repairs require a scan hash and new DWG path. Use free_layers for free notes only.",
        )
    };
    let q: Review = serde_json::from_value(args).map_err(|_| bad())?;
    let mode = q.mode.as_deref().unwrap_or("scan");
    let scan = mode == "scan";
    if !q.trusted
        || extension(&q.drawing) != "dwg"
        || !matches!(mode, "scan" | "repair_database" | "fix_labels" | "repair")
        || scan == q.out.is_some()
        || q.out.as_ref().is_some_and(|p| extension(p) != "dwg")
        || (!scan && (q.source_sha256.is_none() || q.offset != 0))
        || q.offset > 100_000
        || q.free_layers.len() > 16
        || q.free_layers
            .iter()
            .any(|s| s.trim().is_empty() || s.len() > 1020)
        || (mode == "fix_labels" && q.free_layers.is_empty())
        || (mode == "repair_database" && !q.free_layers.is_empty())
    {
        return Err(bad());
    }
    let mut output = root.fresh()?;
    if let Some(path) = &q.out {
        output.preflight(std::slice::from_ref(path), true)?;
    }
    let raw = root.read_bytes(&q.drawing, 8 * MIB)?;
    if !raw.starts_with(b"AC10") {
        return err("FORMAT", "Expected a DWG");
    }
    let digest = sha(&raw);
    if q.source_sha256
        .as_ref()
        .is_some_and(|s| !s.eq_ignore_ascii_case(&digest))
    {
        return err("SOURCE_CHANGED", "Scan this drawing again");
    }
    let request = json!({"trusted":true,"mode":mode,"source_sha256":digest,"free_layers":q.free_layers,"offset":q.offset});
    let (result, mut report) = native(&raw, &request)?;
    if root.read_bytes(&q.drawing, 8 * MIB)? != raw {
        return err("SOURCE_CHANGED", "Drawing changed during review");
    }
    let changed = result != raw;
    if let Some(path) = q.out.filter(|_| changed) {
        output.publish(&path, &result)?;
        report["path"] = json!(path);
    }
    report["committed"] = json!(changed);
    report["drawing"] = json!(q.drawing);
    report["source_sha256"] = json!(digest);
    Ok(report)
}
