"""Check both languages using only Python 3.11+ and the local CADBereit binary."""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile

from agents import profiles, session


def check(exe, base):
    def cli(*args, lang="ru", ok=True, cwd=base):
        process = subprocess.run([exe, *args], cwd=cwd, env={**os.environ, "CADBEREIT_LANG": lang},
                                 stdin=subprocess.DEVNULL, capture_output=True, timeout=90)
        assert (process.returncode == 0) == ok, (process.stdout[:200], process.stderr[:200])
        return (process.stdout if ok else process.stderr).decode("utf8")

    assert "Чертежи" in cli("--help")
    assert "Draft" in cli("--lang", "en", "--help")
    assert "Draft" in cli("--help", lang="en-US")
    assert "Чертежи" in cli("--help", "--lang", "ru", lang="en")
    assert "Self-test passed" in cli("doctor", "--brief", "--lang", "en")
    for args in (("--lang",), ("--lang", "xx"), ("--lang", "en", "--lang", "ru")):
        assert json.loads(cli(*args, ok=False))["error"]["code"] == "LANGUAGE"
    for language, sample in (("ru", "Кабинет"), ("en", "Office")):
        ws = base / language
        result = json.loads(cli("--lang", language, "setup", "--workspace", ws))
        assert result["status"] == "created"
        assert json.loads(cli("setup", "--workspace", ws, lang=language))["status"] == "unchanged"
        configurations = list(profiles(ws))
        assert len(configurations) == 10
        for client, cfg in configurations:
            assert cfg.get("env", {}).get("CADBEREIT_LANG","ru") == language, client
        with session(configurations[0][1], base) as call:
            assert sample in call("inspect",topic="sample")["code"]
            guide = call("inspect",topic="guide")["help"]
            assert guide == (ws/".agents/skills"/exe.stem/"SKILL.md").read_text("utf8")
            assert "CADBereit" in guide
        if language == "en":
            cli("eval", "examples/room-en.ap", "--style", "styles/en-arch.json", "--out", "room.aproj", cwd=ws,lang=language)
            cli("issue", "room.aproj", "--dir", "issue/en", cwd=ws, lang="ru")
            assert (ws/"issue/en/sheets.pdf").read_bytes().startswith(b"%PDF-")
            assert b"Office" in (ws/"issue/en/model.dxf").read_bytes()
            assert json.loads(cli("inspect", "room.aproj", "--id", "room1", "--query", "area", cwd=ws))["area"] == 24
            assert json.loads((ws/"room.aproj").read_bytes())["style"]["language"] == "en"
    print("RU/EN CLI, profiles, MCP, language precedence, English drawing and saved style OK")


if __name__ == "__main__":
    os.environ.pop("CADBEREIT_LANG",None)
    with tempfile.TemporaryDirectory() as temp:
        check(Path(sys.argv[1]).resolve(strict=True), Path(temp).resolve())
