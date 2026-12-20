"""Verify non-destructive array previews and comparison against a saved revision."""
import argparse
import hashlib
import json
from pathlib import Path
import tempfile
from playwright.sync_api import sync_playwright,expect


def check(page,url,exe,root,shots,lang):
    import subprocess
    errors=[]
    page.on("pageerror",lambda e: errors.append(str(e)))
    page.on("console",lambda m: errors.append(m.text) if m.type=="error" else None)
    page.set_default_timeout(10000)
    l=page.locator

    def snapshot(name):
        if not shots or lang!="ru":return
        shots.mkdir(parents=True,exist_ok=True)
        page.wait_for_function("() => document.querySelector('#toast').hidden")
        page.mouse.move(7,7)
        page.screenshot(path=shots/(name+".png"))

    def verify():
        assert not page.evaluate("""() => [...document.querySelectorAll('#repeatBox :is(button,input,select,canvas)')].filter(e=>{
          const b=e.getBoundingClientRect();
          return b.width && (b.left<0||b.right>innerWidth||(!e.innerText?.trim()&&!e.labels?.length&&!e.getAttribute('aria-label')))
        }).map(e=>e.id)""")
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        assert page.evaluate("document.querySelector('#repeatBox').scrollWidth<=document.querySelector('#repeatBox').clientWidth")

    def download(button,name):
        l("#export").click()
        with page.expect_download() as job:l(button).click()
        path=root/name
        job.value.save_as(path)
        return path

    page.goto(url.rstrip("/")+"/?lang="+lang)
    expect(l("#filename")).to_have_text("Flange-A.dxf")
    l("#objects").click()
    l("#search").fill("circle")
    l("#list .row").filter(has=page.get_by_text("54",exact=True)).click()
    expect(l("#repeatModel")).to_be_visible()
    l("#repeatModel").click()
    expect(l("#repeatBox")).to_be_visible()
    l("#repeat-dx").fill("0")
    expect(l("#repeatApply")).to_be_disabled()
    l("#repeat-n").fill("256")
    l("#repeat-dx").fill("48")
    l("#repeat-dy").fill("12")
    expect(l("#repeatApply")).to_be_enabled()
    l("#repeat-n").fill("257")
    expect(l("#repeatApply")).to_be_disabled()
    l("#repeatKind").select_option("polarArray")
    l("#repeat-cx").fill("210")
    l("#repeat-cy").fill("130")
    l("#repeat-n").fill("8")
    expect(l("#repeatStatus")).to_have_class("bad")
    expect(l("#repeatApply")).to_be_disabled()
    expect(l("#repeatStatus")).to_contain_text("7")
    # These are already present in the sample. Choose a different pitch circle.
    l("#repeat-cx").fill("237")
    expect(l("#repeatStatus")).to_contain_text("7")
    expect(l("#repeatApply")).to_be_enabled()
    verify()
    snapshot("polar")
    for width in [320,390,780,1440]:
        page.set_viewport_size({"width":width,"height":844 if width<1000 else 940})
        verify()
        if width==390:snapshot("mobile")
    l("#repeatKind").select_option("rectArray")
    l("#repeat-dx").fill("160/4")
    l("#repeat-dy").fill("-25")
    l("#repeat-cols").fill("3")
    expect(l("#repeatStatus")).to_contain_text("5")
    verify()
    snapshot("rectangle")
    l("#repeatBox button[data-close]").first.click()
    assert not l("#filename").inner_text().startswith("*")
    page.keyboard.press("r")
    expect(l("#repeatBox")).to_be_visible()
    l("#repeat-n").fill("2")
    l("#repeat-dx").fill("420")
    l("#repeat-dy").fill("3.5")
    l("#repeatApply").click()
    expect(l("#repeatBox")).to_be_hidden()
    assert l("#filename").inner_text().startswith("*")
    page.keyboard.press("Control+z")
    expect(l("#filename")).to_have_text("Flange-A.dxf")
    page.keyboard.press("Control+y")
    first=download("#save","first.dxf")
    expect(l("#repeatModel")).to_be_visible()
    l("#repeatModel").click()
    l("#repeatKind").select_option("rectArray")
    l("#repeat-dx").fill("420")
    l("#repeat-dy").fill("0")
    l("#repeat-rows").fill("1")
    l("#repeat-cols").fill("2")
    l("#repeat-dx").fill("0")
    expect(l("#repeatApply")).to_be_disabled()
    l("#repeat-dx").fill("35")
    l("#repeatApply").click()
    patch=download("#revisionSave","pending.json")
    ops=json.loads(patch.read_bytes())["proposal"]["operations"]
    assert len(ops)==4 and all(v["op"]=="circle" for v in ops)
    assert abs(ops[1]["center"][0]-ops[0]["center"][0]-420)<1e-8
    assert abs(ops[2]["center"][0]-ops[0]["center"][0]-35)<1e-8
    assert abs(ops[1]["center"][1]-ops[0]["center"][1]-3.5)<1e-8
    assert len({v["layer"] for v in ops})==1
    # Exporting a second proposal must never silently select the first
    # DXF as the base. Verify the exact bytes with an independent CLI call.
    original=Path(__file__).resolve().parents[1]/"studio/Flange-A.dxf"
    (root/original.name).write_bytes(original.read_bytes())
    subprocess.run([exe,"revise",original.name,"--patch",patch.name,"--out","current.dxf"],cwd=root,check=True,capture_output=True)
    l("#compare").click()
    expect(l("#compareNote")).to_contain_text("Flange-A-rev.dxf")
    l("#compareDemo").click()
    expect(l("#filename")).to_contain_text("Flange-B")
    data=json.loads(download("#report","delta.json").read_bytes())
    assert data["before_sha256"]==hashlib.sha256((root/"current.dxf").read_bytes()).hexdigest()
    assert data["before_sha256"]!=hashlib.sha256(first.read_bytes()).hexdigest()
    assert not errors,errors[:3]
    print(lang,"array preview, narrow viewports, grouped undo/redo and SHA-256 comparison of latest proposal OK",flush=True)


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("url")
    parser.add_argument("exe",type=Path)
    parser.add_argument("--shots",type=Path)
    opt=parser.parse_args()
    with sync_playwright() as pw:
        browser=pw.chromium.launch(channel="msedge",headless=True)
        try:
            for lang in ("ru","en"):
                with tempfile.TemporaryDirectory(prefix="cb-pattern-") as directory:
                    page=browser.new_page(viewport={"width":1440,"height":940},accept_downloads=True)
                    try:check(page,opt.url,opt.exe.resolve(),Path(directory),opt.shots,lang)
                    finally:page.close()
        finally:browser.close()


if __name__=="__main__":main()
