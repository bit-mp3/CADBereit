mod autocad;
mod batch;
mod cad;
mod dwg;
mod dwg_tools;
mod fs;
mod mcp;
mod quality;
mod revision;
mod session;
mod setup;
mod tgv;
mod trace;
use cadbereit_engine::{Error, Result, err};
use serde_json::{Value, json};
use session::{Args, Session, spec};
use std::sync::Arc;

fn command_name() -> &'static str {
    "cadbereit"
}

const AUTOCAD_USAGE: &str = "cadbereit autocad help
cadbereit autocad status
cadbereit autocad scan {FILE.dwg | --document TOKEN} [--layout NAME] [--layer NAME] [--type INSERT] [--block NAME] [--handle HEX] [--text STR] [--offset N] [--limit N]
cadbereit autocad edit FILE.dwg --patch actions.json {--out NEW.dwg | --dry-run} [--source-sha256 HEX]
cadbereit autocad sheets FILE.dwg --manifest book.json [--out NEW.dwg] [--pdf NEW.pdf] [--dry-run] [--source-sha256 HEX]
cadbereit autocad open FILE.dwg [--source-sha256 HEX]
cadbereit autocad view --document TOKEN [--layout NAME] [--zoom extents | --window x1,y1,x2,y2] [--regen]
cadbereit autocad --request request.json";

fn autocad_args(mut args: impl Iterator<Item = String>) -> Result<Value> {
    let usage = || Error::new("ARGUMENT", AUTOCAD_USAGE);
    let action = args.next().ok_or_else(usage)?;
    if action == "--request" {
        let path = args.next().ok_or_else(usage)?;
        return if args.next().is_none() {
            Ok(json!({"request":path}))
        } else {
            Err(usage())
        };
    }
    let allowed = match action.as_str() {
        "status" | "help" => "",
        "scan" => "drawing document layout layer type block handle text offset limit",
        "edit" => "drawing patch out dry_run source_sha256",
        "sheets" => "drawing manifest out pdf dry_run source_sha256",
        "open" => "drawing source_sha256",
        "view" => "document layout zoom window regen",
        _ => return Err(usage()),
    };
    let mut request = json!({"action":action});
    while let Some(flag) = args.next() {
        let key = if let Some(opt) = flag.strip_prefix("--") {
            opt.replace('-', "_")
        } else if !flag.starts_with('-') {
            "drawing".to_owned()
        } else {
            return Err(usage());
        };
        if !allowed.split_whitespace().any(|k| k == key)
            || request.get(&key).is_some()
            || flag == "--drawing"
        {
            return err(
                "ARGUMENT",
                format!(
                    "{} {flag}",
                    tr(
                        "Недопустимый или повторный аргумент",
                        "Invalid or duplicate option"
                    )
                ),
            );
        }
        let mut next = || {
            args.next()
                .filter(|v| !v.starts_with("--") && !v.is_empty())
                .ok_or_else(usage)
        };
        let value = match key.as_str() {
            "drawing" => json!(flag),
            "regen" | "dry_run" => json!(true),
            "offset" | "limit" => {
                let n = next()?.parse::<u64>().map_err(|_| usage())?;
                if key == "limit" && !(1..=100).contains(&n) {
                    return err(
                        "ARGUMENT",
                        tr("--limit от 1 до 100", "--limit must be between 1 and 100"),
                    );
                }
                json!(n)
            }
            "window" => {
                let coords = next()?;
                let coords = serde_json::from_str::<[f64; 4]>(&format!("[{coords}]"))
                    .map_err(|_| usage())?;
                json!(coords)
            }
            _ => json!(next()?),
        };
        request[key] = value;
    }
    let has = |k: &str| request.get(k).is_some();
    match action.as_str() {
        "scan" if has("drawing") == has("document") => return Err(usage()),
        "sheets" if !has("drawing") || !has("manifest") => return Err(usage()),
        "open" if !has("drawing") => return Err(usage()),
        "edit" if !has("drawing") || !has("patch") || has("out") == has("dry_run") => {
            return Err(usage());
        }
        "view" => {
            if !has("document") || !(has("layout") || has("regen") || has("zoom") || has("window"))
            {
                return Err(usage());
            }
            if has("window") {
                if has("zoom") && request["zoom"] != "window" {
                    return Err(usage());
                }
                request["zoom"] = json!("window");
            } else if has("zoom") && request["zoom"] != "extents" {
                return Err(usage());
            }
        }
        _ => (),
    }
    Ok(request)
}

