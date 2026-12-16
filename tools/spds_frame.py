"""Editable A3 landscape frames for the CADBereit examples (paper units in mm).

The three blocks share the tag names used by adapters/autocad/spds.py.
The host CAD application needs the upright GOST 2.304 type A font.
"""

from ezdxf.enums import TextEntityAlignment


_STYLE = "AP_GOST_A"
_LAYER = "AP_SPDS"
_FRAME = "AP_FRAME_A3_L"
_STAMP = "AP_STAMP_F3"
_AGREE = "AP_AGREEMENT"


def _rule(block, x, y, u, v, weight=50):
    block.add_line((x, y), (u, v), dxfattribs={"lineweight": weight})


def _caption(block, x, y, text="", *, tag=None, height=2.5, vertical=False, width=1.0):
    attrs = dict(style=_STYLE, height=height, rotation=90 if vertical else 0, width=width)
    if tag:
        item = block.add_attdef(tag, text=text, dxfattribs=dict(attrs, prompt=tag))
    else:
        item = block.add_text(text, dxfattribs=attrs)
    item.set_placement((x, y), align=TextEntityAlignment.MIDDLE_CENTER)


def _border(block, english):
    for x in (20, 415):
        _rule(block, x, 5, x, 292)
    for y in (5, 292):
        _rule(block, 20, y, 415, y)
    for x in (8, 13):
        _rule(block, x, 5, x, 90)
    for y in (5, 30, 65, 90):
        _rule(block, 8, y, 20, y)
    for y, tag, ru, en in (
        (17.5, "INVENTORY", "Инв. № подл.", "Orig. no."),
        (47.5, "ARCHIVE_DATE", "Подп. и дата", "Sign. & date"),
        (77.5, "REPLACES", "Взам. инв. №", "Replaces no."),
    ):
        _caption(block, 10.5, y, en if english else ru, vertical=True)
        _caption(block, 16.5, y, tag=tag, vertical=True)
    _caption(block, 400, 2.5, "Format A3" if english else "Формат А3")


def _agreement(block, english):
    # Continue the top edge of the archive fields without tracing it twice.
    _rule(block, 5, 90, 8, 90)
    for x in (5, 10, 15):
        _rule(block, x, 90, x, 155)
    for y in (110, 130, 145, 155):
        _rule(block, 5 if y == 155 else 10, y, 20, y)
    _caption(block, 7.5, 122.5, "Approval" if english else "Согласовано", vertical=True)
    for i, x in enumerate((12.5, 17.5), 1):
        for j, y in enumerate((100, 120, 137.5, 150), 1):
            _caption(block, x, y, tag=f"AGREE_{i}_{j}", vertical=True)


def _title_block(block, english):
    # Form 3. The lower and right edges already belong to the sheet border.
    _rule(block, 0, 55, 185, 55)
    for x in (0, 20, 40, 55, 65):
        _rule(block, x, 0, x, 55)
    for x in (10, 30):
        _rule(block, x, 30, x, 55)
    for y in range(5, 55, 5):
        _rule(block, 0, y, 65, y, 50 if y in (30, 35) else 25)
    for y in (15, 30, 45):
        _rule(block, 65, y, 185, y)
    _rule(block, 135, 0, 135, 30)
    for x in (150, 165):
        _rule(block, x, 15, x, 30)
    _rule(block, 135, 25, 185, 25)

    labels = (("Rev.", "Qty.", "Sheet", "Doc.", "Sign.", "Date") if english else
              ("Изм.", "Кол.уч.", "Лист", "№ док.", "Подп.", "Дата"))
    for i, (x, label) in enumerate(zip((5, 15, 25, 35, 47.5, 60), labels), 1):
        _caption(block, x, 32.5, label, width=.9 if i in (2, 4) else 1.)
        for j in range(1, 5):
            _caption(block, x, 57.5 - 5*j, tag=f"REV_{j}_{i}")

    roles = (("Drawn", "Checked", "", "", "Standards", "") if english else
             ("Разраб.", "Пров.", "", "", "Н. контр.", ""))
    for i, role in enumerate(roles, 1):
        y = 32.5 - 5*i
        _caption(block, 10, y, role, tag=f"ROLE_{i}")
        for x, name in ((30, "NAME"), (47.5, "SIGNATURE"), (60, "DATE")):
            _caption(block, x, y, tag=f"{name}_{i}")

    for x, tag, ru, en in (
        (142.5, "STAGE", "Стадия", "Stage"),
        (157.5, "NUMBER", "Лист", "Sheet"),
        (175, "TOTAL", "Листов", "Sheets"),
    ):
        _caption(block, x, 27.5, en if english else ru)
        _caption(block, x, 20, tag=tag, height=3.5)
    for x, y, h, tag in (
        (125, 50, 5, "CODE"),
        (125, 37.5, 5, "OBJECT"),
        (100, 22.5, 3.5, "SECTION"),
        (100, 10.5, 3.5, "TITLE"),
        (100, 4.5, 3.5, "TITLE_LINE2"),
        (160, 7.5, 3.5, "ORGANIZATION"),
    ):
        _caption(block, x, y, tag=tag, height=h)


def add_frame(layout, *, code, project, section, title, second="", number=1, total=1,
              english=False):
    """Add form 3 to an unframed A3 layout and return its editable title block.

    Use one language per drawing. Supply the site or project name in project,
    the building name in section, and the view names in title and second.
    Leave the reserved rectangle (230, 5) to (415, 60) clear of viewports.
    """
    if not layout.is_any_paperspace:
        raise ValueError("An A3 paper layout is required")
    if type(number) is not int or type(total) is not int or not 1 <= number <= total:
        raise ValueError("Expected 1 <= number <= total in whole sheets")
    if any(ref.dxf.name.upper() in (_FRAME, _STAMP, _AGREE) for ref in layout.query("INSERT")):
        raise ValueError("Layout already contains a CADBereit frame")

    doc = layout.doc
    if _LAYER not in doc.layers:
        doc.layers.add(_LAYER, color=7)
    if _STYLE not in doc.styles:
        style = doc.styles.add(_STYLE, font="GOST2304A.ttf")
        style.set_extended_font_data("GOST 2.304 type A")

    def place(name, draw, point=(0, 0), values=None):
        if name not in doc.blocks:
            draw(doc.blocks.new(name), english)
        ref = layout.add_blockref(name, point, dxfattribs={"layer": _LAYER})
        ref.add_auto_attribs(values or {})
        # Keep the INSERT as the owner of its attribute sequence in the DXF.
        for attr in [*ref.attribs, ref.seqend]:
            attr.dxf.owner = ref.dxf.handle
        return ref

    place(_FRAME, _border)
    if number == 1:
        place(_AGREE, _agreement)
    fields = {
        "CODE": code, "OBJECT": project, "SECTION": section,
        "TITLE": title, "TITLE_LINE2": second,
        "NUMBER": str(number) if total > 1 else "",
        "TOTAL": str(total) if number == 1 else "",
    }
    return place(_STAMP, _title_block, (230, 5), fields)
