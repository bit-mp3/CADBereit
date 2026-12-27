"""Editable district networks. Keep physical centre lines in model space once.

The public helpers accept an ezdxf modelspace/layout. Section coordinates
and schedule lengths are in metres, layout and model coordinates in mm.
They check the saved entities independently of text or graphic symbols.
"""
from __future__ import annotations

from collections import defaultdict
from dataclasses import dataclass
from math import dist, fsum, isclose, isfinite, pi, sqrt


APP_ID = "CADBEREIT_TS"
HEAT_LAYER = "TS-HEAT"


def _check(condition: bool, message: str):
    if not condition:
        raise ValueError(message)


def _point(xy):
    x, y = float(xy[0]), float(xy[1])
    _check(isfinite(x) and isfinite(y), "Non-finite district coordinate")
    return x, y


def world(xy_m, origin_mm=(0, 0)):
    """Translate a survey point into drawing coordinates, without scaling details."""
    x, y = _point(xy_m)
    return origin_mm[0] + x * 1000, origin_mm[1] + y * 1000


@dataclass(frozen=True)
class PlanView:
    """A top-view paper window pinned at a known point of the actual model."""

    scale: float
    model_pin: tuple[float, float]
    paper_pin: tuple[float, float]
    bounds: tuple[float, float, float, float]

    def __post_init__(self):
        x0, y0, x1, y1 = self.bounds
        _check(x1 > x0 and y1 > y0 and self.scale > 0, "Invalid map window")
        for pair in (self.model_pin, self.paper_pin, (x0, y0), (x1, y1)):
            _point(pair)
        _check(isfinite(self.scale), "Invalid scale")

    def project(self, model_mm):
        return tuple(self.paper_pin[i] + (model_mm[i] - self.model_pin[i]) / self.scale
                     for i in range(2))

    def unproject(self, paper_mm):
        return tuple(self.model_pin[i] + (paper_mm[i] - self.paper_pin[i]) * self.scale
                     for i in range(2))

    def attach(self, layout, *, layer="S-VP", hide=()):
        x0, y0, x1, y1 = self.bounds
        centre = ((x0 + x1) / 2, (y0 + y1) / 2)
        layers = layout.doc.layers
        if not layers.has_entry(layer):
            layers.add(layer, plot=False)
        _check(not layers.get(layer).dxf.plot, f"{layer} must be a non-plot layer")
        for name in hide:
            _check(layers.has_entry(name), f"No layer {name} to freeze")
        status = 1 + max((v.dxf.status for v in layout.query("VIEWPORT")), default=1)
        viewport = layout.add_viewport(
            centre, (x1 - x0, y1 - y0), self.unproject(centre), (y1 - y0) * self.scale,
            status=status,
            dxfattribs={"layer": layer, "flags": 16384},
        )
        for name in hide:
            viewport.freeze(name)
        return viewport


def branch_counts(sections, root, consumers):
    """Count houses downstream of each edge in a radial supply network.

    Reject disconnected components, cycles, dead branches and multiple feeds.
    A consumer can only be a leaf, not another source or a junction.
    """
    consumers = tuple(consumers)
    leaves = set(consumers)
    _check(len(leaves) == len(consumers) and leaves and root not in leaves,
           "Invalid set of network consumers")
    children = defaultdict(list)
    incoming = {}
    ids = set()
    for row in sections:
        start, end, key = row["start"], row["end"], row["id"]
        _check(start and end and start != end and key not in ids, f"Bad edge {key}")
        _check(end not in incoming and end != root, f"Multiple feeds or cycle at {end}")
        ids.add(key)
        incoming[end] = key
        children[start].append(end)
    _check(set(incoming).difference(children) == leaves, "Network leaves do not match consumers")
    # Reverse breadth-first order avoids a recursive walk for large street trees.
    visit = [root]
    for node in visit:
        visit.extend(children.get(node, ()))
    _check(len(visit) == len(ids) + 1, "Disconnected or cyclic network")
    sizes = {}
    for node in reversed(visit):
        sizes[node] = 1 if node in leaves else sum(sizes[t] for t in children[node])
    _check(sizes[root] == len(leaves), "Consumers are not balanced at source")
    return {key: sizes[node] for node, key in incoming.items()}


def select_pipes(flows_kg_h, catalogue, *, density, reference_speeds, speed_limits):
    """Use one design speed for the tree. Recheck all actual bores after rounding.

    A catalogue entry is (outer diameter, wall thickness, casing diameter), mm.
    Return the first feasible design speed and sizes. Never accept a velocity
    outside the range supplied by the caller.
    """
    low, high = speed_limits
    _check(isfinite(density) and density > 0 and 0 < low <= high, "Invalid hydraulic inputs")
    choices = sorted(catalogue, key=lambda p: p[0] - 2 * p[1])
    flows = tuple(flows_kg_h)
    _check(choices and all(0 < 2 * s < d < jacket for d, s, jacket in choices),
           "Bad pipe dimensions")
    _check(flows and all(isfinite(q) and q > 0 for q in flows), "Bad mass flow")
    for ref in reference_speeds:
        _check(low <= ref <= high, "Reference speed out of range")
        selected = []
        for mass in flows:
            area4 = 4 * mass / (3600 * pi * density)
            calc = 1000 * sqrt(area4 / ref)
            pipe = next((p for p in choices if p[0] - 2 * p[1] >= calc), None)
            if pipe is None:
                break
            od, s, jacket = pipe
            speed = area4 / ((od - 2 * s) / 1000) ** 2
            # A larger bore would only reduce the speed further.
            if not low <= speed <= high:
                break
            selected.append((calc, od, s, jacket, speed))
        if len(selected) == len(flows):
            return ref, selected
    raise ValueError("No compatible pipe series at the specified reference speeds")


