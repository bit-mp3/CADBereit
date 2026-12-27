//! One pinned AutoCAD MCP Pro subprocess per connection. Never replay a mutation.
use cadbereit_engine::{Error, Result, err};
use serde_json::{Value as V, json};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

pub const USAGE: &str = "cadbereit cad [--root DIR] [--com] --request FILE.json";
const MAX_REPLY: u64 = 64 * 1024 * 1024;

pub struct Bridge {
    child: Child,
    input: Option<ChildStdin>,
    replies: Receiver<V>,
    seq: u64,
    pub tools: Vec<V>,
}

fn broken(reason: impl std::fmt::Display) -> Box<Error> {
    Error::new(
        "CAD_ENGINE",
        format!("Ошибка CAD: {reason}. Проверьте комплект adapters/cad и CADBEREIT_PYTHON."),
    )
}

pub const NANO_USAGE: &str = "cadbereit nanocad [--root DIR] --source FILE.dxf --out NEW.dwg";

fn local_config(var: &str, file: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .map(PathBuf::from)
        .or_else(|| {
            let path = std::env::current_exe()
                .ok()?
                .parent()?
                .join("autocad")
                .join(file);
            Some(PathBuf::from(std::fs::read_to_string(path).ok()?.trim()))
        })
        .filter(|p| p.is_absolute() && p.is_file())
}

pub fn nanocad(root: &str, source: &str, out: &str) -> Result<V> {
    let converter = local_config("CADBEREIT_NANOCAD", "nanocad.path")
        .ok_or_else(|| broken("Задайте CADBEREIT_NANOCAD"))?;
    let result = command("nanocad.py")?
        .env("CADBEREIT_NANOCAD", converter)
        .arg("--root")
        .arg(std::path::absolute(root).map_err(broken)?)
        .args(["--source", source, "--out", out])
        .stdin(Stdio::null())
        .output()
        .map_err(broken)?;
    let v: V = serde_json::from_slice(&result.stdout).map_err(|_| broken("нет отчёта nanoCAD"))?;
    if !result.status.success() || v["verified"] != true || v["signature"] != "AC1032" {
        return err(
            "NANOCAD",
            v["error"].as_str().unwrap_or("Проверка DWG не пройдена"),
        );
    }
    Ok(v)
}

pub fn nano_cli(mut args: impl Iterator<Item = String>) -> Result<bool> {
    let (mut root, mut src, mut out) = (None, None, None);
    let usage = || Error::new("ARGUMENT", NANO_USAGE);
    while let Some(k) = args.next() {
        match k.as_str() {
            "--root" if root.is_none() => root = Some(args.next().ok_or_else(usage)?),
            "--source" if src.is_none() => src = Some(args.next().ok_or_else(usage)?),
            "--out" if out.is_none() => out = Some(args.next().ok_or_else(usage)?),
            "--help" | "-h" => {
                println!("{NANO_USAGE}");
                return Ok(true);
            }
            _ => return Err(usage()),
        }
    }
    println!(
        "{}",
        nanocad(
            root.as_deref().unwrap_or("."),
            &src.ok_or_else(usage)?,
            &out.ok_or_else(usage)?
        )?
    );
    Ok(true)
}

