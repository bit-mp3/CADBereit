"""Exercise compact stdio discovery and JSON batch execution without AutoCAD.

Run python tests/cad_bridge.py EXE with the CAD adapter dependencies installed.
All requests, including refused destinations, stay in a private temporary tree.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import ezdxf

from cad_inventory import require


MODERN = {
    "io.modelcontextprotocol/protocolVersion": "2026-07-28",
    "io.modelcontextprotocol/clientCapabilities": {},
}
COMPACT = {"search_tools", "describe_tool", "call_tool", "inspect", "eval", "tx", "export", "revise"}


def execute(exe, root, command, *args, wire=b"", expected=0):
    env = dict(os.environ, CADBEREIT_PYTHON=sys.executable, AUTOCAD_MCP_BACKEND="ezdxf",
               DANGEROUS_COMMANDS_ENABLED="false", PYTHONUTF8="1", PYTHONDONTWRITEBYTECODE="1",
               MPLCONFIGDIR=str(root / "matplotlib"))
    # Keep cwd distinct from --root so an accidental cwd-relative read/write fails.
    proc = subprocess.run([exe, command, "--root", root, *args], env=env, cwd=root.parent,
                          input=wire, capture_output=True, timeout=90,
                          creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    require(proc.returncode == expected,
            f"{command} returned {proc.returncode}: {proc.stderr[-500:]!r} {proc.stdout[-280:]!r}")
    rows = [json.loads(line) for line in proc.stdout.splitlines()]
    ids = set()
    for row in rows:
        require(row.get("jsonrpc") == "2.0" and "result" in row and "error" not in row,
                f"Expected a JSON-RPC result per line: {str(row)[:320]}")
        require(row["id"] not in ids, f"Repeated response id {row['id']}")
        ids.add(row["id"])
    return rows


def call(tool, **kw):
    return dict(name=tool, arguments=kw)


def drawing():
    return [
        call("system_status"),
        call("drawing_new"),
        call("drawing_settings", settings={"units": "mm"}),
        call("entity_create_line", x1=1, y1=2, x2=125, y2=70),
        call("entity_create_circle", cx=30, cy=25, radius=9),
    ]


def check_drawing(path, results):
    require(results[0]["structuredContent"]["backend"] == "ezdxf", "Expected ezdxf")
    doc = ezdxf.readfile(path)
    audit = doc.audit()
    require(not audit.errors and not audit.fixes and doc.units == 4, "Invalid millimetre DXF")
    model = doc.modelspace()
    require(len(model) == 2, "Expected exactly two entities, with no replay")
    line, circle = (doc.entitydb[row["structuredContent"]["handle"]] for row in results[3:5])
    require(line.dxftype() == "LINE" and line.dxf.start == (1, 2, 0)
            and line.dxf.end == (125, 70, 0), "Line changed across calls")
    require(circle.dxftype() == "CIRCLE" and circle.dxf.center == (30, 25, 0)
            and circle.dxf.radius == 9, "Circle changed across calls")


def check_call(result, refused=False):
    require(result.get("isError", False) is refused, str(result.get("content"))[:360])
    if refused:
        require("allowed" in str(result["content"]).lower(), "Expected an allowed-path refusal")


def compact(exe, root, modern):
    root.mkdir()
    outside = root.parent / f"{root.name}-outside.dxf"
    target = root / "Модель 01.dxf"
    requests = []

    def request(method, **params):
        if modern:
            params["_meta"] = MODERN
        requests.append(dict(jsonrpc="2.0", method=method, params=params, id=method + str(len(requests))))

    if modern:
        request("server/discover")
    else:
        request("initialize", protocolVersion="2025-11-25", capabilities={},
                clientInfo={"name": "bridge-test", "version": "1"})
        requests.append(dict(jsonrpc="2.0", method="notifications/initialized"))
    request("tools/list")
    request("tools/call", **call("inspect", topic="environment"))
    request("tools/call", **call("search_tools", query="CIRCLE", limit=3))
    request("tools/call", **call("describe_tool", name="entity_create_circle"))
    for item in [*drawing(), call("drawing_export_dxf", path=str(outside)),
                 call("drawing_export_dxf", path=target.name)]:
        request("tools/call", **call("call_tool", **item))
    wire = b"".join(json.dumps(q, ensure_ascii=False).encode("utf-8") + b"\n" for q in requests)
    rows = execute(exe, root, "mcp", "--cad", wire=wire)
    require([r["id"] for r in rows] == [q["id"] for q in requests if "id" in q],
            "Response ids or order changed")
    results = [r["result"] for r in rows]
    require(all((r.get("resultType") == "complete") == modern for r in results),
            "Unexpected protocol version in results")
    init, listing, native, search, description, *calls = results
    require({"tools", "prompts", "resources"} <= init["capabilities"].keys(), "Missing discovery")
    tools = listing["tools"]
    require(len(tools) == 8 and {t["name"] for t in tools} == COMPACT, "Wrong compact catalog")
    for r in [native, search, description, *calls[:-2], calls[-1]]:
        check_call(r)
    environment = native["structuredContent"]
    require(environment["root"] == "relative" and "dxf" in environment["formats"],
            "Lost native inspect")
    require("entity_create_circle" in str(search["content"]), "CIRCLE search missed its tool")
    info = description["structuredContent"]
    require(info["name"] == "entity_create_circle"
            and set(info["input_schema"]["required"]) == {"cx", "cy", "radius"},
            "Incomplete tool schema")
    check_call(calls[-2], refused=True)
    require(not outside.exists(), "Export escaped --root")
    check_drawing(target, calls)
    print(root.name, "compact discovery, native inspect, search, schema, refusal and DXF retry OK",
          flush=True)


def batch(exe, root):
    root.mkdir()
    target = root / "План 02.dxf"
    outside = root.parent / "forbidden.dxf"
    skipped = root / "skipped.dxf"

    def run(name, items, expected):
        path = root / name
        path.write_text(json.dumps(items, ensure_ascii=False), encoding="utf-8")
        rows = execute(exe, root, "cad", "--request", path.name, expected=expected)
        return [r["result"] for r in rows]

    items = drawing() + [call("drawing_export_dxf", path=target.name)]
    results = run("relative.json", items, 0)
    require(len(results) == len(items), "Expected one JSONL reply per call")
    for result in results:
        check_call(result)
    check_drawing(target, results)
    save = call("drawing_export_dxf", path=skipped.name)
    failed = run("stop.json", [call("drawing_new"), call("drawing_export_dxf", path=str(outside)),
                               save], 1)
    require(len(failed) == 2, "Batch must stop at first tool error")
    check_call(failed[0])
    check_call(failed[1], refused=True)
    require(not outside.exists() and not skipped.exists(), "Batch ran past refusal")
    bad = run("invalid.json", [call("drawing_new"), save, call("nonexistent_cad_tool")], 2)
    require(not bad and not skipped.exists(), "Unknown tool was not rejected before execution")
    print("Batch JSONL, DXF, stop on isError and name validation OK", flush=True)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("exe", type=Path)
    exe = cli.parse_args().exe.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="cadbereit-bridge-") as tmp:
        base = Path(tmp).resolve()
        compact(exe, base / "legacy", False)
        compact(exe, base / "modern", True)
        batch(exe, base / "batch")
