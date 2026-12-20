"""Independent CAD author and reader. Use a disposable DWG and Edge, never a live document."""
import argparse
import hashlib
import json
import re
import subprocess
import tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright,expect


def drawing(core,root,name,script,dwg=None):
    batch=root/(name+".scr")
    assert not batch.exists()
    batch.write_text(script+'\n(princ "\\nCB_TEST_DONE\\n")\n_.QUIT\n_Yes\n',encoding="ascii")
    cmd=[core]+(["/i",dwg] if dwg else [])+["/s",batch]
    p=subprocess.run(cmd,cwd=root,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,
                     timeout=100,creationflags=subprocess.CREATE_NO_WINDOW)
    log=p.stdout.decode("utf-16le",errors="replace").replace("\r","\n")
    assert not p.returncode and re.search(r"^CB_TEST_DONE\s*$",log,re.M), (name,log[-560:])
    return log


def create(core,root):
    src=root/"external.dwg"
    assert not src.exists()
    # Line with different endpoint elevations, a tapered curved contour, repeated
    # circles and text. None of the authoring commands use CADBereit's writers.
    script=r'''(setvar "INSUNITS" 4)
(setvar "TILEMODE" 1)
(entmake '((0 . "LAYER") (100 . "AcDbSymbolTableRecord") (100 . "AcDbLayerTableRecord") (2 . "QA-B") (70 . 0) (62 . 4) (6 . "Continuous")))
(entmake '((0 . "BLOCK") (2 . "QA-VALVE") (70 . 0) (10 0.0 0.0 0.0)))
(entmake '((0 . "LWPOLYLINE") (100 . "AcDbEntity") (100 . "AcDbPolyline") (90 . 4) (70 . 1) (10 -12.0 -7.0) (10 12.0 7.0) (10 12.0 -7.0) (10 -12.0 7.0)))
(entmake '((0 . "ENDBLK")))
(entmake '((0 . "LINE") (10 0.0 0.0 70.0) (11 300.0 0.0 75.0)))
(entmake '((0 . "CIRCLE") (10 75.0 80.0 0.0) (40 . 24.0)))
(entmake '((0 . "CIRCLE") (10 225.0 80.0 0.0) (40 . 24.0)))
(entmake '((0 . "TEXT") (10 20.0 152.0 0.0) (40 . 8.0) (1 . "QA-03")))
(setq a '((0 . "LWPOLYLINE") (100 . "AcDbEntity") (100 . "AcDbPolyline") (90 . 4) (70 . 1) (38 . 11.0)))
(setq b '((10 0.0 5.0) (40 . 1.0) (41 . 2.0) (42 . 0.125) (10 300.0 5.0) (10 300.0 190.0) (10 0.0 190.0)))
(entmake (append a b))
_.SAVEAS

'''+src.as_posix()
    drawing(core,root,"create",script)
    assert src.read_bytes().startswith(b"AC10")
    return src


def inspect(core,root,dwg):
    script=r'''(defun cbrow (e p) (princ (strcat "\nCBENT|" (cdr (assoc 5 e)) "|" (cdr (assoc 0 e)) "|" (itoa (car p)) "|")) (prin1 (cdr p)) (princ "\n"))
(setq all (ssget "_X" '((410 . "Model"))) i 0)
(repeat (sslength all) (setq d (entget (ssname all i)) i (1+ i)) (foreach p d (if (member (car p) '(1 2 8 10 11 13 14 38 40 41 42 43 50 51 70 90)) (cbrow d p))))
_.AUDIT
_No'''
    log=drawing(core,root,"inspect"+dwg.stem+dwg.suffix[1:],script,dwg)
    audit=re.findall(r"(?:Всего найдено ошибок\s*:?\s*|Total errors found\s*:?\s*)(\d+)",log,re.I)
    assert audit and not any(map(int,audit)),audit
    entities={}
    for h,k,code,val in re.findall(r"^CBENT\|([\da-fA-F]+)\|([A-Z0-9]+)\|(\d+)\|([^\n]+)",log,re.M):
        obj=entities.setdefault(h,{"kind":k})
        v=val.strip().replace(",",".")
        if v.startswith("("): v=[float(n) for n in v[1:-1].split()]
        elif v.startswith('"'): v=v[1:-1]
        else: v=float(v)
        obj.setdefault(int(code),[]).append(v)
    assert len(entities)>=5,(entities,log[-350:])
    return entities


