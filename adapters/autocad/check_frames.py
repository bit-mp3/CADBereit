"""Read-only checks on the reopened ObjectDBX copy, after native text alignment.

All coordinates are in paper millimetres. This verifier covers the editable
blocks produced by spds.py, not arbitrary title blocks or engineering content.
"""
import math
import ntpath
from dataclasses import dataclass


_STYLE = "AP_GOST_A"
_LAYER = "AP_SPDS"
_STAMP = "AP_STAMP_F3"
_AGREE = "AP_AGREEMENT"
_PAPER = [(841, 1189), (594, 841), (420, 594), (297, 420), (210, 297)]


def _require(ok, message):
    if not ok:
        raise ValueError(message)


def _near(values, wanted, tolerance=.001):
    return len(values) == len(wanted) and all(
        abs(v - w) <= tolerance for v, w in zip(values, wanted))


def _angle(actual, wanted):
    # A negative angle and its positive coterminal angle are equivalent.
    return abs(math.remainder(actual - wanted, math.tau)) <= 1e-6


@dataclass(frozen=True)
class _Cell:
    x: float
    y: float
    width: float
    height: float
    cap: float = 2.5
    vertical: bool = False
    factor: float = 1.


def _stamp():
    fields = {
        "CODE": _Cell(125, 50, 120, 10, 5),
        "OBJECT": _Cell(125, 37.5, 120, 15, 5),
        "SECTION": _Cell(100, 22.5, 70, 15, 3.5),
        "TITLE": _Cell(100, 10.5, 70, 6, 3.5),
        "TITLE_LINE2": _Cell(100, 4.5, 70, 6, 3.5),
        "ORGANIZATION": _Cell(160, 7.5, 50, 15, 3.5),
    }
    labels = []
    for x, w, name, tag in [(142.5, 15, "Стадия", "STAGE"),
                            (157.5, 15, "Лист", "NUMBER"), (175, 20, "Листов", "TOTAL")]:
        fields[tag] = _Cell(x, 20, w, 10, 3.5)
        labels.append((name, _Cell(x, 27.5, w, 5)))
    revisions = ["Изм.", "Кол.уч.", "Лист", "№ док.", "Подп.", "Дата"]
    for i, (x, name) in enumerate(zip((5, 15, 25, 35, 47.5, 60), revisions), 1):
        w = 15 if i == 5 else 10
        labels.append((name, _Cell(x, 32.5, w, 5, factor=.9 if i in (2, 4) else 1.)))
        for j in range(1, 5):
            fields[f"REV_{j}_{i}"] = _Cell(x, 57.5 - j*5, w, 5)
    for i in range(1, 7):
        for tag, x, w in [("ROLE", 10, 20), ("NAME", 30, 20), ("SIGNATURE", 47.5, 15),
                          ("DATE", 60, 10)]:
            fields[f"{tag}_{i}"] = _Cell(x, 32.5 - i*5, w, 5)
    lines = [(0, 55, 185, 55), (135, 0, 135, 30), (135, 25, 185, 25)]
    lines += [(x, 0, x, 55) for x in (0, 20, 40, 55, 65)]
    lines += [(x, 30, x, 55) for x in (10, 30)]
    lines += [(0, y, 65, y) for y in range(5, 55, 5)]
    lines += [(65, y, 185, y) for y in (15, 30, 45)]
    lines += [(x, 15, x, 30) for x in (150, 165)]
    return fields, labels, lines


def _frame(size, width, height):
    right, top = width - 5, height - 5
    fields, labels = {}, [("Формат А" + size, _Cell(right - 15, 2.5, 30, 5))]
    for tag, y, h, text in [("INVENTORY", 17.5, 25, "Инв. № подл."),
                            ("ARCHIVE_DATE", 47.5, 35, "Подп. и дата"),
                            ("REPLACES", 77.5, 25, "Взам. инв. №")]:
        fields[tag] = _Cell(16.5, y, 7, h, vertical=True)
        labels.append((text, _Cell(10.5, y, 5, h, vertical=True)))
    lines = [(20, 5, 20, top), (right, 5, right, top), (20, 5, right, 5),
             (20, top, right, top), (8, 5, 8, 90), (13, 5, 13, 90)]
    lines += [(8, y, 20, y) for y in (5, 30, 65, 90)]
    return fields, labels, lines


