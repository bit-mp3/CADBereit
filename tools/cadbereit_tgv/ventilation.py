"""Natural exhaust sanity checks for repeated residential floors.

SI units except air volume (m³/h), duct dimensions (mm) and Celsius temperatures.
The result is a design-flow pressure budget, never an equipment certification or
a prediction of unbalanced flow. All loss coefficients are explicit inputs.
"""
from __future__ import annotations

from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from math import fsum, isclose, isfinite, pi
from typing import Any

_PATHS = (("Ванна", "bath", (0, 1, 2)), ("Уборная", "wc", (3, 4, 2)),
          ("Кухня", "kitchen", (5, 6, 7)))
_DUCTS = frozenset(k for _, k, _ in _PATHS)
_COEFFICIENTS = frozenset(("grille", "tee", "bend", "satellite", "through", "outlet"))
_SPEEDS = {"grille": (.5, 1.), "feed": (.5, 1.5), "satellite": (1., 1.5),
           "riser": (2., 2.5), "outlet": (.5, 1.)}


def _number(key: str, x: float, *, zero: bool = False) -> float:
    if isinstance(x, bool) or not isinstance(x, (int, float)) or not isfinite(x):
        raise ValueError(f"{key}: expected a finite number")
    if x < 0 or (not zero and x == 0):
        raise ValueError(f"{key}: out of range ({x})")
    return x


def _keys(obj: Mapping, expected: frozenset[str], name: str) -> None:
    if not isinstance(obj, Mapping) or obj.keys() != expected:
        raise ValueError(f"{name}: expected keys {sorted(expected)}")


def _count(name: str, x: int, *, zero: bool = False) -> int:
    if type(x) is not int or x < (0 if zero else 1):
        raise ValueError(f"{name}: invalid count {x}")
    return x


@dataclass(frozen=True)
class Air:
    """Input conditions for a single design point without wind."""
    indoor: float = 20.
    outdoor: float = 5.
    pressure: float = 101325.
    viscosity: float = 1.5e-5

    def __post_init__(self):
        _number("pressure", self.pressure)
        _number("viscosity", self.viscosity)
        self.density(self.indoor)
        self.density(self.outdoor)

    def density(self, temperature: float) -> float:
        if isinstance(temperature, bool) or not isinstance(temperature, (int, float)):
            raise ValueError("Expected a temperature in degrees Celsius")
        return self.pressure / (287.05 * _number("temperature, K", 273.15 + temperature))

    @property
    def stack_gradient(self) -> float:
        return 9.81 * (self.density(self.outdoor) - self.density(self.indoor))


def section(mark: str, kind: str, flow: float, length: float, size_mm: Any, *,
            air: Air, free_area: float | None = None) -> dict:
    """Compute one resistance from actual length and section, without rounding."""
    _number("flow", flow)
    _number("length", length, zero=kind == "grille")
    if kind not in _SPEEDS:
        raise ValueError(f"Unknown element type {kind!r}")
    if kind == "grille":
        if length != 0:
            raise ValueError("A discrete grille has no distributed duct friction")
        area = _number("grille free area", free_area)
        diameter = 0.
        side = _number("grille side", size_mm)
        if area > (side / 1000) ** 2:
            raise ValueError("Grille free area exceeds its projected area")
        label = f"РВ1-{side:g}×{side:g}"
    elif isinstance(size_mm, (tuple, list)) and len(size_mm) == 2:
        a, b = (_number("duct side", v) for v in size_mm)
        area = a * b / 1e6
        diameter = 2 * a * b / (a + b) / 1000
        label = f"{a:g}×{b:g}"
    else:
        diameter = _number("duct diameter", size_mm) / 1000
        area = pi * diameter**2 / 4
        label = f"Ø{size_mm:g}"
    velocity = flow / (3600 * area)
    low, high = _SPEEDS[kind]
    if not low - 1e-8 <= velocity <= high + 1e-8:
        raise ValueError(f"{mark}: velocity {velocity:g} outside {low}..{high} m/s")
    reynolds = velocity * diameter / air.viscosity
    if diameter and not 4000 <= reynolds < 1e5:
        raise ValueError(f"{mark}: Reynolds number outside the friction model")
    lam = .3164 * reynolds**(-.25) if diameter else 0.
    dynamic = air.density(air.indoor) * velocity**2 / 2
    dp = dynamic * lam * length / diameter if diameter else 0.
    return dict(mark=str(mark), kind=kind, q=flow, length=length, size=label,
                area=area, v=velocity, dh=diameter, Re=reynolds, lam=lam,
                dynamic=dynamic, dp=dp)


