"""Issue editable DWG/DXF blanks for all built-in papers into a fresh output folder."""
import argparse, json, subprocess, tempfile
from pathlib import Path

def cli(exe,workspace,*args):
    p=subprocess.run([exe,*args],cwd=workspace,capture_output=True,timeout=60)
    if p.returncode:raise RuntimeError((str(args[0]), p.stderr[:400].decode("utf8","replace")))
    return json.loads(p.stdout)

def build(exe,dest,dwg):
    if dest.exists():raise FileExistsError(dest)
    dest.mkdir(parents=True)
    with tempfile.TemporaryDirectory() as name:
        work=Path(name)/"Workspace"
        opt=["--dwg"] if dwg else []
        cli(exe,work.parent,"setup","--workspace",work,*opt)
        profile=cli(exe,work,"templates")
        files=sorted((work/"templates/paper").glob("*.ap"))
        assert len(profile["paper_mm"])==len(files)
        index=[]
        for path in files:
            paper=path.stem.replace("-"," ")
            size=profile["paper_mm"][paper]
            print("Issue",paper,flush=True)
            generated=Path("issue")/path.stem
            args=["eval",path.relative_to(work).as_posix(),*opt]
            formats=["json","pdf","dxf"]+(["dwg"] if dwg else [])
            for fmt in formats:args+=["--out",generated.with_suffix("."+fmt).as_posix()]
            cli(exe,work,*args)
            report=json.loads((work/generated.with_suffix(".json")).read_bytes())
            assert not report["warnings"]
            tabs=report["summary"]["sheets"]
            assert tabs==(["main","following"]if size[1]>=210 else ["main"])
            pages=[report["sheets"][t] for t in tabs]
            forms=[s["stamp"]["form"] for s in pages]
            wh=pages[0]["size"]
            assert sorted(wh)==sorted(size) and all(s["size"]==wh for s in pages)
            assert all(s["stamp"]["paper"]==paper for s in pages)
            for ext in formats:
                filename=generated.with_suffix("."+ext).name
                with (dest/filename).open('xb') as out:out.write((work/"issue"/filename).read_bytes())
            with (dest/path.name).open('xb') as out:out.write(path.read_bytes())
            index.append(dict(paper=paper,file=path.stem,size_mm=wh,forms=forms))
        index.sort(key=lambda i:(i['paper'][0],len(i["paper"]),i["paper"]))
        (dest/"index.json").write_text(json.dumps(index,ensure_ascii=False,indent=2)+"\n",encoding="utf-8")
        print("Issued",len(index),"papers",sum(len(i["forms"]) for i in index),"layouts",flush=True)
if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("exe",type=Path)
    p.add_argument("output",type=Path)
    p.add_argument("--dwg",action="store_true")
    args=p.parse_args()
    build(args.exe.resolve(),args.output.resolve(),args.dwg)
