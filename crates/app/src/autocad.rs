//! Opt-in Windows automation. Native COM runs in a short-lived STA helper.
//! Only the parent opens project paths. The helper receives DWG bytes over a
//! bounded pipe and can never be instructed to run arbitrary command strings.
use crate::fs::{Root, extension};
use cadbereit_engine::{Error, Result, err};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const MAX_FILE: usize = 64 * 1024 * 1024;
const MAX_REQUEST: usize = 1024 * 1024;
const MAX_RESPONSE: usize = 4 * 1024 * 1024;

fn invalid() -> Box<Error> {
    Error::new(
        "AUTOCAD_ARGUMENT",
        if crate::english() {
            "Invalid AutoCAD fields. See cadbereit autocad help."
        } else {
            "Неверные поля AutoCAD. См. cadbereit autocad help."
        },
    )
}
fn unavailable() -> Box<Error> {
    Error::new(
        "AUTOCAD_UNAVAILABLE",
        if crate::english() {
            "Requires Windows x64, .NET 8, the autocad/CADBereitAcad.dll adapter and a running AutoCAD instance."
        } else {
            "Нужны Windows x64, .NET 8, адаптер autocad/CADBereitAcad.dll и открытый AutoCAD."
        },
    )
}
fn wire() -> Box<Error> {
    Error::new(
        "AUTOCAD_PROTOCOL",
        "Нет корректного ответа адаптера AutoCAD.",
    )
}

fn json_input(root: &Root, name: &str) -> Result<Value> {
    if extension(name) != "json" {
        return Err(invalid());
    }
    let raw = root.read(name, MAX_REQUEST)?;
    serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .map_err(|_| Error::new("AUTOCAD_JSON", "Требуется JSON в кодировке UTF-8."))
}
fn normalize(root: &Root, mut q: Value) -> Result<Value> {
    if let Some(path) = q.get("request") {
        if q.as_object().map(|o| o.len()) != Some(1) {
            return Err(invalid());
        }
        q = json_input(root, path.as_str().ok_or_else(invalid)?)?;
    }
    if let Some(path) = q.get("patch") {
        if q.get("operations").is_some() || q["action"] != "edit" {
            return Err(invalid());
        }
        let ops = json_input(root, path.as_str().ok_or_else(invalid)?)?;
        q.as_object_mut().unwrap().remove("patch");
        if ops.is_object() {
            // An inspect report can be used as a CLI patch without manually
            // copying handles. Keep both input identity and the operation guard.
            let digest = ops["source_sha256"].as_str().ok_or_else(invalid)?;
            let operations = ops["proposal"]["operations"]
                .as_array()
                .ok_or_else(invalid)?;
            if ops["drawing"] != q["drawing"]
                || ops["committed"] != false
                || q.get("source_sha256")
                    .is_some_and(|s| !s.as_str().is_some_and(|s| s.eq_ignore_ascii_case(digest)))
                || !operations
                    .iter()
                    .all(|op| matches!(op["op"].as_str(), Some("copy" | "set_attribute")))
            {
                return Err(invalid());
            }
            q["source_sha256"] = json!(digest);
            q["operations"] = json!(operations);
        } else {
            q["operations"] = ops;
        }
    }
    if let Some(path) = q.get("manifest") {
        if q["action"] != "sheets" || q.get("book").is_some() {
            return Err(invalid());
        }
        let book = json_input(root, path.as_str().ok_or_else(invalid)?)?;
        q.as_object_mut().unwrap().remove("manifest");
        q["book"] = book;
    }
    validate(&q)?;
    Ok(q)
}

