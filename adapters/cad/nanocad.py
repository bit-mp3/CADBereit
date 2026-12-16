"""Publish a new DWG through an optional, locally installed nanoCAD converter."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path, PureWindowsPath
import re
import stat
import subprocess
import sys
import tempfile


CONVERTER_SHA256 = "ad00c6fb762ee51b22e9a66df33f68bebdb57571ab279d8b4bfc51ecce2f7c23"
LIMIT = 64 * 1024 * 1024


class Refused(Exception):
    pass


def digest(data):
    return hashlib.sha256(data).hexdigest()


def checked(path, *, folder=False):
    """Reject links, junctions and other reparse points in every component."""
    if not path.is_absolute() or ".." in path.parts or path.anchor.startswith("\\\\"):
        raise Refused("Expected a local absolute path without traversal")
    for item in [*reversed(path.parents), path]:
        info = item.lstat()
        if (stat.S_ISLNK(info.st_mode) or
                getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT):
            raise Refused("Links and reparse points are not supported")
    expected = stat.S_ISDIR if folder else stat.S_ISREG
    if not expected(info.st_mode):
        raise Refused("Unexpected file type")
    return path.resolve(strict=True)


def project_file(root, name, suffix, *, new=False):
    parts = name.replace("\\", "/").split("/")
    if (PureWindowsPath(name).anchor or PureWindowsPath(name).suffix.lower() != suffix or
            any(part in ("", ".", "..") or part.endswith((" ", ".")) or
                re.search(r'[<>:"|?*\x00-\x1f]', part) or
                re.match(r"^(?:con|prn|aux|nul|conin\$|conout\$|(?:com|lpt)[0-9¹²³]) *(?:\.|$)",
                         part, re.I) for part in parts)):
        raise Refused("Expected a project-relative " + suffix + " path")
    path = root.joinpath(*parts)
    if not checked(path.parent, folder=True).is_relative_to(root):
        raise Refused("Parent outside project")
    if new:
        if os.path.lexists(path):
            raise Refused("Output already exists")
    elif not checked(path).is_relative_to(root):
        raise Refused("Source outside project")
    return path


def read_file(path, limit=LIMIT):
    with checked(path).open("rb") as stream:
        data = stream.read(limit + 1)
    if not data or len(data) > limit:
        raise Refused("Empty or oversized file")
    return data


def converter():
    path = Path(os.environ.get("CADBEREIT_NANOCAD", ""))
    if not path.is_absolute() or path.name.lower() != "nanocad_convert.py":
        raise Refused("Set CADBEREIT_NANOCAD to the absolute path of nanocad_convert.py")
    code = read_file(path, 1024 * 1024)
    if digest(code) != CONVERTER_SHA256:
        raise Refused("Unexpected nanoCAD converter checksum")
    # Read the allowed base from the pinned script before starting any CAD process.
    match = re.search(r"^ROOT=Path\('([^'\r\n]+)'\)\.resolve\(\)\r?$", code.decode("utf-8"), re.M)
    if not match:
        raise Refused("Unknown converter root")
    return code, checked(Path(match[1]), folder=True)


def verify(report, source, drawing):
    rows = json.loads(read_file(report))
    if not isinstance(rows, list) or len(rows) != 1 or not isinstance(rows[0], dict):
        raise Refused("Invalid converter report")
    row = rows[0]
    if row.get("source") != str(source) or row.get("dwg") != str(drawing):
        raise Refused("Report belongs to another drawing")
    if row.get("geometry_equal") is not True:
        raise Refused("Geometry did not match after reopening DWG")
    geometry = row.get("native_geometry")
    if not isinstance(geometry, dict):
        raise Refused("Missing geometry snapshot")
    n, types, dims = (geometry.get(key) for key in ("count", "types", "dimensions"))
    if (type(n) is not int or n < 0 or not isinstance(types, dict) or
            any(type(v) is not int or v < 1 for v in types.values()) or sum(types.values()) != n or
            not isinstance(dims, list) or
            any(type(v) not in (int, float) or not math.isfinite(v) for v in dims) or
            len(dims) != sum(v for k, v in types.items() if "Dimension" in k)):
        raise Refused("Inconsistent native entity or dimension counts")
    data = read_file(drawing)
    if len(data) <= 128 or data[:6] != b"AC1032" or row.get("signature") != "AC1032":
        raise Refused("Expected a DWG 2018 file")
    checksum = digest(data)
    if row.get("dwg_sha256") != checksum:
        raise Refused("DWG checksum mismatch")
    return data, dict(verified=True, signature="AC1032", dwg_sha256=checksum,
                      entities=n, dimensions=len(dims))


def convert(root, source, out):
    code, base = converter()
    root = checked(Path(root).absolute(), folder=True)
    if not root.is_relative_to(base):
        raise Refused("Project outside the converter's allowed root")
    original = project_file(root, source, ".dxf")
    destination = project_file(root, out, ".dwg", new=True)
    raw = read_file(original)
    with tempfile.TemporaryDirectory(dir=root, prefix="ap-nano-") as directory:
        work = checked(Path(directory), folder=True)
        staged = work / "model.dxf"
        report = work / "report.json"
        with staged.open("xb") as stream:
            stream.write(raw)
        # Feed the exact bytes that passed SHA-256. Isolated mode also prevents
        # PYTHONOPTIMIZE from disabling the native geometry assertions.
        completed = subprocess.run(
            [sys.executable, "-I", "-B", "-X", "utf8", "-", "--report", str(report), str(staged)],
            cwd=work, input=code, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            timeout=240, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        if completed.returncode:
            raise Refused("nanoCAD conversion or native geometry validation failed")
        data, result = verify(report, staged, staged.with_suffix(".dwg"))
        if read_file(staged) != raw or read_file(original) != raw:
            raise Refused("Source changed during conversion")
        # Publish only complete, verified bytes. A hard link is create-only,
        # even when another caller creates the destination after our last check.
        prepared = work / "verified.dwg"
        with prepared.open("xb") as stream:
            stream.write(data)
        if digest(read_file(prepared)) != result["dwg_sha256"]:
            raise Refused("DWG checksum mismatch before publication")
        project_file(root, out, ".dwg", new=True)
        os.link(prepared, destination)
    return dict(result, out=destination.relative_to(root).as_posix())


class Arguments(argparse.ArgumentParser):
    def error(self, message):
        raise Refused("Expected --root DIR --source relative.dxf --out new.dwg")


def main(argv=None):
    parser = Arguments(add_help=False, allow_abbrev=False)
    for key in ("root", "source", "out"):
        parser.add_argument("--" + key, required=True)
    try:
        result = convert(**vars(parser.parse_args(argv)))
    except Refused as exc:
        result = dict(verified=False, error=str(exc))
    except subprocess.TimeoutExpired:
        result = dict(verified=False, error="nanoCAD converter timed out")
    except (OSError, ValueError, OverflowError, RecursionError, RuntimeError):
        result = dict(verified=False, error="Cannot access local files or parse the converter report")
    print(json.dumps(result, allow_nan=False))
    return 0 if result["verified"] else 1


if __name__ == "__main__":
    sys.exit(main())
