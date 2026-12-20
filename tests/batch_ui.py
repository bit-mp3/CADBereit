"""Window/crossing selection and reusable blocks through real Studio controls."""
import argparse
import json
from pathlib import Path
from urllib.parse import urlparse
from playwright.sync_api import expect, sync_playwright


def exercise(page, url, work, dwg):
    errors=[]
    page.on("pageerror", lambda e:errors.append(str(e)))
    page.on("console", lambda m:errors.append(m.text) if m.type in ("error","warning") else None)
    page.set_default_timeout(12000)
    l=page.locator

    def idle():
        expect(l("#busy")).to_be_hidden(timeout=40000)
        expect(l('#draft[aria-busy="true"]')).to_have_count(0,timeout=50000)
        page.evaluate("()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")

    def click(selector):
        l(selector).click()
        idle()

    def save(name):
        idle()
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        assert l("#draft").evaluate("e=> e.scrollWidth <= e.clientWidth+1")
        missing=page.evaluate("""() => [...document.querySelectorAll('button,input,textarea,select')].filter(e=>
          e.getClientRects().length&&!e.innerText?.trim()&&!e.getAttribute("aria-label")&&!e.labels?.length).map(e=>e.id)""")
        assert not missing,missing
        page.screenshot(path=work/(name+".png"),animations="disabled")

    def points(*coords):
        for value in coords:
            l("#sketchPoint").fill(value)
            l("#sketchPoint").press("Enter")
        idle()

    def window(x0,y0,x1,y1,save_frame=False):
        # The fitted plate occupies X=0..150 and Y=0..80 in our new sketch.
        click("#sketchFit")
        box=l("#drawing").bounding_box()
        w,h=box["width"],box["height"]
        zoom=min((w-82)/150,(h-150)/80)*.94
        def pos(x,y):
            return box["x"]+w/2+(x-75)*zoom,box["y"]+h/2+12+(40-y)*zoom
        page.mouse.move(*pos(x0,y0))
        page.mouse.down()
        page.mouse.move(*pos(x1,y1),steps=8)
        if save_frame:save("crossing")
        page.mouse.up()
        idle()

    def download(fmt):
        click("#export")
        with page.expect_download(timeout=60000) as waiting:
            click("#save" if fmt=="dxf" else 'button[data-format="'+fmt+'"]')
        path=work/("assembly."+fmt)
        waiting.value.save_as(path)
        assert path.stat().st_size>100
        return path

    page.goto(url)
    expect(l("#filename")).to_have_text("Flange-A.dxf")
    page.keyboard.press("n")
    expect(l("#draft")).to_be_visible()
    l("#sketchName").fill("Планка")
    click('[data-draw="rect"]')
    points("0,0","150,80")
    click('[data-draw="circle"]')
    points("30,40","13","120,40","13")
    click('[data-draw="select"]')
    window(27,52,124,28)
    expect(l("#sketchObjects")).to_have_value("-1")
    window(124,52,27,28,True)
    expect(l("#draftStatus")).to_have_text("Выбрано 2")
    click("#sketchAdd")
    window(6,70,65,10)
    expect(l("#draftStatus")).to_have_text("Выбрано 2")
    click("#sketchAdd")
    page.keyboard.down("Shift")
    window(6,70,65,10)
    page.keyboard.up("Shift")
    expect(l("#sketchObjects")).to_have_value("2")
    window(6,70,144,10)
    expect(l("#draftStatus")).to_have_text("Выбрано 2")
    click("#sketchMove")
    points("0,0","@0,3")
    expect(l("#draftStatus")).to_have_text("Выбрано 2")
    click("#sketchUndo")
    click("#sketchAll")
    click("#sketchCopy")
    points("0,0","@0,100")
    expect(l("#sketchCount")).to_contain_text("6 ")
    expect(l("#draftStatus")).to_have_text("Выбрано 3")
    click("#sketchRemove")
    expect(l("#sketchCount")).to_contain_text("3 ")
    click("#sketchUndo")
    expect(l("#sketchCount")).to_contain_text("6 ")
    click("#sketchUndo")
    expect(l("#sketchCount")).to_contain_text("3 ")
    l("#drawing").focus()
    page.keyboard.press("Control+a")
    page.keyboard.press("k")
    l("#sketchBlockName").fill("Bad / name")
    points("75,40")
    expect(l("#draftStatus")).to_have_class("bad")
    expect(l("#sketchCount")).to_contain_text("3 ")
    l("#sketchBlockName").fill("Планка_1")
    points("75,40")
    expect(l("#sketchCount")).to_contain_text("1 ")
    click("#sketchExplode")
    expect(l("#sketchCount")).to_contain_text("3 ")
    click("#sketchUndo")
    click('[data-draw="symbol"]')
    click("#symbolDraft")
    expect(l(".symbol-card")).to_have_count(1)
    expect(l(".symbol-card strong")).to_have_text("Планка_1")
    save("local-blocks")
    click("#useSymbol")
    l("#symbolAngle").fill("90")
    points("210,40")
    click('[data-draw="select"]')
    click("#sketchFit")
    click("#sketchAll")
    expect(l("#sketchCount")).to_contain_text("2 ")
    save("assembly")
    page.set_viewport_size({"width":390,"height":844})
    save("assembly-mobile")
    page.set_viewport_size({"width":320,"height":660})
    save("assembly-narrow")
    page.set_viewport_size({"width":1440,"height":920})
    click("#sketchUse")
    code=l("#script").input_value().strip()
    assert code.count("block(")==1 and code.count("place(")==2
    assert "part1_Планка_1" in code and "at=(210,40),rotation=90" in code
    assert "circle((-45,0),13)" in code and "circle((45,0),13)" in code
    click("#build")
    expect(l("#filename")).to_contain_text("sketch.dxf")
    project=download("aproj")
    assert json.loads(project.read_bytes())["source"].strip()==code
    download("dxf")
    if dwg:assert download("dwg").read_bytes().startswith(b"AC10")
    assert download("pdf").read_bytes().startswith(b"%PDF-")
    l("#source").set_input_files(project)
    idle()
    click("#details .link:first-of-type")
    click("#drawSketch")
    expect(l("#sketchCount")).to_contain_text("2 ")
    click('[data-draw="symbol"]')
    click("#symbolDraft")
    expect(l(".symbol-card strong")).to_have_text("Планка_1")
    page.keyboard.press("Escape")
    click("#sketchAll")
    click("#sketchExplode")
    expect(l("#sketchCount")).to_contain_text("6 ")
    click("#sketchUndo")
    click("#sketchExit")
    click("#designer [data-close]")
    assert not errors,errors[:3]
    print("Window, crossing, union, Shift, move/copy/delete, block, rotation, APROJ and undo OK. DWG:",dwg)


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("url")
    parser.add_argument("work",type=Path)
    parser.add_argument("--dwg",action="store_true")
    args=parser.parse_args()
    assert urlparse(args.url).hostname=="127.0.0.1"
    args.work.mkdir(parents=True,exist_ok=False)
    with sync_playwright() as pw:
        browser=pw.chromium.launch(channel="msedge",headless=True)
        try:
            tab=browser.new_page(viewport={"width":1440,"height":920},locale="ru-RU",accept_downloads=True)
            exercise(tab,args.url,args.work,args.dwg)
        finally:
            browser.close()