fn sheet_book(book: &Value) -> bool {
    let Some(obj) = book.as_object() else {
        return false;
    };
    let Some(pages) = book["pages"].as_array() else {
        return false;
    };
    let Some(mode @ ("create" | "update" | "check")) = book["mode"].as_str() else {
        return false;
    };
    let positive = |v: &Value| matches!(v.as_u64(), Some(1..=999999));
    if !(1..=16).contains(&pages.len())
        || !obj.iter().all(|(k, v)| match k.as_str() {
            "mode" | "pages" => true,
            "size" => {
                mode == "create" && matches!(v.as_str(), Some("A0" | "A1" | "A2" | "A3" | "A4"))
            }
            "portrait" => mode == "create" && v.is_boolean(),
            "number_from" => positive(v),
            "digits" => matches!(v.as_u64(), Some(1..=6)),
            "total" => positive(v),
            "shared" => sheet_fields(v),
            _ => false,
        })
    {
        return false;
    }
    if (obj.contains_key("digits") || obj.contains_key("total")) && !obj.contains_key("number_from")
    {
        return false;
    }
    if let Some(first) = book["number_from"].as_u64() {
        let last = first + pages.len() as u64 - 1;
        if last > book["total"].as_u64().unwrap_or(999999) {
            return false;
        }
    }
    let mut names = std::collections::BTreeSet::new();
    pages.iter().all(|p| {
        let Some(row) = p.as_object() else {
            return false;
        };
        let Some(name) = p["layout"].as_str() else {
            return false;
        };
        !name.trim().is_empty()
            && name.len() <= 512
            && !name.chars().any(char::is_control)
            && !name.eq_ignore_ascii_case("Model")
            && names.insert(name.to_lowercase())
            && row.iter().all(|(k, v)| match k.as_str() {
                "layout" => true,
                "fields" => sheet_fields(v),
                _ => false,
            })
    })
}
fn sheet_fields(v: &Value) -> bool {
    v.as_object().is_some_and(|fields| {
        fields.len() <= 57
            && fields.iter().all(|(k, v)| {
                (1..=32).contains(&k.len())
                    && k.bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
                    && v.as_str().is_some_and(|s| {
                        s.chars().count() <= 240
                            && !s.chars().any(char::is_control)
                            && !s.contains("%<")
                            && !s.contains(">%")
                    })
            })
    })
}

fn validate(q: &Value) -> Result<()> {
    let a = q["action"].as_str().ok_or_else(invalid)?;
    let fields = match a {
        "status" | "help" => "",
        "scan" => "drawing document limit offset layout layer type handle block text",
        "edit" => "drawing source_sha256 operations out dry_run",
        "open" => "drawing source_sha256",
        "sheets" => "drawing out pdf book dry_run source_sha256",
        "view" => "document regen layout zoom window",
        _ => return Err(invalid()),
    };
    for (k, v) in q.as_object().ok_or_else(invalid)? {
        if k == "action" {
            continue;
        }
        if !fields.split_ascii_whitespace().any(|f| f == k) {
            return Err(invalid());
        }
        let valid = match k.as_str() {
            "dry_run" | "regen" => v.is_boolean(),
            "limit" => matches!(v.as_u64(), Some(1..=100)),
            "offset" => matches!(v.as_u64(), Some(0..=200000)),
            "handle" => v.as_str().is_some_and(|s| {
                !s.is_empty() && s.len() <= 16 && s.bytes().all(|b| b.is_ascii_hexdigit())
            }),
            "source_sha256" | "document" => v
                .as_str()
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())),
            "operations" => v.as_array().is_some_and(|ops| {
                (1..=256).contains(&ops.len()) && ops.iter().all(Value::is_object)
            }),
            "zoom" => matches!(v.as_str(), Some("window" | "extents")),
            "window" => serde_json::from_value::<[f64; 4]>(v.clone())
                .is_ok_and(|w| w.iter().all(|n| n.abs() <= 1e12) && w[0] < w[2] && w[1] < w[3]),
            "book" => sheet_book(v),
            "pdf" => v.as_str().is_some_and(|s| extension(s) == "pdf"),
            "drawing" | "out" => v.as_str().is_some_and(|s| extension(s) == "dwg"),
            _ => v.as_str().is_some_and(|s| {
                !s.trim().is_empty() && s.len() <= 1024 && !s.chars().any(|c| c.is_control())
            }),
        };
        if !valid {
            return Err(invalid());
        }
    }
    let has = |k: &str| q.get(k).is_some();
    let ok = match a {
        "scan" => has("drawing") != has("document"),
        "view" => {
            has("document")
                && (has("layout") || has("zoom") || q["regen"] == true)
                && (has("window") == (q["zoom"] == "window"))
        }
        "open" => has("drawing"),
        "sheets" => {
            has("drawing")
                && has("book")
                && if q["book"]["mode"] == "check" {
                    !has("out") && !has("dry_run")
                } else {
                    (has("out") != (q["dry_run"] == true)) && (!has("pdf") || has("out"))
                }
        }
        "edit" => has("drawing") && has("operations") && (has("out") != (q["dry_run"] == true)),
        _ => true,
    };
    if !ok {
        return Err(invalid());
    }
    Ok(())
}

