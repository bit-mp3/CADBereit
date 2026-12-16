"""Plan-only workshop plates. Coordinates are local to each CADBereit plan, in mm."""
from math import cos, sin, radians, sqrt
from ezdxf.math import Vec2

COLORS = {
    "OV-DUCT": 0x005D78, "OV-AXIS": 0xC1328C, "OT-T1": 0xDA4045,
    "OT-T2": 0x4279DF, "OT-CABINET": 0x656E75, "K1-PIPE": 0xB43030,
    "VK-FIXTURE": 0x30363C, "A-SCREEN": 0x383D42,
}


def symbol(doc, name, layer, points=(), closed=True, weight=30):
    block = doc.blocks.new(name)
    if points:
        block.add_lwpolyline(points, close=closed, dxfattribs=pen(layer, weight))
    return block


def pen(layer, weight=30):
    return {"layer": layer, "lineweight": weight}


def segment(space, layer, a, b, weight=30):
    space.add_line(a, b, dxfattribs=pen(layer, weight))


def box(space, layer, left, bottom, right, top, weight=30):
    space.add_lwpolyline([(left, bottom), (right, bottom), (right, top), (left, top)],
                         close=True, dxfattribs=pen(layer, weight))


class Plan:
    def __init__(self, doc, report, view):
        self.m = doc.modelspace()
        self.x, self.y = report["views"][view]["model_offset"]

    def at(self, x, y):
        return self.x+x, self.y+y

    def place(self, name, layer, x, y, angle=0):
        self.m.add_blockref(name, self.at(x, y), dxfattribs={"layer": layer, "rotation": angle})

    def path(self, layer, *points, weight=30):
        self.m.add_lwpolyline([self.at(*p) for p in points], dxfattribs=pen(layer, weight))


def fixtures(doc):
    layer = "VK-FIXTURE"
    b = symbol(doc, "CM-BASIN-600", layer, [(-300, 0), (300, 0), (300, -345),
               (265, -420), (180, -465), (-180, -465), (-265, -420), (-300, -345)])
    b.add_ellipse((0, -258), (250, 0), .63, dxfattribs=pen(layer, 20))
    for x, y, r in [(0, -220, 22), (-65, -55, 17), (65, -55, 17)]:
        b.add_circle((x, y), r, dxfattribs=pen(layer, 20))
    box(b, layer, -12, -153, 12, -43, 20)
    segment(b, layer, (-48, -55), (48, -55), 20)
    b = symbol(doc, "CM-FLOOR-DRAIN", layer)
    box(b, layer, -90, -90, 90, 90)
    box(b, layer, -75, -75, 75, 75, 18)
    for x in range(-60, 61, 20):
        segment(b, layer, (x, -75), (x, 75), 20)
    segment(b, layer, (-75, 0), (75, 0), 18)
    b = symbol(doc, "CM-SERVICE-WALL", "A-SCREEN")
    # The service return and the two thin access panels form an L in plan.
    box(b, "A-SCREEN", 9000, 1780, 9100, 2410, 40)
    box(b, "A-SCREEN", 9100, 1780, 10000, 1880, 40)
    box(b, "A-SCREEN", 10000, 670, 10400, 770, 40)
    for x0, y0, x1, y1 in [(9000, 1780, 9100, 2410), (9100, 1780, 10000, 1880),
                            (10000, 670, 10400, 770)]:
        for i in range(-100, max(y1-y0, x1-x0), 56):
            a = (x0+max(i, 0), y0+max(-i, 0))
            dx = min(x1-a[0], y1-a[1])
            if dx > 0 and not (y0 == 670 and a[0] < 10238 and a[0]+dx > 10162):
                segment(b, "A-HATCH", a, (a[0]+dx, a[1]+dx), 13)
    for a, end in [((10000, 770), (10000, 1880)), ((6210, 2210), (9000, 2210))]:
        segment(b, "A-SCREEN", a, end, 35)


def equip(p):
    p.place("CM-SERVICE-WALL", "A-SCREEN", 0, 0)
    for x in (7000, 8200):
        p.place("CM-BASIN-600", "VK-FIXTURE", x, 2210)
    p.place("CM-FLOOR-DRAIN", "VK-FIXTURE", 7450, 900)


