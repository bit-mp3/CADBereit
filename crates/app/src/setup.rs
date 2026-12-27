//! Generate a new project with local, absolute stdio configurations.
//! No changes in the user's home, trust store, or an existing project.
use crate::{dwg::Adapter, fs::Root};
use cadbereit_engine::{Error, Result, catalog, err, project::Project};
use serde_json::{Value, json};
use std::{collections::BTreeMap, env, fs, path::Path};

pub fn guide() -> &'static str {
    crate::tr(
        include_str!("../../../agents/skills/cadbereit/SKILL.md"),
        include_str!("../../../agents/skills/cadbereit/SKILL.en.md"),
    )
}
pub const ROOM: &str = include_str!("../../../examples/room.ap");
pub const ALBUM: &str = include_str!("../../../agents/share/album.ap");
pub const CONTINUATION: &str = include_str!("../../../agents/share/continuation.ap");
const MARKER: &str = ".cadbereit-project.json";
const WORKSHOP: &[u8] = include_bytes!("../../../agents/share/workshop.ap");
const BRIEF: &[u8] = include_bytes!("../../../agents/share/workshop-brief.md");

pub fn environment(dwg: bool) -> Value {
    let mut formats = vec!["ap", "aproj", "dxf", "png", "pdf", "svg", "json", "md"];
    if dwg {
        formats.push("dwg");
    }
    json!({"version":env!("CARGO_PKG_VERSION"),"dwg":dwg,"catalog":catalog::LABEL,
        "blocks":catalog::all().len(),"templates": "inspect(query=templates)", "root":"relative","formats":formats})
}
pub fn doctor(adapter: Option<&Adapter>) -> Result<Value> {
    let _budget = cadbereit_engine::budget::Guard::request();
    let demo = Project::empty().eval(ROOM)?.eval("set W=7200")?;
    let measurement = demo.inspect(Some("room1"), None, Some("area"), false)?;
    let dxf = demo.bytes(1, "dxf", Default::default())?;
    let pdf = demo.bytes(1, "pdf", Default::default())?;
    if measurement["area"] != json!(28.8)
        || !dxf.windows(9).any(|s| s == b"DIMENSION")
        || !pdf.starts_with(b"%PDF-")
    {
        return err(
            "SELF_TEST",
            crate::tr(
                "Не удалось проверить план, площадь и экспорт",
                "Could not verify the plan, area and exported files",
            ),
        );
    }
    let mut info = environment(adapter.is_some());
    info["self_test"] = json!({"width_mm":7200,"area_m2":measurement["area"],
        "dxf_bytes":dxf.len(),"pdf_bytes":pdf.len(),"status":"ok"});
    Ok(info)
}
fn local(e: std::io::Error) -> Box<Error> {
    Error::new("SETUP_IO", e.to_string())
}