pub fn call(root: &Root, args: Value) -> Result<Value> {
    let mut q = normalize(root, args)?;
    if q["action"] == "help" {
        let help = if crate::english() {
            include_str!("../../../schemas/autocad-operations.en.md")
        } else {
            include_str!("../../../adapters/autocad/operations.md")
        };
        return Ok(json!({"help":help}));
    }
    // A prior publish in the same MCP session never authorizes replacing a
    // drawing. A fresh publication table also prevents source/output aliases.
    let mut isolated = root.fresh()?;
    let out = q.get("out").and_then(Value::as_str).map(str::to_owned);
    let pdf = q.get("pdf").and_then(Value::as_str).map(str::to_owned);
    let targets: Vec<_> = out.iter().chain(pdf.iter()).cloned().collect();
    isolated.preflight(&targets, true)?;
    q.as_object_mut().unwrap().remove("out");
    if pdf.is_some() {
        q["pdf"] = json!(true);
    }
    let source = q.get("drawing").and_then(Value::as_str).map(str::to_owned);
    let bytes = if let Some(ref path) = source {
        let data = isolated.read_bytes(path, MAX_FILE)?;
        if data.len() < 64 || !data.starts_with(b"AC10") {
            return err("DWG_FORMAT", "Нет сигнатуры DWG");
        }
        q.as_object_mut().unwrap().remove("drawing");
        data
    } else {
        Vec::new()
    };
    let (mut result, dwg) = invoke(&q, &bytes)?;
    if !result.is_object() {
        return Err(wire());
    }
    if result.get("error").is_some() {
        result["committed"] = json!(false);
        return Ok(result);
    }
    if let Some(ref path) = source {
        result["drawing"] = json!(path)
    }
    if q["action"] == "sheets" {
        let pages = &q["book"]["pages"];
        let n = result["dwg_bytes"].as_u64().ok_or_else(wire)? as usize;
        if result["verified"] != true
            || result["audit"] != 0
            || result["pages"].as_array().map(Vec::len) != pages.as_array().map(Vec::len)
            || n > MAX_FILE
            || n > dwg.len()
            || dwg.len() - n > MAX_FILE
        {
            return Err(wire());
        }
        let (drawing, proof) = dwg.split_at(n);
        if out.is_some() == drawing.is_empty()
            || pdf.is_some() == proof.is_empty()
            || out.is_some() && (drawing.len() < 64 || !drawing.starts_with(b"AC10"))
            || pdf.is_some() && !proof.starts_with(b"%PDF-")
        {
            return Err(wire());
        }
        let original = source.as_ref().ok_or_else(invalid)?;
        if isolated.read_bytes(original, MAX_FILE)? != bytes {
            return err(
                "SOURCE_CHANGED",
                "Исходный DWG изменился во время проверки листов.",
            );
        }
        // Both output names are checked again after the native work, before writing either.
        isolated.preflight(&targets, true)?;
        if let Some(path) = &out {
            isolated.publish(path, drawing)?;
            result["out"] = json!(path);
        }
        if let Some(path) = &pdf {
            if let Err(e) = isolated.publish(path, proof) {
                if let Some(dwg_path) = &out {
                    return Ok(
                        json!({"error":{"code":"PDF_WRITE","message":"DWG сохранён. Не удалось записать PDF."},
                        "out":dwg_path, "committed":true, "verified":true}),
                    );
                }
                return Err(e);
            }
            result["pdf"] = json!(path);
        }
        result["committed"] = json!(!targets.is_empty());
    }
    if q["action"] == "edit" {
        if result["verified"] != true
            || result["changes"].as_array().map(Vec::len)
                != q["operations"].as_array().map(Vec::len)
            || out.is_some() != (dwg.len() >= 64 && dwg.starts_with(b"AC10"))
        {
            return Err(wire());
        }
        if let Some(ref path) = out {
            if isolated.read_bytes(source.as_ref().unwrap(), MAX_FILE)? != bytes {
                return err(
                    "SOURCE_CHANGED",
                    "Исходный DWG изменился в процессе правки. Снова выполните scan.",
                );
            }
            isolated.publish(path, &dwg)?;
            result["out"] = json!(path);
        }
        result["committed"] = json!(out.is_some());
    }
    Ok(result)
}