def verify(original,after):
    assert original.keys()==after.keys()
    for handle,before in original.items():
        result=after[handle]
        assert result["kind"]==before["kind"]
        match result["kind"]:
            case "LINE":
                assert result[10]==[[0,0,70]] and result[11]==[[320,10,75]] and result[8]==["QA-B"],result
            case "LWPOLYLINE":
                assert before[10]==[[0,5],[300,5],[300,190],[0,190]]
                assert result[10]==[[0,5],[300,5],[315,190],[0,190]],result
                for code in (38,40,41,42,70,90): assert result[code]==before[code],(code,result)
                assert result[42][0]==.125 and result[40][0]==1 and result[41][0]==2 and result[38]==[11]
            case "TEXT":
                assert result[40]==[10] and result[1]==["QC-04"] and result[10]==before[10],result
            case "CIRCLE":
                old=before[10][0]
                assert result[10]==[[old[0]+5,old[1]+4,0]] and result[8]==["QA-B"],result
                assert result[40]==([28] if old[0]==75 else [24]),result
            case _: raise AssertionError(result)

def additions():
    return [dict(op="line",layer="QA-B",start=[5,24],end=[5,116]),
            dict(op="circle",layer="QA-B",center=[125,65],radius=8),
            dict(op="arc",layer="QA-B",center=[164,65],radius=8,start_degrees=315,end_degrees=115),
            dict(op="polyline",layer="QA-B",points=[[90,110],[210,110],[210,133],[90,133]],closed=True),
            dict(op="text",layer="QA-B",at=[120,116],value='CHECK "B"',height=5,degrees=0),
            dict(op="insert",layer="QA-B",at=[150,45],block="QA-VALVE",degrees=90,factor=1.5)]


def verify_added(items):
    assert len(items)==6
    by_kind={v["kind"]:v for v in items}
    assert all(v[8]==["QA-B"] for v in items)
    assert by_kind["LINE"][10]==[[5,24,0]] and by_kind["LINE"][11]==[[5,116,0]]
    assert by_kind["CIRCLE"][10]==[[125,65,0]] and by_kind["CIRCLE"][40]==[8]
    assert by_kind["ARC"][10]==[[164,65,0]] and by_kind["ARC"][40]==[8]
    for code,deg in [(50,315),(51,115)]:assert abs(by_kind["ARC"][code][0]*180/3.14159265359-deg)<.002
    assert by_kind["LWPOLYLINE"][10]==[[90,110],[210,110],[210,133],[90,133]]
    assert int(by_kind["LWPOLYLINE"][70][0])&1
    assert by_kind["TEXT"][1][0].replace('\\"','"')=='CHECK "B"' and by_kind["TEXT"][40]==[5]
    assert by_kind["INSERT"][2]==["QA-VALVE"] and by_kind["INSERT"][10]==[[150,45,0]]
    assert by_kind["INSERT"][41]==[1.5] and abs(by_kind["INSERT"][50][0]-1.570796)<.00001

def dimensions():
    return [dict(op="dimension",axis="x",layer="QA-B",start=[0,5],end=[300,5],at=[135,-35],height=6.5),
            dict(op="dimension",axis="y",layer="QA-B",start=[300,5],end=[300,190],at=[365,85])]


def verify_dimensions(dims):
    assert len(dims)==2
    for dim,op,measure in zip(dims,dimensions(),[300,185]):
        assert dim["kind"]=="DIMENSION" and dim[8]==[op["layer"]],dim
        assert dim[13]==[[*op["start"],0]] and dim[14]==[[*op["end"],0]]
        assert dim[2][0].startswith("*D") and int(dim[70][0])&15==0
        assert dim.get(1,[""])[0] in ("","<>")
        if 42 in dim:assert dim[42]==[measure],dim


