"""Single-line K1 graphics for CADBereit's workshop plan and axonometry."""
from ezdxf.math import Vec2, intersection_line_line_2d


def _rim_distance(block, direction):
    """Intersect the actual projected symbol, including the fall in the pipe."""
    circle = block.query("CIRCLE").first
    if circle is not None:
        return circle.dxf.radius
    rim = block.query("LWPOLYLINE").first
    points = [Vec2(p) for p in rim.get_points("xy")]
    radius = max(p.magnitude for p in points) * 2
    ray = (Vec2(), direction.normalize(radius))
    for pair in zip(points, points[1:] + points[:1]):
        hit = intersection_line_line_2d(ray, pair, virtual=False)
        if hit is not None:
            return hit.magnitude
    raise ValueError(f"No rim intersection in {block.name}")


def _replace_graphics(block):
    # Keep ATTDEF entities and every INSERT, including the hidden route data.
    for item in list(block):
        if item.dxftype() != "ATTDEF":
            block.delete_entity(item)


def _run(block, scale, start_gap, end_gap, *, show_flow=False):
    # The first rectangle is the projected run between fittings. The attribute
    # LENGTH_MM instead records its untrimmed 3D length, including the fall.
    rectangle = block.query("LWPOLYLINE").first
    if rectangle is None or not rectangle.closed:
        return
    length = max(p[0] for p in rectangle.get_points("xy"))
    end = length - end_gap
    if end <= start_gap:
        raise ValueError(f"Short drain segment in {block.name}")
    _replace_graphics(block)
    block.add_line((start_gap, 0), (end, 0), dxfattribs={"lineweight": 30})
    if show_flow:
        # Local +X points towards the stack. Only mark the long plan run.
        size = min(1.8 * scale, (end - start_gap) / 3)
        tip = start_gap + 0.64 * (end - start_gap)
        block.add_lwpolyline([(tip - size, size / 2), (tip, 0), (tip - size, -size / 2)],
                             dxfattribs={"lineweight": 20})


def _bend(block):
    arcs = list(block.query("ARC"))
    if len(arcs) != 2:
        return
    # Join the original tangency points with a 45 degree chamfer in plan.
    # In axonometry the same endpoints preserve the projected slope.
    start = arcs[0].start_point.lerp(arcs[1].start_point)
    end = arcs[0].end_point.lerp(arcs[1].end_point)
    block.add_line(start, end, dxfattribs={"lineweight": 30})
    for item in [*arcs, *block.query("HATCH")]:
        block.delete_entity(item)


def _grate(block):
    rim = block.query("LWPOLYLINE").first
    a, b, c, d = (Vec2(p) for p in rim.get_points("xy"))
    _replace_graphics(block)
    block.add_lwpolyline([a, b, c, d], close=True, dxfattribs={"lineweight": 30})
    for t in (0.2, 0.4, 0.6, 0.8):
        block.add_line(a.lerp(b, t), d.lerp(c, t), dxfattribs={"lineweight": 20})


def format_drain(doc, report):
    """Redraw the example's gravity pipe using its original block coordinates."""
    data = report["services"]
    route = data["routes"]["drain"]
    system = route["system"]
    if route["slope"] <= 0 or route["points"][-1] != data["devices"]["st1"]["at"]:
        raise ValueError("Expected the workshop drain to fall towards the stack")
    model = doc.modelspace()
    inserts = [e for e in model.query('INSERT[layer=="P-SANR"]')
               if e.get_attrib_text("SYSTEM") == system]
    for projection, view in (("PLAN", "sp"), ("ISO", "sa")):
        selected = [e for e in inserts if e.dxf.name.startswith(f"AP_{projection}_")]
        trap, = (e for e in selected if e.get_attrib_text("BLOCK") == "trap")
        riser, = (e for e in selected if e.get_attrib_text("BLOCK") == "stack")
        scale = report["views"][view]["scale"]
        _grate(doc.blocks[trap.dxf.name])
        outline = doc.blocks[riser.dxf.name]
        iso = projection == "ISO"
        # A single outer rim identifies the fixture. The coincident PLAN_STACK
        # reference carries the downpipe attributes only.
        if iso:
            for poly in list(outline.query("LWPOLYLINE"))[1:]:
                outline.delete_entity(poly)
        else:
            for circle in list(outline.query("CIRCLE"))[1:]:
                outline.delete_entity(circle)
        for item in outline.query("CIRCLE LWPOLYLINE"):
            item.dxf.lineweight = 30
        # Stop the leaders at the symbol edges, without moving the label text.
        for fixture in (trap, riser):
            rim = doc.blocks[fixture.dxf.name]
            center = Vec2(fixture.dxf.insert)
            for line in model.query('LINE[layer=="P-NOTE"]'):
                start = Vec2(line.dxf.start) - center
                if 0 < start.magnitude < 4 * scale:
                    distance = _rim_distance(rim, start)
                    line.dxf.start = center + start.normalize(distance)
        for insert in selected:
            block = doc.blocks[insert.dxf.name]
            kind = insert.get_attrib_text("TYPE")
            direction = Vec2.from_deg_angle(insert.dxf.rotation)
            if kind == "PIPE_BEND":
                _bend(block)
            elif kind == "STACK" and not iso:
                _replace_graphics(block)
            elif kind == "STACK":
                _run(block, scale, _rim_distance(outline, direction), 0)
            elif kind == "PIPE":
                # Mask only the part under the two symbols. The trap projects
                # as a rhombus in the axonometry and a square on the plan.
                first = insert.dxf.insert.isclose(trap.dxf.insert)
                if first:
                    gap = _rim_distance(doc.blocks[trap.dxf.name], direction)
                    _run(block, scale, gap, 0)
                else:
                    _run(block, scale, 0, _rim_distance(outline, -direction),
                         show_flow=not iso)
