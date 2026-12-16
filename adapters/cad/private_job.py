"""Run one typed editing job per private AutoCAD instance, never on a user's tab."""
import argparse
from contextlib import contextmanager
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from nanocad import Refused, checked, digest, project_file, read_file


# No raw commands, UI prompts, file operations, document switches or nested jobs.
ALLOWED = frozenset("""
entity_get entity_copy entity_move entity_rotate entity_scale entity_mirror
entity_trim entity_extend entity_chamfer entity_fillet entity_offset
entity_create_line entity_create_circle entity_create_arc entity_create_polyline
entity_create_text entity_create_mtext entity_create_ellipse entity_create_point
entity_set_properties layer_create layer_set_current block_insert block_get_attributes
block_set_attributes layout_set_current layout_list viewport_list selection_get
solid_box solid_cylinder solid_boolean solid_extrude solid_revolve analysis_measure_entity
""".split())


def validate(steps):
    if not isinstance(steps, list) or not 1 <= len(steps) <= 500:
        raise Refused("Expected a list of 1 to 500 editing steps")
    for step in steps:
        if (not isinstance(step, dict) or set(step)-{"name","arguments"} or
                not isinstance(step.get("name"), str) or step["name"] not in ALLOWED or
                not isinstance(step.get("arguments", {}), dict)):
            raise Refused("Unexpected operation in the isolated job")
    return steps


def require(ok, message):
    if not ok:
        raise Refused(message)


@contextmanager
def private_session(folder):
    import win32com.client as win
    processes = win.GetObject("winmgmts:")
    if list(processes.ExecQuery("SELECT ProcessId FROM Win32_Process WHERE Name='acad.exe'")):
        raise Refused("AutoCAD is already running. A private job needs a separate idle session.")
    app = win.DispatchEx("AutoCAD.Application")
    require(not app.Visible and app.Documents.Count <= 1, "Expected private Automation session")
    base = app.ActiveDocument if app.Documents.Count else app.Documents.Add()
    require(not base.GetVariable("DWGTITLED") and base.ModelSpace.Count == 0 and not app.Visible,
            "Expected an empty starting document")
    tag = folder / "session.dwg"
    require(not tag.exists(), "Use a fresh folder")
    base.SaveAs(str(tag),64)
    time.sleep(1)
    try:
        for _ in range(50):
            try:
                if win.GetActiveObject("AutoCAD.Application").HWND == app.HWND:
                    break
            except Exception:
                pass
            time.sleep(.2)
        else:
            raise Refused("Private COM session not registered")
        yield app
    finally:
        if (not app.Visible and app.Documents.Count==1 and Path(app.ActiveDocument.FullName)==tag
                and app.ActiveDocument.ModelSpace.Count==0):
            app.ActiveDocument.Close(False)
            time.sleep(1)
            if app.Documents.Count==0:
                app.Quit()


def answers(proc, expected):
    rows = [json.loads(line) for line in proc.stdout.splitlines()]
    replies = []
    for i, row in enumerate(rows):
        result = row.get("result", {})
        data = result.get("structuredContent", {})
        require(not row.get("error") and not result.get("isError") and data
                and not any(data.get(k) for k in ("error","errors","refused","failed"))
                and all(data.get(k) is not False for k in ("ok","success","applied")),
                f"CAD step {i+1} failed. No output published.")
        replies.append(data)
    require(not proc.returncode and len(rows)==expected,"Incomplete CAD job")
    return replies


def save_and_check(exe, folder, steps):
    src = folder/"copy.dwg"
    out = folder/"edited.dwg"
    instructions = [dict(name="drawing_open",arguments=dict(path=str(src))),
                    dict(name="system_status",arguments={}), *steps,
                    dict(name="drawing_export_dwg",arguments=dict(path=str(out),version="R2018"))]
    body = json.dumps(instructions, allow_nan=False).encode()
    require(len(body) <= 1024*1024,"Job too large")
    (folder/"actions.json").write_bytes(body)
    with private_session(folder) as app:
        try:
            env = dict(os.environ, CADBEREIT_CAD_HWND=str(app.HWND),
                       CADBEREIT_PYTHON=sys.executable, CAD_PROGID="AutoCAD.Application")
            proc = subprocess.run([exe,"cad","--com","--root",folder,"--request","actions.json"],
                                  env=env, stdin=subprocess.DEVNULL, capture_output=True,
                                  cwd=exe.parent, timeout=360, creationflags=subprocess.CREATE_NO_WINDOW)
            data = answers(proc,len(instructions))
            require(Path(data[1]["bound_document"]["path"])==src and
                    not data[1]["active_document_changed"],"Unexpected document")
            doc = app.ActiveDocument
            require(not app.Visible and Path(doc.FullName)==out and app.Documents.Count==2,
                    "Unexpected result document")
            snapshot = (doc.ModelSpace.Count, doc.Layouts.Count)
            handles = [d["handle"] for d in data[2:-1] if isinstance(d.get("handle"),str)]
            # Some operations consume the tool body or the original. Check the
            # surviving handles against the state immediately before close.
            before = {}
            for h in handles:
                try:
                    before[h] = doc.HandleToObject(h).ObjectName
                except Exception:
                    if not any(h==s.get("arguments",{}).get("tool_handle") for s in steps):
                        raise
            doc.Close(False)
            time.sleep(1)
            doc = app.Documents.Open(str(out), True)
            time.sleep(1)
            require(Path(doc.FullName)==out and doc.ReadOnly and
                    snapshot==(doc.ModelSpace.Count, doc.Layouts.Count), "Reopen mismatch")
            require(all(doc.HandleToObject(h).ObjectName==kind for h,kind in before.items()),
                    "Object mismatch after reopen")
        finally:
            if (not app.Visible and app.Documents.Count==2 and app.GetAcadState().IsQuiescent
                    and Path(app.ActiveDocument.FullName) in (src,out)):
                app.ActiveDocument.Close(False)
                time.sleep(1)
    return dict(model_count=snapshot[0], layouts=snapshot[1], handles=before)


def run(exe, root, source, request, out):
    root = checked(Path(root).absolute(),folder=True)
    src = project_file(root, source, ".dwg")
    dst = project_file(root, out, ".dwg",new=True)
    raw = read_file(src,512*1024*1024)
    require(raw.startswith(b"AC10"), "Expected DWG")
    steps = validate(json.loads(read_file(project_file(root,request,".json"),1024*1024)))
    with tempfile.TemporaryDirectory(dir=root,prefix="ap-job-") as temp:
        folder = Path(temp)
        (folder/"copy.dwg").write_bytes(raw)
        info = save_and_check(exe.resolve(strict=True),folder,steps)
        dwg = folder/"edited.dwg"
        result = read_file(dwg,512*1024*1024)
        require(result.startswith(b"AC1032") and read_file(src,512*1024*1024)==raw, "File mismatch")
        project_file(root,out,".dwg",new=True)
        os.link(dwg,dst)
    return dict(verified=True, out=out, source_sha256=digest(raw), dwg_sha256=digest(result), **info)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--exe",type=Path,default=Path(__file__).resolve().parents[2]/"bin/windows-x64/cadbereit.exe")
    for arg in ("root","source","request","out"):
        cli.add_argument("--"+arg,required=True)
    try:
        print(json.dumps(run(**vars(cli.parse_args()))))
    except (Refused,ValueError,OSError,subprocess.TimeoutExpired) as exc:
        print(json.dumps(dict(verified=False,error=str(exc))))
        sys.exit(1)
