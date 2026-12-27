//! JSON-RPC 2.0 over stdio. Legacy handshakes and per-request MCP metadata
//! have separate project state. The latter requires a handle for continuity.
use crate::session::{Args, Session};
use serde_json::{Value as V, json};
use std::collections::BTreeMap;
use std::io::{self, BufRead, Read, Write};
const MAX: u64 = 1_048_576;
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const MODERN: &str = "2026-07-28";
const PROTOCOL: &str = "io.modelcontextprotocol/protocolVersion";
const CAPS: &str = "io.modelcontextprotocol/clientCapabilities";
const TOOLS: &str = include_str!("../../../schemas/tools.json");
const AUTOCAD: &str = include_str!("../../../schemas/autocad.json");
const TOOLS_EN: &str = include_str!("../../../schemas/tools.en.json");
const AUTOCAD_EN: &str = include_str!("../../../schemas/autocad.en.json");
const INSTRUCTIONS: &str = "CADBereit. Для чертежей вызовите inspect(topic=\"environment\"), inspect(topic=\"guide\") и inspect(topic=\"sample\"). Вход и выход относятся к папке проекта. Имя файла задавайте относительно неё. Проверяйте lint, checks и изображения. Сохраняйте .aproj для продолжения работы.";
const INSTRUCTIONS_EN: &str = r#"CADBereit. For drawings, start with inspect(topic="environment"), inspect(topic="guide") and inspect(topic="sample"). Use paths relative to the project folder for all input and output files. Review lint, checks and rendered images. Save an .aproj file to resume work later."#;

fn instructions(en: bool, modern: bool) -> String {
    let mut text = String::from(if en { INSTRUCTIONS_EN } else { INSTRUCTIONS });
    if modern {
        text.push_str(if en {
            " When the schema includes project, use the same project name for every call on one model. Keep up to four projects in memory. After saving an .aproj file, release the project with tx(action=\"close\")."
        } else {
            " Передавайте одно имя project во всех вызовах для одной модели, если в схеме есть поле project. В памяти до четырёх проектов. После сохранения .aproj можно освободить проект через tx с action=close."
        });
    }
    text
}

