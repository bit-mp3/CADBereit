"""Independent check of project editing, sheet order and editable title blocks in the issued DXF."""
import argparse, json, tempfile
from pathlib import Path
import ezdxf
from pypdf import PdfReader
from agents import session, run

def check_files(folder, order, start, codes, forms, dwg, volume=12):
    pdf=PdfReader(folder/'sheets.pdf')
    dxf=ezdxf.readfile(folder/'model.dxf')
    report=json.loads((folder/'report.json').read_bytes())
    assert len(pdf.pages)==len(order)==len(report['sheets'])
    assert (folder/'model.dwg').exists()==dwg
    assert dxf.header['$TILEMODE']==0
    assert not dxf.audit().has_errors
    pages=[dxf.layouts.get(name) for name in dxf.layout_names_in_taborder() if name!='Model']
    assert [page.name for page in pages]==order
    used={}
    for i,(name,page,layout) in enumerate(zip(order,pdf.pages,pages)):
        sheet=report['sheets'][name]
        for got,want in zip((page.mediabox.width,page.mediabox.height),sheet['size']):
            assert abs(float(got)*25.4/72-want)<0.02
        num=str(start+i).zfill(3)
        meta=sheet['stamp']
        assert meta['number']==num and meta['form']==forms[i]
        assert meta['fields']['code']==codes[i]
        assert meta['volume']==str(volume+i).zfill(3)
        assert meta['total']==str(start+len(pages)-1)
        inserts=list(layout.query("INSERT"))
        assert len([b for b in inserts if b.dxf.name.startswith("AP_FRAME_")])==1
        stamps=[b for b in inserts if b.dxf.name.startswith("AP_STAMP_F")]
        assert len(stamps)==1
        stamp=stamps[0]
        assert stamp.dxf.name.startswith(f'AP_STAMP_F{forms[i]}_')
        assert stamp.dxf.name==used.setdefault(forms[i],stamp.dxf.name)
        assert stamp.get_attrib_text("NUMBER")==num
        assert stamp.get_attrib_text("CODE")==codes[i]
        assert len(set(a.dxf.tag for a in stamp.attribs))==len(stamp.attribs)
        assert set(a.dxf.tag for a in stamp.attribs)==set(a.dxf.tag for a in dxf.blocks[stamp.dxf.name].query("ATTDEF"))
        for a in stamp.attribs:
            if a.dxf.tag.startswith(("SIGN","NAME_","DATE_")):assert not a.dxf.text
        assert (folder/(name+'.png')).read_bytes().startswith(b'\x89PNG')
    return report

def check(exe,root,dwg):
    run(exe,'setup','--workspace',root,'--auto-dwg')
    launch=json.loads((root/'Profiles/launch.json').read_bytes())
    names=['z_plan','a_section','b_section']
    base=(root/'examples/album.ap').read_text('utf8')
    with session(launch,root.parent) as call:
        env=call("inspect",topic="environment")
        assert env["dwg"]==dwg
        first,nxt=(5,6) if env['blocks']==126 else (1,2)
        assert call("eval",source="examples/album.ap")['committed']
        assert call("inspect",view="a_section",query="stamp")["stamp"]["form"]==nxt
        rev=call('tx',action='checkpoint',tag='start')['rev']
        call("eval",code='fill("job",total="1")',expect_rev=rev,error="SHEET_TOTAL")
        assert call("inspect",view="a_section",query="stamp")["stamp"]["number"]=="008"
        rev=call("eval",code='fill("job",code="АП-02",start="009")',expect_rev=rev)["rev"]
        rev=call("eval",code='fill("a_section",code="ОВ-02")\nlast=sheet("A3",scale=50,views=[a1],title="Повторно")',expect_rev=rev)["rev"]
        stamp=call('inspect',query='stamp',view='last')['stamp']
        assert stamp["number"]=="012" and stamp["form"]==nxt
        result=call('export',bundle='issue/stamps',expect_rev=rev,pixels=880)
        assert len(result["files"])==9+int(dwg)
        call('tx',action='rollback',tag='start')
        assert call("inspect",view="a_section",query="stamp")["stamp"]["number"]=="008"
    check_files(root/'issue/stamps',names+['last'],9,['АП-02','ОВ-02','АП-02','АП-02'],[first]+[nxt]*3,dwg)
    with session(launch,root.parent) as call:
        call("eval",source="issue/stamps/model.aproj")
        assert call('inspect',query='stamp',view='a_section')['stamp']['fields']['code']=='ОВ-02'
        assert call('inspect',query='stamp',view='last')['stamp']['number']=='012'
        # The external profile is read relative to the project root and saved with the project.
        (root/'external.ap').write_text(base.replace('"builtin"','"templates/forms.json"'),encoding='utf8')
        call('eval',source='external.ap')
        call('export',paths=['issue/external.aproj'])
    (root/'templates/forms.json').rename(root/'templates/custom.json')
    with session(launch,root.parent) as call:
        call('eval',source='issue/external.aproj')
        assert call('inspect',query='stamp',view='a_section')['stamp']['number']=='008'
    run(exe,'issue','examples/album.ap','--dir','issue/cli','--fill','job.code=АР-07','--fill','job.start=097','--auto-dwg','--pixels','720',cwd=root)
    check_files(root/'issue/cli',names,97,['АР-07']*3,[first,nxt,nxt],dwg)
    with session(launch,root.parent) as call:
        src=call('inspect',topic='continuation')["code"]
        assert src==(root/'examples/continuation.ap').read_text('utf8')
        call('eval',source='examples/continuation.ap')
        call('export',bundle='issue/later',pixels=720)
    check_files(root/'issue/later',names,10,['УЧ-17-АР']*3,[nxt]*3,dwg,15)
    print(env["catalog"],'MCP, CLI, external profile, continuation, resume, order, numbering, DWG option, DXF attributes and PDF sizes OK')

if __name__=="__main__":
    cli=argparse.ArgumentParser()
    cli.add_argument('exe',type=Path)
    cli.add_argument('--dwg',action='store_true')
    a=cli.parse_args()
    with tempfile.TemporaryDirectory() as name:check(a.exe.resolve(),Path(name).resolve()/"Альбом 02",a.dwg)