def exhaust(doc, p):
    duct, axis = "OV-DUCT", "OV-AXIS"
    b = symbol(doc, "CM-VE-GRILLE", duct, [(0, 0), (170, 100), (170, -100)])
    segment(b, duct, (0, -100), (0, 100))
    b = symbol(doc, "CM-VE-SHAFT", duct)
    box(b, duct, -200, -150, 200, 150, 35)
    segment(b, duct, (-200, -150), (-120, 80))
    segment(b, duct, (-120, 80), (200, 150))
    segment(b, axis, (0, -150), (0, 150), 15)
    b = symbol(doc, "CM-VE-ELBOW", duct)
    for r in (37.5, 112.5):
        b.add_arc((0, 0), r, 180, 270, dxfattribs=pen(duct))
    b.add_arc((0, 0), 75, 180, 270, dxfattribs=pen(axis, 15))
    for angle in range(180, 271, 18):
        t = radians(angle)
        segment(b, duct, (37.5*cos(t), 37.5*sin(t)), (112.5*cos(t), 112.5*sin(t)), 20)
    b = symbol(doc, "CM-VE-TRANSITION", duct)
    b.add_circle((0, 0), 37.5, dxfattribs=pen(duct, 25))
    for t, start in [(-18.75, 0), (18.75, 180)]:
        b.add_arc((t, 0), 18.75, start, start+180, dxfattribs=pen(duct, 20))
    b = symbol(doc, "CM-VE-TEE", duct)
    segment(b, duct, (37.5, -80), (37.5, 80))
    for sign in (-1, 1):
        segment(b, duct, (-37.5, 80*sign), (37.5, 80*sign), 20)
        segment(b, duct, (-37.5, 80*sign), (-37.5, 37.5*sign))
        segment(b, duct, (-37.5, 37.5*sign), (-85, 37.5*sign))
    segment(b, duct, (-85, -37.5), (-85, 37.5), 20)
    segment(b, axis, (-85, 0), (0, 0), 15)
    segment(b, axis, (0, -80), (0, 80), 15)

    def run(x, y, u, v):
        a, b = Vec2(x, y), Vec2(u, v)
        n = (b-a).orthogonal().normalize(37.5)
        for shift in (n, -n):
            p.path(duct, a+shift, b+shift, weight=35)
        p.path(axis, a, b, weight=15)

    p.place("CM-VE-GRILLE", duct, 9240, 2550, 90)
    run(9240, 2550, 9240, 2220)
    p.place("CM-VE-ELBOW", duct, 9315, 2220)
    run(9315, 2145, 9600, 2145)
    p.place("CM-VE-TRANSITION", duct, 9370, 2145)
    p.place("CM-VE-SHAFT", duct, 9800, 2145)
    run(10000, 2145, 10125, 2145)
    p.place("CM-VE-ELBOW", duct, 10125, 2070, 180)
    p.place("CM-VE-TRANSITION", duct, 10200, 2015, 90)
    run(10200, 2070, 10200, 1340)
    p.place("CM-VE-TEE", duct, 10200, 1260)
    run(10200, 1180, 10200, 670)
    run(10115, 1260, 10000, 1260)
    p.place("CM-VE-GRILLE", duct, 10000, 1260, 180)
    p.place("CM-VE-GRILLE", duct, 10200, 670, 270)


