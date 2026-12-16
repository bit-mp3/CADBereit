"""Windows acceptance test. Requires a running AutoCAD and the two local adapters.

Only ObjectDBX copies of a generated fixture are edited. No document windows,
keyboard input, commands or changes to the current AutoCAD drawing are used.
"""
import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(exe, folder, *args, ok=True, data=None):
    proc = subprocess.run([exe, *args], cwd=folder, input=data, capture_output=True, timeout=100)
    assert (proc.returncode == 0) == ok, (args, proc.stderr[:350], proc.stdout[:350])
    if data is not None:
        return [json.loads(line) for line in proc.stdout.splitlines()]
    result = json.loads(proc.stdout or proc.stderr)
    if not ok:
        assert result["error"]["code"], result
    return result


def mcp(exe, folder, enabled, calls):
    # One finite conversation per process so a timeout covers blocked reads too.
    # The server must not require a project for standalone DWG operations.
    meta = {"io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": {}}
    requests = [("tools/list", {})] + [
        ("tools/call", {"name": "autocad", "arguments": args}) for args in calls
    ]
    payload = b"".join(json.dumps(dict(jsonrpc="2.0", id=i, method=method,
                                       params={"_meta": meta, **params}),
                                  ensure_ascii=False).encode("utf8") + b"\n"
                       for i, (method, params) in enumerate(requests))
    opts = ["--autocad"] if enabled else []
    responses = run(exe, folder, "mcp", "--root", ".", *opts, data=payload)
    assert [r["id"] for r in responses] == list(range(len(requests)))
    tools = {t["name"]: t for t in responses[0]["result"]["tools"]}
    assert ("autocad" in tools) == enabled
    if not enabled:
        assert responses[1]["error"]["code"] == -32602
        return
    assert "project" not in tools["autocad"]["inputSchema"].get("required", [])
    output = []
    for r in responses[1:]:
        assert "error" not in r, r.get("error")
        body = r["result"]
        value = body["structuredContent"]
        assert json.loads(body["content"][0]["text"]) == value
        assert body["isError"] == ("error" in value)
        output.append(value)
    return output


def code(scan):
    [(handle, value)] = [(e["handle"], attr["text"]) for e in scan["entities"]
                         for attr in e.get("attributes", []) if attr["tag"] == "CODE"]
    return handle, value


def point(actual, expected):
    assert len(actual) >= 2 and math.dist(actual[:2], expected) < 1e-6, (actual, expected)


def check_handle_scan(exe, root, src, stamp):
    """Direct lookup must expose exactly the same entities as the layout scan."""
    stamp_id, original = code(stamp)
    [item] = [e for e in stamp["entities"] if e["handle"] == stamp_id]
    query = dict(action="scan", drawing=src, handle=stamp_id.lower())
    filters = dict(layout=item["layout"].upper(), layer=item["layer"].lower(),
                   type="insert", block=item["block"].lower(), text=original.lower())

    # The fixture writer preserves DXF handles in DWG. BLOCK and ENDBLK
    # markers share a layout owner but are not returned by the layout iterator.
    lines = (root / src).with_suffix(".dxf").read_text("utf8").splitlines()
    tags = [(int(k), v.strip()) for k, v in zip(lines[::2], lines[1::2])]
    hidden = []
    for kind in ("BLOCK", "ENDBLK", "ATTDEF", "ATTRIB"):
        i = tags.index((0, kind))
        assert tags[i + 1][0] == 5
        hidden.append(tags[i + 1][1])
    misses = [dict(query, **{key: "absent"}) for key in filters]
    misses.extend(dict(query, handle=h) for h in [*hidden, "0", "FFFFFFFFFFFFFFFF"])
    hit, past, *empty = mcp(exe, root, True, [
        dict(query, **filters), dict(query, offset=1), *misses,
    ])
    assert hit["entities"] == [item] and hit["total"] == 1 and hit["next"] is None
    assert past["total"] == 1 and past["offset"] == 1 and past["entities"] == [] and past["next"] is None
    for request, response in zip(misses, empty):
        assert response.get("total") == 0 and response["entities"] == [] and response["next"] is None, request
        assert response["sha256"] == stamp["sha256"] and response["layouts"] == stamp["layouts"]
    print("MCP: exact handle, combined filters, offset, missing and nested records OK", flush=True)