fn find_norms(registry: &V, query: &str) -> Result<V> {
    let pattern = query.trim().to_lowercase();
    if pattern.is_empty() || pattern.len() > 512 {
        return err(
            "ARGUMENT",
            "Укажите обозначение или часть названия документа",
        );
    }
    let docs = registry["documents"]
        .as_array()
        .ok_or_else(|| broken("нет списка документов"))?;
    let mut items = Vec::new();
    for doc in docs {
        let text = ["designation", "title"]
            .map(|k| doc[k].as_str().unwrap_or(""))
            .join(" ")
            .to_lowercase();
        if !pattern.split_whitespace().all(|w| text.contains(w)) {
            continue;
        }
        let mut item = json!({});
        for k in [
            "designation",
            "title",
            "edition_year",
            "effective_date",
            "status_as_published",
            "not_yet_effective",
            "last_checked",
            "full_text_available",
            "consolidated_current_text_verified",
            "amendments_count_substantive",
            "official_url",
        ] {
            if doc[k].is_boolean()
                || doc[k].is_number()
                || doc[k].as_str().is_some_and(|s| s.len() <= 4096)
            {
                item[k] = doc[k].clone()
            }
        }
        items.push(item);
    }
    let count = items.len();
    items.truncate(20);
    let notice = if crate::english() {
        "Registry entries only. Before drawing conclusions, check applicability, effective dates, the full official text and all amendments."
    } else {
        "Карточки реестра. Перед выводами проверьте применимость, дату, полный официальный текст и все изменения."
    };
    Ok(
        json!({"checked_at":registry["checked_at"].as_str(),"total":count,"items":items,"compliance_verified":false,
        "notice":notice}),
    )
}
pub fn norms(query: &str) -> Result<V> {
    let path = local_config("CADBEREIT_NORMS", "norms.path")
        .ok_or_else(|| broken("Задайте CADBEREIT_NORMS для локального реестра"))?;
    let mut data = vec![];
    std::fs::File::open(path)
        .map_err(broken)?
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut data)
        .map_err(broken)?;
    if data.len() > 16 * 1024 * 1024 {
        return Err(broken("слишком большой реестр"));
    }
    let registry: V =
        serde_json::from_slice(&data).map_err(|_| broken("неверный формат реестра"))?;
    find_norms(&registry, query)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_only_returns_bounded_metadata() {
        let doc = json!({"designation":"УЧ 18","title":"Образец","local_file":"private","full_text_available":false});
        let registry = json!({"documents":vec![doc;21]});
        let v = find_norms(&registry, "образец уч").unwrap();
        assert_eq!(v["total"], 21);
        assert_eq!(v["items"].as_array().unwrap().len(), 20);
        assert!(!v.to_string().contains("private"));
        assert_eq!(v["compliance_verified"], false);
        assert!(find_norms(&registry, " ").is_err());
    }
}

