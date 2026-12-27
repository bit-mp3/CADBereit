"""Black-box survey, candidate edits, safeguards and paging on both MCP dialects."""
from hashlib import sha256
import json
from math import isclose,pi
from pathlib import Path
import subprocess
import sys
import tempfile

def record(kind,*pairs):
    assert len(pairs)%2==0
    return '\n'.join(str(v) for v in (0,kind,*pairs))+'\n'

def line(k,x,y,X,Y,z=0,layer='СО_Подача',extra=()):
    return record('LINE',5,k,8,layer,10,x,20,y,30,z,11,X,21,Y,31,z,*extra)

def sheet(*items,units=4,defs=''):
    return (record('SECTION',2,'HEADER',9,'$INSUNITS',70,units)+record('ENDSEC')+
        record('SECTION',2,'TABLES')+defs+record('ENDSEC')+
        record('SECTION',2,'ENTITIES')+''.join(items)+record('ENDSEC')+record('EOF')).encode()

def poly(k,points,bulge=0,closed=0):
    return record("LWPOLYLINE",5,k,8,'СО_Подача',90,len(points),70,closed,
        *(v for i,(x,y) in enumerate(points) for v in (10,x,20,y,42,bulge if not i else 0)))

def test(exe,d,modern):
    proc=subprocess.Popen([exe,'mcp','--root',d,'--quality'],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    def rpc(method,**params):
        if modern:
            params['_meta']={'io.modelcontextprotocol/protocolVersion':'2026-07-28',
                             'io.modelcontextprotocol/clientCapabilities':{}}
        proc.stdin.write(json.dumps(dict(id=1,jsonrpc='2.0',method=method,params=params)).encode()+b'\n')
        proc.stdin.flush()
        out=json.loads(proc.stdout.readline())
        assert 'error' not in out,str(out)[:280]
        return out['result']
    def call(tool,**args):
        return rpc('tools/call',name=tool,arguments=args)['structuredContent']
    def draw(name,*items,**kw):
        raw=sheet(*items,**kw)
        (d/name).write_bytes(raw)
        return dict(drawing=name,source_sha256=sha256(raw).hexdigest())
    def trace(file,code=None,**args):
        out=call('trace_dwg',**file,**args)
        assert not out['committed'] and out.get('error',{}).get('code')==code,str(out)[:510]
        return out
    try:
        if not modern:
            rpc('initialize',protocolVersion='2025-06-18')
            proc.stdin.write(b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
        tool=next(t for t in rpc('tools/list')['tools'] if t['name']=='trace_dwg')
        assert tool['annotations']['readOnlyHint'] and 'baseline' in tool['inputSchema']['properties']
        base=draw('plain.dxf',line('A',0,0,1,0),line('B',1.1,0,2,0),units=1)
        gap=trace(base)
        assert gap['findings']=={'POSSIBLE_GAP':1}
        detail=gap['items'][0]['detail']
        assert isclose(detail['gap_mm'],2.54)
        op=detail['candidate_operation']
        assert op['op']=='set_line' and op['old'][1]==[1.,0.]
        preview=call('revise',**base,operations=[op],dry_run=True)
        assert 'error' not in preview and not preview['committed'],preview
        copy=call('revise',**base,operations=[op],out='copy.dxf')
        assert copy['committed'] and copy['result_sha256']==preview['result_sha256'],copy
        result=trace(dict(drawing='copy.dxf',source_sha256=copy['result_sha256']),baseline=base)
        assert result['findings']=={} and isclose(result['difference']['length_m'],.00254)
        trace(dict(base,source_sha256='0'*64),'SOURCE_CHANGED')
        trace(base,'SOURCE_CHANGED',baseline=dict(base,source_sha256='0'*64))
        trace(base,'PATH_DENIED',baseline={'drawing':'../outside.dxf'})
        trace(base,'ARGUMENT',layers=['aa','AA'])
        trace(base,'ARGUMENT',min_pitch_mm=-1)
        trace(base,'ARGUMENT',mm_per_unit=1)
        trace(base,'ARGUMENT',window=[0,0,0,0])
        assert trace(base,layers=['missing'],baseline=base)['difference'] is None
        assert trace(base,gap_mm=2)['findings']=={}
        no_units=draw('unitless.dxf',line('A',0,0,10,0),units=0)
        trace(no_units,'UNITS_REQUIRED')
        assert trace(no_units,mm_per_unit=1000)['metrics']['length_m']==10
        a=line('A',0,0,100,0)
        b=line('B',102,0,200,0)
        c=line('C',104,-5,104,5)
        for group in ((a,b,c),(b,a,c),(line('A',0,0,100,0,extra=(102,'{ACAD_REACTORS',102,'}')),b),
            (a,b,record("INSERT",5,'D',8,'0',10,101,20,0,2,'Valve'))):
            notes=trace(draw('unsafe.dxf',*group))['items']
            proposals=[n['detail'] for n in notes if n['code']=='POSSIBLE_GAP']
            assert proposals and all(d['candidate_operation'] is None for d in proposals),notes
        lock=record('LAYER',2,'СО_Подача',70,4,62,7)
        assert trace(draw('locked.dxf',a,b,defs=lock))['items'][0]['detail']['candidate_operation'] is None
        hidden=draw('off.dxf',a,line('B',1,5,0,3,layer='T2'),defs=record('LAYER',2,'T2',62,-7))
        assert trace(hidden,layers=['СО_Подача','T2'],baseline=base)['difference'] is None
        t=trace(draw('tee.dxf',a,line('B',90,0,90,-10),line('C',100,0,100,40)),min_pitch_mm=16)
        assert t['findings']=={'CLOSE_TAPS':1} and t['items'][0]['detail']['distance_mm']==10
        # A multi-vertex route misses an existing junction, not two gaps.
        joint=[line('B',0,0,100,0),line('C',0,0,-100,0)]
        def trunk(y,tag=''):
            return poly('A',[(25,-350),(0,-350),(0,y)])+tag
        trial=draw('joint.dxf',trunk(-3),*joint)
        check=trace(trial)
        assert check['findings']=={'POSSIBLE_GAP':1}
        assert check['items'][0]['detail']['target_is_junction']
        assert not check['proposal']['restores_baseline']
        op=check['proposal']['operations'][0]
        assert op['op']=='set_polyline' and op['value']==[[25,-350],[0,-350],[0,0]]
        assert op['old'][-1]==[0,-3] and op['closed'] is False
        out=call('revise',**trial,operations=[op],out='joint_new.dxf')
        assert out['committed'] and not trace({'drawing':'joint_new.dxf'})['findings']
        # Application metadata must never be guessed or stripped.
        tag='1001\nEXTERNAL\n1000\nPIPE\n1070\n1\n'
        src=draw('tagged.dxf',trunk(-3,tag),*joint)
        clean=draw('matched.dxf',trunk(0,tag),*joint)
        for kw in ({},{'baseline':{'drawing':clean['drawing']}},{'baseline':dict(clean,window=[-500,-500,500,500])}):
            refused=trace(src,**kw)
            assert 'proposal' not in refused and refused['items'][0]['detail']['blocked_reason']=='xdata_requires_pinned_baseline'
        for mismatch in ([trunk(0,tag.replace('PIPE','OTHER')),*joint],
                         [trunk(0,tag),joint[0],line('C',0,0,-101,0)]):
            other=draw('mismatch.dxf',*mismatch)
            refused=trace(src,baseline=other)
            assert 'proposal' not in refused and refused['items'][0]['detail']['blocked_reason']=='baseline_mismatch',refused
        safe=trace(src,baseline=clean)
        assert safe['proposal']['restores_baseline'],safe
        recovered=call('revise',**src,operations=safe['proposal']['operations'],out='recovered.dxf')
        assert recovered['committed']
        assert (d/'recovered.dxf').read_bytes()==(d/'matched.dxf').read_bytes()
        assert sha256((d/'tagged.dxf').read_bytes()).hexdigest()==src['source_sha256']
        backwards=trace(draw('self.dxf',poly('A',[(0,0),(100,0),(40,0)])))
        assert isclose(backwards['metrics']['overlap_mm'],60)
        arc=record('ARC',5,'C',8,'T2',10,0,20,0,40,100,50,0,51,180)
        chord=line('B',-200,50,200,50,z=75)
        curved=draw('curves.dxf',arc,chord)
        cut=trace(curved,section='crossings')
        assert cut['metrics']['different_z_crossings']==cut['total']==2,cut
        assert isclose(cut['metrics']['length_m'],.1*pi+.4)
        assert trace(curved,window=[-100,0,100,90])['metrics']['routes']==0
        assert trace(curved,window=[-101,-1,101,101])['metrics']['routes']==1
        for sign in (-1,1):
            t=trace(draw('arc.dxf',poly('1',[(-100,0),(100,0)],sign),line('B',-150,-sign*80,150,-sign*80)))
            assert isclose(t['metrics']['length_m'],.1*pi+.3) and t['metrics']['crossings_xy']==2,t
        coincident=trace(draw('double.dxf',arc,record('ARC',5,'D',8,'T2',10,0,20,0,40,100,50,90,51,270)))
        assert isclose(coincident['metrics']['overlap_mm'],50*pi)
        lines=[line(f'{i+16:X}',i*50,0,i*50+20,0)for i in range(26)]
        dup=draw('many.dxf',*lines,*[s.replace('\n5\n','\n5\nF') for s in lines])
        for section,total in (('summary',26),('issues',26),('routes',52)):
            results=[];n=0
            while n is not None:
                page=trace(dup,section=section,offset=n)
                results.extend(page['items'])
                assert page['next'] is None or page['next']>n
                n=page['next']
            assert len(results)==total
        assert sha256((d/'plain.dxf').read_bytes()).hexdigest()==base['source_sha256']
        print('PASS', 'per-request' if modern else 'stdio', 'geometry, paging, units, read-only survey, copy and resurvey')
    finally:
        proc.stdin.close()
        assert proc.wait(timeout=12)==0

if __name__=='__main__':
    for modern in (False,True):
        with tempfile.TemporaryDirectory() as name:
            test(Path(sys.argv[1]).resolve(), Path(name), modern)
