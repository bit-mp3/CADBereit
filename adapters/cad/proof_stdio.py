"""Isolated adapter for a single generated DXF. Fixed filenames only."""
import base64
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def run():
    data = sys.stdin.buffer.read(32*1024*1024+1)
    if not 0 < len(data) <= 32*1024*1024:
        raise ValueError("Invalid generated document size")
    script = Path(__file__).with_name("plot_verify.py")
    if not script.is_file():
        script = Path(__file__).resolve().parents[2]/"tools"/"plot_verify.py"
    renderer = Path(__file__).with_name("renderer.path")
    with tempfile.TemporaryDirectory(prefix="cb-plot-") as temp:
        wd = Path(temp)
        src = wd/"input.dxf"
        src.write_bytes(data)
        cmd = [sys.executable,"-I","-B","-X","utf8",str(script),"--out",temp,str(src)]
        core_setting = Path(__file__).with_name("core.path")
        if core_setting.is_file():
            core = Path(core_setting.read_text(encoding="utf-8-sig").strip())
            if not core.is_absolute() or core.name.lower() != "accoreconsole.exe" or not core.is_file():
                raise ValueError("Invalid AutoCAD Core Console path")
            cmd.extend(["--core", str(core)])
        if renderer.is_file():
            cmd.extend(["--renderer",renderer.read_text(encoding="utf-8-sig").strip()])
        if len(sys.argv)==4:
            cmd.extend(["--frame",*(str(float(v)) for v in sys.argv[1:])])
        p = subprocess.run(cmd,cwd=wd,stdin=subprocess.DEVNULL,capture_output=True,timeout=145,
                           creationflags=getattr(subprocess,"CREATE_NO_WINDOW",0))
        if not (wd/"input.json").is_file():
            raise ValueError("Plot unavailable. Check AutoCAD, Python packages and Poppler.")
        report=json.loads((wd/"input.json").read_text(encoding="utf8"))
        report.pop("core",None)
        result={"report":report}
        if p.returncode==0 and report["status"]=="plotted":
            if hashlib.sha256(data).hexdigest()!=report["sha256"]:
                raise ValueError("Source mismatch")
            for ext in ("pdf","dwg"):
                path=wd/("input."+ext)
                if path.stat().st_size>16*1024*1024:
                    raise ValueError("Plot too large")
                b=path.read_bytes()
                if hashlib.sha256(b).hexdigest()!=report["files"][ext]:
                    raise ValueError("Output mismatch")
                result[ext]=base64.b64encode(b).decode("ascii")
        return result


if __name__=="__main__":
    try:
        print(json.dumps(run(),ensure_ascii=True))
    except Exception as exc:
        print(json.dumps({"report":{"status":"failed","error":str(exc)[:400]}}))
