"""Fault-injected COM tests. No application, license, or open document needed."""
import asyncio
import math
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'adapters' / 'cad'))
import corners


class Line:
    OwnerID = 5
    ObjectName = 'AcDbLine'
    Layer = 'Test'

    def __init__(self, handle, start, end):
        self.Handle, self.StartPoint, self.EndPoint = handle, start, end
        self.hook = None

    def __setattr__(self, key, value):
        super().__setattr__(key, value)
        if key in ('StartPoint', 'EndPoint') and getattr(self, 'hook', None):
            hook, self.hook = self.hook, None
            hook()


class Space:
    IsLayout = True

    def __init__(self):
        self.created = []

    def add(self, obj):
        obj.OwnerID = 5
        obj.Layer = '0'
        self.created.append(obj)
        obj.Delete = lambda: self.created.remove(obj)
        return obj

    def AddArc(self, center, radius, start, end):
        return self.add(SimpleNamespace(Center=center, Radius=radius, StartAngle=start, EndAngle=end))

    def AddLine(self, start, end):
        return self.add(Line('FF', start, end))


def fail(*args):
    raise RuntimeError('simulated COM error')


class TestCorners(unittest.TestCase):
    def setUp(self):
        class Backend:
            async def _run(self, fn, *args):
                return fn(*args)

        self.a = Line('A', (0., 0., 5.), (100., 0., 5.))
        self.b = Line('B', (100., 0., 5.), (100., 80., 5.))
        self.other = Line('C', self.a.StartPoint, self.a.EndPoint)
        self.space = Space()
        self.layer = SimpleNamespace(Name='0', Lock=False)
        doc = SimpleNamespace(
            ActiveLayer=self.layer, Layers=SimpleNamespace(Item=lambda name: self.layer),
            ObjectIdToObject={5: self.space}.__getitem__,
            HandleToObject={'A': self.a, 'B': self.b, 'C': self.other}.__getitem__)
        self.com = SimpleNamespace(ComBackend=Backend, _acad_doc=lambda: doc,
                                   _com_concrete_entity=lambda e: e, _apoint=lambda *v: v,
                                   _entity_info=lambda e: e)
        with patch.dict(sys.modules, {'backends': SimpleNamespace(com_backend=self.com)}):
            corners.install()
        self.backend = Backend()

    def snapshot(self):
        return [(e.StartPoint, e.EndPoint) for e in (self.a, self.b, self.other)]

    def call(self, operation, *args, **kwargs):
        return asyncio.run(getattr(self.backend, 'entity_' + operation)(*args, **kwargs))

    def test_trim_picks_side_not_nearest_endpoint(self):
        self.b.StartPoint, self.b.EndPoint = (80., -30., 5.), (80., 20., 5.)
        before = self.snapshot()
        self.assertIs(self.call('trim', 'a', 'B', 70, 0.1), self.a)
        self.assertEqual(self.a.StartPoint, (0, 0, 5))
        self.assertEqual(self.a.EndPoint, (80, 0, 5))
        self.assertEqual(self.snapshot()[1:], before[1:])
        self.assertEqual(self.space.created, [])

    def test_reverse_trim_and_extend(self):
        self.a.StartPoint, self.a.EndPoint = (120., 0., 5.), (0., 0., 5.)
        self.call('trim', 'A', 'B', 10, 0)
        self.assertEqual(self.a.StartPoint, (100, 0, 5))
        self.a.StartPoint = (60., 0., 5.)
        with self.assertRaises(ValueError):
            self.call('extend', 'A', 'B', 0, 0)
        self.call('extend', 'A', 'B')
        self.assertEqual(self.a.StartPoint, (100, 0, 5))

    def test_fillet_and_chamfer(self):
        arc = self.call('fillet', 'A', 'B', 10)
        self.assertEqual(arc.Center, (90, 10, 5))
        self.assertEqual(arc.Layer, 'Test')
        self.assertAlmostEqual((arc.EndAngle - arc.StartAngle) % math.tau, math.pi / 2)
        self.assertEqual(self.a.EndPoint, (90, 0, 5))
        self.assertAlmostEqual(self.b.StartPoint[1], 10)
        edge = self.call('chamfer', 'B', 'A', 15, 20)
        self.assertEqual(edge.StartPoint, (100, 15, 5))
        self.assertEqual(edge.EndPoint, (80, 0, 5))
        self.assertEqual(edge.Layer, 'Test')
        self.assertEqual(self.b.StartPoint, edge.StartPoint)
        self.assertEqual(self.a.EndPoint, edge.EndPoint)

    def test_sharp_and_untrimmed(self):
        before = self.snapshot()
        self.call('chamfer', 'A', 'B', 10, trim=False)
        self.call('fillet', 'B', 'A', 3, trim=False)
        self.assertEqual(self.snapshot(), before)
        self.a.EndPoint = (50., 0., 5.)
        self.assertIs(self.call('fillet', 'A', 'B', 0), self.a)
        self.assertEqual(self.snapshot(), before)
        self.assertEqual(len(self.space.created), 2)

    def test_inclined_fillet_both_orientations(self):
        self.b.EndPoint = (130., 40., 5.)
        for handles in (('A', 'B'), ('B', 'A')):
            with self.subTest(order=handles):
                arc = self.call('fillet', *handles, 5)
                self.assertAlmostEqual(math.dist(arc.Center, self.a.EndPoint), 5.)
                self.assertAlmostEqual(math.dist(arc.Center, self.b.StartPoint), 5.)
                self.assertAlmostEqual(arc.Center[0], self.a.EndPoint[0])
                dx = arc.Center[0] - self.b.StartPoint[0]
                dy = arc.Center[1] - self.b.StartPoint[1]
                self.assertAlmostEqual(3 * dx + 4 * dy, 0)
                self.assertAlmostEqual((arc.EndAngle - arc.StartAngle) % math.tau, math.atan2(4, 3))

    def test_ambiguous_cut_is_not_applied(self):
        self.b.StartPoint, self.b.EndPoint = (40., 5., 5.), (40., 7., 5.)
        before = self.snapshot()
        with self.assertRaises(ValueError):
            self.call('trim', 'A', 'B', 40, 0)
        self.assertEqual(self.snapshot(), before)
        self.call('trim', 'A', 'B', 80, 0)
        self.assertEqual(self.a.StartPoint, (40, 0, 5))

    def test_reject_unsafe_edits(self):
        before = self.snapshot()
        for op, args in [('trim', ('A', 'B', 50, 0)), ('extend', ('A', 'B')),
                         ('fillet', ('A', 'B', 80)), ('fillet', ('A', 'B', -2)),
                         ('chamfer', ('A', 'B', math.nan)), ('chamfer', ('A', 'B', 5, 0)),
                         ('fillet', ('A', '0a', 1)), ('fillet', ('A', 'bad-handle', 1)),
                         ('fillet', ('A', 'C', 1)), ('fillet', ('A', 'D', 1))]:
            with self.subTest(op=op, args=args), self.assertRaises((ValueError, KeyError)):
                self.call(op, *args)
        for obj, attr, value in [(self.b, 'OwnerID', 6), (self.space, 'IsLayout', False),
                                 (self.layer, 'Lock', True), (self.b, 'ObjectName', 'AcDbCircle'),
                                 (self.b, 'StartPoint', (100., 0., 7.))]:
            with patch.object(obj, attr, value), self.assertRaises(ValueError):
                self.call('chamfer', 'A', 'B', 12)
        self.assertEqual(self.snapshot(), before)
        self.assertEqual(self.space.created, [])

    def test_restore_even_when_setter_raises_after_writing(self):
        before = self.snapshot()
        self.b.hook = fail
        with self.assertRaisesRegex(RuntimeError, 'simulated'):
            self.call('fillet', 'A', 'B', 10)
        self.assertEqual(self.snapshot(), before)
        self.assertEqual(self.space.created, [])

    def test_remove_new_connector_on_readback_failure(self):
        self.com._entity_info = fail
        before = self.snapshot()
        with self.assertRaisesRegex(RuntimeError, 'simulated'):
            self.call('chamfer', 'A', 'B', 12)
        self.assertEqual(self.snapshot(), before)
        self.assertEqual(self.space.created, [])

    def test_preserve_concurrent_changes(self):
        self.b.hook = lambda: setattr(self.a, 'EndPoint', (34., 0., 5.))
        with self.assertRaisesRegex(RuntimeError, 'Incomplete rollback'):
            self.call('fillet', 'A', 'B', 10)
        self.assertEqual(self.a.EndPoint, (34., 0., 5.))
        self.assertEqual(self.b.StartPoint, (100., 0., 5.))
        self.assertEqual(self.space.created, [])


if __name__ == '__main__':
    unittest.main()
