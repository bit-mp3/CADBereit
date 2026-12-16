"""Private binary bridge for cadbereit autocad sheets. Paths stay in Rust."""
from contextlib import contextmanager
import gc
import hashlib
import io
import json
import logging
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile

LIMIT = 64 * 1024 * 1024
logging.getLogger("pypdf").setLevel(logging.ERROR)


def sha(data):
    return hashlib.sha256(data).hexdigest()


class Refusal(ValueError):
    def __init__(self, code, message):
        super().__init__(message)
        self.code = code


def fields(book):
    """Expand automatic numbering without changing unspecified fields."""
    start = book.get("number_from")
    if book["mode"] == "create":
        start = start or 1
    width = book.get("digits", 1)
    count = book.get("total", len(book["pages"]) if book["mode"] == "create" and start == 1 else None)
    if start == 1 and count is None and book["mode"] == "update":
        raise ValueError("Для перенумерации первого листа задайте total всего документа.")
    expected = {}
    for i, page in enumerate(book["pages"]):
        values = {**book.get("shared", {}), **page.get("fields", {})}
        if start is not None:
            if "NUMBER" in values or "TOTAL" in values:
                raise ValueError("При автоматической нумерации не передавайте NUMBER и TOTAL.")
            values["NUMBER"] = str(start + i).zfill(width)
            if start+i != 1 or count is not None:
                values["TOTAL"] = str(count).zfill(width) if start + i == 1 else ""
        if any("%<" in v or ">%" in v or any(ord(c) < 32 for c in v) for v in values.values()):
            raise ValueError("Недопустимый текст в атрибуте.")
        expected[page["layout"]] = values
    return expected


@contextmanager
def database(app, path):
    prog = "ObjectDBX.AxDbDocument." + app.Version.split(".")[0]
    db = app.GetInterfaceObject(prog)
    try:
        db.Open(str(path))
        yield db
    finally:
        del db


def pages_info(db, names):
    existing = {p.Name: p for p in db.Layouts if not p.ModelType}
    pages = []
    for name in names:
        if name not in existing:
            raise ValueError(f"Нет бумажного листа «{name}».")
        page = existing[name]
        w, h = page.GetPaperSize()
        if page.PlotRotation in (1, 3):
            w, h = h, w
        a, b = page.GetCustomScale()
        if page.PaperUnits != 1 or page.PlotType != 5 or abs(a-b) > 1e-7 or any(abs(x) > .001 for x in page.PlotOrigin):
            raise ValueError(f"{name}: нужна область «Лист», миллиметры, 1:1 и смещение 0,0.")
        handle = page.Handle
        if not re.fullmatch("[0-9A-Fa-f]{1,16}", handle):
            raise ValueError("Некорректный идентификатор листа.")
        first = page.Block.Item(0) if page.Block.Count else None
        primary = first.Handle if first is not None and first.ObjectName == "AcDbViewport" else ""
        if primary and not re.fullmatch("[0-9A-Fa-f]{1,16}", primary):
            raise ValueError("Некорректный идентификатор видового экрана.")
        pages.append((name, handle, round(w), round(h), primary))
    return pages


def free_space(page, w, h):
    # Conservative paper-space check. Reject even partial overlaps with a
    # viewport. A model-space entity cannot cover a point outside its viewport.
    for index, obj in enumerate(page.Block):
        kind = obj.ObjectName
        # The layout block starts with the paper-space viewport. Require the
        # native audit to independently confirm its special ID (group 69).
        if index == 0 and kind == "AcDbViewport":
            continue
        if kind == "AcDbBlockReference" and obj.Layer == spds.LAYER and obj.Name.startswith(
                ("AP_STAMP_", "AP_FRAME_", "AP_AGREEMENT")):
            continue
        try:
            lo, hi = obj.GetBoundingBox()
        except Exception as exc:
            raise ValueError(f"{page.Name}: нет габаритов объекта {obj.Handle}.") from exc
        if max(lo[0], w-190) <= min(hi[0], w-5) and max(lo[1], 5) <= min(hi[1], 60):
            raise Refusal("STAMP_OVERLAP", f"{page.Name}: место штампа занято объектом {obj.Handle} ({kind}).")


def apply(db, book, expected, pages):
    if book["mode"] == "create":
        ids = spds.prepare(db, list(expected), book.get("size", "A1"),
                           book.get("portrait", False), book.get("number_from", 1) == 1)
    else:
        ids = {}
        for layout in expected:
            found = [e.Handle for e in db.Layouts.Item(layout).Block
                     if e.ObjectName == "AcDbBlockReference" and e.Name == spds.STAMP]
            if len(found) != 1:
                raise ValueError(f"{layout}: ожидается ровно один AP_STAMP_F3.")
            ids[layout] = found[0]
    layer = db.Layers.Item(spds.LAYER)
    if layer.Lock or not layer.LayerOn or not layer.Plottable or layer.Freeze:
        raise ValueError("Слой AP_SPDS заблокирован, выключен или не выводится на печать.")
    changes = []
    for name, values in expected.items():
        ref = db.HandleToObject(ids[name])
        if ref.Layer != spds.LAYER:
            raise ValueError(f"{name}: штамп должен быть на слое AP_SPDS.")
        attrs = {a.TagString: a for a in ref.GetAttributes()}
        for k, v in values.items():
            if k not in attrs:
                raise ValueError(f"{name}: неизвестное поле {k}.")
            item = attrs[k]
            if item.TextString != v:
                changes.append({"layout": name, "tag": k, "old": item.TextString, "value": v})
                item.TextString = v
    return changes, list(ids.values())


