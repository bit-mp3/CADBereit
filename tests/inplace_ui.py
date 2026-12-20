"""Responsive browser test of model additions and round trips to both file formats."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
from playwright.sync_api import sync_playwright,expect
from external_ui import create,inspect,verify_added,verify_dimensions


def run(browser,root,url,exe,shots,source=None,core=None):
    errors=[]
    page=browser.new_page(viewport={"width":1440,"height":920},locale="ru-RU",accept_downloads=True)
    page.on("pageerror",lambda e: errors.append(str(e)))
    page.on("console",lambda m: errors.append(m.text) if m.type=="error" else None)
    page.set_default_timeout(12000)
    l=page.locator
    dwg=source is not None
    original=source or Path(__file__).resolve().parents[1]/"studio/Flange-A.dxf"
    digest=lambda file:hashlib.sha256(file.read_bytes()).hexdigest()
    before=digest(original)
    if dwg: prior=inspect(core,root,source)

    def layout():
        missing=page.evaluate("""()=>[...document.querySelectorAll('button,input,textarea,select')].filter(e=>
          e.getClientRects().length&&!e.innerText?.trim()&&!e.getAttribute("aria-label")&&!e.labels?.length).map(e=>e.id)""")
        assert not missing,missing
        over=page.evaluate("""()=>[...document.querySelectorAll('#drawBar, #drawBar button, #drawBar input, #drawBar select, .tools')].filter(e=>{
            const b=e.getBoundingClientRect();return b.width && (b.left<0||b.right>innerWidth||b.bottom>innerHeight)
        }).map(e=>e.id||e.className)""")
        assert not over,over
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")

    def snapshot(name):
        if not shots:return
        shots.mkdir(parents=True,exist_ok=True)
        page.wait_for_function("() => document.querySelector('#toast').hidden")
        layout()
        page.screenshot(path=shots/(name+".png"))

    def pick(kind):
        l('[data-here="'+kind+'"]').click()

    def points(*items):
        for v in items:
            l("#herePoint").fill(v)
            l("#herePoint").press("Enter")

    def download(button,name):
        l("#export").click()
        with page.expect_download(timeout=160000) as job:
            l(button).click()
            if button=="#nativeSave":
                l("#nativeConfirm").click()
                page.wait_for_function("""()=>!document.querySelector('#nativeBox').open||
                    document.querySelector('#nativeProgress').classList.contains('bad')""",timeout=160000)
                if l("#nativeBox").is_visible():raise RuntimeError(l("#nativeProgress").inner_text())
        result=root/name
        job.value.save_as(result)
        return result

    try:
        page.goto(url)
        expect(l("#filename")).to_have_text("Flange-A.dxf")
        if dwg:
            l("#source").set_input_files(source)
            expect(l("#filename")).to_have_text(source.name)
        l("#addHere").click()
        expect(l("#drawBar")).to_be_visible()
        layout()
        l("#hereLayer").select_option("QA-B" if dwg else "Contour")
        points("5,24","@0,90")
        l("#hereExit").click()
        expect(l("#vertexPick")).to_be_visible()
        l("#vertexPick").select_option("1")
        expect(l("#vertexY")).to_have_value("114")
        l("#vertexY").fill("116");l("#vertexY").press("Enter")
        l("#undo").click()
        expect(l("#vertexY")).to_have_value("114")
        l("#redo").click()
        expect(l("#vertexY")).to_have_value("116")
        page.keyboard.press("l")
        pick("circle");points("125,65","8")
        pick("arc");points("164,65","@8<315","164,65")
        # A zero final radius is rejected without consuming the two points.
        expect(l("#toast")).to_have_class("error")
        points("160.619054,72.250462")
        pick("polyline");points("90,110","210,110","210,142")
        l("#hereBack").click();points("210,133","90,133")
        l("#hereClosed").click()
        pick("text")
        l("#hereText").fill('CHECK "B"' if dwg else "Контроль 03")
        l("#hereHeight").fill("5");l("#hereAngle").fill("0")
        points("120,116")
        pick("dimX")
        expect(l("#hereDimHeight")).to_have_value("" if dwg else "6.5")
        if dwg:l("#hereDimHeight").fill("6,5")
        points("0,5","0,18")
        expect(l("#toast")).to_have_class("error")
        points("300,5","135,-35")
        page.keyboard.press("y")
        expect(l('[data-here="dimY"]')).to_have_attribute("aria-pressed","true")
        l("#hereDimHeight").fill("")
        points("300,5","300,190","365,85")
        if dwg:
            pick("insert")
            l("#hereBlock").select_option("QA-VALVE")
            l("#hereScale").fill("1,5");l("#hereAngle").fill("90")
            points("150,45")
            l("#hereExit").click()
            expect(l("#useBlock")).to_be_visible()
            l("#useBlock").click()
            expect(l("#hereBlock")).to_have_value("QA-VALVE")
            l("#hereExit").click()
            l("#objects").click()
            l("#search").fill("QA-VALVE")
            l("#list .row").first.click()
            l("#repeatModel").click()
            l("#repeat-n").fill("2")
            l("#repeat-dx").fill("45")
            l("#repeatApply").click()
            expect(l("#list .row")).to_have_count(3)
            l("#undo").click()
            expect(l("#list .row")).to_have_count(1)
            l("#redo").click()
            expect(l("#list .row")).to_have_count(3)
        else:
            for width in [320,390]:
                page.set_viewport_size({"width":width,"height":844})
                l("#fit").click();layout()
                pick("polyline");layout()
                pick("dimX");layout()
                pick("text");layout()
                if width==390:
                    page.mouse.move(7,7)
                    snapshot("phone")
            page.set_viewport_size({"width":1440,"height":920})
            l("#fit").click();pick("rect")
            points("20,20","@60,40")
            l("#hereExit").click()
            l("#undo").click()
            l("#redo").click()
            expect(l("#details")).to_contain_text("2400")
            # Keep only the measured example for independent read-back.
            l("#undo").click()
        l("#fit").click()
        patch=download("#revisionSave","new-"+("dwg" if dwg else "dxf")+".json")
        report=json.loads(patch.read_bytes())
        assert report["source_sha256"]==before and not report["committed"]
        ops=report["proposal"]["operations"]
        wanted=["line","circle","arc","polyline","text","dimension","dimension"]+(["insert"]*3 if dwg else [])
        assert [op["op"] for op in ops]==wanted,ops
        assert all("handle" not in op for op in ops)
        assert ops[0]["end"]==[5,116] and ops[3]["closed"]
        assert ops[5]["height"]==6.5 and "height" not in ops[6]
        if dwg:
            dst=download("#nativeSave","added.dwg")
            after=inspect(core,root,dst)
            assert all(after[h]==v for h,v in prior.items())
            added=[v for h,v in after.items() if h not in prior]
            inserts=sorted((v for v in added if v["kind"]=="INSERT"),key=lambda v:v[10][0][0])
            assert [v[10][0] for v in inserts]==[[150,45,0],[195,45,0],[240,45,0]]
            assert all(all(v[k]==inserts[0][k] for k in (2,8,41,42,43,50)) for v in inserts)
            verify_added([v for v in added if v["kind"] not in ("DIMENSION","INSERT")]+[inserts[0]])
            verify_dimensions(sorted((v for v in added if v["kind"]=="DIMENSION"), key=lambda v:v[13][0][0]))
        else:
            dst=download("#save","added.dxf")
            (root/original.name).write_bytes(original.read_bytes())
            cmd=[exe,"revise",original.name,"--patch",patch.name,"--out","cli.dxf"]
            p=subprocess.run(cmd,cwd=root,capture_output=True,timeout=60)
            assert not p.returncode,p.stderr[:390]
            assert dst.read_bytes()==(root/"cli.dxf").read_bytes()
            info=json.loads(subprocess.check_output([exe,"scene","added.dxf","--against",original.name],cwd=root))
            assert info["comparison"]["entities"]["added"]==7
            assert info["comparison"]["definitions"]["added"]==2
            ids=json.loads(p.stdout)["verified"]["created"]
            assert sorted(e["measurement"] for e in info["entities"] if e["type"]=="DIMENSION" and e["handle"] in ids)==[185,300]
            if core:
                # Import the actual DXF download into AutoCAD as a separate
                # check of table records, group codes and cached geometry.
                data=inspect(core,root,dst)
                dims=[data[h] for h in ids[-2:]]
                assert [e[42][0] for e in dims]==[300,185]
                assert all(e["kind"]=="DIMENSION" and e[2][0].startswith("*D") for e in dims)
            l("#source").set_input_files(dst)
            expect(l("#filename")).to_have_text("added.dxf")
            l("#objects").click();l("#search").fill("Контроль 03")
            expect(l("#list .row")).to_have_count(1)
        assert digest(original)==before and digest(dst)!=before
        assert not errors,errors[:3]
        print(("DWG" if dwg else "DXF")+": in-place tools, new item correction, history, layer, guarded JSON, export and read-back OK",flush=True)
    finally:page.close()


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("url")
    parser.add_argument("exe",type=Path)
    parser.add_argument("--core",type=Path)
    parser.add_argument("--shots",type=Path)
    opt=parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="cb-here-") as directory,sync_playwright() as pw:
        browser=pw.chromium.launch(channel="msedge",headless=True)
        try:
            root=Path(directory)
            run(browser,root,opt.url,opt.exe.resolve(),opt.shots,core=opt.core)
            if opt.core:
                core=opt.core.resolve(strict=True)
                assert core.name.lower()=="accoreconsole.exe"
                run(browser,root,opt.url,opt.exe.resolve(),opt.shots,create(core,root),core)
        finally:browser.close()


if __name__=="__main__":
    main()
