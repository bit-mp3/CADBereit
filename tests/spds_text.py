"""Run with python tests/spds_text.py. Optional CADBEREIT_FONT_DIR supplies GOST fonts."""

import importlib.util
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

import ezdxf
from ezdxf.enums import TextEntityAlignment as Anchor
from fontTools.pens.boundsPen import BoundsPen
from fontTools.ttLib import TTFont


ROOT = Path(__file__).resolve().parents[1]
MODULE = ROOT / "tools" / "spds_text.py"
if not MODULE.exists():
    MODULE = ROOT / "agents" / "github" / "spds_text.py"
spec = importlib.util.spec_from_file_location("cadbereit_spds_text", MODULE)
text = importlib.util.module_from_spec(spec)
spec.loader.exec_module(text)

SANS = ROOT / "assets" / "DejaVuSans.ttf"
FONTS = Path(os.environ.get("CADBEREIT_FONT_DIR", Path(os.environ.get("WINDIR", "")) / "Fonts"))
GOST_A = FONTS / "GOST2304A.ttf"
GOST_B = FONTS / "GOST_B_Italic.ttf"


def label(space, value, style="AP", rotation=0, anchor=Anchor.MIDDLE_CENTER):
    attrs = dict(height=3.5, width=.8, style=style, rotation=rotation)
    return space.add_text(value, dxfattribs=attrs).set_placement((75, 12, 4), align=anchor)


