"""Direct WCS LINE edits for the AutoCAD MCP Pro 1.7 COM adapter.

The four contracts and far-end convention follow AutoCAD MCP Pro (MIT,
see runtime.zip/LICENSE). Geometry and guarded writes are implemented here.
"""
import math
import re
from dataclasses import dataclass

from ezdxf.math import Vec2


_EPS = 1e-8
_ENDS = ('StartPoint', 'EndPoint')


def _number(value):
    value = float(value)
    if not math.isfinite(value):
        raise ValueError('Coordinates and dimensions must be finite')
    return value


def _xyz(p):
    x, y, z = p
    return _number(x), _number(y), _number(z)


def _close(a, b):
    return math.dist(a, b) <= _EPS


@dataclass
class _Line:
    obj: object
    points: tuple
    layer: str

    @classmethod
    def read(cls, com, doc, handle):
        obj = com._com_concrete_entity(doc.HandleToObject(handle))
        if obj.ObjectName != 'AcDbLine' or str(obj.Handle).upper() != handle:
            raise ValueError(f'Expected LINE at handle {handle}')
        return cls(obj, (_xyz(obj.StartPoint), _xyz(obj.EndPoint)), obj.Layer)

    def xy(self, i):
        return Vec2(self.points[i][:2])

    def ray(self):
        delta = self.xy(1) - self.xy(0)
        if _number(delta.magnitude) <= _EPS:
            raise ValueError('Zero length LINE')
        return delta.normalize()

    def arm(self, origin):
        lengths = [origin.distance(self.xy(i)) for i in range(2)]
        if abs(lengths[0] - lengths[1]) <= _EPS:
            raise ValueError('Ambiguous corner at LINE midpoint')
        far = int(lengths[1] > lengths[0])
        return 1 - far, (self.xy(far) - origin).normalize(), lengths[far]


def _cross(a, b):
    return a.x * b.y - a.y * b.x


def _plan(op, lines, x, y):
    """Return endpoint replacements plus an optional new line or arc."""
    a, b = lines
    u, v = a.ray(), b.ray()
    det = _cross(u, v)
    if abs(det) < 1e-10:
        raise ValueError('Parallel or nearly parallel LINEs')
    t = _number(_cross(b.xy(0) - a.xy(0), v) / det)
    hit = a.xy(0) + u * t
    length = a.xy(0).distance(a.xy(1))
    if op in ('trim', 'extend'):
        if (x is None) != (y is None) or (op == 'trim' and x is None):
            raise ValueError('Supply both pick coordinates')
        pick = None if x is None else (Vec2(_number(x), _number(y)) - a.xy(0)).dot(u)
        if op == 'trim':
            if not _EPS < t < length - _EPS:
                raise ValueError('TRIM requires a cut strictly inside the target')
            # Project the pick onto the target. Nearest endpoint is wrong when
            # the cut lies near one end and the retained segment is longer.
            if not -_EPS <= pick <= length + _EPS or abs(pick - t) <= _EPS:
                raise ValueError('Pick a retained side of the target, away from the cut')
            return [(a, int(pick < t), hit)], None
        if -_EPS <= t <= length + _EPS:
            raise ValueError('EXTEND cannot shorten or reverse the target')
        end = int(t > length)
        if pick is not None and (abs(pick - length / 2) <= _EPS or (pick > length / 2) != end):
            raise ValueError('Selected end points away from the boundary')
        return [(a, end, hit)], None

    i, r1, max1 = a.arm(hit)
    j, r2, max2 = b.arm(hit)
    turn = _cross(r1, r2)
    if op == 'fillet':
        radius = _number(x)
        if radius < 0:
            raise ValueError('Negative radius')
        angle = math.atan2(abs(turn), r1.dot(r2))
        d1 = d2 = _number(radius / math.tan(angle / 2))
    else:
        d1 = _number(x)
        d2 = d1 if y is None else _number(y)
        if min(d1, d2) <= _EPS:
            raise ValueError('CHAMFER distances must be positive')
    if d1 >= max1 - _EPS or d2 >= max2 - _EPS:
        raise ValueError('Corner would consume or reverse a LINE')
    p, q = hit + r1 * d1, hit + r2 * d2
    changes = [(a, i, p), (b, j, q)]
    if op == 'chamfer':
        return changes, ('line', p, q)
    if radius == 0:
        return changes, None
    center = p + Vec2(-r1.y, r1.x) * math.copysign(radius, turn)
    start, stop = ((p - center).angle % math.tau, (q - center).angle % math.tau)
    if (stop - start) % math.tau > math.pi:
        start, stop = stop, start
    if radius <= _EPS or p.distance(q) <= _EPS:
        raise ValueError('Degenerate fillet')
    return changes, ('arc', center, radius, start, stop)