def _agreement():
    fields = {}
    for i, x in enumerate((12.5, 17.5), 1):
        for j, (y, h) in enumerate([(105, 20), (125, 20), (142.5, 15), (155, 10)], 1):
            fields[f"AGREE_{i}_{j}"] = _Cell(x, y, 5, h, vertical=True)
    labels = [("Согласовано", _Cell(7.5, 127.5, 5, 65, vertical=True))]
    lines = [(x, 95, x, 160) for x in (5, 10, 15)]
    lines += [(5 if y in (95, 160) else 10, y, 20, y) for y in (95, 115, 135, 150, 160)]
    return fields, labels, lines


def _text(item, key, cell, offset):
    x, y = cell.x + offset[0], cell.y + offset[1]
    _require(item.StyleName == _STYLE and item.Alignment == 10 and item.Visible
             and _near((item.Height, item.ScaleFactor), (cell.cap, cell.factor))
             and not item.TextGenerationFlag and _angle(item.ObliqueAngle, 0)
             and _angle(item.Rotation, math.pi / 2 if cell.vertical else 0),
             f"{key}: неверный стиль, наклон, высота или выравнивание")
    _require(_near(item.TextAlignmentPoint, (x, y, 0)), f"{key}: смещена точка привязки")
    # ObjectDBX may store the right alignment point but a stale baseline.
    # GetBoundingBox includes descenders and superscripts. Check the actual
    # bounds, not a symmetric box derived from nominal cap height.
    low, high = item.GetBoundingBox()
    for i, (center, span) in enumerate(((x, cell.width), (y, cell.height))):
        _require(center - span/2 + .25 <= low[i] < high[i] <= center + span/2 - .25,
                 f"{key}: надпись заходит на линию ячейки")
    axis = 1 if cell.vertical else 0
    baseline = x + cell.cap/2 if cell.vertical else y - cell.cap/2
    _require(abs((low[axis]+high[axis])/2 - (x, y)[axis]) <= .15
             and abs(item.InsertionPoint[1-axis] - baseline) <= .05,
             f"{key}: не пересчитано выравнивание текста")


def _definition(block, spec):
    fields, labels, lines = spec
    name = block.Name
    _require(_near(block.Origin, (0, 0, 0)), f"{name}: смещено начало блока")
    tags = set()
    for item in block:
        kind = item.ObjectName
        _require(item.Visible and item.Layer == "0", f"{name}: скрытый элемент")
        if kind == "AcDbLine":
            a, b = item.StartPoint, item.EndPoint
            start, end = sorted((a[:2], b[:2]))
            edge = next((e for e in lines if _near(start + end, e)), None)
            _require(edge and _near((a[2], b[2]), (0, 0)), f"{name}: нарушена сетка")
            lines.remove(edge)
        elif kind == "AcDbText":
            text, position = item.TextString, item.TextAlignmentPoint
            label = next((pair for pair in labels if pair[0] == text
                          and _near(position, (pair[1].x, pair[1].y, 0))), None)
            _require(label, f"{name}: подпись у неверной ячейки")
            labels.remove(label)
            _text(item, *label, (0, 0))
        elif kind == "AcDbAttributeDefinition":
            tag = item.TagString
            _require(tag not in tags and tag in fields, f"{name}: неверный атрибут {tag}")
            tags.add(tag)
        else:
            raise ValueError(f"{name}: лишний объект {kind}")
    _require(not lines and not labels and tags == fields.keys(), f"{name}: неполный блок")
    return fields