def agent_copy(exe,root,src,original):
    """Test the packaged CLI and both MCP paths without an interactive AutoCAD."""
    digest=hashlib.sha256(src.read_bytes()).hexdigest()
    line=next(k for k,v in original.items() if v["kind"]=="LINE")
    poly=next(k for k,v in original.items() if v["kind"]=="LWPOLYLINE")
    operations=[dict(op="set_line",handle=line,old=[[0,0],[300,0]],value=[[0,0],[340,15]]),
                dict(op="set_layer",handle=line,old="0",value="QA-B"),
                dict(op="set_polyline",handle=poly,closed=True,old=original[poly][10],value=[[0,5],[320,5],[320,210],[0,210]])]
    operations+=additions()+dimensions()
    patch=root/"changes.json"
    patch.write_text(json.dumps(operations))
    run=lambda args,data=None: subprocess.run([exe,*args],input=data,cwd=root,capture_output=True,timeout=375,
                                               creationflags=subprocess.CREATE_NO_WINDOW)
    args=["revise",src.name,"--patch",patch.name,"--dry-run","--source-sha256",digest]
    for flags in ([],["--autocad"],["--trusted"]):
        test=run(args+flags)
        assert test.returncode and json.loads(test.stderr)["error"]["code"]=="CORE_DISABLED",test.stderr[:160]
    test=run(args+["--autocad","--trusted"])
    assert not test.returncode,test.stderr[:320]
    preview=json.loads(test.stdout)
    assert not preview["committed"] and preview["verified"]["audit_errors"]==0 and not (root/"agent.dwg").exists()
    assert sorted([line,poly,*preview["verified"]["created"]])==preview["verified"]["handles"]
    assert len(preview["verified"]["created"])==8
    meta={"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}
    request=dict(drawing=src.name,source_sha256=digest,operations=operations,trusted=True,out="agent.dwg")
    commands=[("inspect",dict(drawing=src.name,query='geometry(type="LINE")')),
              ("revise",dict(request,source_sha256="0"*64)),("revise",request),("revise",request)]
    payload=b"".join(json.dumps(dict(jsonrpc="2.0",id=i,method="tools/call",
                       params={"_meta":meta,"name":name,"arguments":q})).encode()+b"\n" for i,(name,q) in enumerate(commands))
    batch=run(["mcp","--root",".","--dwg","--autocad"],payload)
    assert batch.returncode==0,batch.stderr[:180]
    scene,rejected,saved,again=[json.loads(line)["result"]["structuredContent"] for line in batch.stdout.splitlines()]
    assert scene["source_sha256"]==digest and scene["entities"][0]["handle"]==line
    assert rejected["error"]["code"]=="SOURCE_CHANGED"
    assert saved.get("committed") and saved["verified"]["audit_errors"]==0,saved
    assert again["error"]["code"]=="SOURCE_PROTECTED"
    dst=root/"agent.dwg"
    assert saved["result_sha256"]==hashlib.sha256(dst.read_bytes()).hexdigest()
    assert digest==hashlib.sha256(src.read_bytes()).hexdigest()
    return dst,line,poly,saved["verified"]["created"]

def refuse_scaled(core,exe,root,src):
    """A style override must never silently double the visible dimension."""
    scaled=root/"scaled.dwg"
    scaled.write_bytes(src.read_bytes())
    drawing(core,root,"scaled-style",'(setvar "DIMLFAC" 2.0)\n_.QSAVE',scaled)
    digest=hashlib.sha256(scaled.read_bytes()).hexdigest()
    patch=root/"size.json"
    patch.write_text(json.dumps(dimensions()))
    proc=subprocess.run([exe,"revise",scaled.name,"--patch",patch.name,"--source-sha256",digest,
                        "--autocad","--trusted","--out","refused.dwg"],
                        cwd=root,capture_output=True,timeout=265,creationflags=subprocess.CREATE_NO_WINDOW)
    assert proc.returncode and json.loads(proc.stderr)["error"]["code"]=="CORE_DIMSTYLE",proc.stderr[:220]
    assert not (root/"refused.dwg").exists() and digest==hashlib.sha256(scaled.read_bytes()).hexdigest()
    print("Non-unit DIMLFAC rejected without publishing a DWG",flush=True)


def edit(page,url,src,dst,original,shots):
    errors=[]
    page.on("pageerror",lambda e: errors.append(str(e)))
    page.on("console",lambda m: errors.append(m.text) if m.type=="error" else None)
    page.set_default_timeout(12000)
    l=page.locator
    page.goto(url)
    expect(l("#filename")).to_have_text("Flange-A.dxf")
    l("#source").set_input_files(src)
    expect(l("#filename")).to_have_text(src.name)
    l("#objects").click()
    def choose(kind,predicate=lambda v:True):
        h=next(h for h,v in original.items() if v["kind"]==kind and predicate(v))
        l("#search").fill(h)
        l("#list .row").filter(has=page.get_by_text(h,exact=True)).click()
    def submit(selector,v):
        l(selector).fill(str(v))
        l(selector).press("Enter")
    def layer():
        l("#edit-layer").select_option("QA-B")
        l("#applyLayer").click()
    def drag(a,b):
        page.mouse.move(*a)
        page.mouse.down()
        page.mouse.move(*b,steps=9)
        page.mouse.up()
    choose("LINE")
    # Exercise a grip by dragging the world-space endpoint. Fit of the
    # selected 300 mm segment has 76 percent of the padded canvas width.
    box=l("#canvas").bounding_box()
    cx=box["x"]+box["width"]/2
    cy=box["y"]+box["height"]/2+12
    z=.76*(box["width"]-82)/300
    drag((cx+150*z,cy),(cx+165*z,cy-12*z))
    expect(l("#vertexPick")).to_have_value("1")
    assert abs(float(l("#vertexX").input_value())-315)<1
    l("#undo").click()
    expect(l("#vertexX")).to_have_value("300")
    l("#redo").click()
    l("#vertexX").fill("320")
    submit("#vertexY",10)
    layer()
    choose("LWPOLYLINE")
    l("#vertexPick").select_option("2")
    submit("#vertexX",315)
    if shots:
        shots.mkdir(parents=True,exist_ok=True)
        l("#fit").click()
        l("#search").fill("")
        page.mouse.move(10,10)
        page.wait_for_function("() => document.querySelector('#toast').hidden")
        page.screenshot(path=shots/"points.png")
    choose("TEXT")
    submit("#edit-text","QC-04")
    submit("#edit-height","10")
    choose("CIRCLE",lambda v:v[10][0][0]==75)
    submit("#edit-radius",28)
    l("#fit").click()
    l("#search").fill("")
    # A left-to-right window enclosing both circles, no other entity.
    w,h=box["width"],box["height"]
    drag((box["x"]+.12*w,box["y"]+.39*h),(box["x"]+.87*w,box["y"]+.76*h))
    expect(l("#list .row.selected")).to_have_count(2)
    l("#moveX").fill("5");submit("#moveY",4)
    layer()
    l("#undo").click()
    expect(l("#list .row.selected")).to_have_count(2)
    l("#redo").click()
    expect(l("#list .row.selected")).to_have_count(2)
    print("Edge grips, numeric edits, layers, group window and undo/redo OK",flush=True)
    l("#export").click()
    expect(l("#save")).to_be_hidden()
    with page.expect_download() as job:l("#revisionSave").click()
    patch=json.loads(job.value.path().read_bytes())
    assert patch["committed"] is False and patch["source_sha256"]==hashlib.sha256(src.read_bytes()).hexdigest()
    assert any(op["op"]=="set_polyline" and op["closed"] is True for op in patch["proposal"]["operations"])
    l("#export").click();l("#nativeSave").click()
    with page.expect_download(timeout=160000) as download:
        l("#nativeConfirm").click()
        page.wait_for_function("""()=>!document.querySelector('#nativeBox').open||
            document.querySelector('#nativeProgress').classList.contains('bad')""",timeout=160000)
        if l("#nativeBox").is_visible():raise RuntimeError(l("#nativeProgress").inner_text())
    download.value.save_as(dst)
    assert not errors,errors[:3]


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("url")
    parser.add_argument("core",type=Path)
    parser.add_argument("--shots",type=Path)
    parser.add_argument("--cli",type=Path)
    parser.add_argument("--only-agent",action="store_true")
    args=parser.parse_args()
    core=args.core.resolve(strict=True)
    assert core.name.lower()=="accoreconsole.exe" and re.fullmatch(r"http://127\.0\.0\.1:\d+(?:/\?lang=(?:ru|en))?",args.url)
    with tempfile.TemporaryDirectory(prefix="cb-acad-") as folder:
        root=Path(folder)
        src=create(core,root)
        sha=lambda p: hashlib.sha256(p.read_bytes()).digest()
        digest=sha(src)
        original=inspect(core,root,src)
        assert len(original)==5
        print("Created and read independent AutoCAD entities, AUDIT clean",flush=True)
        if args.cli:
            output,line,poly,added=agent_copy(args.cli.resolve(strict=True),root,src,original)
            agent=inspect(core,root,output)
            assert agent.keys()==original.keys()|set(added)
            verify_added([agent[h] for h in added[:6]])
            verify_dimensions([agent[h] for h in added[6:]])
            assert agent[line][11]==[[340,15,75]] and agent[line][8]==["QA-B"]
            assert agent[poly][10]==[[0,5],[320,5],[320,210],[0,210]]
            for code in (38,40,41,42,70,90):assert agent[poly][code]==original[poly][code]
            for key in original.keys()-{line,poly}:assert agent[key]==original[key]
            print("CLI dry run, MCP commit, 8 added objects including local block and native dimensions, SHA and AutoCAD read-back OK",flush=True)
            refuse_scaled(core,args.cli.resolve(strict=True),root,src)
        if args.only_agent:
            assert args.cli
            return
        dst=root/"revised.dwg"
        with sync_playwright() as pw:
            browser=pw.chromium.launch(channel="msedge",headless=True)
            try:
                page=browser.new_page(viewport={"width":1440,"height":940},locale="ru-RU",accept_downloads=True)
                edit(page,args.url,src,dst,original,args.shots)
            finally:browser.close()
        verify(original,inspect(core,root,dst))
        assert digest==sha(src) and digest!=sha(dst)
        print("AutoCAD read-back OK. 5 handles retained, layer, XYZ, widths, bulge, elevation, text, radii, SHA-256, AUDIT 0")


if __name__=="__main__":
    main()
