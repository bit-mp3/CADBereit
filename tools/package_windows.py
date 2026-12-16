"""Assemble the Windows x64 release from the Rust binary and two .NET builds."""
from argparse import ArgumentParser
import hashlib
import json
from pathlib import Path
import struct
import subprocess
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[1]
VERSION = "0.1.0"
RELEASE_NAME = f"CADBereit-Windows-x64-{VERSION}"
ACADSHARP = "096e161485c821ff900653e07fd453c7337de9c5fb4d2750923545ce76571349"


def package(exe, dwg, autocad, output):
    binary = exe.read_bytes()
    signature, = struct.unpack_from("<I", binary, 60)
    if not binary.startswith(b"MZ") or binary[signature:signature+6] != b"PE\x00\x00\x64\x86":
        raise ValueError("Expected a Windows x64 binary")
    status = json.loads(subprocess.check_output(
        [exe, "spec", "--topic", "environment"], timeout=20))
    if (status["catalog"], status["version"], status["blocks"]) != ("CADBereit", VERSION, 13):
        raise ValueError("Wrong binary, version or release catalog")
    files = {"bin/windows-x64/cadbereit.exe": binary}
    for path in (ROOT/"licenses").rglob("*"):
        if path.is_file():
            files[path.relative_to(ROOT).as_posix()] = path.read_bytes()
    for path in ("README-EN.md", "README-RU.md"):
        files[path] = (ROOT/"agents/windows-release"/path).read_bytes().replace(b"@VERSION@", VERSION.encode())
    for name in ("Start", "Demo"):
        script = (ROOT/f"agents/windows-release/{name}.cmd").read_bytes()
        files[name+".cmd"] = files[name+"-EN.cmd"] = script
    for folder in ("adapters/cad", "adapters/autocad", "api", "schemas"):
        for path in sorted((ROOT/folder).iterdir()):
            if path.is_file() and (path.suffix in {".py", ".ps1", ".txt", ".zip", ".md", ".gbnf", ".json", ".mjs"}
                                   or path.name == "LICENSE"):
                if path.name != "build-local.ps1":
                    files[path.relative_to(ROOT).as_posix()] = path.read_bytes()
    for name in ("LANGUAGE", "SHEETS", "AGENT", "AUTOCAD-EDIT", "CAD", "THIRD_PARTY"):
        path = f"docs/{name}.md"
        files[path] = (ROOT/path).read_bytes()
    for name in ("assets/LICENSE_DEJAVU", "adapters/dwg/LICENSE-ACadSharp.txt"):
        files[name] = (ROOT/name).read_bytes()
    for folder, source, names in (
        ("dwg", dwg, ("ACadSharp.dll", "CADBereitDwg.dll", "CADBereitDwg.runtimeconfig.json")),
        ("autocad", autocad, ("CADBereitAcad.dll", "CADBereitAcad.runtimeconfig.json")),
    ):
        for name in names:
            files[f"bin/windows-x64/{folder}/{name}"] = (source/name).read_bytes()
    if hashlib.sha256(files["bin/windows-x64/dwg/ACadSharp.dll"]).hexdigest() != ACADSHARP:
        raise ValueError("Unexpected ACadSharp.dll")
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
    opt = parser.parse_args()
    package(opt.exe.resolve(strict=True), opt.dwg, opt.autocad, opt.out)
