"""CLI and both MCP dialects. Usage: tgv_mcp.py EXE [annotated.dwg ...]."""
from pathlib import Path
from tempfile import TemporaryDirectory
import hashlib
import json
import shutil
import subprocess
import sys

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def run(exe,root,modern,quality,targets):
    flags = (['--quality'] if quality else []) + (['--auto-dwg'] if targets else [])
    proc=subprocess.Popen([exe,'mcp','--root',root,*flags],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    def rpc(method,**params):
        if modern:
            params['_meta']={'io.modelcontextprotocol/protocolVersion':'2026-07-28',
                             'io.modelcontextprotocol/clientCapabilities':{}}
        proc.stdin.write(json.dumps(dict(jsonrpc="2.0",method=method,params=params,id=1)).encode()+b'\n')
        proc.stdin.flush()
        out=json.loads(proc.stdout.readline())
        assert 'error' not in out,out.get('error')
        return out['result']
    def call(name='other.dxf',**args):
        return rpc('tools/call',name='verify_tgv',arguments=dict(drawing=name,**args))['structuredContent']
    try:
        if not modern:
            rpc('initialize',protocolVersion='2025-06-18')
            proc.stdin.write(b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
        listing={t['name']:t for t in rpc('tools/list')['tools']}
        assert ('verify_tgv'in listing)==quality
        if not quality:return
        definition=listing['verify_tgv']
        assert definition['annotations']['readOnlyHint'] and definition['inputSchema']['required']==['drawing']
        for result in (call(), call('other.dxf',inlet_curve=[[10,1],[80,40]])):
            assert result['status']=='unverified' and not result['releasable']
            assert result['geometry_ok'] is None and not result['committed']
        for q,code in [
            (dict(name='../no.dxf'),'PATH_DENIED'),(dict(name='other.txt'),'ARGUMENT'),
            (dict(source_sha256='0'*64),'SOURCE_CHANGED'),(dict(inlet_curve=[]),'ARGUMENT'),
            (dict(inlet_curve=[[40,2],[30,3]]),'ARGUMENT'), (dict(name='bad.dxf'),'SERVICE_INPUT')]:
            result=call(**q)
            assert result.get('error',{}).get('code')==code and result['committed'] is False,result
        for path in targets:
            bound=sha(path)
            regular=call(path.name,source_sha256=bound)
            assert regular['geometry_ok'] and regular['source_sha256']==bound, regular.get('issues',regular.get('error'))
            assert not regular['committed']
            for curve in (None,[[35,10],[50,20]],[[0,0],[100,10]]):
                args=['--inlet-curve',json.dumps(curve)] if curve else []
                proc_cli=subprocess.run([exe,'check-tgv',path.name,'--source-sha256',bound,*args],
                                        capture_output=True,cwd=root,timeout=60)
                assert proc_cli.stdout,proc_cli.stderr[:320]
                cli=json.loads(proc_cli.stdout)
                result=call(path.name,source_sha256=bound,inlet_curve=curve) if curve else regular
                assert (proc_cli.returncode==0)==cli['releasable']
                assert result==cli and sha(path)==bound
                if curve:
                    m=result['metrics']
                    assert m['inlet_curve']==curve
                    assert 'inlet_curve_deficit_flats' in m
                    assert m['negative_flats_with_inlet']==regular['metrics']['negative_flats_with_inlet']
                print(path.suffix,result['status'],result['metrics']['negative_flats_with_inlet'],
                      result['metrics'].get('inlet_curve_deficit_flats'),flush=True)
    finally:
        proc.stdin.close()
        assert proc.wait(timeout=20)==0

def main():
    exe=Path(sys.argv[1]).resolve(strict=True)
    with TemporaryDirectory() as temp:
        root=Path(temp)
        raw="0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n%DATA%0\nENDSEC\n0\nEOF\n"
        (root/'other.dxf').write_bytes(raw.replace('%DATA%','').encode())
        (root/'bad.dxf').write_bytes(raw.replace('%DATA%','1001\nCADBEREIT_PLAN\n1000\nCB1:0:2:AAAA\n').encode())
        targets=[]
        for i,file in enumerate(sys.argv[2:]):
            p=Path(file).resolve(strict=True)
            cp=root/('Пример-'+str(i)+p.suffix)
            shutil.copyfile(p,cp);targets.append(cp)
        inventory=lambda: {p.name:sha(p) for p in root.iterdir()}
        before=inventory()
        for modern in (False,True):
            for quality in (False,True):
                run(exe,root,modern,quality,targets)
        assert before==inventory()
    print('PASS CLI and MCP, unsupported plan, bad tags, curves, checksum, root restrictions, read-only')
if __name__=='__main__':main()