def _paths(sections, origin_mm, tol_mm):
    _check(0 <= tol_mm < float("inf"), "Invalid district tolerance")
    nodes, paths = {}, {}
    for row in sections:
        key = str(row["id"])
        _check(key and key not in paths, f"Duplicate section {key}")
        points = tuple(world(p, origin_mm) for p in row["points_m"])
        _check(len(points) >= 2 and len(points) == len(set(points)),
               f"Zero-length or repeated vertex in section {key}")
        length = fsum(dist(p, q) for p, q in zip(points, points[1:]))
        _check(abs(length - 1000 * row["length_m"]) <= tol_mm, f"Schedule length differs at {key}")
        for end, p in ((row["start"], points[0]), (row["end"], points[-1])):
            _check(dist(nodes.setdefault(end, p), p) <= tol_mm, f"Broken connection at {end}")
        paths[key] = (row, points)
    _check(paths, "Empty heat network")
    return paths


def draw_heat_axes(msp, sections, *, origin_mm=(0, 0), layer=HEAT_LAYER, tol_mm=0.01):
    """Write one complete, directed centre line per scheduled section.

    Camera symbols belong to their own layer. Do not cut polylines under them.
    Metadata is stored on the measurable entity, not on repeated viewport labels.
    """
    paths = _paths(sections, origin_mm, tol_mm)
    doc = msp.doc
    _check(msp.is_modelspace and doc.units == 4, "Expected model space in mm")
    _check(not any(e.dxf.layer.casefold() == layer.casefold() for e in msp),
           f"Network already present on {layer}")
    if not doc.appids.has_entry(APP_ID):
        doc.appids.add(APP_ID)
    if not doc.layers.has_entry(layer):
        doc.layers.add(layer, color=7, lineweight=50)
    out = []
    for key, (row, points) in paths.items():
        line = msp.add_lwpolyline(points, dxfattribs={"layer": layer})
        line.set_xdata(APP_ID, [
            (1000, key), (1000, str(row["start"])), (1000, str(row["end"])),
            (1000, str(row["pipe"])), (1040, float(row["length_m"])),
        ])
        out.append(line)
    return out


def audit_heat_axes(msp, sections, *, origin_mm=(0, 0), layer=HEAT_LAYER,
                    total_m=None, tol_mm=0.01):
    """Read back polylines, including vertices and metadata, not just totals."""
    paths = _paths(sections, origin_mm, tol_mm)
    _check(msp.is_modelspace and msp.doc.units == 4, "Expected model space in mm")
    result = {}
    for entity in msp:
        if entity.dxf.layer.casefold() != layer.casefold():
            continue
        _check(entity.dxftype() == "LWPOLYLINE" and not entity.closed and not entity.has_arc,
               f"Unexpected geometry on {layer} at {entity.dxf.handle}")
        _check(entity.has_xdata(APP_ID), f"Untagged route {entity.dxf.handle}")
        tags = entity.get_xdata(APP_ID)
        _check([t.code for t in tags] == [1000, 1000, 1000, 1000, 1040], "Invalid route tags")
        key, start, end, pipe, length = (t.value for t in tags)
        _check(key in paths and key not in result, f"Unexpected or repeated route {key}")
        row, expected = paths[key]
        _check((start, end, pipe) == tuple(str(row[k]) for k in ("start", "end", "pipe")),
               f"Wrong metadata in route {key}")
        vertices = list(entity.vertices_in_wcs())
        _check(len(vertices) == len(expected), f"Vertex count differs in route {key}")
        deviation = max(dist(tuple(v), (*p, 0.)) for v, p in zip(vertices, expected))
        _check(deviation <= tol_mm, f"Misplaced vertex on route {key} ({deviation:g} mm)")
        actual = fsum((b - a).magnitude for a, b in zip(vertices, vertices[1:])) / 1000
        _check(all(abs(actual - value) * 1000 <= tol_mm for value in (length, row["length_m"])),
               f"Measured length differs at {key}")
        result[key] = dict(start=start, end=end, pipe=pipe, length_m=actual, handle=entity.dxf.handle)
    _check(result.keys() == paths.keys(), f"Missing routes {sorted(paths.keys() - result.keys())}")
    total = fsum(r["length_m"] for r in result.values())
    if total_m is not None:
        _check(abs(total - total_m) * 1000 <= tol_mm, "Heat main total differs from schedule")
    return dict(count=len(result), route_m=total, sections=result)


def audit_equipment(msp, expected_mm, *, tol_mm=0.01):
    """Confirm real block locations and reject duplicates, copies or scaled details."""
    _check(msp.is_modelspace and msp.doc.units == 4, "Expected model space in mm")
    remaining = {name.casefold(): [_point(p) for p in points] for name, points in expected_mm.items()}
    for name, points in remaining.items():
        _check(all(dist(a, b) > tol_mm for i, a in enumerate(points) for b in points[:i]),
               f"Duplicate equipment in schedule: {name}")
    counts = {name: len(remaining[name.casefold()]) for name in expected_mm}
    for block in msp.query("INSERT"):
        name = block.dxf.name.casefold()
        if name not in remaining:
            continue
        pos = _point(block.dxf.insert)
        _check(abs(block.dxf.insert.z) <= tol_mm and block.mcount == 1 and all(isclose(v, 1, abs_tol=1e-8)
                                        for v in (block.dxf.xscale, block.dxf.yscale, block.dxf.zscale)),
               f"Multiple or scaled block {block.dxf.handle}")
        match = next((p for p in remaining[name] if dist(p, pos) <= tol_mm), None)
        _check(match is not None, f"Unexpected {block.dxf.name} at {pos}")
        remaining[name].remove(match)
    _check(not any(remaining.values()), "Missing district equipment")
    return counts
