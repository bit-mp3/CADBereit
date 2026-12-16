"""Local CAD issue via HTTP. Run after Start from an extracted CADBereit distribution."""
from pathlib import Path
import argparse, http.client, json, os, re, secrets, subprocess, sys
from contextlib import contextmanager

@contextmanager
def local_server(root, dwg):
    secret = secrets.token_hex(32)
    command = ["node", str(Path(__file__).with_name("server.mjs")), "--root", str(root), "--port", "0"]
    if dwg:
        command.append("--dwg")
    with subprocess.Popen(command, env={**os.environ,"CADBEREIT_TOKEN":secret},
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          creationflags=getattr(subprocess,"CREATE_NO_WINDOW",0)) as server:
        try:
            greeting = server.stdout.readline().decode("utf-8").strip()
            match = re.fullmatch(r"CADBereit http://127\.0\.0\.1:(\d+)",greeting)
            if not match:
                raise RuntimeError("Local server failed to start. Check node, Workspace and platform.")
            port = int(match[1])
            def request(path, data):
                conn = http.client.HTTPConnection("127.0.0.1",port,timeout=140)
                try:
                    conn.request("POST", path, json.dumps(data,ensure_ascii=False).encode("utf-8"),
                                 {"Authorization":"Bearer "+secret, "Content-Type":"application/json"})
                    r = conn.getresponse()
                    result = json.loads(r.read())
                    if r.status != 200 or not result.get("ok"):
                        code = result.get("error",{})
                        if isinstance(code,dict):
                            code = code.get("code","CAD_CHECK_FAILED")
                        raise RuntimeError(f"HTTP {r.status} {code}")
                    return result
                finally:
                    conn.close()
            yield request
        finally:
            if server.poll() is None:
                server.terminate()
            server.wait(timeout=10)

if __name__=="__main__":
    cli=argparse.ArgumentParser()
    cli.add_argument("--root",type=Path,default=Path(__file__).resolve().parents[1]/"Workspace")
    cli.add_argument("--dwg",action="store_true")
    args=cli.parse_args()
    root=args.root.resolve(strict=True)
    name="issue/api-"+secrets.token_hex(4)
    with local_server(root,args.dwg) as request:
        response = request("/v1/issue",{"source":"examples/album.ap","edit":'fill("job",code="API-01",start="011")',"bundle":name,"pixels":1200})
        if not (root/name/"sheets.pdf").is_file() or not all(f['status']=="ok" for f in response['files']):
            sys.exit("Incomplete issue")
        print(name, "files",len(response["files"]), "DWG",response["dwg"])