static ENGLISH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

pub fn english() -> bool {
    ENGLISH.get().copied().unwrap_or(false)
}

fn tr<'a>(ru: &'a str, en: &'a str) -> &'a str {
    if english() { en } else { ru }
}

// Keep arguments such as drawing text and paths literal. Only consume a global
// option at the start, immediately after the command or at the very end.
fn language(args: &mut Vec<String>, fallback: Option<&str>) -> Result<bool> {
    let bad = || {
        Error::new(
            "LANGUAGE",
            "Use --lang ru or --lang en. Укажите --lang ru или --lang en.",
        )
    };
    let mut selected = None;
    let mut pos_list = vec![0, 1, args.len().saturating_sub(2)];
    pos_list.sort_unstable();
    pos_list.dedup();
    for pos in pos_list.into_iter().rev() {
        if args.get(pos).is_some_and(|s| s == "--lang") {
            if selected.is_some() || pos + 1 >= args.len() {
                return Err(bad());
            }
            args.remove(pos);
            selected = Some(args.remove(pos));
        }
    }
    let raw = selected.as_deref().or(fallback).unwrap_or("ru");
    let value = raw.split(['-', '_']).next().unwrap_or_default();
    if value.eq_ignore_ascii_case("en") {
        Ok(true)
    } else if value.eq_ignore_ascii_case("ru") {
        Ok(false)
    } else {
        Err(bad())
    }
}