def heating(doc, p):
    hot, cold, cabinet = "OT-T1", "OT-T2", "OT-CABINET"
    b = symbol(doc, "CM-OT-RADIATOR-1000", hot)
    box(b, hot, 0, 0, 1000, 200, 40)
    b = symbol(doc, "CM-OT-DISTRIBUTOR-4", cabinet)
    box(b, cabinet, 0, 0, 290, 650, 35)
    for layer, x in [(hot, 120), (cold, 70)]:
        segment(b, layer, (x, 45), (x, 605), 35)
    for i in range(4):
        for layer, x, y in [(hot, 120, 90+i*140), (cold, 70, 140+i*140)]:
            segment(b, layer, (x, y), (290, y), 30)
            b.add_circle((x, y), 9, dxfattribs=pen(layer, 25))
            for s in (-1, 1):
                segment(b, layer, (210, y), (210+s*21, y+13), 20)
                segment(b, layer, (210, y), (210+s*21, y-13), 20)
                segment(b, layer, (210+s*21, y-13), (210+s*21, y+13), 20)
    p.place("CM-OT-DISTRIBUTOR-4", cabinet, 50, 3150)
    # Parallel 45 degree mitres. The outer line is offset along both normals.
    for i, x, direction, turn in [(0, 550, -1, 450), (1, 3500, -1, 1150),
                                   (2, 7200, 1, 4150), (3, 2200, 1, 750)]:
        y = 7040 if direction == 1 else 260
        p.place("CM-OT-RADIATOR-1000", hot, x, y if direction == 1 else y-200)
        for layer, dy in [(hot, 0), (cold, 50)]:
            sy = 3240+140*i+dy
            end = x+90+direction*(25-dy)
            start = turn+direction*(25-dy)*(sqrt(2)-1)
            assert start > 340 and end > start and abs(y-sy) > end-start
            p.path(layer, (340, sy), (start, sy), (end, sy+direction*(end-start)),
                   (end, y), weight=35)


def drainage(doc, p):
    layer = "K1-PIPE"
    b = symbol(doc, "CM-K1-RISER-110", layer)
    for r in (55, 75):
        b.add_circle((0, 0), r, dxfattribs=pen(layer, 30))
    b = symbol(doc, "CM-K1-SOCKET", layer)
    b.add_ellipse((0, 0), (0, 29), .36, dxfattribs=pen(layer, 20))
    b = symbol(doc, "CM-K1-OUTLET", layer)
    b.add_circle((0, 0), 23, dxfattribs=pen(layer, 25))
    segment(b, layer, (-16, -16), (16, 16), 20)
    segment(b, layer, (-16, 16), (16, -16), 20)
    p.place("CM-K1-RISER-110", layer, 10200, 900)
    p.path(layer, (7540, 900), (10125, 900), weight=35)
    p.path(layer, (7000, 2013), (7000, 2210), (7100, 2310), (10050, 2310),
           (10200, 2160), (10200, 975))
    p.path(layer, (8200, 2013), (8200, 2210), (8300, 2310))
    for x in (7000, 8200):
        p.place("CM-K1-OUTLET", layer, x, 1990)
    for x, y, angle in [(7130, 2310, 0), (8260, 2270, 45), (8350, 2310, 0),
                         (10030, 2310, 0), (10200, 2130, 90), (10200, 1040, 90),
                         (7610, 900, 0), (10060, 900, 0)]:
        p.place("CM-K1-SOCKET", layer, x, y, angle)