fn sheets_command(bin: &std::path::Path) -> Result<Command> {
    let missing = || {
        Error::new(
            "SHEETS_RUNTIME",
            "Требуются Python с pywin32, pypdf для печати и адаптеры AutoCAD. Задайте CADBEREIT_PYTHON полным путём к python.exe.",
        )
    };
    let dir = bin.join("autocad");
    let host = std::env::var_os("CADBEREIT_PYTHON")
        .map(PathBuf::from)
        .or_else(|| {
            std::fs::read_to_string(dir.join("python.path"))
                .ok()
                .map(|s| PathBuf::from(s.trim()))
        })
        .ok_or_else(missing)?;
    if !host.is_absolute()
        || !host.is_file()
        || !host
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("python.exe"))
    {
        return Err(missing());
    }
    // Resolve only the installed helper, never a project path or the working directory.
    let helper = if dir.join("paper.py").is_file() {
        dir
    } else {
        bin.parent()
            .filter(|p| bin.ends_with("windows-x64") && p.ends_with("bin"))
            .and_then(|p| p.parent())
            .ok_or_else(missing)?
            .join("adapters/autocad")
    };
    for file in ["paper.py", "spds.py", "check_frames.py"] {
        if !helper.join(file).is_file() {
            return Err(missing());
        }
    }
    let mut cmd = Command::new(host);
    cmd.args(["-I", "-B", "-X", "utf8"])
        .arg(helper.join("paper.py"))
        .current_dir(helper);
    Ok(cmd)
}

