"""Prepare CADBereit examples for printing on A3.

Input is the DXF and JSON from a public issue. Coordinates in the model and on
paper are millimetres. New annotations use native objects and locked viewports.
This example-specific layout is deliberately not applied to customer files.
"""
import argparse
import json
import subprocess
from pathlib import Path
from math import hypot

import ezdxf
from ezdxf.enums import TextEntityAlignment as Anchor

from spds_frame import add_frame
from spds_text import align_text, verify_text
import spds_water
import spds_workshop

NAMES = {
    "workshop": (10400, 7300, ("s01", "s02", "s03", "s04")),
    "airflow": (9400, 6300, ("s01", "s02")),
    "water": (6000, 4000, ("sheet1",)),
    "room-en": (6000, 4000, ("sheet1",)),
}


def line(space, a, b, weight=25, layer="CM-TABLE", **props):
    return space.add_line(a, b, dxfattribs=dict(layer=layer, lineweight=weight, **props))


def label(space, point, value, height=3.5, *, left=False, layer="CM-TEXT", **props):
    obj = space.add_text(value, dxfattribs=dict(layer=layer, style="AP", height=height, **props))
    return obj.set_placement(point, align=Anchor.MIDDLE_LEFT if left else Anchor.MIDDLE_CENTER)


def setup(doc):
    face = doc.styles.get("AP")
    face.dxf.font = "GOST_B_Italic.ttf"
    face.set_extended_font_data("GOST B", italic=True)
    for layer in doc.layers:
        if layer.dxf.name.startswith("A-"):
            layer.dxf.discard("true_color")
            layer.color = 7
    for name, rgb in (("A-HATCH", 0x686868), ("M-DUCT", 0x133E59), ("M-NOTE", 0x133E59),
                      ("A-WALL-VIEW", 0x333333), ("P-SANR", 0xA32D27), ("P-NOTE", 0x251A17)):
        if name in doc.layers:
            doc.layers.get(name).dxf.true_color = rgb
    for name in ("CM-TEXT", "CM-AXES", "CM-MARK", "CM-TABLE", "CM-DETAIL", "CM-CUT"):
        doc.layers.add(name, color=7, lineweight=25)
    doc.layers.get("CM-AXES").dxf.true_color = 0x338C9E
    doc.layers.get("CM-MARK").dxf.true_color = 0x226E81
    doc.header["$PSLTSCALE"] = 0
    doc.header["$LTSCALE"] = 1
    doc.header["$LWDISPLAY"] = 1
    doc.header["$MEASUREMENT"] = 1
    for s in (15, 25, 50, 100):
        doc.linetypes.add(f"CM-AXIS-{s}", pattern=[16*s, 12*s, -2*s, 0, -2*s],
                          description="Centre line")
        doc.dimstyles.new(f"CM-{s}", dxfattribs=dict(dimtxsty="AP", dimscale=1,
            dimtxt=2.5*s, dimtad=1, dimtsz=1.05*s, dimdle=1.5*s, dimexe=1.8*s,
            dimexo=0, dimgap=0.9*s, dimdec=0, dimzin=8, dimlunit=2,
            dimlfac=1, dimlwd=25, dimlwe=18, dimtih=0, dimtoh=0, dimasz=1.5*s))
    for obj in doc.modelspace().query("TEXT"):
        obj.dxf.text = obj.dxf.text.replace("−", "-")
    for block in doc.blocks:
        if block.name.startswith("AP_PLAN_"):
            for e in block.query("HATCH"):
                if e.dxf.get("true_color") in (15792122, 9487576, 12442598, 16777215):
                    e.dxf.true_color = 0xFFFFFF
    for layout in doc.layouts:
        if layout.name == "Model":
            continue
        for e in list(layout):
            if e.dxftype() != "VIEWPORT" or e.dxf.id != 1:
                layout.delete_entity(e)
        layout.dxf.plot_layout_flags |= 128


def dimension(m, p, q, at, vertical=False, s=50):
    base = (at, p[1]) if vertical else (p[0], at)
    obj = m.add_linear_dim(base, p, q, angle=90 if vertical else 0,
                           dimstyle=f"CM-{s}", dxfattribs={"layer": "A-DIMS"})
    obj.render()