def audit_and_plot(core, aligned, pages, locale, want_pdf):
    # The script uses verified hex handles and media from a closed list only.
    commands = ["_.AUDIT", "_No"]
    primary_ids = [p[4] for p in pages if p[4]]
    for i, (_, handle, width, height, primary) in enumerate(pages):
        # AutoCAD assigns viewport numbers when a layout becomes active.
        # The first group 1 belongs to plot settings. The last names the layout.
        commands.extend([f'(setq apname (cdr (assoc 1 (reverse (entget (handent "{handle}"))))))',
                         '(setvar "CTAB" apname)',
                         f'(if (= (getvar "CTAB") apname) (princ "\\nAP_TAB_{handle}\\n"))',
                         '_.PSPACE'])
        if primary:
            commands.append(f'(if (= 1 (cdr (assoc 69 (entget (handent "{primary}"))))) (princ "\\nAP_PRIMARY_{primary}\\n"))')
        if want_pdf:
            size = next((k for k, v in spds.SIZES.items() if v == tuple(sorted((width, height)))), None)
            if not size:
                raise ValueError("Для PDF нужен стандартный формат A0, A1, A2, A3 или A4.")
            dims = f"{width:.2f} x {height:.2f}"
            medium = (f"ISO без полей {size} ({dims} мм)" if locale == 1049
                      else f"ISO full bleed {size} ({dims} MM)")
            commands.extend(["_.REGENALL", "_.-PLOT", "_Yes", "", "DWG To PDF.pc3",
                             medium, "_Millimeters", "_Landscape" if width > height else "_Portrait",
                             "_No", "_Layout", "1:1", "0,0", "_No", ".", "_Yes", "_No", "_No", "_No",
                             f"page{i}.pdf", "_No", "_Yes"])
    commands += ['(princ "\\nAP_SHEETS_COMPLETE\\n")', "_.QUIT", "_Yes", ""]
    wd = aligned.parent
    script = wd/"proof.scr"
    script.write_text("\n".join(commands), encoding="cp1251")
    before = sha(aligned.read_bytes())
    p = subprocess.run([core, "/i", aligned, "/s", script], cwd=wd, stdin=subprocess.DEVNULL,
                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=70,
                       creationflags=subprocess.CREATE_NO_WINDOW)
    log = p.stdout.decode("utf-16le", errors="replace")
    errors = re.findall(r"(?:Всего найдено ошибок:\s*|Total errors found\s*:?\s*)(\d+)", log, re.I)
    printed = re.findall(r"^AP_TAB_([0-9A-Fa-f]+)\r*$", log, re.M)
    requested = [p[1] for p in pages]
    if re.findall(r"^AP_PRIMARY_([0-9A-Fa-f]+)\r*$", log, re.M) != primary_ids:
        raise ValueError("Не удалось подтвердить служебные видовые экраны листов.")
    if (p.returncode or printed != requested or errors != ["0"] or "\nAP_SHEETS_COMPLETE" not in log
            or re.search(r";\s*(ошибка|error):|Неизвестная команда|Unknown command", log, re.I)
            or sha(aligned.read_bytes()) != before):
        raise Refusal("SHEETS_AUDIT", "Проверка или печать в AutoCAD не завершилась. Проверьте листы, плоттер и формат.")
    warnings = sorted(set(re.findall(r"(?:Подстановка|Substituting) \[[^\r\n]{1,200}", log, re.I)))
    if not want_pdf:
        return b"", warnings
    from pypdf import PdfReader, PdfWriter
    writer = PdfWriter()
    for i, (name, _, w, h, _) in enumerate(pages):
        file = wd/f"page{i}.pdf"
        if not file.is_file() or file.stat().st_size > LIMIT:
            raise Refusal("SHEETS_PLOT", f"{name}: нет файла печати DWG To PDF.pc3.")
        page = PdfReader(file)
        if len(page.pages) != 1:
            raise ValueError(f"{name}: ожидается одна страница.")
        sheet = page.pages[0]
        if (abs(float(sheet.mediabox.width)*25.4/72-w) > .6 or
                abs(float(sheet.mediabox.height)*25.4/72-h) > .6 or sheet.get_contents() is None
                or not sheet.get_contents().get_data().strip()):
            raise ValueError(f"{name}: проверьте размер и содержимое PDF.")
        writer.add_page(sheet)
        writer.add_outline_item(name, i)
        page.close()
    buf = io.BytesIO()
    writer.write(buf)
    writer.close()
    if buf.tell() > LIMIT or len(PdfReader(io.BytesIO(buf.getvalue())).pages) != len(pages):
        raise ValueError("Неверное число страниц или PDF больше 64 МиБ.")
    return buf.getvalue(), warnings


