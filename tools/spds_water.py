"""One original A3 teaching plate. Paired supply and drainage risers.

These circuits show the drawing conventions only. No pipe sizing, hydraulic
calculations or construction details are provided.
"""
from spds_frame import add_frame


def draw(page, line, label, viewport, axis, dimension):
    doc = page.doc
    m = doc.modelspace()
    for name, rgb in (("VK-B1", 0x1749BD), ("VK-K1", 0xB12F28), ("VK-FIXTURE", 0x151515)):
        doc.layers.add(name, color=7, lineweight=30).dxf.true_color = rgb
    # Keep the diagram origins distinct from the example template origin.
    o = 60000

    def symbol(name, points, closed=True, weight=25):
        b = doc.blocks.new(name)
        b.add_lwpolyline(points, close=closed, dxfattribs={"lineweight": weight})
        return b

    def ref(name, x, y):
        return m.add_blockref(name, (o+x, y), dxfattribs={"layer": "VK-FIXTURE"})

    def path(layer, *points):
        for a, b in zip(points, points[1:]):
            line(m, (o+a[0], a[1]), (o+b[0], b[1]), 30, layer)

    def point(layer, x, y, radius):
        m.add_circle((o+x, y), radius, dxfattribs={"layer": layer, "lineweight": 30})

    def txt(x, y, text, height=125, **kw):
        label(m, (o+x, y), text, height, **kw)

    basin = symbol("CM-BASIN", [(-300, 0), (300, 0), (300, -385), (245, -455),
                                (-245, -455), (-300, -385)])
    basin.add_ellipse((0, -250), (253, 0), .63)
    basin.add_circle((0, -220), 23)
    basin.add_line((0, -30), (0, -132))
    basin.add_line((-63, -51), (63, -51))
    wc = symbol("CM-WC", [(-180, 0), (180, 0), (180, -145), (-180, -145)])
    for radius in (135, 174):
        wc.add_arc((0, -485), radius, 180, 360)
        for side in (-1, 1):
            wc.add_line((side*radius, -485), (side*(radius-45), -145))
    slab = symbol("CM-SLAB", [(-610, 0), (610, 0), (610, -180), (-610, -180)])
    for u in range(-590, 445, 95):
        slab.add_line((u, -180), (u+180, 0), dxfattribs={"lineweight": 18})
    symbol("CM-WC-ISOMETRIC", [(-140, 0), (140, 0), (0, -250)])
    sink = symbol("CM-BASIN-ISOMETRIC", [(-215, 0), (215, 0), (215, -60), (45, -140),
                                          (-45, -140), (-215, -60)])
    sink.add_line((-200, -60), (200, -60))
    stop = symbol("CM-VALVE", [(-70, -50), (70, 50), (70, -50), (-70, 50)])
    stop.add_line((0, 0), (0, 98))
    stop.add_line((-42, 98), (42, 98))
    # A two-fixture room. Pipe routes stay in the service zone behind the fixtures.
    for a, b in ((-200, 3800), (0, 3600)):
        v = 2200-a
        m.add_lwpolyline([(o+450, a), (o+a, a), (o+a, v), (o+b, v), (o+b, a), (o+1350, a)],
                         dxfattribs={"layer": "A-WALL-CUT", "lineweight": 50})
    for u in (450, 1350):
        line(m, (o+u, -200), (o+u, 0), 50, "A-WALL-CUT")
    line(m, (o+450, 0), (o+450, 900), 30, "A-DOOR")
    m.add_arc((o+450, 0), 900, 0, 90, dxfattribs={"layer": "A-DOOR"})
    for i, x in enumerate((-100, 3700)):
        axis(m, (o+x, -750), (o+x, 2500), str(i+1), 25)
    for i, y in enumerate((-100, 2300)):
        axis(m, (o-740, y), (o+3900, y), "АБ"[i], 25)
    dimension(m, (o-100, -200), (o+3700, -200), -485, s=25)
    dimension(m, (o-200, -100), (o-200, 2300), o-490, True, 25)
    line(m, (o, 1850), (o+3600, 1850), 25, "A-WALL-VIEW")
    ref("CM-WC", 950, 1850)
    ref("CM-BASIN", 2220, 1850)
    path("VK-B1", (3350, 2115), (820, 2115), (820, 1850))
    path("VK-B1", (2290, 2115), (2290, 1850))
    point("VK-B1", 3350, 2115, 37.5)
    path("VK-K1", (3100, 1970), (1050, 1970), (950, 1870), (950, 1850))
    path("VK-K1", (2340, 1970), (2220, 1850))
    point("VK-K1", 3100, 1970, 65)
    for x, y, elbow, name in [(3350, 2077.5, 890, "Ст В1-1"), (3100, 1905, 1270, "Ст К1-1")]:
        line(m, (o+x, y), (o+x-92, elbow), 18, "CM-TEXT")
        line(m, (o+x-92, elbow), (o+x-540, elbow), 18, "CM-TEXT")
        txt(x-316, elbow+72, name, 85)
    txt(950, 1040, "Ун", 85)
    txt(2220, 1220, "Ум", 85)
    viewport(page, (o, 0), (-915, -920), (3970, 2550), (128, 178), 25)
    label(page, (128, 276), "План типового этажа (1:25)", 5)
    # Horizontal offsets separate the two diagrams. Each symbol is a reusable block.
    for k, (layer, mark, cx) in enumerate((("VK-B1", "В1", 274), ("VK-K1", "К1", 366))):
        x = 12000 + k*9000
        label(page, (cx, 276), "Схема "+mark+" (1:50)", 5)
        for j in range(3):
            y = j*2700
            ref("CM-SLAB", x, y)
            line(m, (o+x-625, y), (o+x-840, y+215), 35, "A-LEVEL")
            line(m, (o+x-625, y), (o+x-410, y+215), 35, "A-LEVEL")
            line(m, (o+x-625, y), (o+x-625, y+365), 25, "A-LEVEL")
            line(m, (o+x-625, y+365), (o+x-1770, y+365), 25, "A-LEVEL")
            txt(x-1200, y+525, f"{j+1} этаж", 155)
            txt(x-1200, y+198, f"+{y/1000:.3f}".replace(".", ","), 155)
            ref("CM-WC-ISOMETRIC", x+1010, y+505)
            ref("CM-BASIN-ISOMETRIC", x+1750, y+900)
            txt(x+1010, y+696, "Ун", 125)
            txt(x+1750, y+1090, "Ум", 125)
            if k == 0:
                path(layer, (x, y+190), (x+395, y+190))
                path(layer, (x+535, y+190), (x+1350, y+190), (x+1750, y+590), (x+1750, y+760))
                path(layer, (x+870, y+190), (x+870, y+505))
                ref("CM-VALVE", x+465, y+190)
            else:
                path(layer, (x, y+165), (x+1190, y+165), (x+1750, y+725), (x+1750, y+760))
                path(layer, (x+1010, y+255), (x+920, y+165))
        if k == 0:
            path(layer, (x-1400, -935), (x-300, -935), (x, -635), (x, 6000))
            txt(x-880, -780, "Ввод В1", 145)
        else:
            path(layer, (x, 6520), (x, -635), (x+300, -935), (x+1400, -935))
            txt(x+880, -780, "Выпуск К1", 145)
        viewport(page, (o+x, 0), (-1960, -1250), (2130, 6820), (cx, 183), 50)
        label(page, (cx, 91), "Ст "+mark+"-1", 3.5)
    for j, (layer, caption) in enumerate((("VK-B1", "В1   Холодное водоснабжение"),
                                          ("VK-K1", "К1   Бытовая канализация"))):
        y = 81-j*11
        line(page, (39, y), (63, y), 35, layer)
        label(page, (68, y), caption, 3.5, left=True)
    label(page, (31, 39), "1. Ум обозначает умывальник, Ун обозначает унитаз.", left=True)
    label(page, (31, 30), "2. Высота этажа 2,7 м. За отметку 0,000 принят пол первого этажа.", left=True)
    label(page, (31, 21), "3. Схемы учебные. Подбор диаметров и расчёт расходов не выполнялись.", left=True)
    add_frame(page, code="CADBereit", project="Учебный проект", section="Санитарный узел",
              title="План типового этажа", second="Схемы В1 и К1")