def axis(m, p, q, mark, s=50):
    u, v = q[0] - p[0], q[1] - p[1]
    length = hypot(u, v)
    r = 4.5*s
    line(m, (p[0]+u*r/length, p[1]+v*r/length), q, 18, "CM-AXES",
         linetype=f"CM-AXIS-{s}")
    m.add_circle(p, r, dxfattribs={"layer": "CM-MARK", "lineweight": 35})
    label(m, p, mark, 3.5*s, layer="CM-MARK")


def viewport(layout, origin, lo, hi, center, scale):
    x, y = origin
    shape = ((hi[0]-lo[0])/scale, (hi[1]-lo[1])/scale)
    target = (x+(lo[0]+hi[0])/2, y+(lo[1]+hi[1])/2)
    item = layout.add_viewport(center, shape, target, hi[1]-lo[1],
                               dxfattribs={"layer": "AP-VPORT"})
    item.dxf.flags |= 16384
    return item


def layout_table(page, title, x, top, widths, heads, rows, row=9):
    w = sum(widths)
    if title:
        label(page, (x+w/2, top+9), title, 5)
    y = top - 12
    bottom = y - row*len(rows)
    for h in (top, y, bottom):
        line(page, (x, h), (x+w, h), 50)
    for j in range(1, len(rows)):
        line(page, (x, y-row*j), (x+w, y-row*j))
    for j in range(len(widths)+1):
        a = x+sum(widths[:j])
        line(page, (a, top), (a, bottom), 50 if j in (0, len(widths)) else 25)
        if j == len(widths):
            break
        cx = a+widths[j]/2
        label(page, (cx, top-6), heads[j], 3.5)
        for k, values in enumerate(rows):
            label(page, (cx, y-(k+.5)*row), values[j], 3.5)
    return bottom


def notes(page, *lines):
    for i, t in enumerate(lines, 1):
        label(page, (31, 48-9*i), f"{i}. {t}", 3.5, left=True)


def trace(m, x, y, mark):
    line(m, (x, y+210), (x, y-210), 80, "CM-CUT")
    line(m, (x, y), (x-490, y), 35, "CM-CUT")
    m.add_solid([(x-520, y), (x-330, y-35), (x-330, y+35)], dxfattribs={"layer": "CM-CUT"})
    label(m, (x-730, y), mark, 200, layer="CM-CUT")


def plan(page, report, key, w, depth, pos, english=False):
    """The example exterior walls extend 200 mm out from the clear room."""
    m = page.doc.modelspace()
    v = report["views"][key]
    x, y = v["model_offset"]
    xl, xr, yb, yt = x-200, x+w+200, -200, depth+200
    ax, bx, ay, by = xl+100, xr-100, yb+100, yt-100
    letters = ("A", "B") if english else ("А", "Б")
    arch = key in ("arch", "p1")
    for i, u in enumerate((ax, bx)):
        axis(m, (u, yb-1550), (u, yt+250), str(i+1))
    for i, h in enumerate((ay, by)):
        axis(m, (xl-1150, h), (xr+250, h), letters[i])
    dimension(m, (ax, yb), (bx, yb), yb-1050)
    dimension(m, (xl, ay), (xl, by), xl-650, True)
    if arch:
        dimension(m, (x, depth), (x+w, depth), depth-620)
        dimension(m, (x+w, 0), (x+w, depth), x+w-600, True)
        for side, wall, h in (("south", yb, yb-600), ("north", yt, yt+650)):
            points = [xl, xr]
            for opening in report["openings"].values():
                if opening["host"].endswith("."+side):
                    points.extend(x + opening[p][0] for p in ("a", "b"))
            points.sort()
            for a, b in zip(points, points[1:]):
                dimension(m, (a, wall), (b, wall), h)
        for sec in report["views"].values():
            if sec["view"]["kind"] == "section":
                u = x + sec["view"]["origin"][0]
                mark = sec["view"]["mark"].split("-")[0]
                for h in (yb-1510, yt+1150):
                    trace(m, u, h, mark)
    for t in v["view"]["measures"]:
        a, b = t["a"], t["b"]
        vertical = t["vertical"]
        at = t["base"][0]+x if vertical else t["base"][1]
        dimension(m, (a[0]+x, a[1]), (b[0]+x, b[1]), at, vertical)
    x0, y0 = pos
    hi = 29 if arch else 20
    viewport(page, (x, y), (-1650, -2125), (w+1300, depth+200+50*hi),
             (x0 + (w+50)/100, y0 + (depth+400)/100+(hi-38.5)/2), 50)


