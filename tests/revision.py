"""Black box tests for the scene, CLI edit guard and file preservation."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from reference import dxf


def test(exe, root):
    def write(name, data):
        if not isinstance(data, str):
            data=json.dumps(data,ensure_ascii=False)
        (root/name).write_bytes(data.encode("utf-8"))

    def run(*args, error=None):
        p=subprocess.run([exe,*args], cwd=root,capture_output=True,timeout=45)
        data=json.loads(p.stdout or p.stderr)
        assert bool(p.returncode)==bool(error), (args,str(data)[:260])
        if error:
            assert data["error"]["code"]==error, (args,str(data)[:260])
        return data

    tables=("0\nSECTION\n2\nTABLES\n0\nLAYER\n5\nBC\n2\nLocked\n70\n4\n62\n7\n"
            "0\nLAYER\n5\nBD\n2\nPipe\n70\n0\n62\n2\n0\nLAYER\n5\nBE\n2\nFrozen\n70\n1\n62\n4\n0\nENDSEC\n")
    extra=("0\nCIRCLE\n5\n70\n8\nCUT\n10\n2\n20\n4\n40\n15.00\n"
           "0\nTEXT\n5\n71\n1\n  A  \n10\n15\n20\n12\n40\n3\n"
           "0\nLWPOLYLINE\n5\n72\n90\n2\n70\n1\n10\n0\n20\n0\n42\n1\n10\n6\n20\n0\n"
           "0\nARC\n5\n73\n8\nLocked\n10\n0\n20\n0\n40\n3\n50\n350\n51\n10\n"
           "0\nPOINT\n5\n74\n10\n45\n20\n11\n1001\nCUSTOM\n1000\n  keep this  \n"
           "0\nTEXT\n5\n75\n10\n2\n20\n5\n11\n5\n21\n6\n72\n1\n40\n2\n1\nCentre\n"
           "0\nMTEXT\n5\n76\n10\n3\n20\n4\n11\n1\n21\n0\n40\n3\n1\nNote\n"
           "0\nCIRCLE\n5\n77\n10\n2\n20\n4\n40\n5\n230\n-1\n"
           "0\nLINE\n5\n78\n8\nCUT\n10\n-1.000\n20\n0\n30\n123\n11\n2\n21\n1\n31\n123\n"
           "0\nLWPOLYLINE\n5\n79\n8\nCUT\n90\n3\n70\n129\n38\n12\n"
           "10\n2.000\n20\n3\n40\n5\n41\n6\n42\n0.25\n91\n7\n10\n6\n20\n3\n10\n7\n20\n8\n"
           "1001\nCUSTOM\n1000\n  untouched  \n")
    data=(dxf().replace("0\nSECTION\n2\nBLOCKS",tables+"0\nSECTION\n2\nBLOCKS")
          .replace("1\n003\n","1\n003\n10\n5\n20\n10\n8\nStampData\n40\n2.5\n")
          .replace("0\nPOLYLINE\n",extra+"0\nPOLYLINE\n").replace("\n","\r\n"))
    write("a.dxf",data)
    write("lock.dxf",data.replace("StampData","LOCKED"))
    write("external.dxf",data.replace("StampData","Third|Sheet"))
    write("duplicate.dxf",data.replace("5\r\n74","5\r\n70"))
    write("legacy.dxf",data.replace("9\r\n$INSUNITS","9\r\n$ACADVER\r\n1\r\nAC1015\r\n9\r\n$INSUNITS"))
    scene=run("scene","a.dxf")
    assert scene["format"]=="CADBereit.scene.1" and scene["insunits"]==4
    by_id={e["handle"]:e for e in scene["entities"]}
    assert by_id["71"]["implicit_layer"] and "implicit_layer" not in by_id["78"]
    assert next(layer for layer in scene["layers"] if layer["name"]=="CUT")["implicit"]
    assert by_id["30"]["labels"]==[["T",[5,10],2.5,0,"003",0,0,"NUMBER","StampData"]]
    assert by_id["30"]["attributes"][0]["layer"]=="StampData"
    assert by_id["73"]["shape"]==["A",[0,0],3,350,20]
    assert abs(by_id["72"]["area_xy"]-14.137166941154069)<1e-8
    assert abs(by_id["72"]["length_xy"]-15.42477796076938)<1e-8
    assert by_id["71"]["text"]=="  A  "
    assert by_id["40"]["shape"]==["V",[[0,1,0],[7,1,0]],False]
    query=run("inspect","a.dxf","--query",'geometry(type="CIRCLE")')
    assert query["entities"][0]["shape"]==["C",[2,4],15]
    assert query["entities"][0]["move_anchor"]==[2,4]
    aligned=next(e for e in run("inspect","a.dxf","--query",'geometry(type="TEXT")')["entities"] if e["handle"]=="75")
    assert aligned["move_anchor"]==[2,5] and aligned["shape"][1]==[5,6]
    attr=dict(op="set_attribute",handle="30",tag="number",old="003",value="02а")
    radius=dict(op="set_radius",handle="70",old=15,value=8.5)
    text=dict(op="set_text",handle="71",old="  A  ",value=" ΔБ ")
    write("edit.json",[attr,radius,text])
    r=run("revise","a.dxf","--patch","edit.json","--out","b.dxf")
    assert r["committed"] and r["verified"]=={"fields":3,"handles":["30","70","71"]}
    expected=data.replace("15.00\r\n","8.5\r\n").replace("  A  "," ΔБ ").replace("003\r\n","02а\r\n")
    assert (root/"b.dxf").read_bytes()==expected.encode("utf-8")
    diff=run("scene","b.dxf","--against","a.dxf")["comparison"]
    assert diff["total"]==3 and diff["entities"]["modified"]==3 and not diff["partial"]
    assert {item["handle"] for item in diff["changes"]}=={"30","70","71"}
    move=lambda h,old:dict(op="move",handle=h,old=old,delta=[2.5,-1])
    block=move("30",[0,0])
    write("move.json",[move("12",[0,0]),block,attr,move("70",[2,4]),radius,move("72",[0,0]),
                       move("75",[2,5]),move("76",[3,4])])
    run("revise","a.dxf","--patch","move.json","--out","moved.dxf")
    moved=run("scene","moved.dxf","--against","a.dxf")
    assert moved["comparison"]["total"]==6
    by_id={e["handle"]:e for e in moved["entities"]}
    assert by_id["30"]["point"]==[2.5,-1] and by_id["30"]["labels"][0][1]==[7.5,9]
    assert by_id["30"]["labels"][0][4]=="02а"
    assert by_id["12"]["shape"]==["L",[2.5,-1],[22.5,-1]]
    assert by_id["70"]["shape"]==["C",[4.5,3],8.5]
    assert by_id["72"]["shape"]==["V",[[2.5,-1,1],[8.5,-1,0]],True]
    assert by_id["75"]["shape"][1]==[7.5,5] and by_id["76"]["shape"][1]==[5.5,3]
    assert b"11\r\n1\r\n21\r\n0\r\n40\r\n3\r\n1\r\nNote" in (root/"moved.dxf").read_bytes()
    line=dict(op="set_line",handle="78",old=[[-1,0],[2,1]],value=[[-1,0],[3,4]])
    poly=dict(op="set_polyline",handle="79",old=[[2,3],[6,3],[7,8]],value=[[2,3],[9,4],[7,8]],closed=True)
    layer=dict(op="set_layer",handle="78",old="CUT",value="Pipe")
    height=dict(op="set_text_height",handle="71",old=3,value=4.5)
    write("shape.json",[line,poly,layer,height,text])
    revised=run("revise","a.dxf","--patch","shape.json","--out","shape.dxf")
    assert revised["verified"]=={"fields":7,"handles":["71","78","79"]}, revised
    expected=(data.replace("\r\n","\n").replace("78\n8\nCUT","78\n8\nPipe")
              .replace("11\n2\n21\n1\n31\n123","11\n3\n21\n4\n31\n123")
              .replace("91\n7\n10\n6\n20\n3","91\n7\n10\n9\n20\n4")
              .replace("  A  "," ΔБ ").replace("20\n12\n40\n3\n","20\n12\n40\n4.5\n").replace("\n","\r\n"))
    assert (root/"shape.dxf").read_bytes()==expected.encode("utf-8")
    shapes={e["handle"]:e for e in run("scene","shape.dxf")["entities"]}
    assert shapes["78"]["layer"]=="Pipe" and shapes["78"]["shape"]==["L",[-1,0],[3,4]]
    assert shapes["78"]["line_z"]==[123,123]
    assert shapes["79"]["shape"]==["V",[[2,3,0.25],[9,4,0],[7,8,0]],True]
    assert shapes["79"]["elevation"]==12 and shapes["79"]["vertex_widths"]==[[5,6],[0,0],[0,0]]
    assert shapes["71"]["shape"][2]==4.5
    for src,ops,code in [
        ("a",[dict(line,old=[[0,0],[2,1]])],"SOURCE_CHANGED"),
        ("a",[dict(line,value=[[9,0],[9,0]])],"DXF_PATCH"),
        ("a",[dict(line,value=line["old"])],"DXF_PATCH"),
        ("a",[dict(line,value=[[1,0],[1e10,0]])],"DXF_PATCH"),
        ("a",[line,move("78",[-1,0])],"DXF_PATCH"),
        ("a",[move("79",[2,3]),poly],"DXF_PATCH"),
        ("a",[poly,poly],"DXF_PATCH"),
        ("a",[dict(poly,closed=False)],"SOURCE_CHANGED"),
        ("a",[dict(poly,old=[[2,3],[4,3],[7,8]])],"SOURCE_CHANGED"),
        ("a",[dict(poly,value=[[2,3],[6,3],[2,3]])],"DXF_PATCH"),
        ("a",[dict(poly,value=[[2,3],[6,3]])],"DXF_PATCH"),
        ("a",[dict(poly,handle="40")],"DXF_PATCH"),
        ("a",[dict(layer,value="Missing")],"DXF_PATCH"),
        ("a",[dict(layer,value="Locked")],"DXF_PATCH"),
        ("a",[dict(layer,value="Frozen")],"DXF_PATCH"),
        ("a",[dict(layer,old="Missing")],"SOURCE_CHANGED"),
        ("a",[dict(height,value=0)],"DXF_PATCH"),
        ("a",[dict(height,old=2)],"SOURCE_CHANGED"),
        ("a",[attr,attr],"DXF_PATCH"),
        ("legacy",[text],"DXF_ENCODING"),
        ("a",[block,block],"DXF_PATCH"),
        ("a",[dict(block,old=[0,5])],"SOURCE_CHANGED"),
        ("a",[dict(block,delta=[0,0])],"DXF_PATCH"),
        ("a",[move("77",[2,4])],"DXF_PATCH"),
        ("lock",[block],"DXF_PATCH"),("external",[block],"DXF_PATCH"),
        ("a",[attr,dict(radius,old=1)],"SOURCE_CHANGED"),
        ("a",[dict(radius,value=0)],"DXF_PATCH"),
        ("a",[dict(radius,handle="73",old=3)],"DXF_PATCH"),
        ("a",[dict(text,value="x\ny")],"DXF_PATCH"),
        ("a",[dict(text,value="%<field>%")],"DXF_PATCH"),
        ("a",[dict(attr,tag="absent")],"DXF_PATCH"),
        ("a",[dict(attr,handle="FF")],"SOURCE_CHANGED"),
        ("a",[dict(radius,op="erase")],"DXF_PATCH"),
        ("a",[dict(radius,path="../x")],"DXF_PATCH"),
        ("lock",[attr],"DXF_PATCH"),("external",[attr],"DXF_PATCH"),
        ("duplicate",[radius],"DXF_PATCH"),("b",[text],"SOURCE_CHANGED")]:
        write("bad.json",ops)
        run("revise",src+".dxf","--patch","bad.json","--out","refuse.dxf",error=code)
        assert not (root/"refuse.dxf").exists()
    assert (root/"a.dxf").read_bytes()==data.encode()
    # Parsing a guarded report must never trigger COM on these negative paths.
    digest=hashlib.sha256(b"generated").hexdigest()
    report=dict(drawing="x.dwg",source_sha256=digest,committed=False,proposal=dict(operations=[attr]))
    for fields,more in [
        ({},["--source-sha256","0"*64]),
        ({"committed":True},[]),
        ({"source_sha256":"bad"},[]),
        ({"drawing":"y.dwg"},[]),
        ({"proposal":{"operations":[dict(radius,op="erase")]}},[])]:
        write("proposal.json",dict(report,**fields))
        run("autocad","edit","x.dwg","--patch","proposal.json","--dry-run",*more,error="AUTOCAD_ARGUMENT")
    print("Scene, bulges, layout attributes, compact diff, guarded edits, AutoCAD reports and CRLF OK")


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("exe",type=Path)
    opt=parser.parse_args()
    with tempfile.TemporaryDirectory() as working:
        test(opt.exe.resolve(),Path(working))
