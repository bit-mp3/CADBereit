"""One source and one editable CAD layout per available title block."""
from pathlib import Path
import tempfile, json, argparse
from paper_library import cli
def issue_forms(exe,dest,dwg):
    dest.mkdir(parents=True,exist_ok=False)
    with tempfile.TemporaryDirectory() as work:
        work=Path(work)
        cfg=cli(exe,work,"templates")
        for form,info in cfg['forms'].items():
            f="F"+form.zfill(2)
            iso=',standard="iso",profile="iso"' if form=="7" else ',standard="iso",profile="cn"' if form=="8" else ""
            paper="A4" if form in ('5','6') else 'A3'
            empty=',team="Пустые строки"' if "Пустые строки" in cfg['teams'] else ""
            src='units("mm")\n'+f'job=album("builtin",first={form},next={form},code="",start="01"{empty})\n'+f'main=sheet("{paper}",scale=1,views=[],title=""{iso})\n'
            (work/(f+".ap")).write_text(src,encoding="utf-8",newline="\n")
            args=["eval",f+".ap"]
            if dwg:args.append("--dwg")
            formats=['dxf','pdf','json']+(['dwg']if dwg else [])
            for ext in formats:args+=['--out',f+'.'+ext]
            result=cli(exe,work,*args)
            report=json.loads((work/(f+".json")).read_bytes())
            assert not report['warnings']
            main=report["sheets"]["main"]['stamp']
            assert main["form"]==int(form) and main['fields']['code']=='' and main["number"]=="01"
            for ext in formats+['ap']:
                name=f+"."+ext
                with (dest/name).open("xb")as out:out.write((work/name).read_bytes())
            print(f,paper,info['size_mm'],flush=True)
if __name__=="__main__":
    cli_parser=argparse.ArgumentParser()
    cli_parser.add_argument('exe',type=Path)
    cli_parser.add_argument('out',type=Path)
    cli_parser.add_argument('--dwg',action='store_true')
    a=cli_parser.parse_args()
    issue_forms(a.exe.resolve(),a.out.resolve(),a.dwg)
