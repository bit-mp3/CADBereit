"""Opt-in live acceptance test. Only use trusted DWGs containing model block references.
Requires AutoCAD to be closed. Uses a separate COM session, saves new R2018 files
and verifies geometry after reopening. Do not interact with AutoCAD during the run.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import win32com.client

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"adapters/cad"))
from private_job import private_session


def check(ok, text):
    if not ok:
        raise AssertionError(text)


def run(exe, drawings, folder, first_handle=None):
    methods = set()
    for i, original in enumerate(drawings):
        sub = folder / ("job-" + str(i))
        sub.mkdir()
        with private_session(sub) as app:
            exercise(exe, [original], sub, first_handle if i == 0 else None, app)
        methods.update(json.loads((sub/"live.json").read_text("utf8")))
        if i+1 < len(drawings):
            time.sleep(4)
    (folder/"live.json").write_text(json.dumps(sorted(methods)), encoding="utf8")


def exercise(exe, drawings, folder, first_handle, app):

    def idle():
        for _ in range(60):
            try:
                if app.GetAcadState().IsQuiescent:
                    return
            except Exception:
                pass
            time.sleep(.15)
        raise RuntimeError("AutoCAD busy")

    def snapshot():
        return (app.Documents.Count, app.ActiveDocument.FullName, app.ActiveDocument.Saved,
                app.ActiveDocument.ModelSpace.Count, app.ActiveDocument.ActiveLayout.Name)

    def verify(path):
        for _ in range(32):
            idle()
            try:
                doc = app.ActiveDocument
                check(app.Documents.Count == before[0]+1 and Path(doc.FullName).resolve() == path
                      and not doc.ReadOnly and not doc.GetVariable("CMDACTIVE"), "Unexpected active document")
                return doc
            except (AttributeError, win32com.client.pythoncom.com_error):
                time.sleep(.15)
        raise RuntimeError("Cannot verify AutoCAD tab")

    idle()
    before = snapshot()
    methods = set()
    env = dict(os.environ, CADBEREIT_PYTHON=sys.executable, CAD_PROGID="AutoCAD.Application",
               CADBEREIT_CAD_HWND=str(app.HWND))
    with subprocess.Popen([exe, "mcp", "--root", folder, "--cad-full", "--cad-com", "--autocad"],
                          env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          creationflags=subprocess.CREATE_NO_WINDOW) as proc:
        seq = 0

        def rpc(method, params, notify=False):
            nonlocal seq
            seq += 1
            q = dict(jsonrpc="2.0", method=method, params=params)
            if not notify:
                q["id"] = seq
            proc.stdin.write(json.dumps(q).encode()+b"\n")
            proc.stdin.flush()
            if not notify:
                msg = json.loads(proc.stdout.readline())
                check(msg.get("id") == seq and "result" in msg, method)
                return msg["result"]

        def c(tool, **kw):
            if tool not in ("system_status", "drawing_open"):
                verify(current)
            raw = rpc("tools/call", dict(name=tool, arguments=kw))
            check(not raw.get("isError"), f'{tool}: {str(raw.get("content"))[:300]}')
            ans = raw.get("structuredContent", {})
            check(ans and not ans.get("error") and ans.get("ok") is not False
                  and ans.get("applied") is not False, f"{tool}: {str(ans)[:300]}")
            methods.add(tool)
            return ans

        def ident():
            st = c("system_status")
            check(st["backend"] == "com" and not st["active_document_changed"] and
                  Path(st["bound_document"]["path"]).resolve() == current, "MCP document changed")
            return verify(current)

        def open_copy(path):
            nonlocal current
            check(snapshot() == before and path.parent == folder, "Document list changed")
            current = path
            c("drawing_open", path=str(path))
            time.sleep(1.25)
            return ident()

        def close_copy():
            ident()
            time.sleep(1)
            c("document_close", name_or_path=str(current), discard=True)
            time.sleep(1)
            idle()
            check(snapshot() == before, "Original tab changed")

        def line(x1, y1, x2, y2):
            return c("entity_create_line", x1=x1, y1=y1, x2=x2, y2=y2, layer=layer)["handle"]

        owned = set()
        current = None
        try:
            rpc("initialize", dict(protocolVersion="2025-11-25", capabilities={},
                                   clientInfo={"name": "live-check", "version": "1"}))
            rpc("notifications/initialized", {}, True)
            check(len(rpc("tools/list", {})["tools"]) == 254, "Expected 248 CAD + 6 native")
            st = c("system_status")
            check(st["connected"] and st["backend"] == "com" and not st["unsafe_mode"], "COM unavailable")
            print("Attached", st["autocad_version"], "original tab recorded", flush=True)
            for i, original in enumerate(drawings):
                digest = hashlib.sha256(original.read_bytes()).digest()
                source, out = folder/f"source-{i}.dwg", folder/f"edited-{i}.dwg"
                check(not source.exists() and not out.exists(), "Use a fresh folder")
                owned.update([source, out])
                shutil.copyfile(original, source)
                doc = open_copy(source)
                count = doc.ModelSpace.Count
                layouts = c("layout_list")
                vps = c("viewport_list")
                print("Copy", i, count, "model entities", doc.Layouts.Count, "layouts",
                      len(vps.get("viewports", [])), "viewports", flush=True)
                if not doc.ActiveLayout.ModelType:
                    c("layout_set_current", name=next(l.Name for l in doc.Layouts if l.ModelType))
                check(doc.ActiveLayout.ModelType, "Model tab")
                if i == 0:
                    check(c("system_launch", visible=bool(app.Visible))["attached"], "Expected existing app")
                    time.sleep(1)
                    ident()
                    c("system_preferences_get", keys=["Display.CursorSize"])
                    c("system_prompt_message", text="CADBereit, проверка рабочей копии DWG")
                    c("system_run_command", command="_.REGEN")
                    old = doc.GetVariable("USERS1")
                    check(c("system_run_lisp", expression="(+ 40 2)")["result"] == "42", "LISP")
                    check(doc.GetVariable("USERS1")==old,"AutoLISP result slot not restored")
                    c("selection_get")
                ref = (doc.HandleToObject(first_handle) if i == 0 and first_handle else
                       next(x for x in doc.ModelSpace if x.ObjectName == "AcDbBlockReference"))
                handle, name, pos = ref.Handle, ref.Name, ref.InsertionPoint
                c("entity_get", handle=handle)
                clone = c("entity_copy", handle=handle, dx=1000, dy=0)["handle"]
                check(doc.HandleToObject(clone).Name == name and
                      abs(doc.HandleToObject(clone).InsertionPoint[0]-pos[0]-1000)<1e-5, "Block copy")
                print("Block copy OK", handle, clone, flush=True)
                layer = "AP-TEST-"+folder.name[-6:]
                c("layer_create", name=layer, color=4)
                base, cutter = line(0,0,100,0), line(70,-40,70,25)
                c("entity_trim", target_handle=base, cutter_handle=cutter, keep_x=30, keep_y=0)
                offset = c("entity_offset", handle=cutter, distance=15)["handle"]
                check(abs(abs(doc.HandleToObject(offset).StartPoint[0]-70)-15)<1e-5,"Offset distance")
                extline = line(0,200,30,200)
                c("entity_extend",target_handle=extline,boundary_handle=line(55,180,55,230),end_x=30,end_y=200)
                check(abs(doc.HandleToObject(extline).Length-55)<1e-5,"Extension length")
                bevel = c("entity_chamfer", handle1=line(110,200,180,200), handle2=line(180,200,180,260),
                          dist1=3, dist2=4)["handle"]
                check(abs(doc.HandleToObject(bevel).Length-5)<1e-5,"Chamfer length")
                arc = c("entity_fillet", handle1=line(110,0,180,0), handle2=line(180,0,180,60), radius=12)["handle"]
                check(abs(doc.HandleToObject(arc).Radius-12)<1e-6, "Fillet radius")
                c("view_zoom_window", x1=-50, y1=-50, x2=265, y2=160)
                h = doc.GetVariable("VIEWSIZE")
                c("view_zoom_extents")
                check(abs(doc.GetVariable("VIEWSIZE")-h)>1e-3, "View unchanged")
                print("Trim, offset, fillet, zoom OK", flush=True)
                if i == 0:
                    box = c("solid_box", cx=0, cy=0, cz=0, length=10, width=20, height=30)["handle"]
                    measure = c("analysis_measure_entity", handle=box)
                    check(math.isclose(measure["volume"], 6000), "Expected 6000 cubic units")
                    tool = c("solid_cylinder", cx=0, cy=0, cz=0, radius=2, height=60)["handle"]
                    c("solid_boolean", target_handle=box, tool_handle=tool, operation="subtract")
                    circle = c("entity_create_circle", cx=100, cy=20, radius=5)["handle"]
                    ext = c("solid_extrude", profile_handle=circle, height=15)["handle"]
                    profile = c("entity_create_circle", cx=200, cy=30, radius=4)["handle"]
                    rev = c("solid_revolve", profile_handle=profile, axis_x1=0, axis_y1=0,
                            axis_x2=1, axis_y2=0)["handle"]
                    volumes = {box:6000-120*math.pi, ext:375*math.pi, rev:960*math.pi**2}
                n = doc.ModelSpace.Count
                check(n>count and not out.exists(), "Missing edits")
                c("drawing_export_dwg", path=str(out), version="R2018")
                current = out
                ref = doc = None
                close_copy()
                check(out.read_bytes()[:6] == b"AC1032", "Expected R2018")
                time.sleep(.8)
                doc = open_copy(out)
                check(n == doc.ModelSpace.Count and doc.HandleToObject(clone).Name == name, "Lost entities")
                check(abs(doc.HandleToObject(arc).Radius-12)<1e-6, "Lost fillet")
                check(abs(doc.HandleToObject(base).Length-70)<1e-6, "Lost trim")
                check(len(c("layout_list")["layouts"])==len(layouts["layouts"]), "Lost layouts")
                if i == 0:
                    for handle, value in volumes.items():
                        obj = doc.HandleToObject(handle)
                        check(obj.ObjectName == "AcDb3dSolid" and math.isclose(obj.Volume,value,rel_tol=1e-5),
                              f"Solid {handle} expected {value}, got {obj.Volume}")
                    print("Three native ACIS volumes verified", flush=True)
                ref = obj = doc = None
                close_copy()
                check(all(hashlib.sha256(p.read_bytes()).digest() == digest for p in (original,source)), "Source changed")
                print("Reopen verified", n, "model entities, originals intact", flush=True)
                (folder/f"case-{i}.json").write_text(json.dumps(sorted(methods)), encoding="utf8")
            (folder/"live.json").write_text(json.dumps(sorted(methods)), encoding="utf8")
            print(len(methods), "live tools", sorted(methods), flush=True)
        finally:
            proc.stdin.close()
            try:
                proc.wait(timeout=12)
            except subprocess.TimeoutExpired:
                proc.terminate()
            idle()
            if app.Documents.Count == before[0]+1 and Path(app.ActiveDocument.FullName).resolve() in owned:
                app.ActiveDocument.Close(False)
                idle()
            check(snapshot()==before, "Check original document")
            print("Initial empty document preserved", flush=True)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("exe", type=Path)
    cli.add_argument("--live", required=True, nargs="+", type=Path)
    cli.add_argument("--work", required=True, type=Path)
    cli.add_argument("--first-handle", help="Existing INSERT in first file to avoid scanning large drawings")
    args = cli.parse_args()
    folder = Path(tempfile.mkdtemp(prefix="ap-live-", dir=args.work.resolve(strict=True)))
    print("Working folder", folder, flush=True)
    run(args.exe.resolve(strict=True), args.live, folder, args.first_handle)