def select_feed(flow, kind="feed", *, limit_mm=160, catalog=(100,125,140,160,180,200)):
    """Largest supplied round size satisfying the prescribed speed band and free width."""
    _number("flow",flow)
    _number("clear width",limit_mm)
    if kind not in {"feed","satellite"}:
        raise ValueError("Expected a round feed or satellite")
    lo,hi=_SPEEDS[kind]
    sizes=[v for v in catalog if _number("duct diameter",v)<=limit_mm and
           lo<=flow/(3600*pi*(v/2000)**2)<=hi]
    if not sizes:
        raise ValueError(f"No {kind} for {flow} m³/h within {limit_mm} mm")
    return max(sizes)

def _cost(element, terms):
    """Keep local components on the same measuring section as their velocity."""
    element["coefficients"] = dict(terms)
    element["zeta"] = fsum(terms.values())
    element["local"] = element["zeta"] * element["dynamic"]
    return element


def evaluate_stack(*, ducts: Mapping[str, float], bends: Mapping[str, int],
                   flows: Mapping[str, float], feed_mm: Mapping[str, float],
                   sanitary_mm: float, kitchen_mm: float, grilles: Mapping,
                   shaft_mm: Sequence, coefficients: Mapping[str, float],
                   floor_height: float, grille_level: float, rise: float,
                   offset: float, outlet_level: float,
                   valves: int, valve_diameter_mm: float,
                   air: Air = Air(), common_m: float = 0.,
                   housing_mm: tuple[float,float] | None = None) -> dict:
    """One stack, one identical dwelling per level and two separate satellites.

    shaft_mm has one entry per floor. The last is the top discharge above
    the highest junction. Duct lengths include any bends drawn on plan.
    The individual feeds stop at the tee. The shared lead between that tee
    and the sanitary satellite carries the combined flow and is included once
    in BOTH room-to-outlet paths. A direct tee on the riser has common_m=0.
    For conditions with different riser topology or
    air volume by floor, a different network calculation is required.
    """
    for name, arr in (("ducts", ducts), ("flows", flows), ("feed_mm", feed_mm),
                      ("bends", bends), ("grilles", grilles)):
        _keys(arr, _DUCTS, name)
    _keys(coefficients, _COEFFICIENTS, "coefficients")
    for term, value in coefficients.items():
        _number(term, value, zero=True)
    for k in _DUCTS:
        _count(f"{k} bends", bends[k], zero=True)
        _number(f"{k} air volume", flows[k])
        if _number(f"{k} length", ducts[k]) > 10:
            raise ValueError(f"{k}: horizontal run exceeds the 10 m design scope")
    _number("shared sanitary feed", common_m,zero=True)
    if max(ducts["bath"],ducts["wc"])+common_m>10.:
        raise ValueError("Shared horizontal path exceeds design scope")
    if housing_mm is not None:
        if len(housing_mm)!=2:
            raise ValueError("Expected two housing dimensions")
        limits=sorted(_number("housing",v) for v in housing_mm)
        for level,d in enumerate(shaft_mm[:-1],1):
            sides=sorted(d if isinstance(d,(tuple,list)) else (d,d))
            if len(sides)!=2 or any(_number("riser size",v)>limit for v,limit in zip(sides,limits)):
                raise ValueError(f"Storey {level}: riser does not fit the housing")
    _number("floor height", floor_height)
    _number("grille elevation", grille_level)
    _number("offset", offset)
    _number("outlet", outlet_level)
    _count("inlet valves", valves)
    _number("intake diameter", valve_diameter_mm)
    floor_count = _count("floors", len(shaft_mm))
    if grille_level >= floor_height or not 2 <= _number("satellite rise", rise) < floor_height:
        raise ValueError("Check storey height, satellite rise and grille centre")
    top_length = outlet_level - ((floor_count - 1) * floor_height + grille_level + rise)
    _number("outlet length", top_length)
    z = coefficients
    combined = flows["bath"] + flows["wc"]
    total = combined + flows["kitchen"]

    def grille(mark, room):
        side, area = grilles[room]
        return _cost(section(mark, "grille", flows[room], 0, side, air=air, free_area=area), {})

    def feed(mark, room):
        return _cost(section(mark, "feed", flows[room], ducts[room], feed_mm[room], air=air),
                     {"grille": z["grille"], "bend": bends[room] * z["bend"]})

    # Begin the numbering at the longest take-off. Keep stable branch indexes
    # (bath, wc, kitchen) so that formula references do not depend on tracing.
    def horizontal(name):
        return ducts[name]+(0. if name=="kitchen" else common_m)
    primary = max(("kitchen", "bath", "wc"), key=horizontal)
    bath_name = ("1а", "1б") if primary == "bath" else ("В1", "В2")
    wc_name = ("1а", "1б") if primary == "wc" else ("У1", "У2")
    kitchen_name = ("1а", "1б", "1в") if primary == "kitchen" else ("К1", "К2", "К3")
    shared = "В3" if primary == "kitchen" else "1в"
    branches = [
        grille(bath_name[0], "bath"), feed(bath_name[1], "bath"),
        _cost(section(shared, "satellite", combined, rise + offset + common_m, sanitary_mm, air=air),
              {"tee": z["tee"], "satellite": z["satellite"]}),
        grille(wc_name[0], "wc"), feed(wc_name[1], "wc"),
        grille(kitchen_name[0], "kitchen"), feed(kitchen_name[1], "kitchen"),
        _cost(section(kitchen_name[2], "satellite", flows["kitchen"], rise + offset, kitchen_mm, air=air),
              {"satellite": z["satellite"]}),
    ]
    branches[2]["common_m"]=common_m
    branches[2]["rise_m"]=rise
    branches[2]["offset_m"]=offset
    shafts = []
    for floor, size in enumerate(shaft_mm, 1):
        last = floor == floor_count
        part = section(str(floor + 1), "outlet" if last else "riser", total * floor,
                       top_length if last else floor_height, size, air=air)
        shafts.append(_cost(part, {"outlet": z["outlet"]} if last else {"through": z["through"]}))
    intake_speed = total / valves / 3600 / (pi * (valve_diameter_mm / 1000)**2 / 4)
    intake_head = air.density(air.outdoor) * intake_speed**2 / 2
    validation = []
    for j in range(floor_count):
        centre = floor_height * j + grille_level
        height = outlet_level - centre
        available = air.stack_gradient * height
        paths = {}
        for label, key, indexes in _PATHS:
            path = [branches[i] for i in indexes] + shafts[j:]
            friction = fsum(e["dp"] for e in path)
            local = fsum(e["local"] for e in path)
            remaining = available - friction - local
            losses = {e["mark"]: e["local"] for e in path}
            sensitivity = {str(k): remaining - k * intake_head for k in (1, 2, 4)}
            length = fsum(e["length"] for e in path)
            if not isclose(length, horizontal(key) + offset + height, abs_tol=1e-8):
                raise ValueError(f"{label}: disconnected stack geometry")
            paths[label] = dict(length=length, friction=friction,
                                balance_before_local=available - friction,
                                local=local, losses=losses,
                                balance_after_local=remaining,
                                sensitivity=sensitivity)
        critical = min(paths, key=lambda k: paths[k]["balance_after_local"])
        validation.append(dict(floor=j+1, grille=centre, junction=centre+rise,
                               head=height, available=available, paths=paths, critical=critical,
                               minimum=paths[critical]["balance_after_local"]))
    worst = min(validation, key=lambda item: item["minimum"])
    failed = [p["floor"] for p in validation if p["minimum"] <= 0]
    return dict(flow=total, primary=primary, ducts=dict(ducts), bends=dict(bends),
                common_m=common_m, horizontal_m={k:horizontal(k) for k in ducts},
                branches=branches, shafts=shafts, validation=validation,
                intake_speed=intake_speed, intake_dynamic=intake_head,
                critical=dict(floor=worst["floor"], path=worst["critical"], balance=worst["minimum"]),
                deficit_floors=failed, coefficients=dict(coefficients),
                status="deficit" if failed else "unconfirmed")
