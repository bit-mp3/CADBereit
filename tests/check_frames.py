"""SPDS regression checks with in-memory AutoCAD stand-ins. No Windows dependency."""
import importlib.util
import math
from pathlib import Path
import sys
from types import SimpleNamespace as Obj
import unittest
from unittest.mock import patch


ADAPTER = Path(__file__).resolve().parents[1] / "adapters" / "autocad"


def load(name):
    spec = importlib.util.spec_from_file_location(name, ADAPTER / (name + ".py"))
    module = importlib.util.module_from_spec(spec)
    with patch.dict(sys.modules, {name: module}):
        spec.loader.exec_module(module)
    return module


checker = load("check_frames")
with patch.dict(sys.modules, {"pythoncom": Obj(), "check_frames": checker,
                              "win32com.client": Obj(GetActiveObject=None, VARIANT=None)}):
    spds = load("spds")
spds.point = lambda x, y: (x, y, 0)


class Table(dict):
    Item = dict.__getitem__

    def Add(self, origin, name):
        self[name] = Block()
        self[name].Name, self[name].Origin = name, origin
        return self[name]


class Block(list):
    def add(self, kind, **properties):
        item = Obj(ObjectName=kind, Visible=True, **properties)
        self.append(item)
        return item

    def AddLine(self, start, end):
        return self.add("AcDbLine", StartPoint=start, EndPoint=end)

    def AddText(self, text, point, height):
        item = self.add("AcDbText", TextString=text, ObliqueAngle=0, TextGenerationFlag=0)
        item.GetBoundingBox = lambda: bounds(item)
        return item

    def AddAttribute(self, height, flags, prompt, point, tag, value):
        return self.add("AcDbAttributeDefinition", TextString=value, TagString=tag,
                        Invisible=False, TextGenerationFlag=0, ObliqueAngle=0)


def bounds(item):
    x, y, _ = item.TextAlignmentPoint
    half = item.Height / 2
    if not hasattr(item, "InsertionPoint"):
        item.InsertionPoint = (x + half, y - half, 0)
    return ((x - half, y - half, 0), (x + half, y + half, 0))


def insert(block, x=0, y=0):
    attrs = [obj for obj in block if obj.ObjectName == "AcDbAttributeDefinition"]
    for item in attrs:
        u, v, _ = item.TextAlignmentPoint
        item.TextAlignmentPoint = (u+x, v+y, 0)
        item.GetBoundingBox = lambda e=item: bounds(e)
    return Obj(Name=block.Name, ObjectName="AcDbBlockReference", Handle="BAD1", Visible=True,
               Normal=(0, 0, 1), Rotation=0., Layer="AP_SPDS", InsertionPoint=(x, y, 0),
               XScaleFactor=1., YScaleFactor=1., ZScaleFactor=1., GetAttributes=lambda: attrs)


class TestFrames(unittest.TestCase):
    def setUp(self):
        db = self.db = Obj(Blocks=Table(), Layouts=Table(), Layers=Table(), TextStyles=Table())
        db.Layers["AP_SPDS"] = Obj(LayerOn=True, Freeze=False, Plottable=True)
        db.TextStyles["AP_GOST_A"] = Obj(FontFile="GOST2304A.ttf",
                                         GetFont=lambda: ("GOST 2.304 type A", False, False))
        self.frame = insert(spds.frame(db, "A1", 841, 594))
        self.stamp = insert(spds.stamp(db), 651, 5)
        self.page = db.Layouts["А"] = Obj(Name="А", ModelType=False, PaperUnits=1,
                                           PlotType=5, GetPaperSize=lambda: (841, 594),
                                           PlotRotation=0, Block=[self.frame, self.stamp,
                                                                  insert(spds.agreement(db))])
        db.Layouts["Б"] = Obj(ModelType=True)  # unrelated layout, never inspected
        self.fields = {a.TagString: a for a in self.stamp.GetAttributes()}
        self.fields["NUMBER"].TextString = "01"
        self.fields["TITLE"].TextString = "План"
        self.fields["TITLE_LINE2"].TextString = "этажа"

    def check(self):
        return checker.verify(self.db, {"А": {"NUMBER": "01", "TOTAL": ""}})

    def test_selected(self):
        self.assertEqual(self.check(), [dict(layout="А", number="01", handle="BAD1", total="",
                                             attributes=57, checked=6, title="План этажа")])
        self.page.PlotRotation = 1
        self.page.GetPaperSize = lambda: (594, 841)
        self.check()

    def test_one_stamp(self):
        self.page.Block.append(self.stamp)
        with self.assertRaisesRegex(ValueError, "повторный"):
            self.check()
        self.page.Block.clear()
        with self.assertRaisesRegex(ValueError, "Нет рамки"):
            self.check()

    def test_frame_grid(self):
        self.db.Blocks["AP_FRAME_A1_L"][0].StartPoint = (19, 5, 0)
        with self.assertRaisesRegex(ValueError, "сетка"):
            self.check()

    def test_missing_stamp_rule(self):
        self.db.Blocks["AP_STAMP_F3"].pop(0)
        with self.assertRaisesRegex(ValueError, "неполный блок"):
            self.check()

    def test_mirrored_insertion(self):
        self.stamp.XScaleFactor = -1
        with self.assertRaisesRegex(ValueError, "масштаб"):
            self.check()

    def test_wrong_text_or_attribute(self):
        for field in ({"NUMBER": "1"}, {"UNKNOWN": ""}):
            with self.assertRaisesRegex(ValueError, "значение не совпадает"):
                checker.verify(self.db, {"А": field})
        self.stamp.GetAttributes().append(self.fields["NUMBER"])
        with self.assertRaisesRegex(ValueError, "повторный атрибут"):
            self.check()

    def test_substitute_font(self):
        self.db.TextStyles["AP_GOST_A"].FontFile = "simplex.shx"
        with self.assertRaisesRegex(ValueError, "типа А"):
            self.check()

    def test_overflow(self):
        self.fields["NUMBER"].GetBoundingBox = lambda: ((798, 23, 0), (819, 27, 0))
        with self.assertRaisesRegex(ValueError, "NUMBER: надпись"):
            self.check()

    def test_alignment_and_descenders(self):
        item = self.fields["ROLE_1"]
        item.InsertionPoint = (656, 31.25, 0)
        item.GetBoundingBox = lambda: ((656, 30.53, 0), (666, 33.75, 0))
        self.check()
        item.GetBoundingBox = lambda: ((656.5, 30.53, 0), (666.5, 33.75, 0))
        with self.assertRaisesRegex(ValueError, "ROLE_1: не пересчитано"):
            self.check()

    def test_stale_baseline(self):
        self.fields["NUMBER"].InsertionPoint = (806, 24.9, 0)
        with self.assertRaisesRegex(ValueError, "NUMBER: не пересчитано"):
            self.check()

    def test_a4_portrait(self):
        self.page.GetPaperSize = lambda: (210, 297)
        self.page.Block = [insert(spds.frame(self.db, "A4", 210, 297)),
                           insert(spds.stamp(self.db), 20, 5)]
        result = checker.verify(self.db, {"А": {}})
        self.assertEqual(result[0]["attributes"], 57)

    def test_signed_angles(self):
        label = next(obj for obj in self.db.Blocks["AP_FRAME_A1_L"] if obj.ObjectName == "AcDbText")
        label.Rotation = -3 * math.pi / 2
        self.check()
        label.Rotation = -math.pi / 2
        with self.assertRaisesRegex(ValueError, "наклон"):
            self.check()


if __name__ == "__main__":
    unittest.main()