def section(page, report, key, depth, centre, scale):
    m = page.doc.modelspace()
    sec = report["views"][key]
    x, y = sec["model_offset"]
    start, end = x-200, x+depth+200
    s = scale
    en = key != "cut"
    roof = 3200 if en else 3600
    for px, letter in zip((start+100, end-100), "AB" if en else "АБ"):
        axis(m, (px, -200-20*s), (px, roof+4*s), letter, s)
    dimension(m, (start+100, -200), (end-100, -200), -200-11*s, s=s)
    # Opposite sides keep nearby level marks legible without shifting a datum.
    for sign, heights in ((-1, [-200, roof-200]), (1, [0, roof])):
        pos = start if sign < 0 else end
        for z in heights:
            px = pos+sign*5*s
            def rule(i, j, weight=25):
                line(m, (px+sign*i[0]*s, z+i[1]*s), (px+sign*j[0]*s, z+j[1]*s),
                     weight, "A-LEVEL")
            rule((-5, 0), (3, 0))
            rule((-2.5, 2.5), (0, 0), 50)
            rule((2.5, 2.5), (0, 0), 50)
            rule((0, 0), (0, 5))
            rule((0, 5), (15, 5))
            value = f"{z/1000:+.3f}" if z else "±0.000"
            label(m, (px+sign*7.5*s, z+7.6*s), value if en else value.replace(".", ","),
                  2.5*s, layer="A-LEVEL")
    viewport(page, (x, y), (-200-22*s, -200-26*s), (depth+200+22*s, roof+12*s),
             centre, s)


def axon(page, report, key, centre, scale):
    view = report["views"][key]
    b = view["bounds"]
    lo, hi = [z-125 for z in b["lo"]], [z+125 for z in b["hi"]]
    viewport(page, view["model_offset"], lo, hi, centre, scale)


def clean_annotations(doc, report):
    m = doc.modelspace()
    for e in list(m):
        kind = e.dxftype()
        # Base plans may already contain a grid. Replace the grid and its bubbles
        # together when composing the gallery at a different paper scale.
        if (kind == "DIMENSION" or e.dxf.layer in ("A-SECT", "A-GRID")
                or kind == "INSERT" and e.dxf.name.startswith(("AP_SECTION_", "AP_AXIS_"))):
            m.delete_entity(e)
        elif e.dxf.layer == "A-LEVEL":
            cx = e.dxf.start.x if kind == "LINE" else e.dxf.insert.x
            if any(v["view"]["kind"] == "section"
                   and v["model_offset"][0]-250 <= cx <= v["model_offset"][0]+v["bounds"]["hi"][0]+10
                   for v in report["views"].values()):
                m.delete_entity(e)
        elif kind == "INSERT" and e.dxf.name.startswith("AP_OPENING_"):
            for attr in e.attribs:
                attr.dxf.height = 125
                if attr.dxf.text == "Д-02":
                    attr.set_placement((5640, 975), align=Anchor.MIDDLE_CENTER)
                elif attr.dxf.text in ("Д-01", "D-01"):
                    attr.set_placement((attr.dxf.align_point.x, -390), align=Anchor.MIDDLE_CENTER)
    # Remove only orphaned anonymous dimension pictures in our fresh example.
    for b in list(doc.blocks):
        if b.name.upper().startswith("*D") and b.name[2:].isdigit():
            if not m.query("DIMENSION"):
                doc.blocks.delete_block(b.name, safe=False)


def stamp(page, key, number, titles):
    english = key == "room-en"
    project = "Training project" if english else "Учебный проект"
    section_name = "Office" if english else "Мастерская"
    code = {"airflow": "АП-03-ОВ", "workshop": "CADBereit", "room-en": "CADBereit"}[key]
    add_frame(page, code=code, project=project, section=section_name, title=titles[0],
              second=titles[1] if len(titles) == 2 else "", number=number,
              total=len(NAMES[key][2]), english=english)


