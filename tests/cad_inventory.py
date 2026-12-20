"""Compare live stdio MCP inventories against an independent AutoCAD MCP Pro 1.7.0.

Run with a Python environment containing the reference distribution. Use
--reference-only to inspect just the reference. All sessions request ezdxf,
use isolated working folders and never connect to a running CAD application.
The inventory exercises discovery, prompt rendering and static resource reads,
not the execution of every advertised editing command.
"""
import argparse
from contextlib import contextmanager
import hashlib
from importlib.metadata import version
import json
import os
from pathlib import Path
import queue
import subprocess
import sys
import tempfile
import threading


def require(ok, message):
    if not ok:
        raise AssertionError(message)


def digest(value):
    wire = json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(wire.encode("utf-8")).hexdigest()


def read_messages(stream, messages):
    try:
        for line in stream:
            messages.put(json.loads(line))
    finally:
        messages.put(None)


@contextmanager
def connection(exe, root, packs="all", solids=True, discovery="off"):
    root.mkdir()
    env = {k: os.environ[k] for k in (
        "SYSTEMROOT", "WINDIR", "COMSPEC", "PROGRAMFILES", "PROGRAMDATA", "PROGRAMFILES(X86)",
        "LOCALAPPDATA", "APPDATA", "HOME", "USERPROFILE", "PATH", "PATHEXT", "TEMP", "TMP",
        "TMPDIR", "DOTNET_ROOT", "PROCESSOR_ARCHITECTURE", "HOMEDRIVE", "HOMEPATH",
    ) if k in os.environ}
    env.update(AUTOCAD_MCP_BACKEND="ezdxf", LOG_LEVEL="ERROR", ALLOWED_PATHS=str(root),
               TOOL_PROFILE="full", TOOL_PACKS=packs, ENABLE_3D=str(solids).lower(),
               DISCOVERY_MODE=discovery, DANGEROUS_COMMANDS_ENABLED="false",
               EZDXF_UNDO_DEPTH="3", MPLCONFIGDIR=str(root / "matplotlib"),
               CADBEREIT_PYTHON=os.environ.get("CADBEREIT_PYTHON", sys.executable),
               FASTMCP_SHOW_SERVER_BANNER="false", PYTHONUTF8="1", PYTHONDONTWRITEBYTECODE="1")
    cmd = ([exe, "mcp", "--root", root, "--cad-full"] if exe else
           [sys.executable, "-I", "-B", "-X", "utf8", "-m", "server"])
    with subprocess.Popen(cmd, cwd=root, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0)) as proc:
        messages = queue.Queue()
        reader = threading.Thread(target=read_messages, args=(proc.stdout, messages), daemon=True)
        reader.start()
        serial = 0

        def request(method, params=None, notify=False):
            nonlocal serial
            serial += 1
            q = dict(jsonrpc="2.0", method=method, params=params or {})
            if not notify:
                q["id"] = serial
            proc.stdin.write(json.dumps(q).encode("utf-8") + b"\n")
            proc.stdin.flush()
            if notify:
                return
            while True:
                answer = messages.get(timeout=60)
                require(answer is not None, f"{root.name} exited during {method}")
                if "method" in answer and "id" not in answer:
                    continue
                require(answer.get("id") == serial and "result" in answer,
                        f"{root.name} {method}: {str(answer.get('error'))[:240]}")
                return answer["result"]

        try:
            init = request("initialize", dict(protocolVersion="2025-11-25", capabilities={},
                                             clientInfo={"name": "inventory", "version": "1"}))
            require({"tools", "prompts", "resources"} <= init["capabilities"].keys(),
                    f"{root.name} lacks tool, prompt or resource discovery")
            request("notifications/initialized", notify=True)
            yield request
        finally:
            proc.stdin.close()
            try:
                proc.wait(timeout=12)
            except subprocess.TimeoutExpired:
                proc.terminate()
                proc.wait(timeout=5)
            reader.join(timeout=3)


def listing(request, method, result, unique):
    rows = {}
    seen = set()
    params = {}
    while True:
        page = request(method, params)
        for row in page[result]:
            name = row[unique]
            require(name not in rows, f"{method}: repeated {name}")
            rows[name] = row
        cursor = page.get("nextCursor")
        if not cursor:
            return rows
        require(cursor not in seen and len(seen) < 1000, f"{method}: invalid pagination")
        seen.add(cursor)
        params = dict(cursor=cursor)