def _instance(ref, offset, fields):
    _require(ref.Layer == _LAYER and ref.Visible and _near(ref.InsertionPoint, (*offset, 0))
             and _near((ref.XScaleFactor, ref.YScaleFactor, ref.ZScaleFactor), (1, 1, 1))
             and _near(ref.Normal, (0, 0, 1)) and _angle(ref.Rotation, 0),
             f"{ref.Name}: проверьте слой, положение, поворот и масштаб")
    values = {}
    for item in ref.GetAttributes():
        tag, value = item.TagString, item.TextString
        _require(tag in fields and tag not in values, f"Неверный или повторный атрибут {tag}")
        values[tag] = value
        if value:
            _require(value.strip() and not item.Invisible, f"{tag}: скрытая надпись или пробелы")
            _text(item, tag, fields[tag], offset)
    _require(values.keys() == fields.keys(), f"{ref.Name}: неполный набор атрибутов")
    return values


def _sheet(db, name, expected, cache):
    layout = db.Layouts.Item(name)
    _require(layout.Name == name, "Имя листа не совпадает с заданием")
    _require(not layout.ModelType and layout.PaperUnits == 1 and layout.PlotType == 5,
             "Ожидается лист с печатью в миллиметрах")
    w, h = layout.GetPaperSize()
    if layout.PlotRotation in (1, 3):
        w, h = h, w
    size = next((str(i) for i, paper in enumerate(_PAPER)
                 if _near(sorted((w, h)), paper, .05)), None)
    _require(size is not None, "Неизвестный формат листа")
    w, h = round(w), round(h)
    frame = f"AP_FRAME_A{size}_" + ("L" if w > h else "P")
    refs = {}
    for entity in layout.Block:
        if entity.ObjectName != "AcDbBlockReference":
            continue
        key = entity.Name
        if key.upper().startswith(("AP_FRAME_", "AP_STAMP_", _AGREE)):
            _require(key in (frame, _STAMP, _AGREE) and key not in refs,
                     f"Лишний, повторный или неверный блок {key}")
            refs[key] = entity
    _require(frame in refs and _STAMP in refs, "Нет рамки или основной надписи")
    for key, ref in refs.items():
        if key not in cache:
            spec = (_stamp() if key == _STAMP else _agreement() if key == _AGREE
                    else _frame(size, w, h))
            cache[key] = _definition(db.Blocks.Item(key), spec)
        values = _instance(ref, (w - 190, 5) if key == _STAMP else (0, 0), cache[key])
        if key == _STAMP:
            stamp = values
    for tag, value in expected.items():
        _require(tag in stamp and stamp[tag] == value, f"{tag}: значение не совпадает с заданием")
    return dict(layout=name, handle=refs[_STAMP].Handle, number=stamp["NUMBER"],
                title=" ".join(filter(None, (stamp["TITLE"], stamp["TITLE_LINE2"]))),
                total=stamp["TOTAL"], attributes=len(stamp), checked=sum(map(bool, stamp.values())))


def verify(db, expected):
    """Verify selected paper layouts only. expected maps layout names to tag/value pairs."""
    _require(isinstance(expected, dict) and expected, "Не заданы листы для проверки")
    cache, result = {}, []
    scope = "Оформление"
    try:
        layer = db.Layers.Item(_LAYER)
        _require(layer.LayerOn and not layer.Freeze and layer.Plottable, "Отключена печать AP_SPDS")
        style = db.TextStyles.Item(_STYLE)
        family, bold, italic, *_ = style.GetFont()
        _require(ntpath.basename(style.FontFile).lower() == "gost2304a.ttf"
                 and family == "GOST 2.304 type A" and not bold and not italic,
                 "Требуется прямой шрифт ГОСТ типа А")
        for scope, fields in expected.items():
            _require(isinstance(scope, str) and scope and isinstance(fields, dict),
                     "Нужны имя листа и словарь атрибутов")
            result.append(_sheet(db, scope, fields, cache))
    except ValueError as exc:
        raise ValueError(f"{scope}: {exc}") from exc
    except Exception as exc:
        raise ValueError(f"{scope}: AutoCAD не прочитал лист, стиль или геометрию рамки") from exc
    return result
