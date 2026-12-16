"""Add an editable SPDS form 3 to prepared paper layouts, in a new DWG.
Requires full AutoCAD for Windows, pywin32 and GOST 2.304 type A.
Coordinates are in paper millimetres. Reserve the stamp and margins before use.
"""
import argparse
import gc
import os
import hashlib
import json
from pathlib import Path
import tempfile

import pythoncom
from win32com.client import GetActiveObject, VARIANT

STAMP = "AP_STAMP_F3"
STYLE = "AP_GOST_A"
FONT = "GOST2304A.ttf"
FAMILY = "GOST 2.304 type A"
LAYER = "AP_SPDS"
SIZES = {"A0": (841, 1189), "A1": (594, 841), "A2": (420, 594),
         "A3": (297, 420), "A4": (210, 297)}


def point(x, y):
    return VARIANT(pythoncom.VT_ARRAY | pythoncom.VT_R8, (float(x), float(y), 0.0))


def rule(block, x, y, u, v, weight=50):
    line = block.AddLine(point(x, y), point(u, v))
    line.Layer = "0"
    line.Lineweight = weight
    line.Color = 256


def caption(block, x, y, text, height=2.5, *, field=None, angle=0, width=1.0):
    p = point(x, y)
    if field:
        item = block.AddAttribute(height, 0, field, p, field, text)
    else:
        item = block.AddText(text, p, height)
    item.Layer = "0"
    item.StyleName = STYLE
    item.Color = 256
    item.Height = height
    item.ScaleFactor = width
    item.Rotation = angle
    item.Alignment = 10
    item.TextAlignmentPoint = p


def stamp(db):
    b = db.Blocks.Add(point(0, 0), STAMP)
    # Right and bottom edges are part of the border.
    rule(b, 0, 55, 185, 55)
    for x in (0, 20, 40, 55, 65):
        rule(b, x, 0, x, 55)
    for x in (10, 30):
        rule(b, x, 30, x, 55)
    for y in range(5, 55, 5):
        rule(b, 0, y, 65, y, 50 if y in (30, 35) else 25)
    for y in (15, 30, 45):
        rule(b, 65, y, 185, y)
    rule(b, 135, 0, 135, 30)
    for x in (150, 165):
        rule(b, x, 15, x, 30)
    rule(b, 135, 25, 185, 25)
    for i, (x, label) in enumerate(zip((5, 15, 25, 35, 47.5, 60),
                                      ("Изм.", "Кол.уч.", "Лист", "№ док.", "Подп.", "Дата")), 1):
        caption(b, x, 32.5, label, width=.9 if i in (2, 4) else 1.)
        for k in range(1, 5):
            caption(b, x, 57.5 - 5*k, "", field=f"REV_{k}_{i}")
    for i, role in enumerate(("Разраб.", "Пров.", "", "", "Н. контр.", ""), 1):
        y = 32.5 - 5*i
        for x, name in ((10, "ROLE"), (30, "NAME"), (47.5, "SIGNATURE"), (60, "DATE")):
            caption(b, x, y, role if name == "ROLE" else "", field=f"{name}_{i}")
    for x, label, field in ((142.5, "Стадия", "STAGE"), (157.5, "Лист", "NUMBER"),
                             (175, "Листов", "TOTAL")):
        caption(b, x, 27.5, label)
        caption(b, x, 20, "", 3.5, field=field)
    for x, y, h, field in ((125, 50, 5, "CODE"), (125, 37.5, 5, "OBJECT"),
                           (100, 22.5, 3.5, "SECTION"), (100, 10.5, 3.5, "TITLE"),
                           (100, 4.5, 3.5, "TITLE_LINE2"), (160, 7.5, 3.5, "ORGANIZATION")):
        caption(b, x, y, "", h, field=field)
    return b


def frame(db, size, w, h):
    b = db.Blocks.Add(point(0, 0), "AP_FRAME_" + size + ("_L" if w > h else "_P"))
    r, t = w - 5, h - 5
    for x in (20, r):
        rule(b, x, 5, x, t)
    for y in (5, t):
        rule(b, 20, y, r, y)
    # Additional fields for the archive, along the binding edge.
    for x in (8, 13):
        rule(b, x, 5, x, 90)
    for y in (5, 30, 65, 90):
        rule(b, 8, y, 20, y)
    for y, label, tag in ((17.5, "Инв. № подл.", "INVENTORY"),
                          (47.5, "Подп. и дата", "ARCHIVE_DATE"),
                          (77.5, "Взам. инв. №", "REPLACES")):
        caption(b, 10.5, y, label, angle=1.57079632679)
        caption(b, 16.5, y, "", field=tag, angle=1.57079632679)
    caption(b, r - 15, 2.5, "Формат А" + size[-1])
    return b