fn portable(path: &Path) -> Result<String> {
    let p = fs::canonicalize(path).map_err(local)?;
    let raw = p.to_str().ok_or_else(|| {
        Error::new(
            "SETUP_PATH",
            crate::tr("Нужен путь в UTF-8", "Use a UTF-8 path"),
        )
    })?;
    #[cfg(windows)]
    let value = raw.strip_prefix(r"\\?\").unwrap_or(raw).replace('\\', "/");
    #[cfg(not(windows))]
    let value = raw.to_string();
    if value.chars().any(|c| c.is_control())
        || value.contains(['$', '%', '{', '}'])
        || value.starts_with("UNC/")
        || value.starts_with("//")
    {
        return err(
            "SETUP_PATH",
            crate::tr(
                "Распакуйте в локальную папку без управляющих символов, $, %, { и }",
                "Extract to a local folder with no control characters, $, %, { or } in its path",
            ),
        );
    }
    Ok(value)
}
type Entries = BTreeMap<&'static str, Vec<u8>>;
fn formatted(value: &Value) -> Vec<u8> {
    let mut bytes = serde_json::to_vec_pretty(value).unwrap();
    bytes.push(b'\n');
    bytes
}
fn settings(
    exe: &str,
    workspace: &str,
    auto: bool,
    dwg: bool,
    autocad: bool,
    cad: bool,
    quality: bool,
) -> Entries {
    let key = crate::command_name();
    let mut args = vec!["mcp", "--root", workspace];
    if auto {
        args.push("--auto-dwg")
    } else if dwg {
        args.push("--dwg")
    }
    let mut names = vec!["inspect", "eval", "export", "tx", "revise"];
    if quality {
        args.push("--quality");
        names.extend([
            "draw",
            "check",
            "autofix",
            "preview",
            "batch",
            "verify_tgv",
            "trace_dwg",
        ]);
        if dwg {
            names.push("understand_dwg");
        }
        if autocad {
            names.push("review_dwg");
            if dwg {
                names.push("proof_dwg");
            }
        }
    }
    if autocad {
        args.push("--autocad");
        names.push("autocad");
    }
    if cad {
        args.push("--cad");
        names.extend(["search_tools", "describe_tool", "call_tool"]);
    }
    let english = crate::english();
    let profile = |mut value: Value, field: &str| {
        if english {
            value[field] = json!({"CADBEREIT_LANG":"en"});
        }
        value
    };
    let launch = profile(json!({"command":exe,"args":args}), "env");
    let portable = profile(json!({"type":"stdio","command":exe,"args":args}), "env");
    let local = profile(
        json!({"type":"local","command":exe,"args":args,"tools":names}),
        "env",
    );
    let common = json!({"mcpServers":{(key):launch}});
    let mut cmd = vec![exe];
    cmd.extend(args.iter().copied());
    let timeout = if quality && autocad {
        300
    } else if cad || autocad {
        210
    } else if quality {
        150
    } else {
        75
    };
    let opencode = profile(
        json!({"type":"local","command":cmd,"enabled":true,"timeout":timeout*1000}),
        "environment",
    );
    let mut codex = format!(
        "[mcp_servers.{key}]\ncommand = {}\nargs = {}\nstartup_timeout_sec = 45\ntool_timeout_sec = {}\n",
        json!(exe),
        json!(args),
        timeout
    );
    if english {
        codex.push_str("env = { CADBEREIT_LANG = \"en\" }\n");
    }
    let mut out = Entries::new();
    out.insert("Profiles/launch.json", formatted(&launch));
    out.insert("Profiles/claude_desktop_config.json", formatted(&common));
    out.insert(
        "Profiles/mcp-config.json",
        formatted(&json!({"mcpServers":{(key):local}})),
    );
    out.insert(
        "Profiles/vscode/mcp.json",
        formatted(&json!({"servers":{(key):portable}})),
    );
    out.insert("Profiles/codex.toml", codex.as_bytes().to_vec());
    out.insert(".codex/config.toml", codex.into_bytes());
    out.insert(
        ".mcp.json",
        formatted(&json!({"mcpServers":{(key):portable}})),
    );
    out.insert(".gemini/settings.json", formatted(&common));
    out.insert(".cursor/mcp.json", formatted(&common));
    out.insert("opencode.json", formatted(&json!({"mcp":{(key):opencode}})));
    out
}
// Only the embedded catalog can seed a fresh workspace. User imports never create files.
fn paper_examples() -> BTreeMap<String, String> {
    let builtin = cadbereit_engine::templates::built_in();
    let mut examples = BTreeMap::new();
    let (main, next) = (3, 3);
    for (paper, dims) in builtin["paper_mm"].as_object().unwrap() {
        let path = format!("templates/paper/{}.ap", paper.replace(' ', "-"));
        let orientation = if paper == "A4" {
            "portrait"
        } else {
            "landscape"
        };
        // Small formats cannot fit a title block even in landscape orientation.
        let small = dims[1].as_f64().unwrap() < 210.;
        // A5 cannot fit the full approval column on sheet one.
        let (main, next) = if paper == "A5" { (1, 2) } else { (main, next) };
        let src = if small {
            format!(
                "units(\"mm\")\nmain=sheet(\"{paper}\",orientation=\"landscape\",scale=1,views=[],form=0,caption=0)\n"
            )
        } else {
            let profile = if paper.starts_with("ANSI ") {
                ",profile=\"us\""
            } else if paper.starts_with('B') {
                ",profile=\"iso\""
            } else {
                ""
            };
            format!(
                concat!(
                    "units(\"mm\")\n",
                    "job=album(\"builtin\",first={0},next={1},start=\"01\",code=\"\"{2})\n",
                    "main=sheet(\"{3}\",orientation=\"{4}\",scale=1,views=[],title=\"\")\n",
                    "following=sheet(\"{3}\",orientation=\"{4}\",scale=1,views=[],title=\"\")\n"
                ),
                main, next, profile, paper, orientation
            )
        };
        examples.insert(path, src);
    }
    examples
}
pub fn paper_sources() -> Value {
    let usage = crate::tr(
        r#"eval(source="templates/paper/A3.ap"). На листах с основной надписью есть job, main и following. Малые размеры содержат только рамку main."#,
        r#"eval(source="templates/paper/A3.ap"). Templates with title blocks define job, main and following. Small formats contain only the main frame."#,
    );
    json!({"files":paper_examples().keys().collect::<Vec<_>>(),
        "usage":usage})
}
fn templates(entries: &mut Entries) {
    let name = crate::command_name();
    let instructions = crate::tr(
        include_str!("../../../agents/PROJECT.md"),
        include_str!("../../../agents/PROJECT.en.md"),
    )
    .replace("cadbereit", name);
    let skill_paths = [
        ".agents/skills/cadbereit/SKILL.md",
        ".claude/skills/cadbereit/SKILL.md",
        ".agents/skills/cadbereit/agents/openai.yaml",
    ];
    for file in [
        "AGENTS.md",
        "CLAUDE.md",
        "GEMINI.md",
        ".github/copilot-instructions.md",
    ] {
        entries.insert(file, instructions.as_bytes().to_vec());
    }
    for file in &skill_paths[..2] {
        entries.insert(file, guide().as_bytes().to_vec());
    }
    entries.insert(
        skill_paths[2],
        crate::tr(
            include_str!("../../../agents/skills/cadbereit/agents/openai.yaml"),
            include_str!("../../../agents/skills/cadbereit/agents/openai.en.yaml"),
        )
        .replace("cadbereit", name)
        .into_bytes(),
    );
    entries.insert(".gitignore",b"/input/\n/issue/\n/proofs/\n/Profiles/\n/.codex/\n/.cursor/\n/.gemini/\n/.vscode/\n/.mcp.json\n/.cadbereit-project.json\n/opencode.json\n".to_vec());
    entries.insert(
        "templates/forms.json",
        cadbereit_engine::templates::BUILTIN.as_bytes().to_vec(),
    );
    entries.insert("examples/album.ap", ALBUM.as_bytes().to_vec());
    entries.insert("examples/continuation.ap", CONTINUATION.as_bytes().to_vec());
    entries.insert("examples/workshop.ap", WORKSHOP.to_vec());
    entries.insert(
        "examples/wall-plan.ap",
        include_bytes!("../../../examples/wall-plan.ap").to_vec(),
    );
    entries.insert("examples/workshop-brief.md", BRIEF.to_vec());
    entries.insert(
        "styles/ru-arch.json",
        include_bytes!("../../../styles/ru-arch.json").to_vec(),
    );
    entries.insert(
        "styles/en-arch.json",
        include_bytes!("../../../styles/en-arch.json").to_vec(),
    );
    macro_rules! seed {($($file:literal),*) => { $(entries.insert(concat!("examples/",$file),include_bytes!(concat!("../../../examples/",$file)).to_vec());)* }; }
    entries.insert(
        "examples/studio.ap",
        include_bytes!("../../../agents/share/studio.ap").to_vec(),
    );
    seed!(
        "room.ap",
        "room-en.ap",
        "studio-brief.md",
        "furniture.dxf",
        "grille.ap",
        "grille.dxf",
        "two_storey.ap",
        "ventilation.ap",
        "airflow.ap",
        "services.ap",
        "survey.dxf",
        "underlay.ap"
    );
}
pub fn install(
    folder: &str,
    auto: bool,
    adapter: Option<&Adapter>,
    autocad: bool,
    cad: bool,
    quality: bool,
) -> Result<Value> {
    let mut report = doctor(adapter)?;
    let path = Path::new(folder);
    let command = portable(&env::current_exe().map_err(local)?)?;
    if folder.trim().is_empty() {
        return err(
            "SETUP_PATH",
            crate::tr("Укажите новую папку проекта", "Choose a new project folder"),
        );
    }
    if !path.try_exists().map_err(local)? {
        fs::create_dir(path).map_err(local)?
    }
    let meta = fs::symlink_metadata(path).map_err(local)?;
    if !meta.is_dir() || meta.is_symlink() {
        return err(
            "SETUP_PATH",
            crate::tr(
                "Укажите отдельную локальную папку проекта",
                "Choose a separate local project folder",
            ),
        );
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return err(
                "SETUP_PATH",
                crate::tr(
                    "Укажите папку без перенаправления",
                    "Choose a folder without redirection",
                ),
            );
        }
    }
    let workspace = portable(path)?;
    let mut root = Root::open(&workspace)?;
    let mut entries = settings(
        &command,
        &workspace,
        auto,
        adapter.is_some(),
        autocad,
        cad,
        quality,
    );
    let marker = formatted(
        &json!({"version":env!("CARGO_PKG_VERSION"),"catalog":catalog::LABEL,"server":command,"workspace":workspace,"launch":serde_json::from_slice::<Value>(&entries["Profiles/launch.json"]).unwrap()}),
    );
    let empty = fs::read_dir(path).map_err(local)?.next().is_none();
    if empty {
        templates(&mut entries);
        for dir in ["input", "issue", "proofs"] {
            fs::create_dir(path.join(dir)).map_err(local)?;
        }
        for (rel, content) in entries {
            root.publish(rel, &content)?;
        }
        for (rel, content) in paper_examples() {
            root.publish(&rel, content.as_bytes())?;
        }
        root.publish(MARKER, &marker)?;
        report["status"] = json!("created");
    } else {
        if root.read_bytes(MARKER, 32768).ok().as_ref() != Some(&marker) {
            return err(
                "WORKSPACE_EXISTS",
                crate::tr(
                    "Папка занята, перемещена или создана другой сборкой. Используйте setup --workspace Workspace2. Существующие файлы сохранены.",
                    "The folder is occupied, moved or set up with a different build or profile. Use setup --workspace Workspace2. Existing files are unchanged.",
                ),
            );
        }
        let changed: Vec<_> = entries
            .iter()
            .filter(|(p, expected)| root.read_bytes(p, 65536).ok().as_ref() != Some(expected))
            .map(|(p, _)| *p)
            .collect();
        report["status"] = json!("unchanged");
        report["custom_or_missing_configs"] = json!(changed);
    }
    report["workspace"] = json!(workspace);
    report["server"] = json!(command);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quality_settings_cover_all_clients() {
        let files = settings("app", "root", false, true, true, true, true);
        assert_eq!(files.len(), 10);
        for bytes in files.values() {
            let text = std::str::from_utf8(bytes).unwrap();
            assert!(text.contains("--quality") && text.contains("--autocad"));
        }
        let cfg: Value = serde_json::from_slice(&files["Profiles/mcp-config.json"]).unwrap();
        let tools = cfg["mcpServers"][crate::command_name()]["tools"]
            .as_array()
            .unwrap();
        assert!(tools.contains(&json!("batch")) && tools.contains(&json!("preview")));
        for name in [
            "verify_tgv",
            "trace_dwg",
            "understand_dwg",
            "review_dwg",
            "proof_dwg",
        ] {
            assert!(tools.contains(&json!(name)));
        }
        assert_eq!(tools.len(), 19);
    }
    #[test]
    fn cad_profiles_are_opt_in_and_keep_the_same_root() {
        for (acad, cad, len) in [
            (false, false, 5),
            (true, false, 6),
            (false, true, 8),
            (true, true, 9),
        ] {
            let config = settings("ap", "work", false, true, acad, cad, false);
            let parse = |file: &str| serde_json::from_slice::<Value>(&config[file]).unwrap();
            let launch = parse("Profiles/launch.json");
            let args = launch["args"].as_array().unwrap();
            assert_eq!(args[2], "work");
            assert_eq!(args.contains(&json!("--cad")), cad);
            assert_eq!(args.contains(&json!("--autocad")), acad);
            assert!(!args.contains(&json!("--cad-com")));
            assert_eq!(
                parse("Profiles/mcp-config.json")["mcpServers"][crate::command_name()]["tools"]
                    .as_array()
                    .unwrap()
                    .len(),
                len
            );
            for name in [
                ".mcp.json",
                ".gemini/settings.json",
                ".cursor/mcp.json",
                "Profiles/claude_desktop_config.json",
            ] {
                assert_eq!(
                    parse(name)["mcpServers"][crate::command_name()]["args"],
                    launch["args"]
                );
            }
        }
    }
    #[test]
    fn paper_sources_and_continuation() {
        let catalog = cadbereit_engine::templates::built_in();
        let paths = paper_examples();
        assert_eq!(catalog["paper_mm"].as_object().unwrap().len(), paths.len());
        let next = 2;
        for (path, code) in paths {
            let paper = path
                .trim_start_matches("templates/paper/")
                .trim_end_matches(".ap")
                .replace('-', " ");
            let dims = &catalog["paper_mm"][&paper];
            let p = Project::empty()
                .eval(&code)
                .unwrap_or_else(|e| panic!("{path} {e:?}"));
            let count = if dims[1].as_f64().unwrap() < 210. {
                1
            } else {
                2
            };
            assert_eq!(p.model.sheet_order.len(), count);
            if count == 2 {
                let v = p.eval(r#"fill("job",code="АР-02",start="009")"#).unwrap();
                let stamp = v.model.sheets["following"].stamp.as_ref().unwrap();
                assert_eq!(stamp.form, if paper != "A5" { 3 } else { next });
                assert_eq!(stamp.number, "010");
            }
        }
        let c = Project::empty().eval(CONTINUATION).unwrap();
        for id in ["z_plan", "a_section", "b_section"] {
            assert_eq!(c.model.sheets[id].stamp.as_ref().unwrap().form, next);
        }
    }
}