def plan_sheet(page, r, key, w, depth):
    en = key == "room-en"
    if en:
        stamp(page, key, 1, ("Floor plan", "Sections A-A and B-B"))
        label(page, (126, 276), "Floor plan at ±0.000 (1:50)", 5)
        plan(page, r, "p1", w, depth, (68, 128), True)
        for key2, title, cy in (("a1", "Section A-A", 225), ("b1", "Section B-B", 116)):
            label(page, (319, cy+55), title+" (1:50)", 5)
            section(page, r, key2, depth, (319, cy), 50)
        notes(page, "All dimensions are in millimetres. Levels are in metres.",
              "The finished floor is the reference level ±0.000.",
              "Door D-01 opens inwards. Window W-01 has a 900 mm sill.")
    else:
        stamp(page, key, 1, ("План на отм. 0,000", "Разрез А-А"))
        label(page, (158, 280), "План на отм. 0,000 (1:50)", 5)
        plan(page, r, "arch", w, depth, (51, 100))
        label(page, (347, 280), "Разрез А-А (1:100)", 5)
        section(page, r, "cut", depth, (347, 225), 100)
        layout_table(page, "Ведомость проёмов", 289, 158, [30, 59, 27],
                     ["Марка", "Размер, мм", "Кол."],
                     [["Д-01", "1000×2200", "1"], ["Д-02", "900×2100", "1"],
                      ["ОК-01", "2300×1650", "1"], ["ОК-02", "2300×1650", "1"]], 11)
        notes(page, "За отметку 0,000 принят уровень чистого пола мастерской.",
              "Размеры приведены в миллиметрах, отметки в метрах.",
              "Наружные стены 200 мм. Перегородки 140 и 100 мм.")


def ventilation(page, r, key, w, depth):
    stamp(page, key, 1, ("План на отм. 0,000", "Система П1"))
    label(page, (159, 277), "План на отм. 0,000 (1:50)", 5)
    label(page, (347, 276), "Оборудование системы П1", 5)
    plan(page, r, "vp", w, depth, (61, 110))
    layout_table(page, "", 289, 264, [21, 64, 31], ["Марка", "Наименование", "Размер, мм"],
                 r["schedules"]["equipment"]["rows"], 10)
    devices = r["services"]["devices"]
    rows = [[devices[f"a{i}"]["mark"], str(int(r["parameters"][f"Q{i}"]))] for i in range(1, 4)]
    layout_table(page, "Распределение воздуха", 289, 167, [58, 58],
                 ["Диффузор", "Расход, м³/ч"], rows, 10)
    notes(page, "Отметка оси воздуховодов +2,800.",
          "Расходы по ветвям приняты по учебному заданию.",
          "Схему системы П1 см. на листе 2.")


def supply(page, r, key):
    stamp(page, key, 2, ("Схема системы П1",))
    label(page, (151, 276), "Схема системы П1", 5)
    axon(page, r, "va", (151, 162), 40)
    rows = [v[0].split()+v[1:] for v in r["schedules"]["air"]["rows"]]
    layout_table(page, "Расход и скорость воздуха", 273, 267, [21, 37, 35, 40],
                 ["Участок", "Сечение, мм", "Расход, м³/ч", "Скорость, м/с"], rows, 10)
    layout_table(page, "Баланс системы П1", 273, 146, [68, 65],
                 ["Участки", "Расход, м³/ч"], [["У1", rows[0][2]],
                    ["У4 + У5 + У7", str(sum(int(rows[k][2]) for k in (3, 4, 6)))]], 10)
    notes(page, "Скорость определена по заданному расходу и площади сечения.",
          "В таблице приведены расчётные значения для учебного примера.",
          "Размещение оборудования см. на листе 1.")


def dimension_labels(doc):
    # Plain cached labels avoid an unsupported MTEXT annotation context in DWG.
    for block in doc.blocks:
        if block.name.startswith("*D"):
            for mt in list(block.query("MTEXT")):
                label(block, mt.dxf.insert, mt.plain_text(), mt.dxf.char_height,
                      layer=mt.dxf.layer, rotation=mt.get_rotation())
                block.delete_entity(mt)