def agreement(db):
    b = db.Blocks.Add(point(0, 0), "AP_AGREEMENT")
    for x in (5, 10, 15):
        rule(b, x, 95, x, 160)
    for y in (95, 115, 135, 150, 160):
        rule(b, 10 if y not in (95, 160) else 5, y, 20, y)
    caption(b, 7.5, 127.5, "Согласовано", angle=1.57079632679)
    for j, x in enumerate((12.5, 17.5), 1):
        for i, y in enumerate((105, 125, 142.5, 155), 1):
            caption(b, x, y, "", field=f"AGREE_{j}_{i}", angle=1.57079632679)
    return b


def prepare(db, layouts, size="A1", portrait=False, first=True):
    """Add blank frames to the selected, already cleared layouts of a staged copy."""
    w, h = SIZES[size]
    if not portrait:
        w, h = h, w
    if not layouts or len(set(layouts)) != len(layouts):
        raise ValueError("Supply unique paper layouts")
    pages = [db.Layouts.Item(n) for n in layouts]
    for page in pages:
        if page.ModelType or page.PaperUnits != 1 or page.PlotType != 5:
            raise ValueError(f"{page.Name}: expected a layout plotted in millimetres")
        media = page.CanonicalMediaName
        dims = (h, w) if page.PlotRotation in (1, 3) else (w, h)
        if f"{dims[0]:.2f}_x_{dims[1]:.2f}" not in media:
            raise ValueError(f"{page.Name}: check paper size and orientation ({media})")
    if any(b.Name.upper().startswith(("AP_FRAME_", "AP_STAMP_", "AP_AGREEMENT")) for b in db.Blocks):
        raise ValueError("This drawing already has CADBereit or CADBereit frames. Edit attributes instead.")
    if any(layer.Name.upper() == LAYER for layer in db.Layers):
        raise ValueError("Layer name already reserved")
    if any(s.Name.upper() == STYLE for s in db.TextStyles):
        raise ValueError("Text style name already reserved")
    db.Layers.Add(LAYER).Color = 7
    style = db.TextStyles.Add(STYLE)
    style.FontFile = str(Path(os.environ["WINDIR"])/"Fonts"/FONT)
    style.SetFont(FAMILY, False, False, 204, 0)
    if Path(style.FontFile).name.lower() != FONT.lower():
        raise ValueError("GOST type A font was substituted")
    border, form = frame(db, size, w, h), stamp(db)
    agree = agreement(db) if first else None
    stamps = {}
    for i, layout in enumerate(pages):
        sheet = layout.Block
        for block, p in ((border, point(0, 0)), (form, point(w-190, 5)),
                         (agree if i == 0 else None, point(0, 0))):
            if block is None:
                continue
            ref = sheet.InsertBlock(p, block.Name, 1., 1., 1., 0.)
            ref.Layer = LAYER
            if block is form:
                stamps[layout.Name] = ref.Handle
    return stamps


def create(src, dst, layouts, size, portrait, first, core):
    if not (Path(os.environ["WINDIR"])/"Fonts"/FONT).is_file():
        raise FileNotFoundError(FONT)
    if src.suffix.lower() != ".dwg" or dst.suffix.lower() != ".dwg" or dst.exists():
        raise ValueError("Use a source DWG and an unused output DWG path")
    data = src.read_bytes()
    if not data.startswith(b"AC10") or len(data) > 64*1024*1024:
        raise ValueError("Expected a DWG up to 64 MiB")
    app = GetActiveObject("AutoCAD.Application")
    if not app.GetAcadState().IsQuiescent:
        raise RuntimeError("Wait for AutoCAD to finish the current command")
    prog = "ObjectDBX.AxDbDocument." + app.Version.split(".")[0]
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as name:
        work = Path(name)
        (work/"base.dwg").write_bytes(data)
        db = app.GetInterfaceObject(prog)
        try:
            db.Open(str(work/"base.dwg"))
            ids = prepare(db, layouts, size, portrait, first)
            db.SaveAs(str(work/"out.dwg"))
        finally:
            del db
            gc.collect()
        check = app.GetInterfaceObject(prog)
        try:
            check.Open(str(work/"out.dwg"))
            for key, handle in ids.items():
                if check.HandleToObject(handle).Name != STAMP:
                    raise RuntimeError(f"Missing stamp on {key}")
        finally:
            del check
            gc.collect()
        report = align(work/"out.dwg", work/"aligned.dwg", core)
        result = (work/"aligned.dwg").read_bytes()
        if src.read_bytes() != data:
            raise RuntimeError("The original changed during processing")
        with dst.open("xb") as target:
            target.write(result)
        return {"stamps": ids, **report}