def legend(page, items, line, label):
    for i, (layer, text) in enumerate(items):
        x, y = 32+92*(i % 2), 42-17*(i//2)
        line(page, (x, y), (x+21, y), 40, layer)
        label(page, (x+26, y), text, 3.5, left=True)


def draw(doc, report, plan, stamp, viewport, label, line, axis, dimension):
    """Use the same walls, plumbing fixtures and service recess on each plan."""
    if set(report["views"]) != {"arch", "vp", "hp", "sp", "cut"}:
        raise ValueError("Use the workshop-plan.ap base, not the mechanical demo")
    for layer, color in COLORS.items():
        doc.layers.add(layer, color=7).dxf.true_color = color
    plans = {k: Plan(doc, report, k) for k in ("arch", "vp", "hp", "sp")}
    fixtures(doc)
    for p in plans.values():
        equip(p)
    exhaust(doc, plans["vp"])
    heating(doc, plans["hp"])
    drainage(doc, plans["sp"])
    m = doc.modelspace()
    for hatch in m.query("HATCH"):
        x = hatch.paths.paths[0].vertices[0][0]
        if any(-200 <= x-plans[k].x <= 10600 for k in ("vp", "sp")):
            hatch.set_pattern_scale(10.5)
            if abs(x-plans["vp"].x-2600) < .01:
                pts = [(9202.5, 2410.1), (9277.5, 2410.1), (9277.5, 2549.9), (9202.5, 2549.9)]
                hatch.paths.add_polyline_path([plans["vp"].at(*a) for a in pts], is_closed=True, flags=0)
                hatch.dxf.hatch_style = 0
    for k, number, name in [("vp", 2, "Вытяжная вентиляция ВЕ1"), ("sp", 4, "Канализация К1")]:
        p = plans[k]
        page = doc.layouts.get("s0"+str(number))
        scale = 25 if k == "vp" else 15
        stamp(page, "workshop", number, (name, f"План моечной (1:{scale})"))
        if k == "vp":
            label(page, (142, 278), "Вытяжная вентиляция ВЕ1 (1:25)", 5)
            viewport(page, p.at(0, 0), (5040, -780), (10880, 2950), (142, 171), 25)
            label(page, (338, 278), "Узел в нише (1:12,5)", 5)
            viewport(page, p.at(0, 0), (8910, 370), (10660, 2760), (338, 169), 12.5)
            dimension(m, p.at(9000, 1780), p.at(10000, 1780), 1480, s=25)
            dimension(m, p.at(9000, 1780), p.at(9000, 2410), p.x+8740, True, 25)
            legend(page, [("OV-DUCT", "Воздуховод"), ("OV-AXIS", "Ось воздуховода"),
                          ("A-SCREEN", "Перегородка ниши"), ("VK-FIXTURE", "Сантехнические приборы")],
                   line, label)
        else:
            label(page, (217.5, 283), "Канализация К1 (1:15)", 5)
            viewport(page, p.at(0, 0), (5040, -545), (10815, 2765), (217.5, 172), 15)
            dimension(m, p.at(7450, 810), p.at(10200, 825), 350, s=15)
            dimension(m, p.at(7150, 0), p.at(7360, 900), p.x+7150, True, 15)
            for x, y, dx, dy, title in [(8940, 900, -230, 225, "К1  Ø110   i = 0,02"),
                                          (8800, 2310, -210, -930, "К1  Ø50"),
                                          (10147, 953, -570, 620, "Ст. К1  Ø110")]:
                end = x+dx
                p.path("CM-DETAIL", (x, y), (end, y+dy), (end-580, y+dy), weight=18)
                m.add_circle(p.at(x, y), 13, dxfattribs=pen("CM-DETAIL", 20))
                label(m, p.at(end-290, y+dy+52), title, 52.5)
            legend(page, [("K1-PIPE", "Канализация К1"), ("VK-FIXTURE", "Сантехнические приборы"),
                          ("A-SCREEN", "Перегородка ниши")], line, label)
        axis(m, p.at(10500, -200-15*scale), p.at(10500, 2700), "2", scale)
        axis(m, p.at(10600+6*scale, -100), p.at(5100, -100), "А", scale)
        dimension(m, p.at(6210, 0), p.at(10400, 0), -200-8*scale, s=scale)
        for start, end in [(0, 680), (680, 1580), (1580, 2410)]:
            dimension(m, p.at(6210, start), p.at(6210, end), p.x+6490, True, scale)
    page = doc.layouts.get("s03")
    stamp(page, "workshop", 3, ("Отопление", "План и узлы подключения"))
    label(page, (158, 277), "План отопления (1:50)", 5)
    plan(page, report, "hp", 10400, 7300, (51, 101))
    p = plans["hp"]
    label(page, (348, 277), "Коллектор на четыре контура (1:10)", 5)
    viewport(page, p.at(0, 0), (-215, 3070), (855, 3890), (348, 224), 10)
    label(page, (348, 161), "Подключение радиатора (1:10)", 5)
    viewport(page, p.at(0, 0), (2120, 6690), (3280, 7510), (348, 111), 10)
    # The detail is a second view of the same connected pair in model space.
    for x, y, mark in [(304.5, 86, "Т2"), (309.5, 97, "Т1")]:
        page.add_circle((x, y), .65, dxfattribs=pen("CM-DETAIL", 18))
        line(page, (x, y), (x+10, y-5), 18)
        line(page, (x+10, y-5), (x+26, y-5), 18)
        label(page, (x+18, y-2), mark, 3.5)
    legend(page, [("OT-T1", "Подающий трубопровод Т1"), ("OT-T2", "Обратный трубопровод Т2"),
                  ("OT-CABINET", "Коллекторный шкаф")], line, label)