class Origins(unittest.TestCase):
    def setUp(self):
        self.doc = ezdxf.new("R2018")
        self.doc.styles.add("AP", font=SANS.name)
        self.fonts = {"AP": SANS}
        self.m = self.doc.modelspace()

    def test_alignment_and_untouched_entities(self):
        left = label(self.m, "План", anchor=Anchor.MIDDLE_LEFT)
        right = label(self.doc.layout(), "100", rotation=90, anchor=Anchor.MIDDLE_RIGHT)
        original = label(self.m, "Office", style="Standard")
        block = self.doc.blocks.new("*D1")
        mt = block.add_mtext("110", dxfattribs={"style": "AP", "insert": (20, 10)})
        fit = self.m.add_text("W", dxfattribs={"style": "AP"})
        fit.set_placement((4, 5), (10, 5), align=Anchor.FIT)
        with TTFont(SANS) as face:
            cap = face["glyf"]["H"].yMax
            width = sum(face["hmtx"][ch][0] for ch in ("one", "zero", "zero")) * 3.5 * .8 / cap
        self.assertEqual(text.align_text(self.doc, {"ap": SANS}), 2)
        self.assertEqual(left.dxf.insert, (75, 10.25, 4))
        self.assertTrue(right.dxf.insert.isclose((76.75, 12-width, 4)))
        self.assertEqual(right.dxf.align_point, (75, 12, 4))
        self.assertEqual(original.dxf.insert, (75, 12, 4))
        self.assertEqual(fit.dxf.insert, (4, 5, 0))
        self.assertTrue(mt.is_alive)
        self.assertEqual(mt.dxf.insert, (20, 10, 0))
        self.assertEqual(text.verify_text(self.doc, self.fonts), 2)
        right.dxf.insert = right.dxf.align_point
        with self.assertRaisesRegex(ValueError, "origin"):
            text.verify_text(self.doc, self.fonts)

    def test_bad_font_and_missing_glyph_leave_all_origins_unchanged(self):
        first = label(self.m, "П1")
        with self.assertRaisesRegex(ValueError, SANS.name):
            text.align_text(self.doc, {"AP": GOST_A})
        label(self.m, chr(0x10FFFF))
        with self.assertRaisesRegex(ValueError, "10FFFF"):
            text.align_text(self.doc, self.fonts)
        self.assertEqual(first.dxf.insert, first.dxf.align_point)
        self.assertEqual(self.doc.styles.get("AP").dxf.font, SANS.name)

    def test_cli_writes_a_verified_copy(self):
        self.doc.styles.add("Stamp", font=SANS.name)
        label(self.m, "Ventilation")
        label(self.doc.layout(), "Чертёж", style="Stamp")
        with TemporaryDirectory() as folder:
            src, dst = Path(folder) / "in.dxf", Path(folder) / "print.dxf"
            self.doc.saveas(src)
            before = src.read_bytes()
            cmd = [sys.executable, str(MODULE), str(src), str(dst),
                   "--font", f"AP={SANS}", "--font", f"Stamp={SANS}"]
            subprocess.run(cmd, check=True, capture_output=True, timeout=30)
            self.assertEqual(src.read_bytes(), before)
            read = ezdxf.readfile(dst)
            self.assertEqual(text.verify_text(read, {"AP": SANS, "Stamp": SANS}), 2)
            with self.assertRaises(FileExistsError):
                text.align_file(src, dst, self.fonts)
            with self.assertRaises(FileExistsError):
                text.align_file(src, src, self.fonts)

    @unittest.skipUnless(GOST_A.is_file() and GOST_B.is_file(), "GOST TTF files unavailable")
    def test_two_gost_faces_and_rotated_block_attributes(self):
        ap = self.doc.styles.get("AP")
        ap.dxf.font = GOST_B.name
        ap.set_extended_font_data("GOST B", italic=True)
        self.doc.styles.add("Stamp", font=GOST_A.name).set_extended_font_data("GOST 2.304 type A")
        fonts = {"AP": GOST_B, "Stamp": GOST_A}
        b = self.doc.blocks.new("CM_TITLE")
        definition = b.add_attdef("LABEL", text="Лист", height=2.5, dxfattribs={"style": "Stamp"})
        definition.set_placement((10, 5), align=Anchor.MIDDLE_CENTER)
        ref = self.doc.layout().add_blockref(b.name, (40, 20), dxfattribs={"rotation": 90})
        ref.add_auto_attribs({"LABEL": "Sheet 01"})
        attribute = ref.get_attrib("LABEL")
        labels = [label(self.m, s, rotation=90) for s in ("1", "План", "Ø110", "%%c110", "⌀315", "Section")]
        self.assertEqual(text.align_text(self.doc, fonts), len(labels) + 2)
        with TTFont(GOST_A) as face:
            for item in (definition, attribute):
                codes = face.getBestCmap()
                advance = sum(face["hmtx"][codes[ord(ch)]][0] for ch in item.dxf.text)
                delta = (item.dxf.align_point - item.dxf.insert).rotate_deg(-item.dxf.rotation)
                self.assertAlmostEqual(delta.x, advance * 1.25 / face["OS/2"].sCapHeight)
                self.assertAlmostEqual(delta.y, 1.25)
        with TTFont(GOST_B) as face:
            shapes = face.getGlyphSet()
            for item in labels:
                # Check the ink against the actual outline of every character.
                x, edges = 0, []
                for ch in item.dxf.text.replace("%%c", "Ø"):
                    pen = BoundsPen(shapes)
                    glyph = shapes[face.getBestCmap()[ord(ch)]]
                    glyph.draw(pen)
                    edges.extend((x + pen.bounds[0], x + pen.bounds[2]))
                    x += glyph.width
                middle = (min(edges) + max(edges)) / 2
                expected = middle * 3.5 * .8 / face["OS/2"].sCapHeight
                self.assertAlmostEqual(item.dxf.insert.x, 76.75)
                self.assertAlmostEqual(item.dxf.insert.y, 12 - expected, delta=.01)
        self.assertEqual(labels[3].dxf.text, "%%c110")
        self.assertEqual(labels[3].dxf.insert, labels[2].dxf.insert)
        points = [e.dxf.insert for e in labels]
        text.align_text(self.doc, fonts)
        self.assertEqual(points, [e.dxf.insert for e in labels])
        with TemporaryDirectory() as folder:
            path = Path(folder) / "gost.dxf"
            self.doc.saveas(path)
            saved = ezdxf.readfile(path)
            self.assertEqual(text.verify_text(saved, fonts), len(labels) + 2)
            self.assertEqual(saved.layout().query("INSERT").first.get_attrib_text("LABEL"), "Sheet 01")


if __name__ == "__main__":
    unittest.main()
