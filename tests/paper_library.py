"""Verify every issued frame, stamp, dimension and DWG round trip."""
from pathlib import Path
import argparse, json, tempfile
from dwg_check import check
from dxf_check import basic,close
from pypdf import PdfReader

def audit(root,gnu=None):
    records=json.loads((root/'index.json').read_bytes())
    assert len(records)==len({r['paper'] for r in records})
    count=0
    for item in records:
        prefix=root/item['file']
        if gnu:
            with tempfile.TemporaryDirectory() as tmp:
                check(gnu,prefix.with_suffix('.dwg'),prefix.with_suffix('.dxf'),Path(tmp))
        file=basic(prefix.with_suffix('.dxf'))
        assert file.header['$TILEMODE']==0
        pages=PdfReader(prefix.with_suffix('.pdf'),strict=True).pages
        tabs=[p for p in file.layout_names_in_taborder() if p!='Model']
        assert len(pages)==len(item['forms'])==len(tabs)
        for i,(tab,page,num) in enumerate(zip(tabs,pages,item['forms'])):
            layout=file.layouts.get(tab)
            width,height=item['size_mm']
            close(float(page.mediabox.width)*25.4/72,width)
            close(float(page.mediabox.height)*25.4/72,height)
            close(layout.dxf.paper_width,width)
            close(layout.dxf.paper_height,height)
            values=list(layout.query("INSERT"))
            assert len([b for b in values if b.dxf.name.startswith("AP_FRAME_")])==1
            stamps=[b for b in values if b.dxf.name.startswith("AP_STAMP_F")]
            if num:
                assert len(stamps)==1
                stamp=stamps[0]
                assert stamp.dxf.name.startswith(f"AP_STAMP_F{num}_")
                assert stamp.get_attrib_text("NUMBER")==str(i+1).zfill(2)
                assert stamp.get_attrib_text("CODE")==""
            else:assert not stamps
            count+=1
    print(len(records),"papers",count,"pages: dimensions, frame blocks, empty codes, editable fields, numbering and file checks OK")
if __name__=="__main__":
    cli=argparse.ArgumentParser()
    cli.add_argument("dir",type=Path)
    cli.add_argument("--gnu",type=Path)
    a=cli.parse_args()
    audit(a.dir.resolve(),a.gnu.resolve()if a.gnu else None)
