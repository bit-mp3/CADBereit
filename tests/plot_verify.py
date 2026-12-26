"""Headless tests for the AutoCAD proof CLI without an AutoCAD installation."""
from pathlib import Path
import tempfile
import sys
import unittest
from types import SimpleNamespace
from unittest.mock import patch

import ezdxf
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import plot_verify as plot


class ProofTests(unittest.TestCase):
    def setUp(self):
        self.doc = ezdxf.new(units=4)
        self.obj = self.doc.modelspace().add_line((-10, -20), (110, 30))
        self.log = (f"CB_VER|26.0|4\nCB_OBJ|LINE|{self.obj.dxf.handle}|\n"
                    "Всего найдено ошибок: 0\n")

    def test_roundtrip(self):
        self.assertEqual(plot.verify_dwg(self.log, self.doc)["counts"], {"LINE": 1})
        for malformed in (self.log.replace("|4", "|6"), self.log.replace("LINE", "ARC"),
                          self.log.replace("ошибок: 0", "ошибок: 3"), self.log.split("Всего")[0]):
            with self.assertRaises(ValueError):
                plot.verify_dwg(malformed, self.doc)

    def test_excluded_geometry(self):
        plot.check_window(self.doc,(0,0,1))
        self.doc.modelspace().add_circle((500,400),5)
        with self.assertRaisesRegex(ValueError,"excludes"):
            plot.check_window(self.doc,(0,0,1))

    def test_frames(self):
        self.assertEqual(plot.windows(plot.FRAMES["CB02"]), ["-1905,-1544.25", "6705,4544.25"])
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)/"input.dxf"
            self.doc.saveas(path)
            x, y, f = plot.automatic_frame(path)
            self.assertEqual((x, y), (50, 5))
            self.assertGreater(f * 420, 120)
            self.assertGreater(f * 297, 50)
        with self.assertRaises(ValueError):
            plot.windows([0, 0, float("inf")])

    def test_raster(self):
        im = Image.new("RGB", (1260, 891), "white")
        frame = (0, 0, 1)
        with self.assertRaises(ValueError):
            plot.scan_image(im, frame, self.doc)
        label = self.doc.modelspace().add_text("test", height=5)
        label.set_placement((0, 0), align=ezdxf.enums.TextEntityAlignment.MIDDLE_CENTER)
        pen = ImageDraw.Draw(im)
        pen.rectangle((100, 100, 120, 120), fill="blue")
        result = plot.scan_image(im, frame, self.doc)
        self.assertGreater(result["colored_pixels"], 0)
        self.assertEqual(result["missing_label_regions"], [label.dxf.handle])
        pen.rectangle((620, 440, 640, 450), fill="black")
        self.assertEqual(plot.scan_image(im, frame, self.doc)["label_regions"], 1)
        pen.line((0, 10, 200, 200), fill="black")
        with self.assertRaises(ValueError):
            plot.scan_image(im, frame, self.doc)

    def test_partial_resume_and_modified_file(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)/"CB01.dxf"
            self.doc.saveas(path)
            opts = SimpleNamespace(core="AutoCAD", renderer="renderer", language="ru",
                                   frame=None, resume=True, out=path.parent)

            def fake(src, folder, *args):
                (folder/"input.dxf").write_bytes(src.read_bytes())
                for kind in ("dwg", "pdf", "png"):
                    (folder/("proof."+kind)).write_bytes(folder.name.encode())
                return {"missing_label_regions": [], "substitutions": 0}

            with patch.object(plot, "proof", side_effect=fake) as run:
                first = plot.process(path, opts)
                self.assertEqual(first["status"], "plotted")
                self.assertEqual(plot.process(path, opts), first)
                self.assertEqual(run.call_count, 1)
                path.with_suffix(".pdf").rename(path.with_suffix(".saved.pdf"))
                second = plot.process(path, opts)
                self.assertEqual(run.call_count, 2)
                self.assertEqual(second["files"]["dwg"], plot.hashfile(path.with_suffix(".dwg")))
                path.with_suffix(".dwg").write_bytes(b"manual edits")
                with self.assertRaises(ValueError):
                    plot.process(path, opts)
                self.assertEqual(path.with_suffix(".dwg").read_bytes(), b"manual edits")


if __name__ == "__main__":
    unittest.main()