def tools(request):
    return {name: row["inputSchema"] for name, row in listing(
        request, "tools/list", "tools", "name").items()}


def inventory(request):
    prompts = listing(request, "prompts/list", "prompts", "name")
    result = dict(tools=tools(request), resources={}, templates={}, prompts={},
                  prompt_results={}, resource_results={})
    for key, method, field, unique in (
        ("resources", "resources/list", "resources", "uri"),
        ("templates", "resources/templates/list", "resourceTemplates", "uriTemplate"),
    ):
        for uri, row in listing(request, method, field, unique).items():
            result[key][uri] = (row["name"], row.get("mimeType"))
    for name, row in prompts.items():
        result["prompts"][name] = row.get("arguments", [])
        if name.startswith("prompt_"):
            args = {"description": "Draw a rectangle"} if name == "prompt_quick_drawing" else {}
            messages = request("prompts/get", dict(name=name, arguments=args))["messages"]
            require(messages, f"{name}: no prompt content")
            result["prompt_results"][name] = digest(messages)
    for uri in ("autocad://standards/isa51", "autocad://recipes/index",
                "autocad://recipes/foreign_drawing_audit"):
        content = request("resources/read", dict(uri=uri))["contents"]
        require(content, f"{uri}: empty resource")
        result["resource_results"][uri] = digest(content)
    return result


def compare(reference, candidate):
    for key, expected in reference.items():
        data = candidate[key]
        missing = sorted(expected.keys() - data.keys())
        wrong = sorted(name for name, schema in expected.items() if name in data and data[name] != schema)
        require(not missing and not wrong, f"{key}: missing {missing}, different {wrong}")
    extra = sorted(candidate["tools"].keys() - reference["tools"].keys())
    require({"eval", "inspect", "tx", "export", "revise"} <= set(extra),
            f"Missing CADBereit operations, got {extra}")
    return extra


def test(exe, report=None):
    require(version("autocad-mcp-pro") == "1.7.0", "Use an independent 1.7.0 installation")
    with tempfile.TemporaryDirectory() as tmp:
        base = Path(tmp).resolve()
        with connection(None, base/"compact", "core,arch", False, "search") as call:
            compact = tools(call)
            require(set(compact) == {"call_tool", "describe_tool", "search_tools"}, "Search mode changed")
        with connection(None, base/"selected", "core,arch", False) as call:
            selected = tools(call)
            require(len(selected) == 196, f"Unexpected core,arch count {len(selected)}")
        with connection(None, base/"reference") as call:
            ref = inventory(call)
        counts = {k: len(v) for k, v in ref.items()}
        require([counts[k] for k in ("tools", "resources", "templates", "prompts")] == [248, 9, 2, 5],
                f"Unexpected reference totals {counts}")
        require(all(ref["tools"].get(k) == v for k, v in selected.items()), "Profile schemas differ")
        print(f"Reference: search={len(compact)}, core+arch={len(selected)}, full={counts}", flush=True)
        result = dict(reference="1.7.0", counts=counts, core_arch=sorted(selected),
                      search=sorted(compact), full_only=sorted(ref["tools"].keys() - selected.keys()),
                      schema_sha256={k: digest(v) for k, v in ref["tools"].items()},
                      inventory_sha256=digest(ref))
        if exe:
            with connection(exe, base/"cadbereit") as call:
                candidate = inventory(call)
            result["extra_tools"] = compare(ref, candidate)
            result["verified"] = True
            print("All schemas, prompts, static reads and URI entries match. CADBereit adds",
                  result["extra_tools"])
        if report:
            with report.open("x", encoding="utf-8") as file:
                json.dump(result, file, ensure_ascii=False, sort_keys=True, indent=2)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("exe", type=Path, nargs="?")
    cli.add_argument("--reference-only", action="store_true")
    cli.add_argument("--report", type=Path)
    args = cli.parse_args()
    if args.reference_only == bool(args.exe):
        cli.error("Supply a CADBereit executable or --reference-only")
    test(args.exe.resolve(strict=True) if args.exe else None, args.report)