def _apply(com, op, h1, h2, x, y, trim=True):
    handles = []
    for h in (h1, h2):
        if not isinstance(h, str) or not re.fullmatch('[a-fA-F0-9]{1,16}', h) or not int(h, 16):
            raise ValueError('Expected a nonzero hexadecimal handle')
        handles.append(format(int(h, 16), 'X'))
    if handles[0] == handles[1]:
        raise ValueError('Two distinct handles required')
    doc = com._acad_doc()  # inside _run, checks the bound drawing
    lines = [_Line.read(com, doc, h) for h in handles]
    a, b = lines
    if a.obj.OwnerID != b.obj.OwnerID:
        raise ValueError('Both LINEs must belong to the same layout')
    space = com._com_concrete_entity(doc.ObjectIdToObject(a.obj.OwnerID))
    if not space.IsLayout:
        raise ValueError('Editing nested block definitions is not supported')
    z = a.points[0][2]
    if any(abs(point[2] - z) > _EPS for line in lines for point in line.points):
        raise ValueError('Both LINEs must lie in the same WCS XY plane')
    changes, connector = _plan(op, lines, x, y)
    if not trim:
        changes = []
    layers = {line.layer for line, _, _ in changes}
    if connector:
        layers.update((a.layer, doc.ActiveLayer.Name))
    if any(doc.Layers.Item(name).Lock for name in layers):
        raise ValueError('Cannot write to a locked layer')

    def xyz(p):
        return _xyz((p.x, p.y, z))

    def verify():
        for line in lines:
            if line.obj.Layer != line.layer:
                raise RuntimeError('Source layer changed during edit')
            for attr, expected in zip(_ENDS, line.points):
                if not _close(_xyz(getattr(line.obj, attr)), expected):
                    raise RuntimeError('Source geometry changed during edit')

    written = []
    created = None
    try:
        for line, index, p in changes:
            verify()
            attr = _ENDS[index]
            before, after = line.points[index], xyz(p)
            if _close(before, after):
                continue
            # Record before assigning. A COM setter may fail after applying.
            written.append((line.obj, attr, before, after))
            setattr(line.obj, attr, com._apoint(*after))
            line.points = tuple(after if n == index else old for n, old in enumerate(line.points))
        verify()
        if connector:
            if connector[0] == 'line':
                created = space.AddLine(*(com._apoint(*xyz(p)) for p in connector[1:]))
            else:
                created = space.AddArc(com._apoint(*xyz(connector[1])), *connector[2:])
            if created.Layer != a.layer:
                created.Layer = a.layer
            if created.Layer != a.layer or created.OwnerID != a.obj.OwnerID:
                raise RuntimeError('Connector layer or owner differs from the source')
            verify()
        return com._entity_info(created if created is not None else a.obj)
    except Exception as exc:
        incomplete = []
        if created is not None:
            try:
                created.Delete()
            except Exception:
                incomplete.append('connector')
        for obj, attr, before, after in reversed(written):
            try:
                actual = _xyz(getattr(obj, attr))
                if _close(actual, before):
                    continue
                # A concurrent edit must not be overwritten during recovery.
                if _close(actual, after):
                    setattr(obj, attr, com._apoint(*before))
                if not _close(_xyz(getattr(obj, attr)), before):
                    incomplete.append(attr)
            except Exception:
                incomplete.append(attr)
        if incomplete:
            raise RuntimeError(f'Incomplete rollback for handles {handles}: {incomplete}') from exc
        raise


def install():
    from backends import com_backend as com

    async def entity_trim(self, target_handle, cutter_handle, keep_x, keep_y):
        return await self._run(_apply, com, 'trim', target_handle, cutter_handle, keep_x, keep_y)

    async def entity_extend(self, target_handle, boundary_handle, end_x=None, end_y=None):
        return await self._run(_apply, com, 'extend', target_handle, boundary_handle, end_x, end_y)

    async def entity_fillet(self, handle1, handle2, radius, trim=True):
        return await self._run(_apply, com, 'fillet', handle1, handle2, radius, None, trim)

    async def entity_chamfer(self, handle1, handle2, dist1, dist2=None, trim=True):
        return await self._run(_apply, com, 'chamfer', handle1, handle2, dist1, dist2, trim)

    com.ComBackend.entity_trim = entity_trim
    com.ComBackend.entity_extend = entity_extend
    com.ComBackend.entity_fillet = entity_fillet
    com.ComBackend.entity_chamfer = entity_chamfer
