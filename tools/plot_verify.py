"""Round-trip trusted model DXFs through AutoCAD Core Console and plot A3 proofs.

Python 3.10+, ezdxf, Pillow, Poppler pdftoppm. The five CB01..CB05 model
windows reproduce the benchmark. Other models use extents or --frame X Y FACTOR
(model units per paper mm, window centred on X,Y). Never edit the original.
"""
import argparse
import collections
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

import ezdxf
from ezdxf import bbox
from PIL import Image, ImageChops

FRAMES = {
    "CB01": (4200, 2350, 34), "CB02": (2400, 1500, 20.5),
    "CB03": (3800, 1850, 26), "CB04": (3800, 1850, 26), "CB05": (110, 70, .68),
}
MEDIA = {"ru": "ISO без полей A3 (420.00 x 297.00 мм)",
         "en": "ISO full bleed A3 (420.00 x 297.00 MM)"}
SAVE = '''(setvar "FILEDIA" 0)
_.SAVEAS
_2018
proof.dwg
(princ "\\nCB_STORED\\n")
_.QUIT
_Yes
'''
SCAN = r'''(setvar "TILEMODE" 1)
(setvar "BACKGROUNDPLOT" 0)
(setvar "FILEDIA" 0)
(setvar "CMDECHO" 1)
(princ (strcat "\nCB_VER|" (getvar "ACADVER") "|" (itoa (getvar "INSUNITS")) "\n"))
(setq all (ssget "_X" '((410 . "Model"))) i 0)
(repeat (sslength all) (setq d (entget (ssname all i)) i (1+ i)) (princ (strcat "\nCB_OBJ|" (cdr (assoc 0 d)) "|" (cdr (assoc 5 d)) "|")) (if (= (cdr (assoc 0 d)) "DIMENSION") (princ (rtos (cdr (assoc 42 d)) 2 8))) (princ "\n"))
_.AUDIT
_No
'''


def windows(frame):
    x, y, f = frame
    if not all(map(math.isfinite, frame)) or not f > 0:
        raise ValueError("Invalid frame")
    return [f"{x + i*210*f:.12g},{y + i*148.5*f:.12g}" for i in (-1, 1)]


def automatic_frame(src):
    bounds = bbox.extents(ezdxf.readfile(src).modelspace(), fast=True)
    if not bounds.has_data:
        raise ValueError("No visible model objects")
    # Leave at least 5% clear space at each edge, including annotation extents.
    return (bounds.center.x, bounds.center.y,
            max(bounds.size.x / 378, bounds.size.y / 267.3))


