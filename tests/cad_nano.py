"""Verify create-only publication and refusals without launching any CAD process."""
from contextlib import ExitStack, redirect_stdout
from io import StringIO
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "adapters" / "cad"))
import nanocad as nano


class NanoTests(unittest.TestCase):
    def setUp(self):
        private = tempfile.TemporaryDirectory()
        self.addCleanup(private.cleanup)
        self.base = Path(private.name).resolve()
        self.root = self.base / "job"
        self.root.mkdir()
        self.src = self.root / "source.dxf"
        self.src.write_bytes(b"fixture")
        self.out = self.root / "copy.dwg"
        self.converter = self.base / "nanocad_convert.py"
        self.code = f"ROOT=Path('{self.base.as_posix()}').resolve()\n".encode()
        self.converter.write_bytes(self.code)
        stack = ExitStack()
        self.addCleanup(stack.close)
        stack.enter_context(patch.dict(os.environ, CADBEREIT_NANOCAD=str(self.converter)))
        stack.enter_context(patch.object(nano, "CONVERTER_SHA256", nano.digest(self.code)))
        self.process = stack.enter_context(patch.object(subprocess, "run", side_effect=self.fake_run))
        self.dwg = b"AC1032" + bytes(180)
        self.changes = {}
        self.reports = []
        self.hook = None

    def fake_run(self, args, **kw):
        self.assertEqual(kw["input"], self.code)
        self.assertEqual(args[1:7], ["-I", "-B", "-X", "utf8", "-", "--report"])
        report, staged = map(Path, args[-2:])
        self.assertEqual(kw["cwd"], staged.parent)
        self.assertEqual(staged.parent.parent, self.root)
        self.assertEqual(report.parent, staged.parent)
        self.assertFalse(report.exists())
        self.assertNotIn(report, self.reports)
        self.reports.append(report)
        self.assertEqual(staged.read_bytes(), self.src.read_bytes())
        self.assertFalse(staged.samefile(self.src))
        target = staged.with_suffix(".dwg")
        target.write_bytes(self.dwg)
        row = dict(source=str(staged), dwg=str(target), signature="AC1032",
                   dwg_sha256=nano.digest(self.dwg), geometry_equal=True,
                   native_geometry=dict(count=2, types={"AcDbLine": 1, "AcDbRotatedDimension": 1},
                                        dimensions=[42.0], polylines=[], inserts=[]))
        row.update(self.changes)
        report.write_text(json.dumps([row]), encoding="utf-8")
        if self.hook:
            self.hook(staged, report)
        return subprocess.CompletedProcess(args, 0)

    def invoke(self, *, root=None, source="source.dxf", out="copy.dwg", expected=False):
        stream = StringIO()
        with redirect_stdout(stream):
            status = nano.main(["--root", str(root or self.root), "--source", source, "--out", out])
        self.assertEqual(len(stream.getvalue().splitlines()), 1)
        reply = json.loads(stream.getvalue())
        self.assertIs(reply["verified"], expected)
        self.assertEqual(status, 0 if expected else 1)
        if not expected:
            self.assertTrue(reply["error"])
            self.assertNotIn(str(self.base), reply["error"])
        self.assertFalse(list(self.root.glob("ap-nano-*")))
        return reply

    def test_create_once(self):
        result = self.invoke(expected=True)
        self.assertEqual(result, dict(verified=True, signature="AC1032", dwg_sha256=nano.digest(self.dwg),
                                      entities=2, dimensions=1, out="copy.dwg"))
        self.invoke()
        self.process.assert_called_once()
        self.assertEqual(self.out.read_bytes(), self.dwg)
        self.assertEqual(self.src.read_bytes(), b"fixture")
        (self.root / "ready").mkdir()
        result = self.invoke(out="ready\\new.DWG", expected=True)
        self.assertEqual(result["out"], "ready/new.DWG")
        self.assertEqual(len(self.reports), 2)

    def test_reject_paths_and_checksum_before_start(self):
        for value in ("../escape", "..\\escape", "a/../escape", "a//b", "/root", "A:drive",
                      "B:\\absolute", "name:stream", "NUL", "COM1", "folder. /bad", "file?"):
            with self.subTest(path=value):
                self.invoke(out=value + ".dwg")
                self.invoke(source=value + ".dxf")
        self.invoke(root=self.base.parent)
        self.invoke(source="source.dwg")
        self.invoke(out="new.dxf")
        self.invoke(out="missing/file.dwg")
        self.converter.write_bytes(b"unexpected script")
        self.invoke()
        os.environ["CADBEREIT_NANOCAD"] = "nanocad_convert.py"
        self.invoke()
        self.process.assert_not_called()

    def test_reparse_directory(self):
        inspect = Path.lstat

        def reparse(path):
            info = inspect(path)
            if path == self.root:
                class Junction:
                    st_mode = info.st_mode
                    st_file_attributes = stat.FILE_ATTRIBUTE_REPARSE_POINT
                return Junction()
            return info

        with patch.object(Path, "lstat", reparse):
            self.invoke()
        self.process.assert_not_called()

    def test_reject_bad_report_or_output(self):
        for change in (dict(source="elsewhere"), dict(dwg="elsewhere"), dict(geometry_equal=False),
                       dict(signature="AC1024"), dict(dwg_sha256="wrong"), dict(native_geometry=None),
                       dict(native_geometry=dict(count=4, types={"AcDbLine": 3}, dimensions=[])),
                       dict(native_geometry=dict(count=1, types={"AcDbLine": 1}, dimensions=[1]))):
            with self.subTest(change=change):
                self.changes = change
                self.invoke()
                self.assertFalse(self.out.exists())
        self.changes = {}
        for self.dwg in (b"AC1032", b"AC1018" + bytes(180)):
            self.invoke()
            self.assertFalse(self.out.exists())

    def test_reject_changes_during_conversion(self):
        self.hook = lambda source, report: source.write_bytes(b"changed")
        self.invoke()
        self.assertEqual(self.src.read_bytes(), b"fixture")
        self.hook = lambda source, report: report.write_bytes(b"not JSON")
        self.invoke()
        self.hook = lambda source, report: self.src.write_bytes(b"user change")
        self.invoke()
        self.assertFalse(self.out.exists())
        self.assertEqual(self.src.read_bytes(), b"user change")
        self.hook = lambda source, report: self.out.write_bytes(b"other writer")
        self.invoke()
        self.assertEqual(self.out.read_bytes(), b"other writer")

    def test_atomic_collision(self):
        link = os.link

        def concurrent(source, destination):
            destination.write_bytes(b"winner")
            return link(source, destination)

        with patch.object(os, "link", concurrent):
            self.invoke()
        self.assertEqual(self.out.read_bytes(), b"winner")

    def test_failure_and_timeout(self):
        self.process.side_effect = subprocess.TimeoutExpired("converter", 240)
        self.invoke()
        self.process.side_effect = None
        self.process.return_value = subprocess.CompletedProcess([], 1)
        self.invoke()
        self.assertFalse(self.out.exists())


if __name__ == "__main__":
    unittest.main()
