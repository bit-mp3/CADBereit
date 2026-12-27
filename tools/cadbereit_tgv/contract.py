"""Embed independent calculation targets for the native CADBereit verifier.

CADBEREIT is a short object identifier. CADBEREIT_PLAN contains only data,
never code. The payload is bounded and distributed over existing non-plot
contours. It requires no additional files when the DWG is handed to others.
"""
import base64
from collections import defaultdict
import json
from math import isclose
from .floor import require

APP='CADBEREIT_PLAN'
VERSION='cadbereit.tgv/1'


def schedule(floor, cores, heat, vent, site, origins, levels, *, min_bend=128, pitch=100, pipe=16,
             default_valve=2., added_pressure=0., scales=(), equipment=None,
             depths_mm=(-45.,-105.),pipe_clearance=32.,diagram_prefix=None):
    """Use calculated lengths, areas and flows, not a second list of plotted dimensions."""
    rooms={r['room_id']:dict(flat=r['flat'],hall=r['kind']=='passage',net=r['area_m2'],
           gross=r['area_axes_m2'],air=r['supply_m3_h'],heat=r['q_emit_w'],load=r['q_w']) for r in heat['rooms']}
    require(len(rooms)==len(heat['rooms']),'duplicate room numbers in calculation')
    panels={p['key']:dict(room=p['room_id'],width=p['width_mm'],power=p['q_w'],window=p['window_mm'],
            t1=p['supply_m'],t2=p['return_m']) for p in heat['radiators']}
    require(len(panels)==len(heat['radiators']),'duplicate radiator ids in calculation')
    groups=defaultdict(lambda:[0.,0.])
    for s in heat['segments']:
        direction=('supply','return').index(s['direction'])
        groups[str(s['flat'])][direction]+=s['length_m']
    systems={}
    for core in cores:
        n=str(core.number)
        s=vent['systems'][n]
        paths=[]
        for row in s['validation']:
            data=row['paths']
            require(len(data)==len(core.outlets),'missing extraction path '+n)
            paths.append([[round(v,8) for v in (row['available'],p['friction'],p['local'],p['balance_after_local'])]
                          for p in data.values()])
        branches=s['branches']
        choices={'kitchen':(5,6),'wc':(3,4),'bath':(0,1)}
        outlets={}
        for outlet in core.outlets:
            g,b=choices[outlet.kind]
            d=round(1000*branches[b]['dh'],6)
            gr=int(branches[g]['size'].split('-')[-1].split('×')[0])
            require(d==outlet.diameter and gr==outlet.grid, f'duct/terminal diameter discrepancy {outlet.room}')
            require(isclose(s['ducts'][outlet.kind],outlet.length,abs_tol=1e-6),'stale shaft lengths '+n)
            outlets[outlet.kind]=dict(room=outlet.room,flow=outlet.flow,diameter=d,grid=gr,length=s['ducts'][outlet.kind])
        require(isclose(s["common_m"],core.common_m) and isclose(branches[2]['q'],75.) and
                isclose(branches[2]["length"],s["common_m"]+branches[7]["length"]) and
                isclose(branches[2]["dh"]*1000,core.sanitary_d) and isclose(branches[7]["dh"]*1000,core.kitchen_d),
                'shared duct or satellite mismatch '+n)
        systems[n]=dict(flow=s['flow'],intake_dynamic=s['intake_dynamic'],outlets=outlets,paths=paths,
                        common_m=s["common_m"],kitchen_d=core.kitchen_d,sanitary_d=core.sanitary_d)
    require(len(depths_mm)==2 and depths_mm[0]-depths_mm[1]>=max(pipe,60) and pipe_clearance>=pipe,
            'unsafe separation in service plan')
    shape={'depths_mm':list(depths_mm),'pipe_clearance':pipe_clearance,'rooms':rooms,'panels':panels,'groups':groups,'systems':systems,
           'levels':levels,'scales':list(scales),'origin_h':origins['h'],'origin_v':origins['v'],
           'doors':len(floor.doors),'windows':len(floor.windows),'openings':len(floor.holes),
           'min_bend':min_bend,'pitch':pitch,'diameter':pipe,'valve_zeta':default_valve,
           'added_pa':added_pressure,'heat_w':heat['floor']['q_emit_w'],'floor_flow':heat['floor']['supply_m3_h']}
    if diagram_prefix is not None:
        key=vent['main'].removeprefix('ВЕ')
        riser=vent['systems'][key]
        require(len(riser['shafts'])==levels,'floor count differs from diagram')
        shape['diagram']=dict(system=key,prefix=diagram_prefix,
             heights=[z['length'] for z in riser['shafts']],
             satellite=riser['branches'][7]['length'],step=vent['levels']['step'])
    if site:
        shape['district']=dict(lengths=[r['length_m'] for r in site['sections']],
                              total=site['network']['route_m'],equipment=equipment or {
                                'TS-KAMERA':int(site['network']['chambers']),
                                'TS-BK':len(site['boiler']['modules_mw']),'TS-GRP':1})
    return dict(schema=VERSION,**shape)


def embed(doc,data):
    if APP not in doc.appids: doc.appids.new(APP)
    carriers=[e for e in doc.modelspace() if e.dxf.layer=='CB-ROOM' and e.has_xdata('CADBEREIT')]
    encoded=json.dumps(data,ensure_ascii=False,allow_nan=False,sort_keys=True,separators=(',',':')).encode('utf-8')
    text=base64.b64encode(encoded).decode('ascii')
    items=[text[i:i+200] for i in range(0,len(text),200)]
    require(len(items)<=min(2048,len(carriers)*25),'too few room contours for schedule')
    for i,elem in enumerate(carriers):
        chunks=[(1000,f'CB1:{j}:{len(items)}:'+items[j]) for j in range(i,len(items),len(carriers))]
        if chunks:elem.set_xdata(APP,chunks)
    return len(items)
