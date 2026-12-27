"""Geometry-driven heat allocation and two-pipe circuits. SI units unless named.

Callers supply the heating method, climate, hydraulic allowances and radiator
catalogue. No inferred corridor area or invented branch lengths are used.
"""
from collections import defaultdict
from math import fsum, isclose, isfinite, log10, pi, sqrt


def _real(x, name, *, minimum=None):
    if isinstance(x, bool) or not isinstance(x, (int, float)) or not isfinite(x):
        raise ValueError(f"{name}: finite number required")
    if minimum is not None and x < minimum:
        raise ValueError(f"{name}: {x} < {minimum}")
    return x


def _positive(x, name):
    if _real(x, name) <= 0:
        raise ValueError(f"{name}: expected a positive value")
    return x


def _match(a, b, name, tolerance=1e-6):
    if not isclose(a, b, abs_tol=tolerance, rel_tol=1e-9):
        raise ValueError(f"{name}: {a} differs from {b}")


def measured_rooms(geometry, *, unheated=()):
    """Normalize measured net/axes areas in m² and shared lengths in m."""
    result = {}
    if set(unheated) & set(geometry):
        raise ValueError("A heated room cannot also be excluded")
    if not geometry:
        raise ValueError("Missing room contours")
    for key, spec in geometry.items():
        net = _positive(spec["net"], f"{key}.net")
        axes = _positive(spec["axes"], f"{key}.axes")
        if "points" in spec:
            points = spec["points"]
            if len(points) < 3:
                raise ValueError(f"{key}: incomplete clear contour")
            for x, y in points:
                _real(x, f"{key}.x")
                _real(y, f"{key}.y")
            area = abs(fsum(x * b - y * a for (x, y), (a, b) in
                            zip(points, points[1:] + points[:1]))) / 2e6
            _match(net, area, f"{key}.net vs contour in mm", 1e-5)
        if axes + 1e-6 < net:
            raise ValueError(f"{key}: area to wall axes smaller than clear area")
        result[key] = {"net": net, "axes": axes, "adjacent": {}}
    for key, spec in geometry.items():
        for other, length in spec["adjacent"].items():
            if key == other or (other not in result and other not in unheated):
                raise ValueError(f"{key}: invalid adjacent room {other}")
            _real(length, f"{key}.{other}.length", minimum=0)
            if not length:
                continue
            sizes = result[key]["adjacent"]
            if other in sizes:
                _match(sizes[other], length, f"{key}.{other} shared length", 1e-5)
                continue
            sizes[other] = length
            if other in result:
                result[other]["adjacent"][key] = length
    return result


def heat_load(measurement, *, height_m, t_room, t_outside, k_w_m3k,
              air_m3_h, household_w_m2, living):
    """Volumetric educational method. Household gains use net floor area."""
    _positive(height_m, "floor height")
    _positive(k_w_m3k, "thermal coefficient")
    _real(air_m3_h, "airflow", minimum=0)
    _real(household_w_m2, "household heat", minimum=0)
    _real(t_room, "room temperature", minimum=-272.99)
    delta = _positive(t_room - _real(t_outside, "outside temperature"), "temperature difference")
    net, axes = measurement["net"], measurement["axes"]
    volume = height_m * axes
    qtr = k_w_m3k * volume * delta
    base = 3 * net if living else 0
    rho = 353 / (273 + t_room)
    gain = household_w_m2 * net
    k_air = .278 * 1.005 * rho * delta
    return dict(area_m2=net, area_axes_m2=axes, adjacent=dict(measurement["adjacent"]),
                volume_m3=volume, t_c=t_room, rho=rho, q_tr_w=qtr,
                supply_base_m3_h=base, q_vent_base_w=k_air*base,
                supply_m3_h=air_m3_h, q_vent_w=k_air*air_m3_h,
                q_house_w=gain, q_base_w=qtr + k_air*base - gain,
                q_w=qtr + k_air*air_m3_h - gain, q_emit_w=0)


