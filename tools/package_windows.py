"""Assemble the Windows x64 release from the Rust binary and two .NET builds."""
from argparse import ArgumentParser
import hashlib
import json
import os
from pathlib import Path
import re
import struct
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[1]
VERSION = "0.5.0"
RELEASE_NAME = f"CADBereit-Windows-x64-{VERSION}"
ACADSHARP = "096e161485c821ff900653e07fd453c7337de9c5fb4d2750923545ce76571349"
NODE_DIST = "node-v24.24.0-win-x64"
NODE_ZIP = "97cde0e6f2bfc44422cdb37ea507ca06f257b8bd70852ee532d44684e46561fc"
NODE_EXE = "48d1892809ac34d21aed7b21b3fbf6d6a4273b34a6637215e02f2d8fcefcb38e"

# Deliberately independent of git status and of the operator's local settings.
CONTENT = {
    "adapters/cad": "LICENSE corners.py host.py live.py nanocad.py private_job.py proof_stdio.py requirements.txt runtime.zip setup.ps1",
    "tools": "plot_verify.py",
    "tools/cadbereit_tgv": "__init__.py contract.py dimensioning.py district.py floor.py heating.py labels.py readback.py routing.py ventilation.py wetcore.py",
    "agents/skills/cadbereit": "SKILL.md SKILL.en.md",
    "adapters/autocad": "check_frames.py operations.md paper.py spds.py",
    "api": "README-RU.md example.py native.mjs openapi.json server.mjs",
    "schemas": "autocad-operations.en.md autocad.en.json autocad.json cadbereit.gbnf tools.en.json tools.json",
    "docs": "LANGUAGE.md SHEETS.md AGENT.md QUALITY.md AUTOCAD-EDIT.md CAD.md THIRD_PARTY.md STUDIO.md REFERENCE.md REVISIONS.md ARCHITECTURE.md BUILD.md",
    "examples": "studio-brief.md studio.ap workshop-brief.md workshop.ap room-en.ap room.ap album.ap floor-studio.ap wall-plan.ap revision.json",
    "styles": "en-arch.json ru-arch.json",
    "assets": "LICENSE_DEJAVU shared.json",
    "adapters/dwg": "LICENSE-ACadSharp.txt"
}

def read_public(name):
    p = ROOT/name
    if not p.is_relative_to(ROOT) or p.resolve(strict=True) != p or not p.is_file():
        raise ValueError(f"Expected a regular release file: {name}")
    return p.read_bytes()

def notices():
    files = {}
    for row in read_public("tools/notices.sha256").decode().splitlines():
        digest, name = row.split("  ", 1)
        if not name.startswith("licenses/") or name in files or ".." in name:
            raise ValueError("Invalid license path")
        raw = read_public(name)
        if hashlib.sha256(raw.replace(b"\r\n", b"\n")).hexdigest() != digest:
            raise ValueError(f"Review the license change: {name}")
        files[name] = raw
    if "licenses/rust/COPYRIGHT-library.html" not in files:
        raise ValueError("Missing notice")
    return files

def check_adapters(files):
    """Run the actual packaged binaries, with no GUI or COM access."""
    with TemporaryDirectory(prefix="cadbereit-rc-") as work:
        root = Path(work)
        for key, raw in files.items():
            if not key.startswith("bin/windows-x64/") or "/studio/" in key:
                continue
            p = root/key.removeprefix("bin/windows-x64/")
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(raw)
        exe = root/"cadbereit.exe"
        def cli(*args):
            cmd = subprocess.run([exe, *args], cwd=root, capture_output=True, timeout=60)
            if cmd.returncode:
                raise RuntimeError(f"Adapter check failed: {args} {cmd.stderr[:400]!r}")
            return json.loads(cmd.stdout)
        (root/"test.ap").write_bytes(files["examples/room.ap"])
        cli("eval", "test.ap", "--out", "test.dwg", "--dwg")
        doc = cli("scene", "test.dwg", "--dwg")
        digest = hashlib.sha256((root/"test.dwg").read_bytes()).hexdigest()
        if doc.get("source_sha256") != digest or not doc.get("entities") or doc.get("format") != "CADBereit.scene.1":
            raise ValueError("Incompatible DWG adapter")
        (root/"Flange-A.dxf").write_bytes(files["studio/Flange-A.dxf"])
        (root/"revision.json").write_bytes(files["examples/revision.json"])
        preview = cli("revise", "Flange-A.dxf", "--patch", "revision.json", "--dry-run")
        if (preview.get("committed") is not False or len(preview["verified"]["created"]) != 12
                or len(preview["verified"]["created_definitions"]) != 4):
            raise ValueError("Incompatible drawing revision example")
        # A zero length is rejected before the adapter dispatches any action.
        host = Path(os.environ["ProgramFiles"])/"dotnet"/"dotnet.exe"
        response = subprocess.check_output([host, root/"autocad/CADBereitAcad.dll"],
                                           cwd=root, input=bytes(4), timeout=15)
        if len(response) < 4 or struct.unpack("<I", response[:4])[0] != len(response)-4 or \
                json.loads(response[4:]).get("error", {}).get("code") != "LIMIT":
            raise ValueError("Incompatible AutoCAD adapter protocol")


