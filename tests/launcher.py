"""Portable Windows package test. Requires Playwright and installed Edge."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from urllib.request import urlopen
from playwright.sync_api import sync_playwright, expect


def verify_files(root):
    hashes = (root/"SHA256SUMS").read_text(encoding="utf-8").splitlines()
    for item in hashes:
        digest, name = item.split("  ", 1)
        path = (root/name).resolve(strict=True)
        assert path.is_relative_to(root)
        assert hashlib.sha256(path.read_bytes()).hexdigest() == digest, name
    print(len(hashes), "file hashes OK", flush=True)


def exercise(root, tmp):
    exe = root/"CADBereit.exe"
    env = dict(os.environ, NODE_OPTIONS="--not-a-real-node-option")
    for args in [["--check"], ["--en", "--check"]]:
        test = subprocess.run([exe, *args], cwd=tmp, capture_output=True, timeout=30, env=env)
        assert test.returncode == 0, (test.returncode, test.stdout[:200], test.stderr[:200])
    assert subprocess.run([exe, "--check", "--exe", "other.exe"], cwd=tmp,
                          capture_output=True, timeout=30, env=env).returncode == 2
    # Windows normalises ProgramFiles when it creates a process. Exercise
    # the missing backend branch with a copy that omits the .NET adapters.
    for path in ["CADBereit.exe", "assets/shared.json", "styles/en-arch.json", "bin/windows-x64/cadbereit.exe",
                 "bin/windows-x64/studio/node.exe", "bin/windows-x64/studio/LICENSE"]:
        (tmp/path).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(root/path, tmp/path)
    shutil.copytree(root/"studio", tmp/"studio")
    proc = subprocess.Popen([tmp/"CADBereit.exe", "--no-open", "--en"], cwd=tmp, env=env,
                            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, creationflags=subprocess.CREATE_NO_WINDOW)
    try:
        boot = proc.stdout.readline()
        address = re.search(rb"http://127\.0\.0\.1:\d+/\?lang=en", boot)
        assert address, boot[:200]
        url = address.group().decode()
        with urlopen(url.split("/?")[0]+"/api/capabilities", timeout=10) as response:
            assert json.load(response) == {"core": False, "session": True}
        with sync_playwright() as pw:
            browser = pw.chromium.launch(channel="msedge", headless=True)
            errors = []
            try:
                context = browser.new_context()
                def open_tab():
                    tab = context.new_page()
                    tab.on("pageerror", lambda e: errors.append(str(e)))
                    failed = []
                    tab.on("requestfailed", lambda r: failed.append((r.url, r.failure)))
                    try:
                        with tab.expect_response(lambda r:r.url.endswith("/api/session"),timeout=30000) as event:
                            tab.goto(url)
                    except Exception as exc:
                        raise AssertionError(("Studio startup", proc.poll(), errors[:2], failed[:4])) from exc
                    assert event.value.status == 200
                    expect(tab.locator("#filename")).to_have_text("Flange-A.dxf")
                    return tab
                first = open_tab()
                second = open_tab()
                first.close()
                with second.expect_response(lambda r:r.url.endswith("/api/session"),timeout=30000) as event:
                    second.reload()
                assert event.value.status == 200
                second.locator("#create").click()
                second.locator("#build").click()
                expect(second.locator("#filename")).to_contain_text("plate.dxf")
                second.locator("#export").click()
                with second.expect_download() as file:
                    second.locator("#save").click()
                assert file.value.suggested_filename.endswith(".dxf")
                second.locator("#export").click()
                with second.expect_download() as package:
                    second.locator('[data-format="zip"]').click()
                assert package.value.suggested_filename.endswith("-dxf.zip")
                expect(second.locator("#toast")).to_contain_text("DWG unavailable")
                second.locator("#export").click()
                with second.expect_response(lambda r:r.url.endswith("/api/build")) as failure:
                    second.locator('[data-format="dwg"]').click()
                assert failure.value.status == 422, failure.value.status
                assert failure.value.json()["error"] == "DWG_BACKEND_UNAVAILABLE"
                expect(second.locator("#toast")).to_contain_text(".NET")
                assert not errors,errors[:2]
                try:
                    proc.wait(timeout=14)
                except subprocess.TimeoutExpired:
                    pass
                else:
                    raise AssertionError("Server exited with the second tab still open")
                second.close()
            finally:
                browser.close()
        assert proc.wait(timeout=30) == 0
        print("Portable EXE, isolated Node, missing DWG adapter fallback, two Edge tabs, reload and last-tab exit OK")
    finally:
        if proc.poll() is None:
            # The server times out on its own if no browser ever connected.
            proc.wait(timeout=105)


if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    folder=parser.parse_args().folder.resolve(strict=True)
    verify_files(folder)
    with tempfile.TemporaryDirectory(prefix="studio-exe-") as work:
        exercise(folder, Path(work))
