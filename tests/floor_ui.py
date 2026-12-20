"""Independent, local Studio floor editor test. All inputs are generated."""
import argparse
import csv
import hashlib
import io
import json
from pathlib import Path
from urllib.parse import urlparse
import zipfile
from playwright.sync_api import expect, sync_playwright


def exercise(page, url, work, dwg):
    errors=[]
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("console", lambda m: errors.append(m.text) if m.type in ("error","warning") else None)
    page.set_default_timeout(12000)
    l=page.locator

    def idle():
        expect(l("#busy")).to_be_hidden(timeout=40000)
        expect(l('#floorDialog[aria-busy="true"]')).to_have_count(0,timeout=50000)
        page.evaluate("()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")

    def click(selector):
        l(selector).click()
        idle()

    def save(name):
        idle()
        page.mouse.move(1,1)
        page.screenshot(path=work/(name+".png"), animations="disabled")
        assert page.evaluate("""() => [...document.querySelectorAll('dialog[open],.floor-panel,#floorProps')]
            .every(e=>!e.clientWidth||e.scrollWidth<=e.clientWidth+1)""")
        assert page.evaluate("""() => [...document.querySelectorAll('#floorDialog button,#floorDialog input,#floorDialog select')].every(e=>
          !e.getClientRects().length||e.innerText?.trim()||e.getAttribute("aria-label")||e.labels?.length)""")

    def edit(key,value):
        e=l("#fl-"+key)
        e.fill(str(value))
        e.press("Enter")
        idle()

    def pick(value):
        l("#floorPick").select_option(value)
        idle()

    def export(ext,stem):
        click("#export")
        with page.expect_download(timeout=60000) as waiting:
            click("#save" if ext=="dxf" else '[data-format="'+ext+'"]')
        path=work/(stem+"."+ext)
        assert not path.exists()
        waiting.value.save_as(path)
        assert path.stat().st_size>100
        return path

    page.goto(url)
    expect(l("#filename")).to_have_text("Flange-A.dxf")
    click("#create")
    click("#drawFloor")
    expect(l("#floorReadout")).to_contain_text("64,64")
    save("floor")
    click('[data-pick="room:r10"]')
    expect(l("#fl-name")).to_have_value("Кабинет")
    l("#fl-name").fill("Зал")
    click('[data-pick="room:r110"]')
    expect(l("#floorPick")).to_have_value("room:r110")
    expect(l("#floorPreview")).to_contain_text("Зал")
    click('[data-pick="room:r10"]')
    l("#fl-number").fill("03")
    click('[data-pick="room:r110"]')
    expect(l("#floorPick")).to_have_value("room:r10")
    expect(l("#fl-number")).to_be_focused()
    expect(l("#floorError")).to_be_visible()
    page.keyboard.press("Escape")
    expect(l("#fl-number")).to_have_value("02")
    click("#floorSplitY")
    expect(l("#floorWarning")).to_contain_text("Нет прохода")
    expect(l("#floorPick")).to_have_value("wall:r10")
    edit("at",4000)
    click("#floorPlaceDoor")
    expect(l("#floorWarning")).to_be_hidden()
    expect(l("#floorPick")).to_have_value("hole:7")
    l("#fl-hinge").select_option("end")
    l("#fl-swing").select_option("in")
    edit("width",850)
    edit("at",50)
    expect(l("#fl-at")).to_have_attribute("aria-invalid","true")
    expect(l("#floorError")).to_be_visible()
    click("#floorApply")
    expect(l("#floorDialog")).to_be_visible()
    edit("at",1900)
    expect(l("#floorError")).to_be_hidden()
    expect(l("#fl-width")).to_have_value("850")
    expect(l("#fl-swing")).to_have_value("in")
    save("floor-door")
    pick("room:r101")
    edit("name","Архив № 1")
    pick("wall:r10")
    handle=l('[data-pick="wall:r10"] circle')
    geom=handle.bounding_box()
    if not geom: raise AssertionError("Wall has no drag handle")
    x,y=geom["x"]+geom["width"]/2,geom["y"]+geom["height"]/2
    page.mouse.move(x,y)
    page.mouse.down()
    page.mouse.move(x,y-23,steps=6)
    page.mouse.up()
    moved=int(l("#fl-at").input_value())
    assert moved>4000 and moved%50==0, moved
    click("#floorUndo")
    expect(l("#fl-at")).to_have_value("4000")
    click("#floorRedo")
    expect(l("#fl-at")).to_have_value(str(moved))
    click("#floorUndo")
    click("#floorApply")
    expect(l("#floorDialog")).to_be_hidden()
    assert 'name="Архив № 1"' in l("#script").input_value()
    click("#titleBox summary")
    l("#stamp-start").fill("07")
    l("#stamp-code").fill("F-29")
    click("#build")
    expect(l("#designer")).to_be_hidden()
    expect(l("#filename")).to_contain_text("floor.dxf")
    snap=export("aproj","plan")
    for ext in (["dxf","dwg","pdf"] if dwg else ["dxf","pdf"]):
        export(ext,"plan")
    archive=export("zip","plan")
    with zipfile.ZipFile(archive) as z:
        assert z.testzip() is None
        files=set(z.namelist())
        assert {"model.ap","model.aproj","model.dxf","sheets.pdf","report.json","manifest.json",
                "SHA256SUMS","sheets/01.png","sheets/02.png","sheets/03.png","tables/01.csv","tables/02.csv"}<=files
        if dwg:assert z.read("model.dwg").startswith(b"AC10")
        sums=z.read("SHA256SUMS").decode("ascii").splitlines()
        assert {line[66:] for line in sums}==files-{"SHA256SUMS"}
        for line in sums:assert hashlib.sha256(z.read(line[66:])).hexdigest()==line[:64]
        assert all(z.read("sheets/0"+str(i)+".png").startswith(b"\x89PNG") for i in [1,2,3])
        assert z.read("sheets.pdf").startswith(b"%PDF-")
        assert z.read("model.dxf")==(work/"plan.dxf").read_bytes()
        assert json.loads(z.read("model.aproj"))==json.loads(snap.read_bytes())
        meta=json.loads(z.read("manifest.json"))
        assert meta["summary"]["rooms"]==5 and meta["warnings"]==0
        assert [p["sheet"] for p in meta["sheets"]]==["floor01","floor02","floor03"]
        rooms=next(t["file"] for t in meta["tables"] if t["id"]=="room_list")
        values=list(csv.reader(io.StringIO(z.read(rooms).decode("utf-8-sig")),delimiter=";"))
        assert len(values)==6 and any(row[1]=="Архив № 1" for row in values)
    before=json.loads(snap.read_text(encoding="utf-8"))
    assert len(before["ids"])==49 and 'start="07"' in before["source"]
    l("#source").set_input_files(snap)
    idle()
    click("#details .link:first-of-type")
    expect(l("#script")).to_have_attribute("readonly","")
    click("#drawFloor")
    pick("room:r101")
    expect(l("#fl-name")).to_have_value("Архив № 1")
    pick("wall:r10")
    click("#floorMergeButton")
    expect(l("#floorReadout")).to_contain_text("64,64")
    click("#floorApply")
    click("#build")
    expect(l("#designer")).to_be_hidden()
    saved=json.loads(export("aproj","merged").read_text(encoding="utf-8"))
    with zipfile.ZipFile(export("zip","merged")) as z:
        assert json.loads(z.read("model.aproj"))==saved
        assert json.loads(z.read("manifest.json"))["revision"]==saved["rev"]
    assert saved["rev"]==before["rev"]+1 and len(saved["ids"])==44
    assert saved["style"]==before["style"] and saved["assets"]==before["assets"]
    assert 'code="F-29"' in saved["source"] and 'name="Архив № 1"' not in saved["source"]
    page.set_viewport_size({"width":390,"height":844})
    page.keyboard.press("Shift+N")
    expect(l("#floorDialog")).to_be_visible()
    pick("hole:0")
    save("floor-mobile")
    click("#floorBlank")
    expect(l("#floorReadout")).to_contain_text("66,96")
    pick("room:r")
    click("#floorSplitX")
    click("#floorPlaceDoor")
    pick("wall:south")
    click("#floorPlaceDoor")
    pick("wall:north")
    click("#floorPlaceWindow")
    expect(l("#floorWarning")).to_be_hidden()
    page.set_viewport_size({"width":320,"height":660})
    save("floor-narrow")
    click("#floorApply")
    click("#build")
    expect(l("#designer")).to_be_hidden()
    assert 'op_03 = window' in json.loads(export("aproj","small").read_text(encoding="utf-8"))["source"]
    page.goto(url.split("?")[0]+"?lang=en")
    expect(l("#filename")).to_have_text("Flange-A.dxf")
    page.set_viewport_size({"width":1260,"height":800})
    page.keyboard.press("Shift+N")
    pick("wall:r1")
    save("floor-en")
    expect(l("#floorHeading")).to_have_text("Floor plan")
    expect(l("#floorWarning")).to_be_hidden()
    click("#floorApply")
    click("#build")
    expect(l("#designer")).to_be_hidden()
    english=json.loads(export("aproj","english").read_text(encoding="utf-8"))
    assert english["style"]["language"]=="en" and 'name="Office"' in english["source"]
    assert not errors,errors[:5]
    print("Floor editor RU/EN, split, door, invalid move, drag, undo, merge, 3 sheets, ZIP, CSV, SHA256, DXF, APROJ, PDF, mobile and browser console OK. DWG:",dwg)


if __name__=="__main__":
    cmd=argparse.ArgumentParser(description=__doc__)
    cmd.add_argument("url")
    cmd.add_argument("out",type=Path)
    cmd.add_argument("--dwg",action="store_true")
    args=cmd.parse_args()
    assert urlparse(args.url).hostname=="127.0.0.1"
    args.out.mkdir(parents=True,exist_ok=False)
    with sync_playwright() as pw:
        browser=pw.chromium.launch(channel="msedge",headless=True)
        try:
            tab=browser.new_page(viewport={"width":1440,"height":920},locale="ru-RU",accept_downloads=True)
            exercise(tab,args.url,args.out,args.dwg)
        finally:
            browser.close()