def check_paper(doc):
    """The printable area excludes the title block, even on continuation sheets."""
    for layout in doc.layouts:
        if layout.name == "Model":
            continue
        stamps = layout.query('INSERT[name=="AP_STAMP_F3"]')
        if len(stamps) != 1:
            raise ValueError(f"{layout.name} needs a single title block")
        for item in layout.query("VIEWPORT"):
            v = item.dxf
            if v.id == 1:
                continue
            x, y = v.center.x, v.center.y
            left, right = x-v.width/2, x+v.width/2
            bottom, top = y-v.height/2, y+v.height/2
            if (left < 20 or bottom < 5 or right > 415 or top > 292
                    or right > 230 and bottom < 60):
                raise ValueError(f"Viewport {layout.name}/{v.id} overlaps frame or title block")


def prepare(key, folder, output, font_path=Path("C:/Windows/Fonts/GOST2304A.ttf")):
    w, depth, sheets = NAMES[key]
    r = json.loads((folder/"report.json").read_bytes())
    doc = ezdxf.readfile(folder/"model.dxf")
    if (r["parameters"]["W"] != w or tuple(r["summary"]["sheets"]) != sheets
            or doc.units != 4 or [v.name for v in doc.layouts if v.name != "Model"] != list(sheets)):
        raise ValueError("Use the original, unmodified CADBereit example issue")
    setup(doc)
    clean_annotations(doc, r)
    if key == "workshop":
        spds_workshop.draw(doc, r, plan, stamp, viewport, label, line, axis, dimension)
        plan_sheet(doc.layouts.get("s01"), r, key, w, depth)
    elif key == "airflow":
        ventilation(doc.layouts.get("s01"), r, key, w, depth)
        supply(doc.layouts.get("s02"), r, key)
    elif key == "water":
        # Reuse the blank ISO page setup only, with an independent model.
        doc.modelspace().delete_all_entities()
        spds_water.draw(doc.layouts.get("sheet1"), line, label, viewport, axis, dimension)
    else:
        plan_sheet(doc.layouts.get("sheet1"), r, key, w, depth)
    for space in doc.layouts:
        # Replacing the default view can leave a gap before the first detail.
        # DWG readers enumerate paper viewports in tab order starting at one.
        for index, view in enumerate(space.query("VIEWPORT"), 1):
            view.dxf.id = index
        for ref in space.query("INSERT"):
            if ref.attribs:
                for a in [*ref.attribs, ref.seqend]:
                    a.dxf.owner = ref.dxf.handle
    if output.exists() or output.suffix.lower() != ".dxf":
        raise ValueError("Choose an unused DXF path")
    check_paper(doc)
    dimension_labels(doc)
    fonts = {"AP_GOST_A": font_path, "AP": font_path.parent/"GOST_B_Italic.ttf"}
    if "AP_GOST_B" in doc.styles:
        fonts["AP_GOST_B"] = fonts["AP"]
    count = align_text(doc, fonts)
    doc.saveas(output)
    result = ezdxf.readfile(output)
    audit = result.audit()
    if audit.errors or audit.fixes:
        raise ValueError([e.message for e in (audit.errors+audit.fixes)[:5]])
    if verify_text(result, fonts) != count:
        raise ValueError("Text count changed after saving")
    return result


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("example", choices=NAMES)
    cli.add_argument("issue", type=Path)
    cli.add_argument("output", type=Path)
    cli.add_argument("--font", type=Path, default=Path("C:/Windows/Fonts/GOST2304A.ttf"))
    cli.add_argument("--dwg-adapter", type=Path, help="Local CADBereitDwg.dll from CADBereit")
    args = cli.parse_args()
    dwg = args.output.with_suffix(".dwg")
    if args.dwg_adapter and (dwg.exists() or not args.dwg_adapter.is_file()
                             or args.dwg_adapter.name != "CADBereitDwg.dll"):
        cli.error("Use a trusted CADBereit adapter and a new DWG destination")
    prepare(args.example, args.issue, args.output, args.font)
    if args.dwg_adapter:
        data = subprocess.run(["dotnet", str(args.dwg_adapter.resolve())],
                              input=args.output.read_bytes(), capture_output=True, timeout=90)
        if data.returncode or not data.stdout.startswith(b"AC1032"):
            raise ValueError(data.stderr.decode(errors="replace")[:200] or "DWG conversion failed")
        with dwg.open("xb") as target:
            target.write(data.stdout)