fn invoke(q: &Value, raw: &[u8]) -> Result<(Value, Vec<u8>)> {
    if !cfg!(windows) {
        return Err(unavailable());
    }
    let exe = std::env::current_exe().map_err(|_| unavailable())?;
    let bin = exe.parent().ok_or_else(unavailable)?;
    let sheets = q["action"] == "sheets";
    let mut command = if sheets {
        sheets_command(bin)?
    } else {
        let dir = bin.join("autocad");
        let host = PathBuf::from(
            std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into()),
        )
        .join("dotnet/dotnet.exe");
        let dll = dir.join("CADBereitAcad.dll");
        if !host.is_absolute()
            || !host.is_file()
            || !dll.is_file()
            || !dir.join("CADBereitAcad.runtimeconfig.json").is_file()
        {
            return Err(unavailable());
        }
        let mut cmd = Command::new(host);
        cmd.arg(dll).current_dir(dir);
        cmd
    };
    let body = serde_json::to_vec(q).map_err(|_| invalid())?;
    if body.len() > MAX_REQUEST {
        return err("LIMIT", "Запрос больше 1 МиБ");
    }
    let max_output = if sheets { 2 * MAX_FILE } else { MAX_FILE };
    command
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_NOLOGO", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn().map_err(|_| unavailable())?;
    let mut input = child.stdin.take().unwrap();
    let mut output = child.stdout.take().unwrap();
    thread::scope(|scope| {
        let send = scope.spawn(move || -> std::io::Result<()> {
            input.write_all(&(body.len() as u32).to_le_bytes())?;
            input.write_all(&body)?;
            input.write_all(&(raw.len() as u32).to_le_bytes())?;
            input.write_all(raw)
        });
        let recv = scope.spawn(move || -> Result<(Value, Vec<u8>)> {
            let mut size = [0; 4];
            output.read_exact(&mut size).map_err(|_| wire())?;
            let len = u32::from_le_bytes(size) as usize;
            if !(2..=MAX_RESPONSE).contains(&len) {
                return Err(wire());
            }
            let mut json = vec![0; len];
            output.read_exact(&mut json).map_err(|_| wire())?;
            let data = serde_json::from_slice(&json).map_err(|_| wire())?;
            let mut file = vec![];
            output
                .take(max_output as u64 + 1)
                .read_to_end(&mut file)
                .map_err(|_| wire())?;
            if file.len() > max_output {
                return Err(wire());
            }
            Ok((data, file))
        });
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    if !status.success() {
                        return Err(wire());
                    }
                    break;
                }
                Ok(None)
                    if start.elapsed() < Duration::from_secs(if sheets { 110 } else { 90 }) =>
                {
                    thread::sleep(Duration::from_millis(12))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return err(
                        "AUTOCAD_TIMEOUT",
                        "Время ожидания AutoCAD истекло. Проверьте состояние приложения.",
                    );
                }
            }
        }
        send.join().map_err(|_| wire())?.map_err(|_| wire())?;
        recv.join().map_err(|_| wire())?
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sheet_requests_preserve_paths_and_book_contract() {
        let q = json!({"action":"sheets","drawing":"in.dwg","out":"b.dwg","pdf":"b.pdf","book":{"mode":"update",
            "pages":[{"layout":"Первый","fields":{"TITLE":"Этаж"}}],"number_from":3,"digits":2,"total":3}});
        assert!(validate(&q).is_ok());
        let mut bad = q.clone();
        bad["book"]["pages"][0]["fields"]["CODE"] = json!("%<field>%");
        assert!(validate(&bad).is_err());
        for (k, v) in [
            ("dry_run", json!(true)),
            ("pdf", json!("result.scr")),
            ("core", json!("app.exe")),
        ] {
            let mut r = q.clone();
            r[k] = v;
            assert!(validate(&r).is_err());
        }
        for (k, v) in [
            ("mode", json!("check")),
            ("total", json!(2)),
            ("size", json!("A1")),
            ("digits", json!(7)),
            ("pages", json!([{"layout":"Тест"},{"layout":"тест"}])),
            ("pages", json!([{"layout":"Model"}])),
        ] {
            let mut r = q.clone();
            r["book"][k] = v;
            assert!(validate(&r).is_err());
        }
        assert!(
            validate(&json!({"action":"sheets","drawing":"b.dwg",
          "book":{"mode":"check","pages":[{"layout":"Лист 1"}]}}))
            .is_ok()
        );
    }
    #[test]
    fn rejects_ambiguous_or_unsafe_calls_before_contacting_autocad() {
        let token = "A".repeat(64);
        for bad in [
            json!({"action":"status","command":"X"}),
            json!({"action":"scan","drawing":"test.dwg","document":token}),
            json!({"action":"scan","drawing":"test.dwg","limit":101}),
            json!({"action":"edit","drawing":"test.dwg","operations":[{}],"dry_run":true,"out":"a.dwg"}),
            json!({"action":"edit","drawing":"test.dwg","operations":[{}],"out":"a.exe"}),
            json!({"action":"view","document":token,"zoom":"window","window":[0,1,1,1]}),
            json!({"action":"view","document":token,"zoom":"extents","window":[0,0,1,1]}),
        ] {
            assert!(validate(&bad).is_err(), "{bad}")
        }
        assert!(
            validate(&json!({"action":"view","document":token,"zoom":"window","window":[0,0,1,1]}))
                .is_ok()
        );
    }
}