def job(q, data):
    global spds
    digest = sha(data)
    if q.get("source_sha256", digest).lower() != digest:
        raise Refusal("SOURCE_CHANGED", "Контрольная сумма DWG изменилась. Выполните scan заново.")
    book = q["book"]
    expected = fields(book)
    check_only = book["mode"] == "check"
    if not (Path(os.environ["WINDIR"])/"Fonts"/"GOST2304A.ttf").is_file():
        raise Refusal("FONT_MISSING", "Для штампов требуется установленный GOST2304A.ttf.")
    import win32com.client
    import spds
    from check_frames import verify
    try:
        app = win32com.client.GetActiveObject("AutoCAD.Application")
    except Exception as exc:
        raise Refusal("AUTOCAD_UNAVAILABLE", "Откройте полный AutoCAD в этом сеансе Windows.") from exc
    if not app.GetAcadState().IsQuiescent:
        raise Refusal("AUTOCAD_BUSY", "AutoCAD занят выполнением другой команды.")
    core = Path(app.Path)/"accoreconsole.exe"
    if not core.is_absolute() or not core.is_file():
        raise Refusal("CORE_MISSING", "В каталоге AutoCAD не найден accoreconsole.exe.")
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as name:
        work = Path(name)
        src = work/"source.dwg"
        src.write_bytes(data)
        saved, ready = work/"saved.dwg", work/"ready.dwg"
        changes = []
        if not check_only:
            with database(app, src) as before:
                pages = pages_info(before, expected)
                model_count = before.ModelSpace.Count
                changes, ids = apply(before, book, expected, pages)
                before.SaveAs(str(saved))
            del before
            gc.collect()
            spds.align(saved, ready, core, ids if book["mode"] == "update" else None)
        else:
            ready = src
        with database(app, ready) as checked:
            info = pages_info(checked, expected)
            if not check_only and (model_count != checked.ModelSpace.Count or info != pages):
                raise ValueError("После записи изменилось число объектов модели или параметры листов.")
            report = verify(checked, expected)
            for layout, _, w, h, _ in info:
                free_space(checked.Layouts.Item(layout), w, h)
        del checked
        gc.collect()
        pdf, warnings = audit_and_plot(core, ready, info, app.LocaleId, q.get("pdf", False))
        dwg = b"" if check_only or q.get("dry_run") else ready.read_bytes()
        if len(dwg) > LIMIT:
            raise ValueError("Итоговый файл превышает 64 МиБ.")
        answer = dict(verified=True, sha256=digest, pages=report, audit=0, warnings=warnings,
                      changes=changes, mode=book["mode"], dwg_bytes=len(dwg))
        if dwg:
            answer["output_sha256"] = sha(dwg)
        if pdf:
            answer["pdf_sha256"] = sha(pdf)
            answer["pdf_bytes"] = len(pdf)
        return answer, dwg, pdf


def read_part(maximum):
    size, = struct.unpack("<I", sys.stdin.buffer.read(4))
    if not 0 < size <= maximum:
        raise ValueError("Недопустимый размер запроса.")
    data = sys.stdin.buffer.read(size)
    if len(data) != size:
        raise ValueError("Неполный запрос.")
    return data


def main():
    dwg = pdf = b""
    try:
        q = json.loads(read_part(1024 * 1024))
        raw = read_part(LIMIT)
        if q["action"] != "sheets" or not raw.startswith(b"AC10"):
            raise ValueError("Ожидается исходный DWG и задание sheets.")
        result, dwg, pdf = job(q, raw)
    except ImportError as exc:
        result = {"error": {"code": "SHEETS_RUNTIME", "message": f"Нет модуля {exc.name}. Проверьте pywin32, pypdf и адаптеры."}}
    except ValueError as exc:
        result = {"error": {"code": getattr(exc, "code", "SHEETS_CHECK"), "message": str(exc)[:480]}}
    except subprocess.TimeoutExpired:
        result = {"error": {"code": "AUTOCAD_TIMEOUT", "message": "Core Console не завершила печать или проверку."}}
    except Exception as exc:
        hr = getattr(exc, "hresult", 0) & 0xFFFFFFFF
        result = {"error": {"code": "SHEETS_ERROR", "message": f"Не удалось обработать листы ({type(exc).__name__}, 0x{hr:08X})."}}
    body = json.dumps(result, ensure_ascii=False).encode("utf-8")
    stream = sys.stdout.buffer
    stream.write(struct.pack("<I", len(body)))
    stream.write(body)
    stream.write(dwg)
    stream.write(pdf)


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    main()
