"""Package the reviewed Git working tree without its history or local data."""
from argparse import ArgumentParser
import hashlib
from pathlib import Path, PurePosixPath
import subprocess
import tomllib
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[1]
SKIP = {".git", ".env", ".venv", "bin", "node_modules", "__pycache__", "obj",
        "target", "workspace", "workspace-en", "run", "work", "outputs", ".playwright-mcp"}
SKIP_EXT = {".key", ".pfx", ".p12", ".pem", ".log", ".dll", ".exe", ".pyc", ".pdb", ".bak"}


def reviewed_files(extra):
    def git(*args):
        return subprocess.check_output(["git", "-C", str(ROOT), *args])
    if Path(git("rev-parse", "--show-toplevel").decode().strip()).resolve() != ROOT:
        raise ValueError("Run from the original project checkout")
    names = set(git("ls-files", "--cached", "-z").decode().strip("\0").split("\0"))
    if extra:
        for line in extra.read_text(encoding="utf-8-sig").splitlines():
            if line and not line.startswith("#"):
                names.add(line)
    seen = set()
    for name in sorted(names):
        path = PurePosixPath(name)
        key = name.casefold()
        if (not name or "\\" in name or ":" in name or path.is_absolute()
                or name != path.as_posix() or ".." in path.parts or key in seen
                or any(c in name for c in "\r\n\t") or key == "sha256sums"
                or any(k.lower() in SKIP or k.lower().startswith(".env.") for k in path.parts)
                or path.suffix.lower() in SKIP_EXT):
            raise ValueError(f"Unexpected source entry: {name!r}")
        file = ROOT/path
        if not file.is_file() or file.resolve(strict=True) != file:
            raise ValueError(f"Missing, reparse or symlinked path: {name}")
        seen.add(key)
        yield name, file


def package(out, extra=None):
    version = tomllib.loads((ROOT/"Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
    root = f"CADBereit-Source-{version}"
    files = {name: p.read_bytes() for name, p in reviewed_files(extra)}
    must = {"Cargo.lock", "crates/app/src/main.rs", "studio/server.mjs", "docs/STUDIO.md",
            "crates/app/src/revision.rs", "crates/engine/src/selection/append.rs",
            "crates/engine/src/selection/dimensions.rs", "docs/REVISIONS.md",
            "studio/Flange-A.dxf", "examples/revision.json", "studio/revise.mjs",
            "studio/inplace.mjs", "studio/edits.mjs", "studio/additions.mjs",
            "studio/handles.mjs", "studio/pattern.mjs", "tests/revise_mcp.py",
            "tools/notices.sha256", "tools/package_windows.py", "tools/package_source.py",
            "crates/app/src/dwg_tools.rs", "examples/wall-plan.ap", "studio/dwg-review.mjs",
            "studio/dwg-flatten.mjs", "studio/dwg-networks.mjs", "studio/dwg-building.mjs",
            "studio/dwg-proof.mjs", "studio/dwg-sheets.mjs", "studio/dwg-understand.mjs",
            "crates/app/src/cad-discovery.json", "crates/app/src/trace.rs", "crates/app/src/tgv.rs",
            "crates/engine/src/selection/trace.rs", "tests/trace_mcp.py",
            "tests/dwg-building.mjs", "tests/dwg-review.mjs", "tests/tgv_geometry.py", "tests/tgv_mcp.py"}
    must.update("crates/engine/src/tgv/" + name + ".rs" for name in
                "building diagram heat input intake mod ventilation".split())
    must.update("tools/cadbereit_tgv/" + name + ".py" for name in
                "__init__ contract dimensioning district floor heating labels readback routing ventilation wetcore".split())
    if must - files.keys():
        raise ValueError(f"Missing project files: {sorted(must - files.keys())}")
    files["SHA256SUMS"] = "".join(
        f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name, data in files.items()
    ).encode()
    with ZipFile(out, "x", ZIP_DEFLATED) as archive:
        for name, data in sorted(files.items()):
            entry = ZipInfo(f"{root}/{name}")
            entry.compress_type = ZIP_DEFLATED
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, data)
    print(f"{out.name}: {len(files)} files")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--include-list", type=Path, help="Reviewed extra project paths, one per line")
    args = parser.parse_args()
    package(args.out, args.include_list)