fn run() -> Result<bool> {
    let mut raw = std::env::args().skip(1).collect::<Vec<_>>();
    let lang = language(&mut raw, std::env::var("CADBEREIT_LANG").ok().as_deref())?;
    let _ = ENGLISH.set(lang);
    let mut args = raw.into_iter();
    let mut against = None;
    let cmd = args.next().unwrap_or_else(|| "--help".into());
    if matches!(cmd.as_str(), "--help" | "-h" | "help") {
        println!(
            "CADBereit {}\n{}\ncadbereit setup --workspace NEW_DIR [--auto-dwg | --dwg] [--autocad] [--cad] [--quality] [--brief]\ncadbereit doctor [--auto-dwg | --dwg] [--brief]\ncadbereit issue FILE --dir DIR [--auto-dwg | --dwg] [--brief] [--fill job.code=ID] [--patch changes.ap]\ncadbereit templates [--id NUMBER]\ncadbereit library FILE|builtin [--query NAME] [--offset N] [--out PAGE.png] [--dwg]\ncadbereit spec [--topic sections]\ncadbereit eval FILE [--set W=7200] [--patch changes.ap] [--strict] [--style FILE] [--out PATH]...\ncadbereit inspect DRAWING.dxf|DRAWING.dwg [--dwg] [--query layers|entities()|geometry()|inventory()|audit]\ncadbereit scene DRAWING.dxf|DRAWING.dwg [--dwg] [--against PREVIOUS]\ncadbereit revise SOURCE.dxf --patch edits.json {{--out NEW.dxf | --dry-run}} [--source-sha256 HEX]\ncadbereit revise SOURCE.dwg --autocad --trusted --source-sha256 HEX --patch edits.json {{--out NEW.dwg | --dry-run}}\ncadbereit spec --topic reference\ncadbereit inspect FILE [--id ID] [--view ID] [--query area] [--json]\ncadbereit lint FILE --json\ncadbereit check-tgv FILE.dxf|FILE.dwg [--source-sha256 HEX]\ncadbereit export FILE [--view ID] [--crop x0,y0,x1,y1] [--pixels N] --out PATH\ncadbereit mcp --root DIR [--auto-dwg | --dwg] [--autocad] [--cad | --cad-full] [--cad-com] [--nanocad] [--quality]\ncadbereit norms --query TEXT\n{}\n{}\n{AUTOCAD_USAGE}",
            env!("CARGO_PKG_VERSION"),
            tr(
                "Чертежи и листы из параметрической модели. Выберите язык через cadbereit --lang ru|en КОМАНДА или CADBEREIT_LANG.",
                "Draft and publish drawings from a parametric model. Choose a language with cadbereit --lang ru|en COMMAND or CADBEREIT_LANG."
            ),
            cad::USAGE,
            cad::NANO_USAGE
        );
        return Ok(true);
    }
    if cmd == "--version" {
        println!("{} {}", command_name(), env!("CARGO_PKG_VERSION"));
        return Ok(true);
    }
    if cmd == "nanocad" {
        return cad::nano_cli(args);
    }
    if cmd == "check-tgv" {
        return tgv::cli(args);
    }
    if cmd == "norms" {
        let fields = args.collect::<Vec<_>>();
        if fields.len() != 2 || fields[0] != "--query" {
            return err("ARGUMENT", "cadbereit norms --query TEXT");
        }
        println!("{}", cad::norms(&fields[1])?);
        return Ok(true);
    }
    if cmd == "cad" {
        return cad::batch(args);
    }
    if cmd == "autocad" {
        let mut args = args.peekable();
        if matches!(args.peek().map(String::as_str), Some("--help" | "-h")) {
            println!("{AUTOCAD_USAGE}");
            return Ok(true);
        }
        let result = autocad::call(&fs::Root::open(".")?, autocad_args(args)?)?;
        println!("{}", serde_json::to_string_pretty(&result).unwrap());
        return Ok(result.get("error").is_none());
    }
    let mut a = Args::default();
    let mut style = None;
    let mut src = None;
    let mut sets = vec![];
    let mut patch = None;
    let mut revision_hash = None;
    let mut trusted = false;
    let mut fills =
        std::collections::BTreeMap::<String, std::collections::BTreeMap<String, String>>::new();
    let mut enable_dwg = false;
    let mut auto_dwg = false;
    let mut enable_autocad = false;
    let mut cad_mode = None;
    let mut cad_com = false;
    let mut quality = false;
    let mut nano = false;
    let mut workspace = None;
    let mut brief = false;
    let mut root = ".".to_string();
    while let Some(k) = args.next() {
        let mut val = || {
            args.next().ok_or_else(|| {
                Error::new(
                    "ARGUMENT",
                    format!("{} {k}", tr("Нет значения", "Missing value for")),
                )
            })
        };
        match k.as_str() {
            "--autocad" if matches!(cmd.as_str(), "mcp" | "setup" | "revise") => {
                enable_autocad = true
            }
            "--trusted" if cmd == "revise" && !trusted => trusted = true,
            "--source-sha256" if cmd == "revise" && revision_hash.is_none() => {
                revision_hash = Some(val()?)
            }
            "--cad" if cmd == "setup" && cad_mode.is_none() => cad_mode = Some(false),
            "--cad" | "--cad-full" if cmd == "mcp" && cad_mode.is_none() => {
                cad_mode = Some(k == "--cad-full")
            }
            "--nanocad" if cmd == "mcp" => nano = true,
            "--cad-com" if cmd == "mcp" && !cad_com => cad_com = true,
            "--quality" if matches!(cmd.as_str(), "mcp" | "setup") => quality = true,
            "--cad" | "--cad-full" | "--cad-com" => {
                return err(
                    "ARGUMENT",
                    tr(
                        "Проверьте параметры mcp --cad или --cad-full",
                        "Check mcp --cad or --cad-full options",
                    ),
                );
            }
            "--dwg" => enable_dwg = true,
            "--auto-dwg" => auto_dwg = true,
            "--brief" if matches!(cmd.as_str(), "setup" | "issue" | "doctor") => brief = true,
            "--workspace" if cmd == "setup" => workspace = Some(val()?),
            "--dir" => a.bundle = Some(val()?),
            "--root" => root = val()?,
            "--out" => a.out.push(val()?),
            "--id" => a.id = Some(val()?),
            "--topic" => a.topic = Some(val()?),
            "--query" => a.query = Some(val()?),
            "--offset" => {
                a.offset = Some(val()?.parse().map_err(|_| {
                    Error::new(
                        "ARGUMENT",
                        tr(
                            "Укажите целое смещение от нуля",
                            "Provide a non-negative integer offset",
                        ),
                    )
                })?)
            }
            "--view" => a.view = Some(val()?),
            "--against" if cmd == "scene" && against.is_none() => against = Some(val()?),
            "--patch" if matches!(cmd.as_str(), "eval" | "issue" | "revise") && patch.is_none() => {
                patch = Some(val()?)
            }
            "--set" => sets.push(format!("set {}", val()?)),
            "--fill" if matches!(cmd.as_str(), "eval" | "issue") => {
                let text = val()?;
                let invalid = || {
                    Error::new(
                        "ARGUMENT",
                        tr(
                            "Ожидается --fill job.code=УЧ-01",
                            "Expected --fill job.code=DEMO-01",
                        ),
                    )
                };
                let (left, value) = text.split_once('=').ok_or_else(invalid)?;
                let (id, field) = left.split_once('.').ok_or_else(invalid)?;
                if id.is_empty()
                    || field.is_empty()
                    || !field.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                {
                    return Err(invalid());
                }
                let literal = if matches!(
                    field,
                    "form" | "first" | "next" | "total_first" | "bottom" | "caption"
                ) {
                    value.parse::<u8>().map_err(|_| invalid())?.to_string()
                } else {
                    json!(value).to_string()
                };
                if fills
                    .entry(id.into())
                    .or_default()
                    .insert(field.into(), literal)
                    .is_some()
                {
                    return err("DUPLICATE_EDIT", left);
                }
            }
            "--strict" => a.strict = Some(true),
            "--dry-run" => a.dry_run = true,
            "--style" => style = Some(val()?),
            "--json" => (),
            "--crop" => {
                a.crop = Some(serde_json::from_str(&format!("[{}]", val()?)).map_err(|_| {
                    Error::new(
                        "ARGUMENT",
                        tr(
                            "Ожидается --crop x0,y0,x1,y1",
                            "Expected --crop x0,y0,x1,y1",
                        ),
                    )
                })?)
            }
            "--pixels" => {
                a.pixels = Some(val()?.parse().map_err(|_| {
                    Error::new(
                        "ARGUMENT",
                        tr("Нужен целый размер", "An integer size is required"),
                    )
                })?)
            }
            _ if !k.starts_with('-') && src.is_none() => src = Some(k),
            _ => return err("ARGUMENT", k),
        }
    }
    for (key, fields) in fills {
        let change = fields
            .into_iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(",");
        sets.push(format!("fill({},{change})", json!(key)));
    }
    if cmd == "templates" {
        let t = if let Some(id) = a.id {
            cadbereit_engine::templates::form(
                cadbereit_engine::templates::BUILTIN,
                id.parse().map_err(|_| {
                    Error::new(
                        "STAMP_FORM",
                        tr("Укажите номер формы", "Provide a form number"),
                    )
                })?,
            )?
        } else {
            cadbereit_engine::templates::built_in()
        };
        println!("{}", serde_json::to_string_pretty(&t).unwrap());
        return Ok(true);
    }
    if auto_dwg && enable_dwg {
        return err(
            "ARGUMENT",
            tr(
                "Выберите --dwg или --auto-dwg",
                "Choose --dwg or --auto-dwg",
            ),
        );
    }
    let adapter = if auto_dwg {
        dwg::Adapter::probe().ok()
    } else if enable_dwg {
        Some(if matches!(cmd.as_str(), "setup" | "doctor" | "spec") {
            dwg::Adapter::probe()?
        } else {
            dwg::Adapter::locate()?
        })
    } else {
        None
    };
    if cmd == "setup" || cmd == "doctor" {
        if src.is_some() || !a.out.is_empty() || a.bundle.is_some() || root != "." {
            return err(
                "ARGUMENT",
                tr(
                    "Используйте setup --workspace DIR либо doctor",
                    "Use setup --workspace DIR or doctor",
                ),
            );
        }
        let info = if cmd == "setup" {
            setup::install(
                workspace.as_deref().unwrap_or("Workspace"),
                auto_dwg,
                adapter.as_ref(),
                enable_autocad,
                cad_mode.is_some(),
                quality,
            )?
        } else {
            setup::doctor(adapter.as_ref())?
        };
        if brief {
            println!(
                "\nCADBereit {}   |   {}   |   {} {}\n",
                env!("CARGO_PKG_VERSION"),
                if info["dwg"] == true {
                    "DWG, DXF, PDF"
                } else {
                    "DXF, PDF"
                },
                info["blocks"],
                tr("блоков", "blocks")
            );
            println!(
                "{}",
                tr(
                    "Самопроверка пройдена. При ширине 7200 мм площадь кабинета равна 28,8 м².",
                    "Self-test passed. A 7200 mm wide office has a floor area of 28.8 m²."
                )
            );
            if cmd == "setup" {
                println!(
                    "{}\n{}\n",
                    tr(
                        "Откройте в агенте папку",
                        "Open this folder in your AI client"
                    ),
                    info["workspace"].as_str().unwrap_or("")
                );
                println!(
                    "{}",
                    tr(
                        "Пример запроса\n«Через CADBereit открой examples/room.ap, задай W=7200, проверь площадь и выпусти комплект в issue/demo01».\n",
                        "Try this prompt\nOpen examples/room-en.ap in CADBereit with styles/en-arch.json, set W=7200, check the area and export a drawing package to issue/demo01.\n"
                    )
                );
                if let Some(paths) = info["custom_or_missing_configs"]
                    .as_array()
                    .filter(|v| !v.is_empty())
                {
                    println!(
                        "{}",
                        tr(
                            "Эти настройки изменены или отсутствуют. Проверьте их перед подключением.",
                            "These settings are missing or modified. Review them before connecting."
                        )
                    );
                    for p in paths {
                        println!("  {}", p.as_str().unwrap_or(""))
                    }
                }
            }
            if info["dwg"] != true {
                println!(
                    "{}",
                    tr(
                        "Сейчас доступен DXF. Для DWG нужен адаптер и .NET 8 x64.",
                        "DXF is available. DWG requires the adapter and .NET 8 x64."
                    )
                );
            }
        } else {
            println!("{}", serde_json::to_string_pretty(&info).unwrap());
        }
        return Ok(true);
    }
    if cmd == "spec" && a.topic.as_deref() == Some("environment") {
        println!("{}", setup::environment(adapter.is_some()));
        return Ok(true);
    }
    if cmd == "spec" {
        println!("{}", spec(a.topic.as_deref().unwrap_or(""))?);
        return Ok(true);
    }
    let mut s = Session::new(&root)?;
    s.dwg = adapter;
    if cmd == "mcp" {
        if cad_com && cad_mode.is_none() {
            return err(
                "ARGUMENT",
                tr(
                    "Для --cad-com укажите --cad или --cad-full",
                    "--cad-com requires --cad or --cad-full",
                ),
            );
        }
        let engine = cad_mode
            .map(|full| cad::Connection::new(&root, full, cad_com))
            .transpose()?;
        mcp::serve(
            &mut s,
            enable_autocad,
            engine,
            nano.then_some(root),
            quality,
        )
        .map_err(|e| Error::new("MCP_IO", e.to_string()))?;
        return Ok(true);
    }
    let Some(src) = src else {
        return err(
            "ARGUMENT",
            tr(
                "Укажите путь к .ap или .aproj",
                "Provide a path to an .ap or .aproj file",
            ),
        );
    };
    if cmd == "revise" {
        if a.out.len() > 1
            || !sets.is_empty()
            || style.is_some()
            || a.bundle.is_some()
            || a.query.is_some()
            || a.id.is_some()
            || a.view.is_some()
            || a.topic.is_some()
            || a.crop.is_some()
            || a.pixels.is_some()
            || a.offset.is_some()
        {
            return err(
                "ARGUMENT",
                "cadbereit revise SOURCE --patch edits.json {--out NEW | --dry-run}",
            );
        }
        let patch = patch.ok_or_else(|| Error::new("ARGUMENT", "Expected --patch edits.json"))?;
        let request = revision::Request {
            drawing: src,
            operations: vec![],
            out: a.out.pop(),
            source_sha256: revision_hash,
            dry_run: a.dry_run,
            trusted,
        };
        println!(
            "{}",
            revision::cli(&s.root, request, &patch, enable_autocad)?
        );
        return Ok(true);
    }
    if cmd == "scene" {
        if style.is_some()
            || !sets.is_empty()
            || patch.is_some()
            || !a.out.is_empty()
            || a.bundle.is_some()
            || a.query.is_some()
            || a.view.is_some()
            || a.id.is_some()
        {
            return err(
                "ARGUMENT",
                "cadbereit scene DRAWING.dxf|DRAWING.dwg [--dwg]",
            );
        }
        let _budget = cadbereit_engine::budget::Guard::request();
        let mut hashes = std::collections::BTreeMap::new();
        let raw = s.read_inspection(&src, &mut hashes)?;
        let mut scene = cadbereit_engine::selection::reference::drawing_scene(&raw)?;
        if fs::extension(&src) == "dwg" {
            revision::native_layers(&mut scene);
            scene["additions"] =
                json!({"model":true,"text":true,"dimension":true,"custom_dimension_height":true});
        }
        if let Some(base) = against {
            let other = s.read_inspection(&base, &mut hashes)?;
            scene["comparison"] =
                cadbereit_engine::selection::reference::change_index(&other, &raw)?;
        }
        if let Some(hash) = hashes.get(&src) {
            scene["source_sha256"] = json!(hash);
        }
        println!("{scene}");
        return Ok(true);
    }
    if let Some(path) = patch {
        if fs::extension(&path) != "ap" {
            return err(
                "SOURCE_FORMAT",
                tr("Для --patch нужен файл .ap", "--patch requires an .ap file"),
            );
        }
        let code = s.root.read(&path, 256 * 1024)?;
        if code.trim().is_empty() {
            return err(
                "ARGUMENT",
                tr("Файл правок пуст", "The patch file is empty"),
            );
        }
        sets.push(code);
    }
    if cmd == "inspect"
        && (matches!(fs::extension(&src).as_str(), "dxf" | "dwg")
            || fs::extension(&src) == "json"
                && a.query
                    .as_deref()
                    .is_some_and(cadbereit_engine::selection::reference::accepts))
    {
        if style.is_some() || !sets.is_empty() || !a.out.is_empty() || a.bundle.is_some() {
            return err(
                "ARGUMENT",
                tr(
                    "Исследование DXF и DWG работает только для чтения",
                    "DXF and DWG inspection is read-only",
                ),
            );
        }
        a.drawing = Some(src);
        let (v, _) = s.run("inspect", a, false);
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
        return Ok(v.get("error").is_none());
    }
    if cmd == "library" {
        a.library = Some(src);
        let (v, _) = s.run("inspect", a, false);
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
        return Ok(v.get("error").is_none());
    }
    if a.offset.is_some() {
        return err(
            "ARGUMENT",
            tr(
                "--offset только для library",
                "--offset is only supported by library",
            ),
        );
    }
    if cmd == "eval" && sets.is_empty() && fs::extension(&src) == "ap" {
        if a.bundle.is_some() {
            return err(
                "ARGUMENT",
                tr(
                    "Используйте issue FILE --dir DIR",
                    "Use issue FILE --dir DIR",
                ),
            );
        }
        a.source = Some(src);
        a.style = style;
        let (v, _) = s.run("eval", a, false);
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
        return Ok(v.get("error").is_none());
    }
    let profile = style
        .map(|p| -> Result<_> {
            serde_json::from_str(&s.root.read(&p, 65536)?)
                .map_err(|e| Error::new("STYLE", e.to_string()))
        })
        .transpose()?;
    let _budget = cadbereit_engine::budget::Guard::request();
    let (p, rev) = s.load(&src, profile, a.strict)?;
    if (cmd == "issue") != a.bundle.is_some() {
        return err(
            "ARGUMENT",
            tr(
                "Используйте issue FILE --dir DIR",
                "Use issue FILE --dir DIR",
            ),
        );
    }
    if cmd != "eval" && cmd != "issue" && !sets.is_empty() {
        return err(
            "ARGUMENT",
            tr("Для --set используйте eval", "Use eval for --set"),
        );
    }
    let tool = match cmd.as_str() {
        "eval" | "issue" | "export" | "inspect" | "lint" => {
            s.current = Arc::new(p);
            s.rev = rev;
            if cmd == "issue" && !sets.is_empty() {
                s.current = Arc::new(s.patch(&sets.join("\n"), None, true)?);
                s.rev += 1;
                "export"
            } else if !sets.is_empty() {
                a.code = Some(sets.join("\n"));
                "eval"
            } else if cmd == "inspect" || cmd == "lint" {
                a.lint = cmd == "lint";
                "inspect"
            } else if cmd == "eval" && a.out.is_empty() {
                "inspect"
            } else {
                a.paths = std::mem::take(&mut a.out);
                "export"
            }
        }
        _ => return err("ARGUMENT", tr("Неизвестная подкоманда", "Unknown command")),
    };
    let (v, _) = s.run(tool, a, false);
    if brief && v.get("error").is_none() {
        println!("\n{}", tr("Готовый комплект", "Drawing package created"));
        for file in v["files"].as_array().unwrap() {
            println!("  {}", file["path"].as_str().unwrap_or(""))
        }
        println!(
            "{}",
            tr(
                "Для просмотра откройте sheets.pdf. Для продолжения работы используйте model.aproj.",
                "Open sheets.pdf to review the sheets. Resume editing with model.aproj."
            )
        );
    } else {
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
    }
    Ok(v.get("error").is_none() && (cmd != "lint" || v["valid"] == true))
}
fn main() {
    let result = std::thread::Builder::new()
        .name(command_name().into())
        .stack_size(16 * 1024 * 1024)
        .spawn(run)
        .expect("thread")
        .join()
        .expect("engine");
    match result {
        Ok(true) => (),
        Ok(false) => std::process::exit(1),
        Err(e) => {
            eprintln!("{}", json!({"error":e,"committed":false}));
            std::process::exit(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Value> {
        autocad_args(line.split_whitespace().map(str::to_string))
    }

    #[test]
    fn explicit_language_wins_and_preserves_input() {
        let mut args = vec![
            "--lang".into(),
            "en".into(),
            "inspect".into(),
            "План.ap".into(),
        ];
        assert!(language(&mut args, Some("ru")).unwrap());
        assert_eq!(args, ["inspect", "План.ap"]);
        assert!(!language(&mut vec![], None).unwrap());
        assert!(language(&mut vec![], Some("en-US")).unwrap());
        for command in ["--lang de", "--lang", "--lang ru --lang en"] {
            let mut args = command.split_whitespace().map(str::to_string).collect();
            assert!(language(&mut args, None).is_err());
        }
    }

    #[test]
    fn autocad_cli_maps_to_native_requests() {
        assert_eq!(
            parse("--request change.json").unwrap(),
            json!({"request":"change.json"})
        );
        assert_eq!(
            parse("scan план.dwg --limit 25 --offset 3 --type INSERT --layout Model").unwrap(),
            json!({"action":"scan","drawing":"план.dwg","limit":25,"offset":3,"type":"INSERT","layout":"Model"})
        );
        assert_eq!(
            parse("edit base.dwg --patch actions.json --dry-run").unwrap(),
            json!({"action":"edit","drawing":"base.dwg","patch":"actions.json","dry_run":true})
        );
        assert_eq!(
            parse("view --document abc --window -5,0,10,20 --regen").unwrap(),
            json!({"action":"view","document":"abc","zoom":"window","window":[-5.,0.,10.,20.],"regen":true})
        );
    }

    #[test]
    fn autocad_cli_rejects_mixed_or_ambiguous_intent() {
        for line in [
            "status --out report",
            "scan base.dwg --document token",
            "scan --document token --limit 101",
            "edit base.dwg --patch x.json",
            "edit base.dwg --patch x.json --dry-run --out y.dwg",
            "edit base.dwg --patch x.json --out y.dwg --out z.dwg",
            "view --regen",
            "view --document id --window 1,2,3",
            "view --document id --window 0,1,2,3 --zoom extents",
            "open base.dwg --patch x.json",
            "--request x.json --out z.dwg",
        ] {
            assert!(parse(line).is_err(), "{line}");
        }
    }
}