fn cad_instructions(en: bool, com: bool, search: bool) -> String {
    let mut text = String::from(match (en, com) {
        (true, true) => {
            "AutoCAD COM edits the active document. First confirm that a working copy is open."
        }
        (true, false) => {
            "The ezdxf engine handles DXF files without accessing a running AutoCAD instance."
        }
        (false, true) => {
            "CAD: AutoCAD COM, редактирует активный документ. Сначала проверьте, что открыта рабочая копия."
        }
        (false, false) => "CAD: ezdxf, работает с DXF без доступа к открытому AutoCAD.",
    });
    text.push_str(if en {
        " Use one drawing per CAD session."
    } else {
        " Один чертёж на сеанс CAD."
    });
    if search {
        text.push_str(if en {
            " Use search_tools, describe_tool and call_tool."
        } else {
            " Используйте search_tools, describe_tool, call_tool."
        });
    }
    text
}
fn info() -> V {
    json!({"name":crate::command_name(),"title":"CADBereit","version":env!("CARGO_PKG_VERSION")})
}
fn error(id: &V, n: i64, msg: &str) -> V {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":n,"message":msg}})
}
fn tools(modern: bool, enable_autocad: bool, en: bool) -> V {
    let mut list = serde_json::from_str::<V>(if en { TOOLS_EN } else { TOOLS }).unwrap();
    for tool in list.as_array_mut().unwrap() {
        // Several hosts reject top-level JSON Schema unions. The native
        // validator enforces the exclusive argument pairs for all clients.
        let read = tool["name"] == "inspect";
        let tx = tool["name"] == "tx";
        let revision = tool["name"] == "revise";
        let schema = &mut tool["inputSchema"];
        schema.as_object_mut().unwrap().remove("oneOf");
        if modern && !revision {
            let project = if en {
                "Project name for the entire task, such as hall_01. Always supply it when working with the model."
            } else {
                "Единое имя проекта на всю задачу, например hall_01. Всегда передавайте его для работы с моделью."
            };
            schema["properties"]["project"] = json!({"type":"string","maxLength":64,"minLength":1,"pattern":"^[A-Za-z0-9_-]+$","description":project});
            if !read {
                if !schema["required"].is_array() {
                    schema["required"] = json!([])
                }
                schema["required"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("project"));
            }
            if tx {
                schema["properties"]["action"]["enum"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("close"));
            }
            let mut desc = tool["description"].as_str().unwrap_or_default().to_owned();
            desc.push_str(if en {
                " Use the same project name for every operation on one model."
            } else {
                " Используйте одинаковый project для всех операций с одной моделью."
            });
            if tx {
                desc.push_str(if en {
                    " Save an .aproj file before using close to release the project from memory."
                } else {
                    " close освобождает память проекта, предварительно сохраните .aproj."
                });
            }
            tool["description"] = V::String(desc);
        }
        tool["annotations"] =
            json!({"readOnlyHint":read,"destructiveHint":!read&&!revision,"openWorldHint":false});
    }
    // The local AutoCAD tool is opt-in. It operates independently of any
    // parametric model, including on the per-request MCP transport.
    if enable_autocad {
        list.as_array_mut()
            .unwrap()
            .push(serde_json::from_str(if en { AUTOCAD_EN } else { AUTOCAD }).unwrap());
    }
    list
}
fn nanocad_tool(en: bool) -> V {
    let description = if en {
        "Create a new DWG from a DXF and check the geometry in nanoCAD. Keep both paths inside the project folder."
    } else {
        "Выпустить новый DWG из DXF и сверить геометрию в nanoCAD. Пути внутри папки проекта."
    };
    json!({"name":"nanocad_convert","description":description,"inputSchema":{"type":"object","properties":{"source":{"type":"string"},"out":{"type":"string"}},"required":["source","out"],"additionalProperties":false}})
}
fn tool_result(v: V, image: Option<String>) -> V {
    let mut blocks = vec![json!({"type":"text","text":v.to_string()})];
    if let Some(data) = image {
        blocks.push(json!({"type":"image","mimeType":"image/png","data":data}))
    }
    json!({"content":blocks,"structuredContent":v,"isError":v.get("error").is_some()})
}
struct Server<'a> {
    legacy: &'a mut Session,
    tools: V,
    per_request: V,
    projects: BTreeMap<String, Session>,
    state: u8,
    cad: Option<crate::cad::Connection>,
    nano: Option<String>,
}
impl Server<'_> {
    fn reply(&mut self, req: V) -> Option<V> {
        let id = &req["id"];
        let params = &req["params"];
        let bad = |code, msg: &str| Some(error(id, code, msg));
        if req["jsonrpc"] != "2.0"
            || !req["method"].is_string()
            || (req.get("id").is_some() && !id.is_string() && !id.is_i64() && !id.is_u64())
        {
            return Some(error(&V::Null, -32600, "Invalid request"));
        }
        let method = req["method"].as_str()?;
        if req.get("id").is_none() {
            if method == "notifications/initialized" && self.state == 1 {
                self.state = 2
            }
            return None;
        }
        if req.get("params").is_some() && !params.is_object() {
            return bad(-32602, "Invalid params");
        }
        let meta = &params["_meta"];
        let modern =
            method == "server/discover" || meta.get(PROTOCOL).is_some() || meta.get(CAPS).is_some();
        if modern {
            let Some(version) = meta[PROTOCOL].as_str() else {
                return bad(-32602, "Missing protocol metadata");
            };
            if version != MODERN {
                let mut out = error(id, -32022, "Unsupported protocol version");
                out["error"]["data"] = json!({"supported":[MODERN],"requested":version});
                return Some(out);
            }
            if !meta[CAPS].is_object() {
                return bad(-32602, "Missing client capabilities");
            }
        }
        let list = if modern {
            &self.per_request
        } else {
            &self.tools
        };
        let mut result = match method {
            "server/discover" => {
                json!({"supportedVersions":[MODERN],"capabilities":{"tools":{}},"cacheScope":"private","ttlMs":300000,
                "instructions":instructions(crate::english(), true)})
            }
            "initialize" if !modern => {
                let Some(version) = params["protocolVersion"].as_str() else {
                    return bad(-32602, "Missing protocolVersion");
                };
                if self.state != 0 {
                    return bad(-32600, "Already initialized");
                }
                self.state = 1;
                json!({"protocolVersion":if VERSIONS.contains(&version){version}else{VERSIONS[0]},"capabilities":{"tools":{"listChanged":false}},
            "serverInfo":info(),"instructions":instructions(crate::english(), false)})
            }
            "ping" => json!({}),
            _ if !modern && self.state != 2 => {
                return bad(
                    if self.state == 0 { -32602 } else { -32002 },
                    "Not initialized",
                );
            }
            "tools/list" => {
                if modern {
                    json!({"tools":list,"cacheScope":"private","ttlMs":300000})
                } else {
                    json!({"tools":list})
                }
            }
            _ if self.cad.as_ref().is_some_and(|cad| match method {
                "tools/call" => params["name"].as_str().is_some_and(|name| cad.has(name)),
                "prompts/list"
                | "prompts/get"
                | "resources/list"
                | "resources/templates/list"
                | "resources/read" => true,
                _ => false,
            }) =>
            {
                let mut forwarded = if params.is_null() {
                    json!({})
                } else {
                    params.clone()
                };
                if modern && let Some(meta) = forwarded["_meta"].as_object_mut() {
                    meta.remove(PROTOCOL);
                    meta.remove(CAPS);
                }
                let mut reply = match self.cad.as_mut()?.request(method, forwarded) {
                    Ok(msg) => msg,
                    Err(e) => return bad(-32603, &e.message),
                };
                if reply.get("error").is_some() {
                    reply["id"] = id.clone();
                    return Some(reply);
                }
                reply["result"].take()
            }
            "tools/call" => 'call: {
                let Some(name) = params["name"].as_str() else {
                    return bad(-32602, "Missing name");
                };
                let Some(tool) = list.as_array()?.iter().find(|t| t["name"] == name) else {
                    return bad(-32602, "Unknown tool");
                };
                let mut args = params.get("arguments").cloned().unwrap_or(json!({}));
                if !args.as_object().is_some_and(|o| {
                    o.iter().all(|(k, v)| {
                        !v.is_null() && tool["inputSchema"]["properties"].get(k).is_some()
                    })
                }) {
                    return bad(-32602, "Invalid arguments");
                }
                if name == "batch" {
                    let allowed = list.as_array()?.iter().any(|t| t["name"] == "autocad");
                    let value = crate::batch::run(self.legacy, args, allowed)
                        .unwrap_or_else(|e| json!({"error":e,"complete":false}));
                    break 'call tool_result(value, None);
                }
                if name == "nanocad_convert" {
                    let (Some(root), Some(src), Some(out)) =
                        (&self.nano, args["source"].as_str(), args["out"].as_str())
                    else {
                        return bad(-32602, "Missing source or out");
                    };
                    let value =
                        crate::cad::nanocad(root, src, out).unwrap_or_else(|e| json!({"error":e}));
                    break 'call tool_result(value, None);
                }
                if name == "inspect"
                    && let Some(query) = args["query"]
                        .as_str()
                        .and_then(|q| q.strip_prefix("norms:"))
                {
                    if args
                        .as_object()?
                        .keys()
                        .any(|k| k != "query" && k != "project")
                    {
                        return bad(-32602, "Use norms: as a standalone query");
                    }
                    let v = crate::cad::norms(query).unwrap_or_else(|e| json!({"error":e}));
                    break 'call tool_result(v, None);
                }
                if name == "trace_dwg" {
                    let result =
                        crate::trace::run(&self.legacy.root, self.legacy.dwg.as_ref(), args)
                            .unwrap_or_else(|e| json!({"error":e,"committed":false}));
                    break 'call tool_result(result, None);
                }
                if name == "verify_tgv" {
                    let result = crate::tgv::run(&self.legacy.root, self.legacy.dwg.as_ref(), args)
                        .unwrap_or_else(
                            |e| json!({"error":e,"releasable":false,"committed":false}),
                        );
                    break 'call tool_result(result, None);
                }
                if matches!(name, "understand_dwg" | "proof_dwg") {
                    let (value, image) = crate::dwg_tools::run(
                        &self.legacy.root,
                        self.legacy.dwg.as_ref(),
                        name,
                        args,
                    )
                    .unwrap_or_else(|e| (json!({"error":e,"committed":false}), None));
                    break 'call tool_result(value, image);
                }
                if name == "review_dwg" {
                    let value = crate::revision::review(&self.legacy.root, args)
                        .unwrap_or_else(|e| json!({"error":e,"committed":false}));
                    break 'call tool_result(value, None);
                }
                if name == "revise" {
                    let allowed = list.as_array()?.iter().any(|t| t["name"] == "autocad");
                    let v = crate::revision::mcp(&self.legacy.root, args, allowed)
                        .unwrap_or_else(|e| json!({"error":e,"committed":false}));
                    break 'call tool_result(v, None);
                }
                if name == "autocad" {
                    // The preceding lookup restricts this branch to --autocad.
                    // The schema also excludes the CLI-only patch/request paths.
                    let v = crate::autocad::call(&self.legacy.root, args)
                        .unwrap_or_else(|e| json!({"error":e,"committed":false}));
                    break 'call tool_result(v, None);
                }
                let project = args.as_object_mut()?.remove("project");
                let quality = list.as_array()?.iter().any(|t| t["name"] == "autofix");
                let allow_plot = list.as_array()?.iter().any(|t| t["name"] == "autocad");
                let Ok(mut a) = serde_json::from_value::<Args>(args) else {
                    return bad(-32602, "Invalid arguments");
                };
                let name = if name == "draw" { "eval" } else { name };
                a.quality = quality;
                let environment = a.topic.as_deref() == Some("environment");
                let static_query = a.query.as_deref().is_some_and(|q| {
                    matches!(q, "templates" | "blocks")
                        || q.starts_with("template:")
                        || q.starts_with("blocks:")
                });
                let needs_model = name != "inspect"
                    || a.drawing.is_none()
                        && (!static_query && a.query.is_some() && a.library.is_none()
                            || a.id.is_some()
                            || a.view.is_some()
                            || a.lint);
                if modern && project.is_none() && needs_model {
                    return bad(
                        -32602,
                        "Pass the same project argument for all operations on the model, e.g. hall_01",
                    );
                }
                let mut once;
                let mut created = false;
                let s = if !modern {
                    &mut *self.legacy
                } else if let Some(key) = &project {
                    let Some(k) = key.as_str().filter(|v| {
                        !v.is_empty()
                            && v.len() <= 64
                            && v.bytes()
                                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
                    }) else {
                        return bad(-32602, "Invalid project");
                    };
                    if !self.projects.contains_key(k) && name == "eval" {
                        if self.projects.len() >= 4 {
                            return bad(
                                -32000,
                                "At most four open projects. Save .aproj and use tx action=close for a finished project.",
                            );
                        }
                        let Ok(p) = self.legacy.fresh() else {
                            return bad(-32603, "Workspace unavailable");
                        };
                        self.projects.insert(k.into(), p);
                        created = true;
                    }
                    if let Some(s) = self.projects.get_mut(k) {
                        s
                    } else if !needs_model {
                        let Ok(p) = self.legacy.fresh() else {
                            return bad(-32603, "Workspace unavailable");
                        };
                        once = p;
                        &mut once
                    } else {
                        return bad(
                            -32602,
                            "Project is not open. Load a source or .aproj through eval with the correct project name.",
                        );
                    }
                } else {
                    let Ok(p) = self.legacy.fresh() else {
                        return bad(-32603, "Workspace unavailable");
                    };
                    once = p;
                    &mut once
                };
                let closing = modern && name == "tx" && a.action == "close";
                let (mut v, img) = if closing {
                    (
                        json!({"status":"closed","rev":s.rev,"committed":false,"files":[]}),
                        None,
                    )
                } else {
                    s.run(name, a, true)
                };
                if closing || (created && s.rev == 0) {
                    self.projects.remove(project.as_ref()?.as_str()?);
                }
                if let Some(key) = project {
                    v["project"] = key
                }
                if environment && name == "inspect" && v.get("error").is_none() {
                    if quality {
                        v["profile"] = json!(crate::batch::PROFILE);
                    }
                    v["server"] = json!("CADBereit");
                    v["quality"] = json!(quality);
                    v["autocad_enabled"] = json!(allow_plot);
                    v["cad_bridge"] = json!(self.cad.is_some());
                    v["cad_loaded"] = json!(self.cad.as_ref().is_some_and(|b| b.loaded()));
                    v["tools"] = json!(
                        list.as_array()?
                            .iter()
                            .map(|t| &t["name"])
                            .collect::<Vec<_>>()
                    );
                }
                tool_result(v, img)
            }
            _ => return bad(-32601, "Method not found"),
        };
        if matches!(method, "initialize" | "server/discover")
            && list.as_array()?.iter().any(|t| t["name"] == "autofix")
        {
            let help = crate::tr(
                "Внешние DWG и DXF проверяйте через trace_dwg. Для разбора помещений используйте understand_dwg с section=rooms, если доступно. Для размеченных проектов есть verify_tgv. draw создаёт модель, check находит пересечения, preview показывает результат исправлений. export исправляет копию. Для печати одного вида в AutoCAD используйте proof=true, если доступно. Статус layout_only не подтверждает печать.",
                "Survey external DWG and DXF routes with trace_dwg. Read room areas with understand_dwg section=rooms when available. Run verify_tgv on tagged projects. Use draw to build, check for overlaps, preview for a corrected view. Export repairs a copy. Use proof=true when available for an AutoCAD model plot. layout_only does not certify the plot.",
            );
            result["instructions"] = json!(format!(
                "{} {help}",
                result["instructions"].as_str().unwrap_or_default()
            ));
        }
        if matches!(method, "initialize" | "server/discover")
            && let Some(cad) = &self.cad
        {
            result["capabilities"]["prompts"] = json!({});
            result["capabilities"]["resources"] = json!({});
            let backend = cad_instructions(crate::english(), cad.com, cad.has("search_tools"));
            result["instructions"] = json!(format!(
                "{} {backend}",
                result["instructions"].as_str().unwrap_or_default()
            ));
        }
        if modern {
            result["resultType"] = json!("complete");
            result["_meta"] = json!({"io.modelcontextprotocol/serverInfo":info()})
        }
        Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
    }
}
pub fn serve(
    s: &mut Session,
    enable_autocad: bool,
    cad: Option<crate::cad::Connection>,
    nano: Option<String>,
    quality: bool,
) -> io::Result<()> {
    let en = crate::english();
    let dwg_available = s.dwg.is_some();
    let combined = |modern| {
        let mut all = tools(modern, enable_autocad, en);
        if quality {
            crate::quality::extend(&mut all, enable_autocad, en);
            all.as_array_mut()
                .unwrap()
                .extend([crate::tgv::schema(en), crate::trace::schema(en)]);
            if dwg_available {
                crate::dwg_tools::extend(&mut all, enable_autocad, en);
            }
        }
        if nano.is_some() {
            all.as_array_mut().unwrap().push(nanocad_tool(en));
        }
        if let Some(extra) = &cad {
            all.as_array_mut()
                .unwrap()
                .extend(extra.tools.iter().cloned());
        }
        all
    };
    let mut server = Server {
        legacy: s,
        tools: combined(false),
        per_request: combined(true),
        cad,
        nano,
        projects: BTreeMap::new(),
        state: 0,
    };
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    loop {
        let mut bytes = vec![];
        let n = input.by_ref().take(MAX + 1).read_until(b'\n', &mut bytes)?;
        if n == 0 {
            break;
        }
        let reply = if n as u64 > MAX {
            if bytes.last() != Some(&b'\n') {
                input.skip_until(b'\n')?;
            }
            Some(error(&V::Null, -32600, "Request exceeds 1 MiB"))
        } else {
            match serde_json::from_slice(&bytes) {
                Ok(req) => server.reply(req),
                Err(_) => Some(error(&V::Null, -32700, "Parse error")),
            }
        };
        if let Some(v) = reply {
            serde_json::to_writer(&mut output, &v)?;
            output.write_all(b"\n")?;
            output.flush()?
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_translation(ru: &V, en: &V) {
        match (ru, en) {
            (V::Array(a), V::Array(b)) => {
                assert_eq!(a.len(), b.len());
                for (left, right) in a.iter().zip(b) {
                    check_translation(left, right);
                }
            }
            (V::Object(a), V::Object(b)) => {
                assert_eq!(a.len(), b.len());
                for (key, left) in a {
                    let right = &b[key];
                    if key == "description" {
                        assert_ne!(left, right);
                        let text = right.as_str().unwrap();
                        assert!(!text.trim().is_empty() && text.is_ascii(), "{text}");
                    } else {
                        check_translation(left, right);
                    }
                }
            }
            _ => assert_eq!(ru, en),
        }
    }

    #[test]
    fn language_changes_only_descriptions_in_every_schema() {
        // Check the source files too. MCP intentionally omits the top-level oneOf.
        for (ru, en) in [(TOOLS, TOOLS_EN), (AUTOCAD, AUTOCAD_EN)] {
            check_translation(
                &serde_json::from_str(ru).unwrap(),
                &serde_json::from_str(en).unwrap(),
            );
        }
        for modern in [false, true] {
            for autocad in [false, true] {
                check_translation(
                    &tools(modern, autocad, false),
                    &tools(modern, autocad, true),
                );
            }
        }
        check_translation(&nanocad_tool(false), &nanocad_tool(true));
    }

    #[test]
    fn english_instructions_cover_both_protocols_and_cad_modes() {
        for modern in [false, true] {
            let introduction = instructions(true, modern);
            assert!(introduction.is_ascii() && introduction.contains("inspect(topic=\"guide\")"));
            assert_eq!(introduction.contains("tx(action=\"close\")"), modern);
        }
        for com in [false, true] {
            for search in [false, true] {
                let text = cad_instructions(true, com, search);
                assert!(text.is_ascii());
                assert_eq!(text.contains("active document"), com);
                assert_eq!(text.contains("ezdxf"), !com);
                assert_eq!(text.contains("search_tools"), search);
            }
        }
        let help = include_str!("../../../schemas/autocad-operations.en.md");
        let schema: V = serde_json::from_str(AUTOCAD_EN).unwrap();
        let ops =
            &schema["inputSchema"]["properties"]["operations"]["items"]["properties"]["op"]["enum"];
        for op in ops.as_array().unwrap() {
            assert!(
                help.contains(&format!("`{}`", op.as_str().unwrap())),
                "{op}"
            );
        }
    }

    #[test]
    fn autocad_is_explicit_and_stateless_on_both_protocols() {
        for enabled in [false, true] {
            let mut session = Session::new(".").unwrap();
            let mut server = Server {
                legacy: &mut session,
                tools: tools(false, enabled, crate::english()),
                per_request: tools(true, enabled, crate::english()),
                projects: BTreeMap::new(),
                state: 2,
                cad: None,
                nano: None,
            };
            for modern in [false, true] {
                let mut rpc = |method: &str, mut params: V| {
                    if modern {
                        params["_meta"] = json!({ (PROTOCOL): MODERN, (CAPS): {} });
                    }
                    server
                        .reply(json!({"jsonrpc":"2.0","id":9,"method":method,"params":params}))
                        .unwrap()
                };
                let listing = rpc("tools/list", json!({}));
                let list = listing["result"]["tools"].as_array().unwrap();
                assert_eq!(list.len(), if enabled { 6 } else { 5 });
                let mut call =
                    |args: V| rpc("tools/call", json!({"name":"autocad","arguments":args}));
                let help = call(json!({"action":"help"}));
                if !enabled {
                    assert_eq!(help["error"]["code"], -32602);
                    continue;
                }
                assert_eq!(list[5]["name"], "autocad");
                assert_eq!(help["result"]["isError"], false);
                assert_eq!(help["result"].get("resultType").is_some(), modern);
                for key in ["project", "request", "patch"] {
                    let reply = call(json!({"action":"help",(key):"forbidden"}));
                    assert_eq!(reply["error"]["code"], -32602);
                }
            }
            assert!(server.projects.is_empty());
            assert_eq!(server.legacy.rev, 0);
        }
    }
}
