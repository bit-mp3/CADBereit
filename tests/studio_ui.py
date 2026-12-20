"""Headless Edge smoke tests against a local Studio server. No user files."""
from argparse import ArgumentParser
import hashlib
import json
from pathlib import Path
import tempfile
from urllib.parse import urlparse

from playwright.sync_api import sync_playwright, expect


def exercise(page, url, work, shots, dwg, core):
    errors=[]
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("console", lambda m: errors.append(m.text) if m.type in ("error", "warning") else None)
    page.set_default_timeout(12000)
    l=page.locator

    def idle():
        expect(l("#busy")).to_be_hidden(timeout=50000)
        expect(l('#draft[aria-busy="true"]')).to_have_count(0,timeout=60000)
        page.evaluate("()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")

    def snapshot(name):
        idle()
        if shots:
            page.mouse.move(1,1)
            page.screenshot(path=shots/(name+".png"),animations="disabled")
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        missing=page.evaluate("""() => [...document.querySelectorAll('button,input,textarea,select')].filter(e=>
          e.getClientRects().length&&!e.innerText?.trim()&&!e.getAttribute("aria-label")&&!e.labels?.length).map(e=>e.id)""")
        assert not missing,missing

    def click(css):
        l(css).click()
        idle()

    def download(css):
        click("#export")
        with page.expect_download(timeout=60000) as waiting:
            click(css)
        download=waiting.value
        path=work/download.suggested_filename
        download.save_as(path)
        assert path.stat().st_size>1
        return path

    def choose(path):
        l("#source").set_input_files(path)
        idle()

    def native_copy(button, name):
        if button=="#nativeSave":click("#export")
        click(button)
        expect(l("#nativeBox")).to_be_visible()
        if button=="#nativeSave":snapshot("native")
        click("#nativeCancel")
        expect(l("#nativeBox")).to_be_hidden()
        if button=="#nativeSave":click("#export")
        click(button)
        with page.expect_download(timeout=240000) as download_info:
            click("#nativeConfirm")
            page.wait_for_function("""()=>!document.querySelector('#nativeBox').open||
                document.querySelector('#nativeProgress').classList.contains('bad')""",timeout=240000)
            assert not l("#nativeBox").is_visible(),l("#nativeProgress").inner_text()
        path=work/name
        download_info.value.save_as(path)
        assert path.read_bytes().startswith(b"AC10")
        return path

    page.goto(url)
    expect(l("#filename")).to_have_text("Flange-A.dxf")
    idle()
    # Use real DOMMatrix/Path2D transforms, including rotated block axes,
    # viewports, circular bulges and arc centres outside the visible curve.
    page.evaluate("""async()=>{
      const {prepare,Viewer}=await import("/canvas.mjs");
      const entity=(shape,layer="A",layout="Model")=>({shape,layer,layout,type:"TEST"});
      const block={name:"PART",base:[1,0],items:[entity(["C",[1,0],5],"0")]};
      const items=[entity(["I","PART",[20,25],2,2,37]),entity(["L",[5,33],[50,33]],"B")];
      function pick(entities,p,hidden=[],layout="Model"){
        const scene=prepare({entities,blocks:[block],layers:[]} ,layout);
        const v=Object.assign(Object.create(Viewer.prototype),{
          zoom:10,scene,hidden:new Set(hidden),mode:"current"
        });
        return v.pick(p,true);
      }
      const match=(pt,x,y)=>{
        if(!pt||Math.hypot(pt[0]-x,pt[1]-y)>1e-8)throw Error(JSON.stringify({pt,x,y}));
      }
      match(pick(items,[26.1,33.1]),26,33);
      match(pick(items,[30,25.1]),30,25);
      if(pick(items,[26.1,33.1],["B"]))throw Error("Hidden layer snap");
      const vp=entity(["W",[50,40],80,60,[20,25],2,[0,0],0,[]],"0","Page");
      match(pick([...items,vp],[62.1,56.2],[],"Page"),62,56);
      const arc=entity(["A",[66,45],10,55,80]);
      match(pick([arc],[66.1,45]),66,45);
      const bow=entity(["V",[[0,0,1],[10,0,0]],false]);
      match(pick([bow,entity(["L",[-10,-4],[20,-4]])],[2.1,-4]),2,-4);
    }""")
    assert page.evaluate("document.documentElement.lang")=="ru"
    snapshot("studio")
    click("#copySketch")
    expect(l("#reuseStats")).to_contain_text("87 / 87")
    expect(l("#reuseTypes")).to_have_text("")
    snapshot("reuse")
    l("#reuseUnits").select_option("0")
    expect(l("#reuseOpen")).to_be_disabled()
    l("#reuseUnits").select_option("4")
    click("#reuseOpen")
    expect(l("#draft")).to_be_visible(timeout=30000)
    expect(l("#sketchCount")).to_contain_text("113 ")
    snapshot("imported")
    click("#sketchUse")
    click("#build")
    expect(l("#filename")).to_have_text("* detail.dxf")
    derived=download('button[data-format="aproj"]')
    copied_source=json.loads(derived.read_bytes())["source"]
    assert copied_source.count("place(")==4 and copied_source.count("measure(")==7
    assert copied_source.count("note(")==4 and "Ø88" in copied_source
    click("#help")
    click("#restore")
    expect(l("#filename")).to_have_text("Flange-A.dxf")
    click("#create")
    click("#drawSketch")
    click('[data-draw="symbol"]')
    expect(l(".symbol-card")).to_have_count(13)
    snapshot("library")
    l("#symbolFilter").fill("Трап")
    click("#useSymbol")
    l("#sketchPoint").fill("0,0")
    l("#sketchPoint").press("Enter")
    click("#sketchSymbol")
    click("#symbolOpen")
    studio=Path(__file__).resolve().parents[1]/"studio"
    l("#symbolFile").set_input_files(studio/"Flange-B.dxf")
    expect(l("#symbolCaption")).to_have_text("Flange-B.dxf")
    l("#symbolFilter").fill("COUNTERBORE")
    expect(l(".symbol-card")).to_have_count(1)
    click("#useSymbol")
    l("#symbolAngle").fill("90")
    l("#sketchPoint").fill("240,0")
    l("#sketchPoint").press("Enter")
    click("#sketchUse")
    assert 'place(part2_COUNTERBORE,at=(240,0),rotation=90)' in l("#script").input_value()
    click("#build")
    expect(l("#filename")).to_contain_text("sketch.dxf")
    test_proj=download('button[data-format="aproj"]')
    choose(test_proj)
    click("#details .link:first-of-type")
    click("#drawSketch")
    expect(l("#sketchCount")).to_contain_text("2 ")
    click('[data-draw="symbol"]')
    l("#symbolFilter").fill("Диффузор")
    click("#useSymbol")
    l("#sketchPoint").fill("600,0")
    l("#sketchPoint").press("Enter")
    expect(l("#sketchCount")).to_contain_text("3 ")
    l("#sketchScale").select_option("5")
    click("#sketchUse")
    click("#build")
    assert not l("#designer").is_visible(),l("#buildError").inner_text()
    updated=download('button[data-format="aproj"]')
    updated_project=json.loads(updated.read_bytes())
    assert 'place(part3_' in updated_project['source'] and updated_project['rev']>=2
    choose(updated)
    click("#details .link:first-of-type")
    click("#drawSketch")
    expect(l("#sketchCount")).to_contain_text("3 ")
    click("#sketchExit")
    click("#designer [data-close]")
    click("#help")
    click("#restore")
    expect(l("#filename")).to_have_text("Flange-A.dxf")
    click("#tables")
    expect(l("#setTitle")).to_contain_text("87")
    studio=Path(__file__).resolve().parents[1]/"studio"
    l("#inputSet").set_input_files([studio/"Flange-A.dxf",studio/"Flange-B.dxf"])
    expect(l("#setTitle")).to_contain_text("176")
    click("#commonRows")
    expect(l("#filterSet")).to_be_visible()
    snapshot("inventory")
    with page.expect_download() as waiting:
        click("#saveSet")
    waiting.value.save_as(work/"summary.csv")
    assert "Flange-B.dxf" in (work/"summary.csv").read_text(encoding="utf-8-sig")
    click("#reportBox [data-close]")
    eye=l("#list .eye").first
    eye.click()
    expect(l("#list .eye").first).to_have_attribute("aria-pressed","false")
    click("#summary button")
    l("#list .isolate").first.click()
    expect(l("#summary")).to_contain_text("1 / 6")
    l("#list .isolate").first.click()
    expect(l("#summary")).to_contain_text("6 / 6")
    click("#compare")
    click("#compareDemo")
    expect(l("#filename")).to_contain_text("Flange-B.dxf")
    expect(l("#list .row")).to_have_count(10)
    snapshot("compare")
    report=json.loads(download("#report").read_bytes())
    assert report["total"]==10 and report["entities"]["modified"]==4
    click("#old")
    expect(l("#old")).to_have_attribute("aria-pressed","true")
    click("#current")
    click("#overlay")
    l("#list .modified").first.click()
    expect(l("#details")).to_contain_text("До")
    click("#exitCompare")
    expect(l("#filename")).to_have_text("Flange-A.dxf")
    page.keyboard.press("d")
    canvas=l("#canvas")
    canvas.click(position={"x":260,"y":330})
    canvas.click(position={"x":400,"y":330})
    expect(l("#reading")).to_contain_text("мм")
    page.keyboard.press("a")
    for x,y in [(200,310),(270,310),(250,380)]:
        canvas.click(position={"x":x,"y":y})
    click("#finish")
    expect(l("#reading")).to_contain_text("мм²")
    page.keyboard.press("Escape")
    expect(l("#measurement")).to_be_hidden()
    click("#objects")
    l("#search").fill("circle")
    l("#list .row").first.click()
    before=l("#edit-radius").input_value()
    next_value=str(float(before)+1.25)
    l("#edit-radius").fill(next_value.replace(".",","))
    click("#details form:not(.translate) button")
    assert l("#filename").inner_text().startswith("*")
    page.keyboard.press("Control+z")
    expect(l("#edit-radius")).to_have_value(before)
    page.keyboard.press("Control+y")
    expect(l("#edit-radius")).to_have_value(next_value)
    l("#moveX").fill("3,5")
    l("#moveY").fill("-1.25")
    click("#details .translate button")
    expect(l("#edit-radius")).to_have_value(next_value)
    click("#compare")
    l("#compareDemo").click()
    expect(l("#confirmBox")).to_be_visible()
    click("#confirmBox button[value=cancel]")
    expect(l("#edit-radius")).to_have_value(next_value)
    rev=download("#save")
    assert rev.name.endswith("-rev.dxf")
    assert not l("#filename").inner_text().startswith("*")
    click("#undo")
    assert l("#filename").inner_text().startswith("*")
    click("#undo")
    click("#compare")
    expect(l("#compareNote")).to_contain_text("Flange-A.dxf")
    click("#compareBox [data-close]")
    click("#redo")
    click("#redo")
    assert not l("#filename").inner_text().startswith("*")
    choose(rev)
    expect(l("#filename")).to_have_text(rev.name)
    assert download("#csv").read_bytes().startswith(b"\xef\xbb\xbf")
    assert download("#png").read_bytes().startswith(b"\x89PNG")
    click("#create")
    l("#params input[name=W]").fill("330")
    l("#preset").select_option("room")
    expect(l("#confirmBox")).to_be_visible()
    click("#confirmBox button[value=cancel]")
    expect(l("#params input[name=W]")).to_have_value("330")
    page.keyboard.press("Escape")
    expect(l("#confirmBox")).to_be_visible()
    click("#confirmBox button[value=cancel]")
    expect(l("#designer")).to_be_visible()
    l("#preset").select_option("room")
    click("#confirmBox button[value=yes]")
    expect(l("#params input[name=W]")).to_have_value("6400")
    l("#params input[name=W]").fill("6200")
    click("#titleBox summary")
    l("#stamp-code").fill("TEST-17")
    l("#stamp-object").fill("Демонстрационный проект")
    l("#stamp-start").fill("07")
    snapshot("designer")
    click("#build")
    expect(l("#filename")).to_contain_text("room.dxf")
    expect(l("#designer")).to_be_hidden()
    ap=download('[data-format="ap"]')
    assert "W = 6200" in ap.read_text(encoding="utf-8")
    dxf=download("#save")
    assert b"TEST-17" in dxf.read_bytes()
    assert download('[data-format="pdf"]').read_bytes().startswith(b"%PDF-")
    proj=download('[data-format="aproj"]')
    assert proj.stat().st_size>512
    l("#layout").select_option("page")
    snapshot("sheet")
    assert page.evaluate("""() => {
        const c=document.querySelector('#canvas'),p=c.getContext('2d').getImageData(0,0,c.width,c.height).data;
        let white=0,ink=0;
        for(let i=0;i<p.length;i+=16){
          if(p[i]>250&&p[i+1]>250&&p[i+2]>250)white++;
          if(p[i]<80&&p[i+3]===255)ink++;
        }
        return white>10000&&ink>200;
    }""")
    if dwg:
        drawing=download('[data-format="dwg"]')
        assert drawing.read_bytes().startswith(b"AC10")
        choose(drawing)
        expect(l("#filename")).to_have_text("room.dwg")
        click("#objects")
        l("#search").fill("CIRCLE")
        l("#list .row").first.click()
        click("#copySketch")
        expect(l("#reuseStats")).to_contain_text("1 / 1")
        click("#reuseBox .bare[data-close]")
        l("#edit-radius").fill("46")
        click("#details form:not(.translate) button")
        if l("#moveX").count():
            l("#moveX").fill("-15")
            click("#details .translate button")
        patch=json.loads(download("#save").read_bytes())
        assert patch["source_sha256"]==hashlib.sha256(drawing.read_bytes()).hexdigest()
        assert patch["dry_run"] and patch["operations"][0]["radius"]==46
        click("#compare")
        expect(l("#compareNote")).to_contain_text("JSON")
        click("#compareBox [data-close]")
        if len(patch["operations"])>1:
            assert patch["operations"][1]["delta"]==[-15,0,0]
        if core:
            native_copy("#nativeSave","native.dwg")
            choose(work/"native.dwg")
            click("#objects")
            l("#search").fill("CIRCLE")
            l("#list .row").first.click()
            expect(l("#edit-radius")).to_have_value("46")
            assert patch["source_sha256"]==hashlib.sha256(drawing.read_bytes()).hexdigest()
            choose(drawing)
            click("#tables")
            click("#attrsTab")
            with page.expect_download() as waiting:
                click("#getRegister")
            waiting.value.save_as(work/"titles.csv")
            title=(work/"titles.csv").read_text(encoding="utf-8-sig")
            assert "TEST-17" in title
            l("#inputRegister").set_input_files({"name":"titles.csv","mimeType":"text/csv",
                "buffer":title.replace("TEST-17","TEST-19").encode("utf-8-sig")})
            expect(l("#nativeFields")).to_be_visible(timeout=30000)
            native_copy("#nativeFields","titles.dwg")
            click("#checkCopy")
            expect(l("#filename")).to_contain_text("fields.dwg")
            click("#exitCompare")
        else:
            expect(l("#nativeSave")).to_be_hidden()
    choose(proj)
    expect(l("#filename")).to_have_text("room.dxf")
    click("#details .link:first-of-type")
    expect(l("#script")).to_have_attribute("readonly","")
    l("#params input[name=W]").fill("6000")
    click("#build")
    expect(l("#filename")).to_have_text("* room.dxf")
    saved=json.loads(download('[data-format="aproj"]').read_bytes())
    assert "W = 6000" in saved["source"] and saved["rev"]>=2 and saved["assets"]
    choose(dxf)
    click("#tables")
    click("#attrsTab")
    with page.expect_download() as waiting:
        click("#getRegister")
    waiting.value.save_as(work/"attr.csv")
    fields=(work/"attr.csv").read_text(encoding="utf-8-sig")
    assert "TEST-17" in fields
    (work/"attr.csv").write_text(fields.replace("TEST-17","TEST-18"),encoding="utf-8-sig")
    l("#inputRegister").set_input_files(work/"attr.csv")
    expect(l("#changeGrid")).to_contain_text("TEST-18")
    snapshot("attributes")
    with page.expect_download() as waiting:
        click("#writeCopy")
    waiting.value.save_as(work/"edited.dxf")
    assert b"TEST-18" in (work/"edited.dxf").read_bytes() and b"TEST-18" not in dxf.read_bytes()
    click("#checkCopy")
    expect(l("#list .modified")).to_have_count(1)
    click("#exitCompare")
    choose(ap)
    expect(l("#designer")).to_be_visible()
    expect(l("#params input[name=W]")).to_have_value("6200")
    click("#designer [data-close]")
    click("#language")
    expect(l("#open")).to_have_accessible_name("Open")
    click("#help")
    click("#restore")
    expect(l("#filename")).to_have_text("Flange-A.dxf")
    page.set_viewport_size({"width":390,"height":844})
    snapshot("mobile")
    click("#tables")
    assert l("#reportGrid tr").nth(1).bounding_box()["height"]<48
    snapshot("mobile-tables")
    click("#reportBox [data-close]")
    click("#show")
    expect(l("#panel")).to_be_visible()
    click("#hide")
    click("#export")
    expect(l("#save span")).to_be_visible()
    page.keyboard.press("Escape")
    click("#create")
    l("#preset").select_option("album")
    click("#build")
    expect(l("#filename")).to_have_text("album.dxf")
    assert "section02" in l("#layout").inner_text()
    l("#layout").select_option("plan01")
    snapshot("mobile-sheet")
    page.set_viewport_size({"width":320,"height":600})
    snapshot("narrow")
    click("#language")
    page.set_viewport_size({"width":1400,"height":900})
    raw=("0\nSECTION\n2\nENTITIES\n0\nLINE\n5\n10\n10\n0\n20\n0\n11\n50\n21\n0\n"
         "0\nLINE\n5\n11\n10\n50\n20\n0\n11\n0\n21\n0\n"
         "0\nTEXT\n5\n12\n1\n<img src=x onerror=alert(1)>\n10\n0\n20\n-10\n40\n2\n"
         "0\nTEXT\n5\n13\n1\n=SUM(1,1)\n10\n0\n20\n-15\n40\n2\n0\nENDSEC\n0\nEOF\n")
    choose({"name":"check.dxf","mimeType":"application/octet-stream","buffer":raw.encode()})
    click("#objects")
    assert not l("#list img").count()
    assert "'=SUM(1,1)" in download("#csv").read_text(encoding="utf-8-sig")
    click("#help")
    click("#warnings")
    expect(l("#findings button")).to_have_count(1)
    click("#findings button")
    expect(l("#clear")).to_be_visible()
    # Do a second drawing from an empty sheet, both point entry and mouse.
    page.keyboard.press("n")
    expect(l("#draft")).to_be_visible()
    def entry(value):
        l("#sketchPoint").fill(value)
        l("#sketchPoint").press("Enter")
    def draw(tool,*points):
        click('[data-draw="'+tool+'"]')
        for value in points:
            entry(value)
    l("#sketchName").fill("Панель")
    draw("rect","0,0","@220,130")
    draw("circle","36,65","20")
    draw("arc","144,65","@28<-90","144,93")
    draw("polyline","144,93","105,93","105,37","144,37")
    click('[data-draw="circle"]')
    expect(l("#sketchEnd")).to_be_visible()
    expect(l("#sketchEnd")).to_have_text("Без замыкания")
    expect(l("#draftStatus")).to_have_class("bad")
    click("#sketchEnd")
    l("#sketchLayer").select_option("grid")
    draw("line","-5,65","225,65")
    draw("dimX","0,0","220,0","100,-18")
    draw("dimY","220,0","220,130","237,20")
    draw("note")
    l("#sketchNote").fill("М2")
    entry("110,113")
    expect(l("#sketchCount")).to_contain_text("8 ")
    click("#sketchUndo")
    expect(l("#sketchCount")).to_contain_text("7 ")
    click("#sketchRedo")
    click("#sketchFit")
    snapshot("sketch")
    click('[data-draw="select"]')
    def modify(item,action):
        l("#sketchObjects").select_option(str(item))
        click("#sketchModify")
        expect(l("#modifyBox")).to_be_visible()
        l("#changeTool").select_option(action)
    modify(1,"polarArray")
    l("#modify-n").fill("0")
    expect(l("#changeStatus")).to_have_class("bad")
    expect(l("#changeApply")).to_be_disabled()
    l("#modify-n").fill("4")
    l("#modify-pivot").fill("70,65")
    expect(l("#changeStatus")).to_contain_text("11")
    snapshot("modify")
    click("#changeApply")
    expect(l("#sketchCount")).to_contain_text("11 ")
    click("#sketchUndo")
    expect(l("#sketchCount")).to_contain_text("8 ")
    modify(0,"offset")
    l("#modify-d").fill("-7,5")
    click("#changeApply")
    expect(l("#sketchCount")).to_contain_text("9 ")
    click("#sketchUndo")
    modify(4,"trim")
    l("#modify-cut").select_option("2")
    click("#changeApply")
    expect(l("#sketchCount")).to_contain_text("9 ")
    click("#sketchUndo")
    modify(7,"properties")
    l("#modify-text").fill("М3")
    click("#changeApply")
    click("#sketchUndo")
    modify(3,"properties")
    l("#modify-vertices").fill("\n".join(f"{i},{i%2}" for i in range(256)))
    click("#changeApply")
    modify(3,"rectArray")
    l("#modify-cols").fill("1")
    l("#modify-rows").fill("25")
    l("#modify-dy").fill("3")
    click("#changeApply")
    # One deliberately oversized drawing. Chromium logs an HTTP resource
    # error for the expected 422. Scope it to this request only.
    start_errors=len(errors)
    with page.expect_response(lambda r:r.url.endswith("/api/project") or r.url.endswith("/api/build")) as check:
        click("#sketchUse")
    assert check.value.status==422 and check.value.json()["error"]=="LIMIT"
    expect(l("#draft")).to_be_visible()
    expect(l("#draftStatus")).to_contain_text("лимит модели")
    if errors[start_errors:]==["Failed to load resource: the server responded with a status of 422 (Unprocessable Entity)"]:
        errors.pop()
    expect(l("#sketchCount")).to_contain_text("32 ")
    click("#sketchUndo")
    click("#sketchUndo")
    expect(l("#sketchCount")).to_contain_text("8 ")
    click("#sketchUse")
    expect(l("#draft")).to_be_hidden()
    code=l("#script").input_value()
    assert 'arc((144,65),28,270,90)' in code and 'measure("y"' in code and 'note("М2"' in code
    click("#build")
    expect(l("#filename")).to_contain_text("sketch.dxf")
    drawn=download('button[data-format="aproj"]')
    assert json.loads(drawn.read_bytes())["source"].strip()==code
    assert download('button[data-format="pdf"]').read_bytes().startswith(b"%PDF-")
    if dwg:
        assert download('button[data-format="dwg"]').read_bytes().startswith(b"AC10")
    choose(drawn)
    click("#details .link:first-of-type")
    click("#drawSketch")
    expect(l("#sketchCount")).to_contain_text("8 ")
    page.set_viewport_size({"width":390,"height":844})
    modify(1,"rectArray")
    expect(l("#changeStatus")).to_contain_text("13")
    snapshot("modify-mobile")
    click("#changeCancel")
    draw("line","bad,point")
    expect(l("#draftStatus")).to_have_class("bad")
    l("#sketchPoint").fill("")
    click("#sketchStep")
    click("#sketchOrtho")
    l("#drawing").click(position={"x":91,"y":110})
    l("#drawing").click(position={"x":220,"y":125})
    expect(l("#sketchCount")).to_contain_text("9 ")
    click("#sketchUndo")
    click("#sketchFit")
    snapshot("sketch-mobile")
    click("#sketchExit")
    expect(l("#draft")).to_be_hidden()
    click("#designer [data-close]")
    assert not errors,errors[:3]
    print("Headless Edge: RU/EN, wide + 390 + 320, overlay, measures, drafts, undo, DXF, reports, PDF, AP, APROJ, sheets, audit, DOM, console OK. DWG:",dwg)


if __name__=="__main__":
    parser=ArgumentParser()
    parser.add_argument("url")
    parser.add_argument("--shots",type=Path)
    parser.add_argument("--dwg",action="store_true")
    parser.add_argument("--core",action="store_true")
    args=parser.parse_args()
    assert urlparse(args.url).hostname=="127.0.0.1"
    if args.shots:args.shots.mkdir(exist_ok=True,parents=True)
    with tempfile.TemporaryDirectory() as tmp,sync_playwright() as pw:
        browser=pw.chromium.launch(channel="msedge",headless=True)
        try:
            tab=browser.new_page(viewport={"width":1440,"height":920},locale="ru-RU",accept_downloads=True)
            exercise(tab,args.url,Path(tmp),args.shots,args.dwg,args.core)
        finally:
            browser.close()
