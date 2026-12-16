"""Isolated job contract. No COM session is created."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
from types import SimpleNamespace

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"adapters/cad"))
import private_job as job


class Job(unittest.TestCase):
    def test_commands(self):
        for name in ("document_close", "cad_batch", "call_tool", "system_run_lisp",
                     "system_run_command", "drawing_open", "system_preferences_set",
                     "drawing_save", "user_select"):
            with self.assertRaises(job.Refused):
                job.validate([dict(name=name)])
        self.assertEqual(len(job.validate([dict(name="entity_fillet",arguments={})])),1)

    def test_incomplete(self):
        for code, result in [(1,dict(ok=True)),(0,dict(error="no")),(0,dict(ok=False)),
                             (0,dict(applied=False)),(0,dict(refused=True)),(0,{})]:
            row = json.dumps(dict(result=dict(structuredContent=result)))
            proc = SimpleNamespace(returncode=code,stdout=row.encode())
            with self.assertRaises(job.Refused):
                job.answers(proc,1)

    def test_publish(self):
        with tempfile.TemporaryDirectory() as d:
            base=Path(d).resolve()
            original=base/"in.dwg"
            dest=base/"result.dwg"
            original.write_bytes(b"AC1032source")
            (base/"actions.json").write_text('[{"name":"layout_list"}]',encoding="utf8")

            def action():
                return job.run(Path(sys.executable),base,"in.dwg","actions.json","result.dwg")

            def simulate(exe, folder, steps):
                self.assertEqual((folder/"copy.dwg").read_bytes(),original.read_bytes())
                (folder/"edited.dwg").write_bytes(b"AC1032verified")
                return dict(model_count=5)

            with patch.object(job,"save_and_check",side_effect=simulate) as engine:
                self.assertEqual(action()["model_count"],5)
                self.assertEqual(dest.read_bytes(),b"AC1032verified")
                self.assertEqual(original.read_bytes(),b"AC1032source")
                with self.assertRaises(job.Refused):
                    action()
                self.assertEqual(engine.call_count,1)


if __name__=="__main__":
    unittest.main()