pub(crate) fn command(script: &str) -> Result<Command> {
    let exe = std::env::current_exe().map_err(broken)?;
    let bin = exe.parent().ok_or_else(|| broken("папка установки"))?;
    let python = std::env::var_os("CADBEREIT_PYTHON")
        .map(PathBuf::from)
        .or_else(|| {
            std::fs::read_to_string(bin.join("autocad/python.path"))
                .ok()
                .map(|s| PathBuf::from(s.trim()))
        })
        .filter(|p| {
            p.is_absolute()
                && p.is_file()
                && (!cfg!(windows)
                    || p.file_name()
                        .and_then(|s| s.to_str())
                        .is_some_and(|s| s.eq_ignore_ascii_case("python.exe")))
        })
        .ok_or_else(|| broken("укажите абсолютный путь к Python 3.12 или 3.13"))?;
    let mut dir = bin.join("cad");
    if !dir.join("host.py").is_file() && bin.ends_with("bin/windows-x64") {
        dir = bin
            .parent()
            .and_then(|p| p.parent())
            .unwrap()
            .join("adapters/cad");
    }
    let mut cmd = Command::new(python);
    cmd.args(["-I", "-B", "-X", "utf8"])
        .arg(dir.join(script))
        .current_dir(dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    Ok(cmd)
}
/// The compact service advertises its pinned discovery metadata without
/// starting the optional Python adapter. The live tool schemas are checked
/// before forwarding the first operation. Never retry a forwarded operation.
pub struct Connection {
    pub tools: Vec<V>,
    pub com: bool,
    root: String,
    metadata: Option<V>,
    running: Option<Bridge>,
}
impl Connection {
    pub fn new(root: &str, full: bool, com: bool) -> Result<Self> {
        if full || com {
            let engine = Bridge::start(root, full, com)?;
            return Ok(Self {
                tools: engine.tools.clone(),
                com,
                root: root.to_owned(),
                metadata: None,
                running: Some(engine),
            });
        }
        let folder = std::path::absolute(root).map_err(broken)?;
        if !folder.is_dir() || folder.to_string_lossy().contains(',') {
            return err(
                "INVALID_ROOT",
                "CAD needs an existing folder without commas",
            );
        }
        // Fail early for a missing installation, without importing modules.
        let cmd = command("host.py")?;
        let dir = cmd.get_current_dir().ok_or_else(|| broken("path"))?;
        if !dir.join("host.py").is_file() || !dir.join("runtime.zip").is_file() {
            return Err(broken("CAD adapter files"));
        }
        let meta: V = serde_json::from_str(include_str!("cad-discovery.json")).map_err(broken)?;
        let tools = meta["tools/list"]["tools"]
            .as_array()
            .ok_or_else(|| broken("tools"))?
            .clone();
        Ok(Self {
            tools,
            com: false,
            root: root.to_owned(),
            metadata: Some(meta),
            running: None,
        })
    }
    pub fn has(&self, name: &str) -> bool {
        self.tools.iter().any(|t| t["name"] == name)
    }
    pub fn loaded(&self) -> bool {
        self.running.is_some()
    }
    pub fn request(&mut self, method: &str, params: V) -> Result<V> {
        if self.running.is_none() {
            if matches!(
                method,
                "resources/list" | "prompts/list" | "resources/templates/list"
            ) && params
                .as_object()
                .is_some_and(|p| p.keys().all(|k| k == "_meta"))
                && let Some(data) = self.metadata.as_ref().and_then(|m| m.get(method))
            {
                return Ok(json!({"jsonrpc":"2.0","id":0,"result":data}));
            }
            let engine = Bridge::start(&self.root, false, false)?;
            if self.tools.len() != engine.tools.len()
                || !self.tools.iter().all(|tool| {
                    engine.tools.iter().any(|real| {
                        real["name"] == tool["name"] && real["inputSchema"] == tool["inputSchema"]
                    })
                })
            {
                return Err(broken(
                    "CAD adapter schema changed. Rebuild the discovery metadata",
                ));
            }
            self.running = Some(engine);
            self.metadata = None;
        }
        self.running.as_mut().unwrap().request(method, params)
    }
}

impl Bridge {
    pub fn start(root: &str, full: bool, com: bool) -> Result<Self> {
        let folder = std::path::absolute(root).map_err(broken)?;
        if !folder.is_dir() || folder.to_string_lossy().contains(',') {
            return err(
                "INVALID_ROOT",
                "CAD требует существующую папку без запятых в пути",
            );
        }
        let mut cmd = command("host.py")?;
        cmd.arg(if full { "off" } else { "search" })
            .arg(if com { "com" } else { "ezdxf" })
            .arg(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        let mut child = cmd.spawn().map_err(broken)?;
        let input = child.stdin.take();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let (send, replies) = mpsc::sync_channel(4);
        std::thread::spawn(move || {
            loop {
                let mut line = Vec::new();
                if !matches!(
                    output
                        .by_ref()
                        .take(MAX_REPLY + 1)
                        .read_until(b'\n', &mut line),
                    Ok(n) if n>0 && n as u64<=MAX_REPLY
                ) {
                    break;
                }
                let Ok(value) = serde_json::from_slice::<V>(&line) else {
                    break;
                };
                if send.send(value).is_err() {
                    break;
                }
            }
        });
        let mut engine = Self {
            child,
            input,
            replies,
            seq: 0,
            tools: vec![],
        };
        engine.request("initialize",json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":crate::command_name(),"version":env!("CARGO_PKG_VERSION")}}))?;
        engine.send(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}))?;
        let mut params = json!({});
        for _ in 0..32 {
            let reply = engine.request("tools/list", params)?;
            let tools = reply["result"]["tools"]
                .as_array()
                .ok_or_else(|| broken("список команд"))?;
            for tool in tools {
                let name = tool["name"].as_str().ok_or_else(|| broken("имя команды"))?;
                if engine.has(name)
                    || matches!(
                        name,
                        "eval" | "inspect" | "tx" | "export" | "revise" | "autocad"
                    )
                {
                    return Err(broken("конфликт команд"));
                }
                engine.tools.push(tool.clone());
            }
            let Some(cursor) = reply["result"]["nextCursor"].as_str() else {
                break;
            };
            params = json!({"cursor":cursor});
        }
        if engine.tools.len() != if full { 248 } else { 3 } {
            return Err(broken(format!("неполный каталог ({})", engine.tools.len())));
        }
        Ok(engine)
    }
    pub fn has(&self, name: &str) -> bool {
        self.tools.iter().any(|t| t["name"] == name)
    }
    fn send(&mut self, value: &V) -> Result<()> {
        let input = self.input.as_mut().ok_or_else(|| broken("канал закрыт"))?;
        serde_json::to_writer(&mut *input, value).map_err(broken)?;
        input
            .write_all(b"\n")
            .and_then(|_| input.flush())
            .map_err(broken)
    }
    pub fn request(&mut self, method: &str, params: V) -> Result<V> {
        self.seq += 1;
        self.send(&json!({"jsonrpc":"2.0","id":self.seq,"method":method,"params":params}))?;
        let until = Instant::now() + Duration::from_secs(180);
        loop {
            let Ok(value) = self
                .replies
                .recv_timeout(until.saturating_duration_since(Instant::now()))
            else {
                self.input.take();
                let _ = self.child.kill();
                return Err(broken(
                    "процесс CAD не ответил, проверьте состояние чертежа перед повтором",
                ));
            };
            if value.get("method").is_some() && value.get("id").is_none() {
                continue;
            }
            if value["id"] != self.seq
                || (value.get("result").is_some() == value.get("error").is_some())
            {
                return Err(broken("некорректный ответ"));
            }
            return Ok(value);
        }
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.input.take();
        for _ in 0..100 {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn batch(mut args: impl Iterator<Item = String>) -> Result<bool> {
    let (mut com, mut root, mut file) = (false, None, None);
    let usage = || Error::new("ARGUMENT", USAGE);
    while let Some(k) = args.next() {
        match k.as_str() {
            "--com" if !com => com = true,
            "--root" if root.is_none() => root = Some(args.next().ok_or_else(usage)?),
            "--request" if file.is_none() => file = Some(args.next().ok_or_else(usage)?),
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(true);
            }
            _ => return Err(usage()),
        }
    }
    let folder = root.as_deref().unwrap_or(".");
    let path = file.ok_or_else(usage)?;
    let raw = crate::fs::Root::open(folder)?.read(&path, 1024 * 1024)?;
    let calls: Vec<V> = serde_json::from_str(&raw).map_err(|_| usage())?;
    if !(1..=512).contains(&calls.len()) {
        return Err(usage());
    }
    let mut engine = Bridge::start(folder, true, com)?;
    for item in &calls {
        if !item["name"].as_str().is_some_and(|n| engine.has(n))
            || !item
                .as_object()
                .is_some_and(|o| o.keys().all(|k| k == "name" || k == "arguments"))
            || item.get("arguments").is_some_and(|v| !v.is_object())
        {
            return Err(usage());
        }
    }
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for call in calls {
        let reply = engine.request("tools/call", call)?;
        serde_json::to_writer(&mut out, &reply).map_err(broken)?;
        out.write_all(b"\n")
            .and_then(|_| out.flush())
            .map_err(broken)?;
        if reply.get("error").is_some() || reply["result"]["isError"] == true {
            return Ok(false);
        }
    }
    Ok(true)
}
