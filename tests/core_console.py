"""AutoCAD round trip for CADBereit-generated test pairs. No changes to input files."""
import argparse
import collections
import math
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

import ezdxf

SCRIPT = r"""
(defun cblog (s) (princ (strcat "\nCADBEREIT:" s "\n")) (princ))
(defun cbtag (e / a) (while (and (setq e (entnext e)) (setq a (entget e)) (= "ATTRIB" (cdr (assoc 0 a)))) (if (member (cdr (assoc 2 a)) '("NUMBER" "CODE" "OBJECT" "ROLE_1")) (cblog (strcat "A|" (cdr (assoc 5 a)) "|" (cdr (assoc 2 a)) "|" (cdr (assoc 1 a)))))))
(defun cbscan (/ s i d e h k) (setq s (ssget "_X") i 0) (if s (repeat (sslength s) (setq e (ssname s i) d (entget e) i (1+ i) h (cdr (assoc 5 d)) k (cdr (assoc 0 d))) (cblog (strcat (if (eq (cdr (assoc 67 d)) 1) "P|" "E|") h "|" k)) (if (and (= k "DIMENSION") (assoc 42 d)) (cblog (strcat "D|" h "|" (rtos (cdr (assoc 42 d)) 2 8)))) (if (and (= k "INSERT") (eq (cdr (assoc 66 d)) 1)) (cbtag e)))))
(cblog (strcat "V|" (getvar "ACADVER") "|" (itoa (getvar "INSUNITS"))))
(cbscan)
_.AUDIT
_No
(cblog "DONE")
_.QUIT
_Yes
""".strip() + "\n"


def audit(core, drawing):
    assert drawing.suffix.lower() == ".dwg"
    dxf = ezdxf.readfile(drawing.with_suffix(".dxf"))
    expected = collections.Counter((e.dxf.handle.upper(), e.dxftype()) for e in dxf.modelspace())
    papers = collections.Counter((e.dxf.handle.upper(), e.dxftype()) for layout in dxf.layouts
                                 if layout.name != "Model" for e in layout)
    measures = {e.dxf.handle.upper(): e.get_measurement() for e in dxf.modelspace().query("DIMENSION")}
    stamps = {(a.dxf.handle.upper(), a.dxf.tag): a.dxf.text for layout in dxf.layouts
              for insert in layout.query("INSERT") for a in insert.attribs
              if a.dxf.tag in ("NUMBER", "CODE", "OBJECT", "ROLE_1")}
    checks = dxf.audit()
    assert not checks.errors and not checks.fixes, (len(checks.errors), len(checks.fixes))
    with tempfile.TemporaryDirectory(prefix="cb-acad-") as work:
        folder = Path(work)
        work_dwg = folder / "test.dwg"
        shutil.copyfile(drawing, work_dwg)
        script = folder / "run.scr"
        script.write_text(SCRIPT, encoding="ascii")
        proc = subprocess.run(
            [core, "/i", work_dwg, "/s", script],
            cwd=folder, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, timeout=160, creationflags=subprocess.CREATE_NO_WINDOW,
        )
        log = proc.stdout.decode("utf-16le", errors="replace").replace("\r", "\n")
    actual = collections.Counter(re.findall(r"^CADBEREIT:E\|([A-F0-9]+)\|([A-Z0-9_]+)", log, re.M))
    sheets = collections.Counter(re.findall(r"^CADBEREIT:P\|([A-F0-9]+)\|([A-Z0-9_]+)", log, re.M))
    lengths = {h: float(s.replace(",", ".")) for h, s in
               re.findall(r"^CADBEREIT:D\|([A-F0-9]+)\|([-0-9.,]+)", log, re.M)}
    fields = {(h, tag): text for h, tag, text in
              re.findall(r"^CADBEREIT:A\|([A-F0-9]+)\|([A-Z_0-9]+)\|([^\n]*)", log, re.M)}
    errors = re.findall(r"(?:Всего найдено ошибок\s*:?\s*|Total errors found\s*:?\s*)(\d+)", log, re.I)
    version = re.search(r"^CADBEREIT:V\|([^|\n]+)\|(\d+)", log, re.M)
    substitutes = len(re.findall(r"Подстановка \[|Substituting \[", log))
    print(drawing.name, "version", version.groups() if version else "unknown",
          "model entities", sum(actual.values()), "/", sum(expected.values()), "audit", errors,
          "paper", sum(sheets.values()), "dimensions", len(lengths), "fields", len(fields),
          "substitutions", substitutes, "code", proc.returncode, flush=True)
    if not version or not errors or "CADBEREIT:DONE" not in log:
        print([s.strip()[:190] for s in log.splitlines() if s.strip()][-14:])
    assert not proc.returncode and version and "CADBEREIT:DONE" in log
    assert errors and not any(map(int, errors))
    assert int(version.group(2)) == dxf.header["$INSUNITS"]
    assert actual and actual == expected, ((actual - expected).most_common(3), (expected - actual).most_common(3))
    assert sheets == papers, ((sheets - papers).most_common(3), (papers - sheets).most_common(3))
    assert fields == stamps, [key for key in fields.keys() | stamps.keys() if fields.get(key) != stamps.get(key)][:5]
    assert lengths.keys() == measures.keys(), lengths.keys() ^ measures.keys()
    for key, value in measures.items():
        assert math.isclose(value, lengths[key], abs_tol=.001), (key, value, lengths[key])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--core", required=True, type=Path)
    parser.add_argument("drawings", type=Path, nargs="+")
    args = parser.parse_args()
    for path in args.drawings:
        audit(args.core.resolve(strict=True), path)
