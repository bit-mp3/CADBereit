"""Simulate operator input and preferences through the bundled FastMCP server.

Run python tests/cad_interaction.py in an environment with the CAD dependencies.
No live application, pywin32 calls, user input or registry settings are involved.
"""
import asyncio
from hashlib import sha256
import io
import logging
import os
from pathlib import Path
import runpy
import sys
import tempfile
from types import SimpleNamespace
from unittest.mock import AsyncMock, Mock, patch
from zipfile import ZipFile

from fastmcp import Client

from cad_inventory import require


ADAPTER = Path(__file__).resolve().parents[1] / "adapters" / "cad"


class SimulatedError(Exception):
    pass


def escape(reason):
    return SimulatedError(-2147352567, "Exception", (0, "Test", reason, None, 0, 0), None)


async def exercise(client, utility, display, missing):
    async def invoke(tool, **kw):
        response = await client.call_tool(tool, kw)
        data = response.structured_content
        require(data["backend"] == "com", f"{tool} did not reach the simulated backend")
        return data

    async def rejected(tool, message, **kw):
        response = await client.call_tool(tool, kw, raise_on_error=False)
        require(response.is_error and message in str(response.content),
                f"Expected refusal for {tool}: {str(response.content)[:200]}")

    # A 90 degree rotation around Z and a translated UCS origin (50, 80, 2).
    def translate(point, source, destination, displacement):
        require((source, destination, displacement) == (1, 0, False), "Expected UCS to WCS")
        require(point.kind == 0x2005 and point.value == [12, -7, 3], "Expected double array")
        x, y, z = point.value
        return 50 - y, 80 + x, 2 + z

    utility.TranslateCoordinates.side_effect = translate
    utility.GetEntity.return_value = (SimpleNamespace(Handle="2A"), (12, -7, 3))
    selected = await invoke("user_select", prompt="Укажите блок", mode="single")
    utility.GetEntity.assert_called_once_with("\nУкажите блок")
    require(selected["cancelled"] is False and selected["mode"] == "single"
            and selected["handles"] == ["2A"] and selected["picked"] == [57, 92],
            f"Wrong pick in world coordinates: {selected}")

    utility.GetPoint.return_value = (57, 92, 5)
    point = await invoke("user_pick_point", prompt="Точка")
    utility.GetPoint.assert_called_once_with(missing, "\nТочка")
    utility.TranslateCoordinates.assert_called_once()
    require(point["cancelled"] is False and [point[k] for k in "xyz"] == [57, 92, 5],
            "GetPoint already returns world coordinates")

    utility.GetEntity.side_effect = escape("Function cancelled")
    utility.GetPoint.side_effect = escape("User input is a keyword")
    selected = await invoke("user_select", prompt="Выберите")
    point = await invoke("user_pick_point", prompt="Точка")
    require(selected["cancelled"] and selected["handles"] == [] and "picked" not in selected
            and selected["reason"] == "Function cancelled", "Selection cancellation")
    require(point["cancelled"] and point["reason"] == "User input is a keyword"
            and "x" not in point, "Point cancellation")
    utility.TranslateCoordinates.assert_called_once()
    await rejected("user_select", "mode must be", prompt="Выбор", mode="unknown")
    require(utility.GetEntity.call_count == 2, "Invalid mode requested input")

    key = "Display.CursorSize"
    change = await invoke("system_preferences_set", key=key, value=65)
    require(change["changed"] and (change["old"], change["new"], display.CursorSize) == (8, 65, 65),
            "Preference did not round-trip through the mock")
    for bad in (0, 101):
        await rejected("system_preferences_set", "between 1 and 100", key=key, value=bad)
        require(display.CursorSize == 65, "Invalid preference value was applied")
    require((await invoke("system_preferences_get", keys=[key]))["values"] == {key: 65},
            "Preference readback after refusal failed")


async def run(folder):
    import server
    from backends import com_backend as com

    for module in (server, com):
        require(Path(module.__file__).resolve().is_relative_to(folder),
                "Expected the bundled runtime")

    class InMemoryBackend(com.ComBackend):
        async def _run(self, fn, *args, **kwargs):
            return fn(*args, **kwargs)

    utility = Mock(spec=["GetEntity", "GetPoint", "TranslateCoordinates"])
    display = SimpleNamespace(CursorSize=8)
    doc = SimpleNamespace(Utility=utility)
    app = SimpleNamespace(Preferences=SimpleNamespace(Display=display))
    constants = SimpleNamespace(Missing=object(), VT_ARRAY=0x2000, VT_R8=5)

    def variant(kind, value):
        return SimpleNamespace(kind=kind, value=value)

    # Replace the factory before the server lifespan starts. No executor runs.
    factory = AsyncMock(return_value=InMemoryBackend())
    with patch.object(server, "_make_backend", factory), patch.multiple(
        com, create=True, _acad_doc=lambda: doc, _acad_app=lambda: app,
        _COM_ERROR=(SimulatedError,), pythoncom=constants,
        win32com=SimpleNamespace(client=SimpleNamespace(VARIANT=variant)),
    ):
        async with Client(server.mcp) as client:
            await exercise(client, utility, display, constants.Missing)
        factory.assert_awaited_once()


def main():
    raw = (ADAPTER / "runtime.zip").read_bytes()
    require(sha256(raw).hexdigest() == runpy.run_path(str(ADAPTER / "host.py"))["DIGEST"],
            "Unexpected runtime checksum")
    with tempfile.TemporaryDirectory(prefix="cadbereit-interaction-") as tmp:
        folder = Path(tmp).resolve()
        with ZipFile(io.BytesIO(raw)) as archive:
            archive.extractall(folder)
        # Also prevent pywin32 imports, even on a workstation with AutoCAD installed.
        blocked = dict.fromkeys(("pythoncom", "pywintypes", "win32com", "win32com.client", "win32gui"))
        with patch.dict(sys.modules, blocked), patch.object(sys, "path", [str(folder), *sys.path]), \
                patch.dict(os.environ, AUTOCAD_MCP_BACKEND="ezdxf", DISCOVERY_MODE="off",
                           TOOL_PROFILE="full", TOOL_PACKS="all", ALLOWED_PATHS=str(folder),
                           DANGEROUS_COMMANDS_ENABLED="false", LOG_LEVEL="ERROR"):
            previous = logging.root.manager.disable
            try:
                # Expected invalid input otherwise triggers verbose tracebacks.
                logging.disable(logging.CRITICAL)
                asyncio.run(run(folder))
            finally:
                logging.disable(previous)
    print("Simulated FastMCP: user_select (UCS to WCS), user_pick_point, cancellations, "
          "system_preferences_set and range checks OK. No live COM.")


if __name__ == "__main__":
    main()