def win64(path):
    binary = path.read_bytes()
    signature, = struct.unpack_from("<I", binary, 60)
    if not binary.startswith(b"MZ") or binary[signature:signature+6] != b"PE\x00\x00\x64\x86":
        raise ValueError("Expected a Windows x64 binary")
    return binary


def package(exe, dwg, autocad, output, node_zip=None, launcher=None):
    binary = win64(exe)
    status = json.loads(subprocess.check_output(
        [exe, "spec", "--topic", "environment"], timeout=20))
    if (status["catalog"], status["version"], status["blocks"]) != ("CADBereit", VERSION, 13):
        raise ValueError("Wrong binary, version or release catalog")
    files = {"bin/windows-x64/cadbereit.exe": binary}
    launcher = launcher or exe.with_name("cadbereit-studio.exe")
    if launcher.is_file():
        files["CADBereit.exe"] = win64(launcher)
    elif node_zip is not None:
        raise ValueError("Build cadbereit-studio or specify --launcher")
    files.update(notices())
    for path in ("README-EN.md", "README-RU.md"):
        # These guides move from agents/windows-release to the archive root.
        guide = read_public("agents/windows-release/"+path)
        files[path] = guide.replace(b"@VERSION@", VERSION.encode()).replace(b"](../../docs/", b"](docs/")
    for name in ("Start", "Demo", "Studio"):
        script = read_public(f"agents/windows-release/{name}.cmd").replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
        files[name+".cmd"] = files[name+"-EN.cmd"] = script
        if name == "Studio":
            files["Studio-AutoCAD.cmd"] = files["Studio-AutoCAD-EN.cmd"] = script
    files["Review-DWG.cmd"] = read_public("agents/windows-release/Review-DWG.cmd").replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
    for name in ("app.mjs", "server.mjs", "autocad.mjs", "revise.mjs", "templates.mjs", "reports.mjs", "canvas.mjs", "sketch.mjs", "picker.mjs", "symbols.mjs", "snap.mjs",
                 "drafting.mjs", "edits.mjs", "handles.mjs", "additions.mjs", "inplace.mjs", "pattern.mjs", "batch.mjs", "construction.mjs", "modify.mjs", "reuse.mjs", "floor.mjs", "floor-editor.mjs", "archive.mjs",
                 "index.html", "logo.svg", "ui.css", "Flange-A.dxf", "Flange-B.dxf"):
        files["studio/"+name] = read_public("studio/"+name)
    for name in "dwg-review dwg-flatten dwg-building dwg-networks dwg-sheets dwg-proof dwg-understand".split():
        files[f"studio/{name}.mjs"] = read_public(f"studio/{name}.mjs")
    if node_zip is not None:
        if hashlib.sha256(node_zip.read_bytes()).hexdigest() != NODE_ZIP:
            raise ValueError(f"Expected the official {NODE_DIST}.zip")
        with ZipFile(node_zip) as archive:
            node = archive.read(NODE_DIST + "/node.exe")
            if hashlib.sha256(node).hexdigest() != NODE_EXE:
                raise ValueError("Unexpected node.exe")
            files["bin/windows-x64/studio/node.exe"] = node
            files["bin/windows-x64/studio/LICENSE"] = archive.read(NODE_DIST + "/LICENSE")
    for folder, names in CONTENT.items():
        for name in names.split():
            path = folder+"/"+name
            files[path] = read_public(path)
    for path, data in files.items():
        if path.startswith("studio/") and path.endswith(".mjs"):
            for name in re.findall(rb'from\s*"\./([^"]+)"', data):
                if "studio/"+name.decode() not in files:
                    raise ValueError(f"Missing import from {path}: {name!r}")
    for folder, source, names in (
        ("dwg", dwg, ("ACadSharp.dll", "CADBereitDwg.dll", "CADBereitDwg.runtimeconfig.json")),
        ("autocad", autocad, ("CADBereitAcad.dll", "CADBereitAcad.runtimeconfig.json")),
    ):
        for name in names:
            files[f"bin/windows-x64/{folder}/{name}"] = (source/name).read_bytes()
    if hashlib.sha256(files["bin/windows-x64/dwg/ACadSharp.dll"]).hexdigest() != ACADSHARP:
        raise ValueError("Unexpected ACadSharp.dll")
    check_adapters(files)
    files["SHA256SUMS"] = "".join(
        f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name, data in sorted(files.items())
    ).encode()
    with ZipFile(output, "x", ZIP_DEFLATED) as out:
        for name, data in sorted(files.items()):
            item = ZipInfo(f"{RELEASE_NAME}/{name}")
            item.compress_type = ZIP_DEFLATED
            out.writestr(item, data)
    print(f"{output.name}: {len(files)} files")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    for name in ("exe", "dwg", "autocad", "out"):
        parser.add_argument("--"+name, type=Path, required=True)
    parser.add_argument("--node-zip", type=Path, help=f"Bundle the verified {NODE_DIST}.zip runtime and its license")
    parser.add_argument("--launcher", type=Path, help="Override the cadbereit-studio.exe path")
    opt = parser.parse_args()
    package(opt.exe.resolve(strict=True), opt.dwg, opt.autocad, opt.out, opt.node_zip, opt.launcher)