def allocate_heat(rows, emitters, direct):
    """Allocate within a single apartment or one section's common area.

    Explicit transfers have priority (e.g. bathroom to kitchen). Otherwise use
    adjacent heated rooms and shared wall lengths. A closet can be separated
    from every heated room by a hall. In that case transfer via the nearest
    unheated passage(s) only, retaining the path for the calculation note.
    """
    rooms = {r["room_id"]: r for r in rows}
    emitters = set(emitters)
    if len(rooms) != len(rows) or not emitters or not emitters <= rooms.keys():
        raise ValueError("Duplicate room or missing emitter location")
    if len({(r["flat"], r["section"]) for r in rows}) != 1:
        raise ValueError("Heat must not be allocated across apartments or sections")
    if not direct.keys() <= (rooms.keys() - emitters) or not set(direct.values()) <= emitters:
        raise ValueError("Invalid manual heat transfer")
    for row in rows:
        row["emit_weights"] = {}
    for key, row in rooms.items():
        if key in emitters or key in direct:
            rooms[direct.get(key, key)]["emit_weights"][key] = 1.0
            row["transfer_via"] = []
            continue
        source = [key]
        seen = set()
        via = []
        while source:
            lengths = defaultdict(float)
            next_rooms = set()
            for cur in source:
                seen.add(cur)
                for other, length in rooms[cur]["adjacent"].items():
                    _positive(length, f"{cur}.{other} shared length")
                    if other in emitters:
                        lengths[other] += length
                    elif other in rooms and other not in direct:
                        next_rooms.add(other)
            if lengths:
                total = fsum(lengths.values())
                for other, length in lengths.items():
                    rooms[other]["emit_weights"][key] = length / total
                row["transfer_via"] = via
                break
            source = sorted(next_rooms - seen)
            via.extend(source)
        else:
            raise ValueError(f"{key}: missing adjacency to a room with an emitter")
    for key, row in rooms.items():
        _match(fsum(r["emit_weights"].get(key, 0) for r in rows), 1.0,
               f"{key} load allocation")
        row["q_emit_w"] = fsum(rooms[k]["q_w"]*share for k, share in row["emit_weights"].items())
        if key in emitters:
            _positive(row["q_emit_w"], f"{key} heating load")
    _match(fsum(r["q_emit_w"] for r in rows), fsum(r["q_w"] for r in rows), "heat balance")


def allocate_apartment(rows, geometry, windows, mounts):
    """Exterior rooms get their own emitter. Interior sanitary rooms use the closest
    heated room by polygon distance, never an unconditional kitchen fallback.
    """
    from shapely import Polygon
    from collections import deque
    if not rows:
        raise ValueError('missing apartment')
    ids={r['room_id'] for r in rows}
    rooms={i:Polygon(geometry[i]['points']) for i in ids}
    emitters=set()
    for i in ids:
        area=geometry[i]
        exposure=_real(area['exterior_mm'],i+'.exterior',minimum=0)
        if exposure>0 and not windows.get(i) and i not in mounts:
            raise ValueError(f"{i}: exterior wall without heating provision")
        if windows.get(i) or i in mounts:emitters.add(i)
    if not emitters:
        raise ValueError('apartment without emitters')
    direct={}
    for row in rows:
        i=row['room_id']
        if i in emitters or row['kind'] not in ('bath','wc'):continue
        direct[i]=min(emitters,key=lambda k:(rooms[i].distance(rooms[k]),-geometry[i]['adjacent'].get(k,0),k))
    allocate_heat(rows,sorted(emitters),direct)
    for row in rows:
        i=row['room_id']
        if i not in direct:continue
        dest=direct[i]
        frontier=deque([[i]])
        seen={i}
        while frontier:
            path=frontier.popleft()
            if path[-1]==dest:
                row['transfer_via']=path[1:-1]
                row['transfer_to']=dest
                break
            for other in sorted(geometry[path[-1]]['adjacent']):
                if other in ids and other not in seen:
                    seen.add(other)
                    frontier.append(path+[other])
        else:raise ValueError(f'{i}: no interior heat path to {dest}')
    return sorted(emitters)


def select_radiator(catalog, *, required_w, window_mm, reserve, width_fraction=.5):
    _positive(required_w, "radiator duty")
    _real(window_mm, "window width", minimum=0)
    _real(reserve, "reserve", minimum=0)
    _real(width_fraction, "window fraction", minimum=0)
    choices = [item for item in catalog
               if item["width_mm"] >= width_fraction * window_mm
               and item["nominal_w"] >= required_w * (1 + reserve)]
    if not choices:
        raise ValueError(f"No radiator for {required_w:.1f} W and {window_mm} mm window")
    return min(choices, key=lambda item: (item["nominal_w"], item["width_mm"]))


def pipe(g, d_mm, *, density, viscosity, roughness):
    """Hydraulic state for a uniform circular pipe carrying g kg/h."""
    d = _positive(d_mm, "inside diameter") / 1000
    rho = _positive(density, "density")
    _real(roughness, "roughness", minimum=0)
    speed = 4 * _positive(g, "flow kg/h") / (3600 * rho * pi * d**2)
    reynolds = rho * speed * d / _positive(viscosity, "viscosity")
    coefficient = (64 / reynolds if reynolds < 2300 else
                   (-1.8 * log10((roughness / d / 3.7)**1.11 + 6.9 / reynolds))**-2)
    dyn = rho * speed**2 / 2
    return dict(d_mm=d_mm, speed_ms=speed, re=reynolds, friction=coefficient,
                dyn_pa=dyn, r_pa_m=coefficient * dyn / d)