def console(core, path, commands, marker):
    script = path.with_suffix(".scr")
    script.write_text(commands, encoding="cp1251")
    proc = subprocess.run([core, "/i", path, "/s", script], cwd=path.parent,
                          stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, timeout=120,
                          creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    log = proc.stdout.decode("utf-16le", errors="replace").replace("\r", "\n")
    if proc.returncode or f"\n{marker}\n" not in log:
        last = [s.strip() for s in log.splitlines() if s.strip()][-8:]
        raise RuntimeError(f"AutoCAD {path.suffix} failure ({proc.returncode}): " + " ".join(last)[-550:])
    return log


def verify_dwg(log, doc):
    errors = re.findall(r"(?:Всего найдено ошибок|Total errors found)\s*:?\s*(\d+)", log, re.I)
    version = re.search(r"^CB_VER\|([^|\n]+)\|(\d+)", log, re.M)
    read = re.findall(r"^CB_OBJ\|(\w+)\|(\w+)\|([0-9.,-]*)", log, re.M)
    if not errors or any(map(int, errors)) or not version or version[2] != "4":
        raise ValueError("Missing or failed AutoCAD AUDIT or wrong units")
    expected = collections.Counter((e.dxftype(), e.dxf.handle.upper()) for e in doc.modelspace())
    if not expected or expected != collections.Counter((kind, key) for kind, key, _ in read):
        raise ValueError("DWG model object handles/types differ from DXF")
    values = {k: float(s.replace(",", ".")) for t, k, s in read if t == "DIMENSION"}
    for e in doc.modelspace().query("DIMENSION"):
        if not math.isclose(e.get_measurement(), values[e.dxf.handle.upper()], abs_tol=.001):
            raise ValueError("Dimension changed: " + e.dxf.handle)
    return dict(autocad=version[1], audit=0, units="mm",
                counts=collections.Counter(o[0] for o in read), dimensions=values,
                substitutions=len(re.findall(r"Подстановка \[|Substituting \[", log)))


def scan_image(image, frame, doc):
    """Ink and clipping checks. This is not a glyph-level or engineering review."""
    w, h = image.size
    if w < 1000 or abs(w/h - 420/297) > .005:
        raise ValueError("Plot is not A3 landscape")
    channels = image.convert("RGB").split()
    chroma = ImageChops.lighter(ImageChops.difference(channels[0], channels[1]),
                               ImageChops.difference(channels[1], channels[2]))
    colors = sum(chroma.histogram()[5:])
    ink = image.convert("L").point(lambda x: 255 if x < 225 else 0)
    box = ink.getbbox()
    if not box or sum(ink.histogram()[1:]) < 100:
        raise ValueError("Blank plot")
    if min(box[0], box[1], w-box[2], h-box[3]) < 2:
        raise ValueError("Plot touches the edge, possible clipping")
    x, y, scale = frame
    hits, missing = [], []
    for e in doc.modelspace().query("TEXT"):
        # The rendered label should have visible ink at the declared placement.
        # Centred, horizontal model labels only. Report coverage explicitly.
        if (e.dxf.halign, e.dxf.valign, e.dxf.rotation) != (1, 2, 0):
            continue
        p = e.dxf.align_point
        px = (.5 + (p.x-x)/(420*scale))*w
        py = (.5 - (p.y-y)/(297*scale))*h
        size = e.dxf.height*w/(420*scale)
        if not (0 < px < w and 0 < py < h and 0 < size < h):
            missing.append(e.dxf.handle)
            continue
        area = (max(0, int(px-size)), max(0, int(py-.55*size)),
                min(w, math.ceil(px+size)), min(h, math.ceil(py+.55*size)))
        (hits if ink.crop(area).getbbox() else missing).append(e.dxf.handle)
    return dict(ink_box=box, colored_pixels=colors, label_regions=len(hits),
                missing_label_regions=missing, model_texts=len(doc.modelspace().query("TEXT")))


def hashfile(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def check_window(doc, frame):
    """A blank strip at an edge cannot detect an object wholly outside the plot."""
    bounds = bbox.extents(doc.modelspace())
    x, y, scale = frame
    windows(frame)
    if (not bounds.has_data or bounds.extmin.x < x-210*scale
            or bounds.extmax.x > x+210*scale or bounds.extmin.y < y-148.5*scale
            or bounds.extmax.y > y+148.5*scale):
        raise ValueError("Plot window excludes model geometry")


def proof(src, folder, core, renderer, lang, frame):
    model = folder / "input.dxf"
    shutil.copyfile(src, model)
    doc = ezdxf.readfile(model)
    if doc.header.get("$INSUNITS") != 4 or doc.audit().errors:
        raise ValueError("Invalid DXF or units other than mm")
    check_window(doc, frame)
    console(core, model, SAVE, "CB_STORED")
    dwg = folder / "proof.dwg"
    with dwg.open("rb") as f:
        if f.read(6) != b"AC1032":
            raise ValueError("Unexpected DWG signature")
    # Open a second copy, so the plotted file cannot be changed by background commands.
    copy = folder / "readback.dwg"
    shutil.copyfile(dwg, copy)
    window = windows(frame)
    commands = ["_.ZOOM", "_W", *window, "_.-PLOT", "_Yes", "", "DWG To PDF.pc3",
                MEDIA[lang], "_Millimeters", "_Landscape", "_No", "_Window", *window,
                "_Fit", "_Center", "_Yes", "monochrome.ctb", "_Yes", "_As",
                "proof.pdf", "_No", "_Yes", '(princ "\\nCB_PLOTTED\\n")', "_.QUIT", "_Yes", ""]
    report = verify_dwg(console(core, copy, SCAN + "\n".join(commands), "CB_PLOTTED"), doc)
    pdf = folder / "proof.pdf"
    if not pdf.read_bytes().startswith(b"%PDF-"):
        raise ValueError("Missing PDF")
    subprocess.run([renderer, "-singlefile", "-scale-to", "2600", "-png", pdf, folder/"proof"],
                   check=True, timeout=60, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                   creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    with Image.open(folder/"proof.png") as image:
        report.update(scan_image(image, frame, doc))
    return report


def process(src, opts):
    key = src.stem
    frame = opts.frame or FRAMES.get(key.upper()) or automatic_frame(src)
    windows(frame)
    target = opts.out / (key + ".json")
    outputs = {ext: opts.out/(key + "." + ext) for ext in ("dwg", "pdf", "png")}
    report = dict(name=key, sha256=hashfile(src), frame=list(frame), language=opts.language,
                  helper=hashfile(Path(__file__)), core=str(opts.core), status="failed")
    owned = {}
    if target.exists() and opts.resume:
        prior = json.loads(target.read_text(encoding="utf-8"))
        if any(prior.get(k) != v for k, v in report.items() if k != "status"):
            raise ValueError("Inputs changed, specify a new --out folder")
        if any(p.exists() and hashfile(p) != prior.get("files", {}).get(k) for k, p in outputs.items()):
            raise ValueError("Output modified, specify a new --out folder")
        owned = prior.get("files", {})
        if prior.get("status") in ("plotted", "review") and all(p.exists() for p in outputs.values()):
            return prior
    elif target.exists() or any(p.exists() for p in outputs.values()):
        raise FileExistsError("Use a new --out folder or --resume")
    try:
        with tempfile.TemporaryDirectory(dir=opts.out, prefix="cad-") as temp:
            folder = Path(temp)
            report.update(proof(src, folder, opts.core, opts.renderer, opts.language, frame))
            if report["sha256"] != hashfile(folder/"input.dxf") or report["sha256"] != hashfile(src):
                raise ValueError("Input changed")
            report["files"] = {k: hashfile(folder/("proof."+k)) for k in outputs}
            for k, dest in outputs.items():
                item = folder/("proof."+k)
                if dest.exists():
                    if hashfile(dest) != owned.get(k):
                        raise ValueError(f"{dest.name} changed while plotting")
                    item.replace(dest)
                else:
                    item.rename(dest)
            report["status"] = "review" if report["missing_label_regions"] or report["substitutions"] else "plotted"
    except Exception as exc:
        report["files"] = {k: hashfile(p) for k, p in outputs.items()
                           if p.exists() and hashfile(p) in (owned.get(k), report.get("files", {}).get(k))}
        report["error"] = str(exc)[:800]
    target.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    return report


def default_core():
    explicit = os.environ.get("ACCORECONSOLE") or shutil.which("accoreconsole")
    if explicit:
        return Path(explicit)
    roots = [Path(os.environ.get("ProgramFiles", "C:/Program Files")) / "Autodesk"]
    for root in roots:
        for path in sorted(root.glob("AutoCAD 20??/accoreconsole.exe"), reverse=True):
            if path.is_file():
                return path
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sources", nargs="+", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--core", type=Path, default=default_core())
    parser.add_argument("--renderer", default=shutil.which("pdftoppm"))
    parser.add_argument("--language", choices=MEDIA, default=os.environ.get("CADBEREIT_PLOT_LANG", "ru"))
    parser.add_argument("--frame", nargs=3, type=float, metavar=("X", "Y", "FACTOR"))
    parser.add_argument("--resume", action="store_true")
    opts = parser.parse_args()
    if not opts.core or not opts.core.is_file() or not opts.renderer or opts.language not in MEDIA:
        parser.error("Provide --core and install Poppler pdftoppm")
    opts.core = opts.core.resolve()
    opts.out = opts.out.resolve()
    opts.out.mkdir(exist_ok=True, parents=True)
    if any(p.suffix.lower() != ".dxf" or not p.is_file() or p.stem.lower() == "summary" for p in opts.sources):
        parser.error("Expected input DXF files")
    if len({s.stem.lower() for s in opts.sources}) != len(opts.sources):
        parser.error("Duplicate source stem")
    summary = opts.out / "summary.json"
    if summary.exists():
        if not opts.resume:
            parser.error("Use a new --out folder or --resume")
        # A previous summary can contain handwritten notes or different jobs.
        with tempfile.NamedTemporaryFile(dir=opts.out, prefix="summary-",suffix=".json",delete=False) as fresh:
            summary = Path(fresh.name)
    reports = []
    for source in opts.sources:
        try:
            result = process(source, opts)
        except Exception as exc:
            result = dict(name=source.stem, status="failed", error=str(exc))
        reports.append(result)
        print(json.dumps(result, ensure_ascii=True), flush=True)
        summary.write_text(json.dumps(reports, ensure_ascii=False, indent=2), encoding="utf-8")
    return int(any(item["status"] != "plotted" for item in reports))


if __name__ == "__main__":
    raise SystemExit(main())