def test(exe, base):
    run(exe, base, "setup", "--workspace", "Workspace", "--dwg")
    root = base / "Workspace"
    run(exe, root, "issue", "examples/album.ap", "--dir", "issue/album", "--dwg")
    src, dst, final = "issue/album/model.dwg", "input/Копия 1.dwg", "input/Копия 2.dwg"
    before = digest(root / src)
    layer = "AP-Тест"

    def cad(*args, **kw):
        return run(exe, root, "autocad", *args, **kw)

    cad("status")
    mcp(exe, root, False, [dict(action="status")])
    stamp = cad("scan", src, "--layout", "b_section", "--type", "INSERT")
    assert stamp["sha256"].lower() == before
    stamp_id, original = code(stamp)
    assert original == "УЧ-17-АР"
    check_handle_scan(exe, root, src, stamp)
    model = cad("scan", src, "--layout", "Model", "--type", "INSERT")
    block = next(e["block"] for e in model["entities"] if e["block"].startswith("AP_"))
    actions = [
        dict(op="create_layer", name=layer, color=3),
        dict(op="line", start=[10, 0], end=[20, 0], layer=layer),
        dict(op="circle", center=[500, 300], radius=20, layer=layer),
        dict(op="polyline", points=[[0, 0], [100, 0], [100, 100]], closed=True, layer=layer),
        dict(op="text", at=[0, 300], height=20, value="Зал 1", layer=layer),
        dict(op="insert", at=[800, 900], block=block, layer=layer),
        dict(op="set_attribute", handle=stamp_id, tag="CODE", old=original, value="ТЕСТ-24"),
    ]
    patch = root / "ops.json"
    patch.write_text(json.dumps(actions, ensure_ascii=False), encoding="utf8")
    cmd = ["edit", src, "--patch", patch.name]
    preview = cad(*cmd, "--dry-run")
    assert not preview["committed"] and len(preview["changes"]) == len(actions)
    assert digest(root / src) == before and not (root / dst).exists()
    cad(*cmd, "--out", src, ok=False)
    cad(*cmd, "--out", "../outside.dwg", ok=False)
    assert not (base / "outside.dwg").exists() and digest(root / src) == before
    result = cad(*cmd, "--out", dst)
    assert result["verified"] and result["committed"]
    assert [c["op"] for c in result["changes"]] == [a["op"] for a in actions]
    first = digest(root / dst)
    assert first != before and digest(root / src) == before
    cad(*cmd, "--out", dst, ok=False)
    assert digest(root / dst) == first
    added = cad("scan", dst, "--layer", layer)
    assert added["total"] == 5 and added["sha256"].lower() == first
    assert code(cad("scan", dst, "--type", "INSERT", "--layout", "b_section")) == (stamp_id, "ТЕСТ-24")
    assert code(cad("scan", dst, "--type", "INSERT", "--layout", "z_plan"))[1] == original
    print("CLI: immutable input, dry run, layers, geometry, insertion and sheet attributes OK", flush=True)

    handles = {c["op"]: c["handle"] for c in result["changes"] if c["op"] != "create_layer"}
    assert {e["handle"] for e in added["entities"]} == {handles[a["op"]] for a in actions[1:6]}
    line = handles["line"]
    update = [
        dict(op="set_line", handle=line, start=[0, 0], end=[30, 0]),
        dict(op="rotate", handle=line, base=[0, 0], degrees=90),
        dict(op="scale", handle=line, base=[0, 0], factor=2),
        dict(op="move", handle=line, delta=[10, 20]),
        dict(op="set_color", handle=line, color=5),
        dict(op="copy", handle=line, delta=[100, 0]),
        dict(op="set_radius", handle=handles["circle"], radius=40),
        dict(op="set_text", handle=handles["text"], old="Зал 1", value="Зал 2"),
        dict(op="set_layer", handle=handles["insert"], layer="0"),
        dict(op="delete", handle=handles["polyline"]),
    ]
    edit = dict(action="edit", drawing=dst, operations=update, source_sha256=first)
    reject = [update[0], dict(update[7], old="Неверное ожидаемое значение")]
    stale, wrong, valid, scan, moved = mcp(exe, root, True, [
        dict(edit, out="stale.dwg", source_sha256=before),
        dict(edit, out="partial.dwg", operations=reject),
        dict(edit, out=final),
        dict(action="scan", drawing=final, layer=layer),
        dict(action="scan", drawing=final, handle=handles["insert"]),
    ])
    assert stale["error"]["code"] and wrong["error"]["code"]
    assert not (root / "stale.dwg").exists() and not (root / "partial.dwg").exists()
    assert valid.get("committed") and valid["verified"], valid.get("error")
    assert digest(root / src) == before and digest(root / dst) == first
    assert digest(root / final) == scan["sha256"].lower() != first
    items = {e["handle"]: e for e in scan["entities"]}
    copied = next(c["handle"] for c in valid["changes"] if c["op"] == "copy")
    assert set(items) == {line, copied, handles["circle"], handles["text"]}
    for key, x in [(line, 10), (copied, 110)]:
        point(items[key]["start"], [x, 20])
        point(items[key]["end"], [x, 80])
        assert items[key]["color"] == 5
    assert items[handles["circle"]]["radius"] == 40
    assert items[handles["text"]]["text"] == "Зал 2"
    assert moved["total"] == 1 and moved["entities"][0]["layer"] == "0"
    print("MCP: opt-in, revision guard, atomic rejection, edits, transforms and rescan OK")

    # Branch from the first copy, before its polyline was deleted. Read the
    # existing dimension's override from the DWG, independently of its length.
    third = "input/Копия 3.dwg"
    previous = digest(root / final)
    dim = cad("scan", dst, "--layout", "Model", "--type", "DIMENSION")["entities"][0]
    points = [[0, 0], [150, 0], [150, 150], [0, 150]]
    details = [
        dict(op="dimension", layer=layer, start=[0, 0], end=[300, 400], at=[-100, 200], factor=2),
        dict(op="set_dimension_text", handle=dim["handle"], old=dim["text"], value="L=<>"),
        dict(op="set_polyline", handle=handles["polyline"], points=points, closed=False),
        dict(op="set_text_height", handle=handles["text"], height=32),
        dict(op="arc", layer=layer, center=[20, 30], radius=25, start_degrees=20, end_degrees=120),
    ]
    saved, on_layer, changed = mcp(exe, root, True, [
        dict(edit, operations=details, out=third),
        dict(action="scan", drawing=third, layer=layer),
        dict(action="scan", drawing=third, handle=dim["handle"]),
    ])
    assert saved.get("committed") and saved["verified"], saved.get("error")
    assert [c["op"] for c in saved["changes"]] == [a["op"] for a in details]
    assert digest(root / src) == before and digest(root / dst) == first
    assert digest(root / final) == previous
    assert digest(root / third) == on_layer["sha256"].lower() != first
    rows = {e["handle"]: e for e in on_layer["entities"]}
    assert len(rows) == 7
    aligned = rows[saved["changes"][0]["handle"]]
    assert aligned["type"] == "DIMENSION" and math.isclose(aligned["measurement"], 500)
    [overridden] = changed["entities"]
    assert overridden["text"] == "L=<>" and overridden["measurement"] == dim["measurement"]
    poly = rows[handles["polyline"]]
    assert poly["type"] == "LWPOLYLINE" and poly["vertices"] == 4 and not poly["closed"]
    assert poly["coordinates"] == [x for xy in points for x in xy]
    text = rows[handles["text"]]
    assert text["height"] == 32 and text["text"] == "Зал 1"
    arc = rows[saved["changes"][-1]["handle"]]
    assert arc["type"] == "ARC" and arc["radius"] == 25
    point(arc["point"], [20, 30])
    assert math.isclose(arc["start_angle"], 20) and math.isclose(arc["end_angle"], 120)
    print("MCP: native aligned dimension, override, polyline vertices, text height and arc OK")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run without -O")
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(sys.argv[1]).resolve(strict=True), Path(tmp).resolve())