ALIGN = r"""(setq apn 0 aplist nil)
(defun apcollect (e types stop / d i) (setq i 0) (while (and (< i 256) (setq e (entnext e)) (not (member (cdr (assoc 0 (setq d (entget e)))) stop))) (setq i (1+ i)) (if (member (cdr (assoc 0 d)) types) (setq aplist (cons e aplist)))))
(defun apblock (key / e) (if (setq e (tblobjname "BLOCK" key)) (apcollect e '("ATTDEF" "TEXT") '("ENDBLK"))))
(defun apref (r) (if (= (cdr (assoc 66 (entget r))) 1) (apcollect r '("ATTRIB") '("SEQEND"))))
(defun aprefs (s / i) (if s (progn (setq i 0) (repeat (sslength s) (apref (ssname s i)) (setq i (1+ i))))))
(foreach k '("AP_STAMP_F3" "AP_AGREEMENT" "AP_FRAME_A0_L" "AP_FRAME_A1_L" "AP_FRAME_A2_L" "AP_FRAME_A3_L" "AP_FRAME_A4_L" "AP_FRAME_A0_P" "AP_FRAME_A1_P" "AP_FRAME_A2_P" "AP_FRAME_A3_P" "AP_FRAME_A4_P") (apblock k))
(aprefs (ssget "_X" '((0 . "INSERT") (2 . "AP_FRAME_*,AP_STAMP_F3,AP_AGREEMENT") (8 . "AP_SPDS"))))
(foreach apitem aplist (if (and (= "AP_GOST_A" (cdr (assoc 7 (entget apitem)))) (entmod (entget apitem))) (setq apn (1+ apn))))
_.REGENALL
(princ (strcat "\nAPALIGN_" (itoa apn) "_OK\n"))
_.AUDIT
_No
_.QSAVE
_.QUIT
_Yes
"""


def align(src, dst, core, handles=None):
    """Use the native text engine to recalculate alignment after ObjectDBX edits."""
    import re
    import subprocess
    if src.suffix.lower() != ".dwg" or dst.suffix.lower() != ".dwg" or dst.exists():
        raise ValueError("Supply DWG paths and an unused destination")
    data = src.read_bytes()
    if not data.startswith(b"AC10") or len(data) > 64*1024*1024:
        raise ValueError("Expected a DWG up to 64 MiB")
    with tempfile.TemporaryDirectory() as name:
        work = Path(name)
        dwg = work/"source.dwg"
        dwg.write_bytes(data)
        scr = work/"align.scr"
        program = ALIGN
        minimum = 133
        if handles is not None:
            if not handles or not all(re.fullmatch(r"[a-fA-F0-9]{1,16}", h) for h in handles):
                raise ValueError("Invalid stamp references")
            # With existing frames, update just the selected inserts.
            program = "\n".join(line for line in ALIGN.splitlines()
                                if not line.startswith(("(foreach k ", "(aprefs (ssget ")))
            refs = "\n".join(f'(apref (handent "{h}"))' for h in handles)
            program = program.replace("(foreach apitem ", refs + "\n(foreach apitem ") + "\n"
            minimum = 57 * len(handles)
        scr.write_text(program, encoding="ascii")
        proc = subprocess.run([core, "/i", dwg, "/s", scr], cwd=work, stdin=subprocess.DEVNULL,
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=100,
                              creationflags=subprocess.CREATE_NO_WINDOW)
        log = proc.stdout.decode("utf-16le", errors="replace")
        counts = re.findall(r"APALIGN_(\d+)_OK", log)
        audit = re.findall(r"(?:Всего найдено ошибок:\s*|Total errors found\s*:?\s*)(\d+)", log, re.I)
        if (proc.returncode or not counts or int(counts[0]) < minimum or audit != ["0"]
                or re.search(r";\s*(ошибка|error):|Неизвестная команда", log, re.I)):
            raise ValueError("Native alignment or drawing audit failed: " + str((proc.returncode,counts,audit)))
        result = dwg.read_bytes()
        if data == result or src.read_bytes() != data:
            raise RuntimeError("Alignment did not save or the input changed")
        with dst.open("xb") as target:
            target.write(result)
        return {"aligned": int(counts[0]), "audit": 0, "sha256": hashlib.sha256(result).hexdigest()}


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("source", type=Path)
    cli.add_argument("out", type=Path)
    cli.add_argument("--layout", action="append")
    cli.add_argument("--size", choices=SIZES, default="A1")
    cli.add_argument("--portrait", action="store_true")
    cli.add_argument("--continuation", action="store_true")
    cli.add_argument("--align", action="store_true")
    cli.add_argument("--core", type=Path)
    a = cli.parse_args()
    if not a.core or not a.core.is_absolute() or a.core.name.lower() != "accoreconsole.exe" or not a.core.is_file():
        cli.error("Supply the full path to accoreconsole.exe via --core")
    if a.align:
        report = align(a.source, a.out, a.core)
    else:
        if not a.layout:
            cli.error("Specify one or more --layout names")
        report = create(a.source, a.out, a.layout, a.size, a.portrait, not a.continuation, a.core)
    print(json.dumps(report, ensure_ascii=False))