def _paths(circuit, line, terms, direction, state, segments, losses,
           min_spacing_m, independent):
    if not terms or set(line) != set(terms):
        raise ValueError(f"{circuit}.{direction}: missing or extra radiator branches")
    paths = {key: [] for key in terms}

    def add(kind, length, keys):
        if not length:
            return
        g = fsum(terms[key]["g_kg_h"] for key in keys)
        data = state(g)
        zeta = _real(losses[kind], f"{kind} loss coefficient", minimum=0)
        loss = (length * data["r_pa_m"] + zeta * data["dyn_pa"]) / 1000
        segment = dict(id=len(segments)+1, flat=circuit, direction=direction,
                       kind=kind, length_m=length, terminals=list(keys),
                       g_kg_h=g, zeta=zeta, drop_kpa=loss, **data)
        segments.append(segment)
        for key in keys:
            paths[key].append(segment)

    main = _real(next(iter(line.values()))["main"], "main length", minimum=0)
    for key, branch in line.items():
        name = f"{circuit}.{direction}.{key}"
        _match(_real(branch["main"], name+" main", minimum=0), main, name+" main length")
        _positive(branch["tail"], name+" tail")
        _real(branch["offset"], name+" offset")
        if independent and (main or branch["offset"]):
            raise ValueError(name + ": independent branch contains a shared header")
    if not independent:
        ordered = sorted((branch["offset"], key) for key, branch in line.items())
        for (x1, k1), (x2, k2) in zip(ordered, ordered[1:]):
            if x2 - x1 < min_spacing_m - 1e-9:
                raise ValueError(f"{circuit}.{direction}: taps {k1}, {k2} separated by "
                                 f"{(x2-x1)*1000:.2f} mm, require {min_spacing_m*1000:.2f} mm")
    add("main", main, terms)
    for sign in (-1, 1):
        side = {key: row["offset"] * sign for key, row in line.items() if sign * row["offset"] > 0}
        prev = 0
        for end in sorted(side.values()):
            add("header", end - prev, [key for key, distance in side.items() if distance >= end])
            prev = end
    for key, row in line.items():
        add("tail", row["tail"], [key])
        _match(fsum(p["length_m"] for p in paths[key]), main + abs(row["offset"]) + row["tail"],
               f"{circuit}.{direction}.{key} path")
    return paths


def resolve_circuit(group, linework, terms, segments, *, state, density, losses,
                    available_kpa, valves_kpa, fixed_kpa, min_spacing_m, independent=False):
    """Resolve complete supply/return rings and append unique physical segments.

    A shared run is counted once in the schedule but contributes to the losses
    of every terminal downstream. An independent feed pair has neither a main
    nor header offsets. Commit only after checking both lines and pressure.
    """
    name = group["flat"]
    _positive(density, "density")
    _positive(valves_kpa, "valve allowance")
    _real(fixed_kpa, "fixed losses", minimum=0)
    _positive(min_spacing_m, "minimum spacing")
    _match(fsum(r["g_kg_h"] for r in terms.values()), group["g_kg_h"], f"{name} flow")
    result = list(segments)
    paths = [_paths(name, linework[side+"_m_branches"], terms, side, state, result,
                    losses, min_spacing_m, independent) for side in ("supply", "return")]
    terminals = {}
    for key, term in terms.items():
        legs = [fsum(s["length_m"] for s in path[key]) for path in paths]
        loop = paths[0][key] + paths[1][key]
        terminals[key] = dict(key=key, supply_m=legs[0], return_m=legs[1], length_m=sum(legs),
                              segments=[s["id"] for s in loop],
                              pipe_kpa=fsum(s["drop_kpa"] for s in loop))
    worst = max(terminals.values(), key=lambda x: x["pipe_kpa"])
    branch = worst["pipe_kpa"] + valves_kpa + fixed_kpa
    reserve = _positive(available_kpa, "available pressure") - branch
    if reserve < 0:
        raise ValueError(f"{name}: hydraulic deficit {-reserve:.3f} kPa")
    for key, term in terms.items():
        dp = valves_kpa + worst["pipe_kpa"] - terminals[key]["pipe_kpa"]
        _match(terminals[key]["pipe_kpa"] + dp + fixed_kpa + reserve, available_kpa,
               f"{key} pressure balance")
        terminals[key].update(valve_kpa=dp, kv=term["g_kg_h"]/density/sqrt(dp/100))
    for key, term in terms.items():
        term.update(terminals[key])
    segments.extend(result[len(segments):])
    group.update(critical=worst["key"], pipe_kpa=worst["pipe_kpa"], branch_kpa=branch,
                 balance_kpa=reserve, max_length_m=max(t["length_m"] for t in terminals.values()),
                 **{k: worst[k] for k in ("supply_m", "return_m", "length_m")})
