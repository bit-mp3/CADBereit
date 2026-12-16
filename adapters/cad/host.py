"""Start the pinned CAD engine on private stdio. Invoked by cadbereit with -I."""
from hashlib import sha256
import io
import logging
import os
from pathlib import Path
import sys
import tempfile
import zipfile


DIGEST = "3b24e7e6dd54fc0b8a09b0fd5cf40a3aae84597fa9a23ad7a7e55cc4b5390cc9"


def main():
    if not sys.flags.isolated or len(sys.argv) != 4:
        raise SystemExit("Use cadbereit mcp --cad or --cad-full.")
    mode, backend, folder = sys.argv[1:]
    root = Path(folder).resolve(strict=True)
    if not root.is_dir() or "," in str(root) or str(root).strip() != str(root):
        raise SystemExit("Invalid CAD project folder")
    if mode not in ("search", "off") or backend not in ("com", "ezdxf"):
        raise SystemExit("Invalid CAD mode")
    raw = Path(__file__).with_name("runtime.zip").read_bytes()
    if sha256(raw).hexdigest() != DIGEST:
        raise SystemExit("Invalid CAD runtime checksum")
    os.environ.update(AUTOCAD_MCP_BACKEND=backend, DISCOVERY_MODE=mode, TOOL_PACKS="all",
                      TOOL_PROFILE="full", ENABLE_3D="true", ALLOWED_PATHS=str(root),
                      DANGEROUS_COMMANDS_ENABLED="false", ALLOW_REMOTE_HTTP="false",
                      LOG_LEVEL="ERROR", FASTMCP_LOG_LEVEL="ERROR", FASTMCP_SHOW_SERVER_BANNER="false")
    logging.disable(logging.INFO)
    sys.argv[:] = ["autocad-mcp"]
    with tempfile.TemporaryDirectory(prefix="cadbereit-cad-") as private:
        # The engine uses paths relative to its modules for recipes and templates.
        with zipfile.ZipFile(io.BytesIO(raw)) as z:
            z.extractall(private)
        # Optional per-installation, trusted Python packages (for XLSX export).
        extras = Path(__file__).resolve().parent / "extras"
        if extras.is_dir():
            sys.path.append(str(extras))
        sys.path.insert(0, private)
        import server
        if Path(server.__file__).resolve().parent != Path(private).resolve():
            raise SystemExit("Invalid CAD module origin")
        if backend == "com":
            sys.path.insert(1, str(Path(__file__).resolve().parent))
            import corners
            import live
            corners.install()
            live.install()
        os.chdir(root)
        try:
            server.main()
        finally:
            os.chdir(Path(__file__).resolve().parent)


if __name__ == "__main__":
    main()
