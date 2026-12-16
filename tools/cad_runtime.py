"""Reproduce the audited AutoCAD MCP Pro 1.7.0 runtime from its installed wheel.

Run with the build interpreter in isolated mode (-I -B). No network, package
installation, AutoCAD interaction, imports of third-party code or entry points.
Names in collect() and the ZIP are relative to the runtime directory.
"""
import argparse
import base64
import hashlib
import importlib.metadata
import io
from pathlib import Path
import re
import stat
import sysconfig
import zipfile


PACKAGE = "autocad-mcp-pro"
VERSION = "1.7.0"
COUNT = 183
TREE_SHA256 = "17cd088d6bb1f36fa97716dfcff340a7b688224d797ac8c20860c013d78e97d5"
DIST = f"autocad_mcp_pro-{VERSION}.dist-info"
LICENSE = f"{DIST}/licenses/LICENSE"
METADATA = f"{DIST}/METADATA"
MODULES = {"config.py", "security.py", "server.py", "version.py"}
TEMPLATES = {"ansi_b_mech", "ansi_d_arch", "iso_a1_arch", "iso_a3_mech", "iso_a3_pid"}


def _selected(name: str) -> bool:
    if name in MODULES or name in (LICENSE, METADATA):
        return True
    if re.fullmatch(r"(?:backends|engineering|discovery)/(?:[a-zA-Z_]\w*/)*[a-zA-Z_]\w*\.py",
                    name, re.ASCII):
        return True
    if re.fullmatch(r"engineering/recipes/data/[a-z0-9_]+\.json", name):
        return True
    # The wheel's binary DWT files retain the publisher's user profile path.
    # The live engine supports building its own DWT cache from the DXF twins.
    template = re.fullmatch(r"templates/([a-z0-9_]+)\.dxf", name)
    return bool(template and template[1] in TEMPLATES)


def tree_digest(files: dict[str, bytes]) -> str:
    tree = hashlib.sha256()
    for name, body in sorted(files.items()):
        tree.update(name.encode("utf-8") + b"\0" + hashlib.sha256(body).digest())
    return tree.hexdigest()


def validate(files: dict[str, bytes]) -> None:
    """Also usable on an unpacked release without the original distribution."""
    if len(files) != COUNT or tree_digest(files) != TREE_SHA256:
        raise ValueError(f"{PACKAGE} {VERSION}: runtime contents differ from the audited release")


def collect() -> dict[str, bytes]:
    dist = importlib.metadata.distribution(PACKAGE)
    if dist.version != VERSION or dist.name != PACKAGE:
        raise ValueError(f"Expected {PACKAGE} {VERSION}")
    root = Path(sysconfig.get_path("purelib")).resolve(strict=True)
    if Path(dist.locate_file("")).resolve(strict=True) != root:
        raise ValueError("Use the interpreter containing the trusted wheel")
    files = {}
    seen = set()
    for entry in dist.files or []:
        name = entry.as_posix()
        if not _selected(name):
            continue
        path = root / name
        if path.resolve(strict=True) != path or not path.is_file():
            raise ValueError(f"Unexpected runtime path: {name}")
        if not entry.hash or entry.hash.mode != "sha256" or entry.size is None:
            raise ValueError(f"No SHA-256 and size in RECORD: {name}")
        if path.stat().st_size != entry.size or entry.size > 4 * 1024 * 1024:
            raise ValueError(f"Unexpected runtime file size: {name}")
        data = path.read_bytes()
        digest = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=").decode("ascii")
        if digest != entry.hash.value or len(data) != entry.size:
            raise ValueError(f"Runtime file differs from RECORD: {name}")
        key = "LICENSE" if name == LICENSE else name
        if key.casefold() in seen:
            raise ValueError(f"Duplicate runtime entry: {name}")
        seen.add(key.casefold())
        files[key] = data
    validate(files)
    return dict(sorted(files.items()))


def archive(files: dict[str, bytes] | None = None) -> bytes:
    """Return a ZIP with fixed order, timestamps, permissions and compression."""
    if files is None:
        files = collect()
    validate(files)
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as out:
        for name, data in sorted(files.items()):
            info = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            info.create_system = 3
            info.external_attr = (stat.S_IFREG | 0o644) << 16
            out.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    result = buf.getvalue()
    with zipfile.ZipFile(io.BytesIO(result)) as check:
        if check.namelist() != sorted(files) or any(check.read(k) != v for k, v in files.items()):
            raise ValueError("ZIP round-trip failed")
    return result


ZIP_SHA256 = "3b24e7e6dd54fc0b8a09b0fd5cf40a3aae84597fa9a23ad7a7e55cc4b5390cc9"


def audit_archive(raw: bytes) -> dict[str, bytes]:
    if hashlib.sha256(raw).hexdigest() != ZIP_SHA256:
        raise ValueError("Unexpected CAD runtime archive")
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        files = {name: z.read(name) for name in z.namelist()}
    validate(files)
    return files


def release_files(read):
    files = {"adapters/cad/"+name: read("adapters/cad/"+name) for name in (
        "LICENSE", "requirements.txt", "setup.ps1", "runtime.zip", "host.py", "live.py", "corners.py", "nanocad.py", "private_job.py")}
    contents = audit_archive(files["adapters/cad/runtime.zip"])
    if files["adapters/cad/LICENSE"] != contents["LICENSE"]:
        raise ValueError("AutoCAD MCP Pro license mismatch")
    if ZIP_SHA256.encode() not in files["adapters/cad/host.py"]:
        raise ValueError("CAD host version mismatch")
    files["docs/CAD.md"] = read("docs/CAD.md")
    return files


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, help="New or empty runtime directory")
    parser.add_argument("--zip", type=Path, help="New ZIP file")
    args = parser.parse_args()
    if not (args.out or args.zip):
        parser.error("Choose --out or --zip, or both")
    if args.out and args.out.exists() and (not args.out.is_dir() or any(args.out.iterdir())):
        parser.error("--out must be a new or empty directory")
    if args.zip and args.zip.exists():
        parser.error("--zip must be a new file")
    files = collect()
    print(PACKAGE, VERSION, len(files), "files, tree SHA-256", TREE_SHA256)
    if args.out:
        args.out.mkdir(parents=True, exist_ok=True)
        for name, data in files.items():
            dest = args.out / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            with dest.open("xb") as stream:
                stream.write(data)
        validate({name: (args.out / name).read_bytes() for name in files})
    if args.zip:
        result = archive(files)
        args.zip.parent.mkdir(parents=True, exist_ok=True)
        with args.zip.open("xb") as stream:
            stream.write(result)
        if args.zip.read_bytes() != result:
            raise ValueError("ZIP differs after writing")
        print("ZIP bytes", len(result), "SHA-256", hashlib.sha256(result).hexdigest())


if __name__ == "__main__":
    main()
