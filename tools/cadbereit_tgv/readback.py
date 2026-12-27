"""Read back a tagged residential plan from the CAD entities, not the renderer.

Coordinates in mm. The independent room schedule and the design calculations are
inputs, never substitutes for measuring the delivered drawing. No layout is
modified. Missing/malformed geometry fails closed, including untagged duplicates
on dedicated service layers. The first fault includes a code for the issue log.
"""
from collections import defaultdict, Counter
from itertools import combinations, pairwise
from math import dist, isclose
import json

from shapely import Point, LineString, Polygon, STRtree, union_all, box
from .floor import parts, flat_id
from .routing import Pipe, collisions, line_length, projection

TOL = .01  # coordinate tolerance, mm
AREA = .1  # max symmetric difference, mm²


def check(ok, code, subject):
    if not ok:
        raise ValueError(f"{code}: {subject}")


def near(a, b, tol=TOL):
    return isclose(a, b, abs_tol=tol, rel_tol=0.)


def xy(v, o):
    return (v[0]-o[0], v[1]-o[1])


def centre(e, o):
    # A mirrored nested block can have a negative extrusion and negative OCS x.
    return xy(e.ocs().to_wcs(e.dxf.center), o)


def line(e, o):
    return LineString([xy(e.dxf.start, o), xy(e.dxf.end, o)])


def poly(e, o):
    check(e.dxftype() == 'LWPOLYLINE' and e.closed and not e.has_arc,
          'CONTOUR', e.dxf.handle)
    p = Polygon([xy(z, o) for z in e.vertices_in_wcs()])
    check(p.is_valid and p.area > AREA, 'CONTOUR', e.dxf.handle)
    return p


def same(a, b, code, label):
    area = a.symmetric_difference(b).area
    check(area <= AREA, code, f'{label}, difference {area:.3f} mm²')


def rows(items, key):
    result = {}
    for fields, e in items:
        k = key(*fields)
        check(k not in result, 'DUPLICATE', (fields, e.dxf.handle))
        result[k] = (fields, e)
    return result


def group_by_handle(doc):
    dedicated = {
        'A-WALL','CB-ROOM','CB-AREA','CB-VOID','CB-OPEN','CB-WALL',
        'CB-CHECK','A-MARK','OV-RAD','OV-T1','OV-T2','OV-IN','OV-AX','OV-EX'}
    hidden={'room':'CB-ROOM','lift':'CB-ROOM','gross':'CB-AREA','void':'CB-VOID',
            'opening':'CB-OPEN','envelope':'CB-WALL','niche':'CB-CHECK'}
    tags = defaultdict(list)
    for e in doc.modelspace():
        layer = e.dxf.layer
        special = (e.dxftype() == 'INSERT' and layer in ('A-SHAFT','A-GLASS','A-DOOR'))
        if not e.has_xdata('CADBEREIT'):
            check(layer not in dedicated and not special, 'UNTAGGED', (layer, e.dxf.handle))
            continue
        key, *fields = json.loads(e.get_xdata('CADBEREIT')[0].value)
        lay = doc.layers.get(layer)
        if key in hidden:
            check(layer==hidden[key] and not lay.dxf.plot, 'LAYER', (key,e.dxf.handle))
        else:
            check(not (e.dxf.invisible or lay.is_off() or lay.is_frozen() or not lay.dxf.plot),
                  'HIDDEN', (key, e.dxf.handle))
        tags[key].append((fields, e))
    check(doc.units == 4 and tags['room'] and tags['wall'], 'UNVERIFIED',
          'expected a CADBereit service plan in mm')
    return tags


def circle_disjoint(objects, code):
    for (a, x), (b, y) in combinations(objects.items(), 2):
        check(x.intersection(y).area <= AREA, code, (a, b))


def room_checks(q, geometry, heat, origins):
    h = origins['h']
    expected = geometry['rooms']
    loaded = {r['room_id']:r for r in heat['rooms']}
    declared = {k:poly(e, h) for k, (_,e) in rows(q['room'],lambda k,_:k).items()}
    lift = {k:poly(e, h) for k, (_,e) in rows(q['lift'],lambda k,_:k).items()}
    check(set(declared) == set(expected) == set(loaded) and len(loaded)==len(heat['rooms']),
          'A3', 'room set does not match the schedules')
    declared.update(lift)
    shafts = {i:poly(e,h) for i,(_,e) in rows(q['niche'],lambda i,k:i).items()}
    check(set(shafts)=={f['id'] for f in geometry['flats']}, 'V7','reserved niches')
    for (n,k),e in q['niche']:
        check(k in loaded and loaded[k]['kind']=='kitchen' and loaded[k]['flat']==n and
              declared[k].intersection(shafts[n]).length>0,'V7',f'niche in wrong apartment {n}')
    shell = union_all([poly(e,h) for _,e in q['envelope']])
    plugs = {k:poly(e,h) for k,(_,e) in rows(q['opening'],lambda k:k).items()}
    closed = union_all([*plugs.values(), *shafts.values()])
    check(near(closed.area,sum(t.area for t in [*plugs.values(), *shafts.values()]), AREA),
          'A5', 'overlapping holes or shafts')
    walls = {}
    for plan,o in origins.items():
        cuts = defaultdict(list)
        for (z,k),e in q['wall-hole']:
            if z == plan: cuts[k].append(poly(e,o))
        pieces = {}
        for (z,k),e in q['wall']:
            if z != plan: continue
            check(k not in pieces and e.dxf.layer=='A-WALL', 'A5', e.dxf.handle)
            pieces[k] = poly(e,o).difference(union_all(cuts.pop(k,[])))
        check(pieces and not cuts, 'A5','missing wall or stray hole')
        walls[plan] = union_all(list(pieces.values()))
        check(near(walls[plan].area, sum(p.area for p in pieces.values()), AREA),
              'A5', f'{plan} overlapping wall outlines')
        check(walls[plan].difference(shell).area <= AREA, 'A5', 'wall outside envelope')
        check(walls[plan].intersection(closed).area <= AREA, 'H1', 'wall crosses opening or shaft')
    same(walls['h'],walls['v'],'A5','different wall layouts')
    # Reconstruct the free regions from printable wall contours closed by plugs.
    recovered = list(parts(shell.difference(walls['h'].union(closed))))
    check(len(recovered)==len(declared),'A4',f'{len(recovered)} closed regions for {len(declared)} rooms')
    by_room = {}
    for k,target in declared.items():
        candidates=[p for p in recovered if p.covers(target.representative_point())]
        check(len(candidates)==1,'A4',k)
        same(candidates[0],target,'A4',k)
        by_room[k] = candidates[0]
    check(len({id(t) for t in by_room.values()})==len(recovered),'A4','duplicate room shells')
    axes = rows(q['gross'],lambda k:k)
    check(set(axes)==set(by_room), 'A4','missing axes')
    holes = defaultdict(list)
    for (k,),e in q['void']:
        holes[k].append(poly(e,h))
    check(set(holes).issubset(expected),'A4','unknown void')
    net=gross=apartments=0.
    for k,ref in expected.items():
        s=by_room[k]
        g=poly(axes[k][1],h).difference(union_all(holes[k]))
        same(s,Polygon(ref['points']),'A4',k)
        same(g,Polygon(ref['axes_points'],ref.get('axes_holes',[])),'A4',k)
        for a,b,c in [(s.area,ref['net'],loaded[k]['area_m2']),
                      (g.area,ref['axes'],loaded[k]['area_axes_m2'])]:
            check(near(a,b*1e6,AREA) and near(a,c*1e6,AREA),'A4',k)
        net+=s.area
        gross+=g.area
        if flat_id(k):apartments+=s.area
    check(near(net,heat['floor']['area_m2']*1e6,AREA) and
          near(gross,heat['floor']['area_axes_m2']*1e6,AREA),'A4','floor totals')
    bubbles=rows(q['bubble'],lambda k:k)
    captions=rows(q['label'],lambda k:k)
    check(set(bubbles)==set(captions)==set(expected),'A3','room label list')
    badges={}
    loads=rows(q['power'],lambda k:k)
    check(set(loads)==set(expected),'A4','missing load label')
    for k,(_,e) in captions.items():
        mark=bubbles[k][1]
        point=centre(mark,h)
        check(e.dxf.text==k and e.dxf.halign==1 and e.dxf.valign==2 and
              dist(point,xy(e.dxf.align_point,h))<TOL,'A3',k)
        badges[k]=Point(point).buffer(mark.dxf.radius)
        check(by_room[k].covers(badges[k]) and by_room[k].boundary.distance(badges[k])>=25-TOL,'A3',k)
        value=loads[k][1]
        check(value.dxf.text==str(round(loaded[k]['q_w'])) and
              value.dxf.halign==1 and value.dxf.valign==2 and near(value.dxf.rotation,0),'A4',f'load {k}')
        x,y=xy(value.dxf.align_point,h)
        a,b=66*len(value.dxf.text)+12,value.dxf.height*.601
        area=box(x-a,y-b,x+a,y+b)
        check(by_room[k].covers(area) and area.distance(badges[k])>=15-TOL,'A3',f'load on badge {k}')
        badges[k]=badges[k].union(area)
    return (dict(rooms=len(expected),lift_shafts=len(lift),closed_regions=len(recovered),
                 apartment_m2=apartments/1e6,common_m2=(net-apartments)/1e6,
                 net_m2=net/1e6,gross_m2=gross/1e6,labels=len(captions)),
            by_room,plugs,shafts,walls['h'],loaded,badges)


def opening_checks(q, origins, rooms, plugs, shafts, walls, loaded, badges):
    swings={}
    by_window={}
    left=set(plugs)
    graph=defaultdict(set)
    entrances=defaultdict(list)
    for plan,o in origins.items():
        unused=set(plugs)
        for (z,k,i,width),e in q['window']:
            if z!=plan:continue
            entries=[poly(a,o) for a in e.virtual_entities() if a.dxftype()=='LWPOLYLINE']
            check(len(entries)==1 and e.dxf.name=='W'+str(width),'H1',k)
            outline=entries[0]
            options=[j for j in unused if plugs[j].buffer(TOL).covers(outline)]
            check(len(options)==1,'H1',f'window {k}')
            j=options[0]
            hole=plugs[j]
            check(near(hole.intersection(rooms[k]).length,width) and
                  near(max(a-b for a,b in zip(outline.bounds[2:],outline.bounds[:2])),width),
                  'H1',f'wrong width or facade {k}')
            if plan=='h':
                check(i not in by_window,'H1',k)
                by_window[i]=(k,outline,j)
            else:
                check(i in by_window and (k,j)==(by_window[i][0],by_window[i][2]),'H1',k)
                same(outline,by_window[i][1],'H1',k)
            unused.remove(j)
        for (z,index,a,b,width,target),e in q['door']:
            if z!=plan:continue
            check(a in rooms and b in rooms and target in (a,b),'A1',(a,b))
            elements=list(e.virtual_entities())
            arcs=[x for x in elements if x.dxftype()=='ARC']
            leaves=[line(x,o) for x in elements if x.dxftype()=='LINE']
            check(len(arcs)==len(leaves)==1,'A6',index)
            arc=arcs[0]
            arm=leaves[0]
            hinge=centre(arc,o)
            check(near(arc.dxf.radius,width) and near(arm.length,width) and
                  near((arc.dxf.end_angle-arc.dxf.start_angle)%360,90) and
                  dist(arm.coords[0],hinge)<TOL and dist(arm.coords[1],xy(arc.end_point,o))<TOL,
                  'A6',f'door {index} leaf and arc mismatch')
            resting=LineString([hinge,xy(arc.start_point,o)])
            options=[k for k in unused if plugs[k].buffer(TOL).covers(resting)]
            check(len(options)==1,'A1',f'opening {index} {a}/{b}')
            j=options[0]
            unused.remove(j)
            hole=plugs[j]
            for k in (a,b):
                check(near(hole.intersection(rooms[k]).length,width),'A1',f'door {index} is not on {k} boundary')
            sweep=Polygon([hinge,*[xy(p,o) for p in arc.flattening(.02)]])
            check(sweep.difference(rooms[target].union(hole).buffer(TOL)).area<AREA,'A6',f'door {index} obstructed')
            check(sweep.intersection(walls).area<AREA and
                  all(sweep.intersection(t).area<=AREA for t in shafts.values()),
                  'V1',f'obstructed sweep {index}')
            if plan=='h':
                check(index not in swings,'A1','duplicate door')
                swings[index]=sweep
                graph[a].add(b)
                graph[b].add(a)
                fa,fb=flat_id(a),flat_id(b)
                if fa and fb:
                    check(fa==fb,'A1',f'door leads to another apartment {a}/{b}')
                elif fa or fb:
                    private,public=(a,b) if fa else (b,a)
                    check(loaded[private]['kind']=='passage' and not flat_id(public),
                          'A2',f'entry into {private}')
                    entrances[fa or fb].append(private)
            else:
                check(index in swings,'A1',index)
                same(swings[index],sweep,'A6',index)
        # Elevator openings are sliding. Every other wall plug must be justified.
        lift_rooms=[k for k in rooms if k not in loaded]
        check(len(unused)==len(lift_rooms),'A1',f'unmatched plugs {unused}')
        for k in lift_rooms:
            check(sum(rooms[k].intersection(plugs[j]).length>1 for j in unused)==1,
                  'A1',f'lift opening {k}')
        if plan=='h':left=unused
        else:check(left==unused,'A1','inconsistent plans')
    circle_disjoint(swings,'A6')
    for k,badge in badges.items():
        check(all(s.disjoint(badge) for s in swings.values()),'A3',f'badge on door {k}')
    flats=set(map(flat_id,loaded))-{0}
    for i in flats:
        check(len(entrances[i])==1,'A1',f'{i} has {len(entrances[i])} entrances')
        todo=list(entrances[i])
        seen=set()
        while todo:
            k=todo.pop()
            if k not in seen:
                seen.add(k)
                todo.extend(t for t in graph[k] if flat_id(t)==i)
        check(seen=={k for k in loaded if flat_id(k)==i},'A2',f'isolated rooms {i}')
    return dict(apartments=len(flats),doors=len(swings),windows=len(by_window),
                hall_entries=len(entrances),sliding_lifts=len(left)),swings,by_window


def measurement_audit(doc, layer_factors):
    """Distinguish model millimetres from linear dimensions displayed e.g. in m."""
    result = {name: [] for name in layer_factors}
    for dim in doc.modelspace().query('DIMENSION'):
        name = dim.dxf.layer
        if name not in layer_factors:
            continue
        what = f'{name} #{dim.dxf.handle}'
        check(dim.dimtype in (0, 1), 'UNITS', f'{what} not a linear dimension')
        check(dim.dxf.get('text','') in ('','<>'), 'UNITS', f'{what} fixed label')
        raw = dim.get_measurement()
        factor = dim.override().get('dimlfac',1.)
        check(0 < raw < float('inf') and 0 < factor and near(factor, layer_factors[name],1e-10),
              'UNITS', f'{what} DIMLFAC {factor}')
        result[name].append(raw*factor)
    for name, values in result.items():
        check(values, 'UNITS', f'{name} missing')
        values.sort()
    return {name: dict(count=len(seq),factor=layer_factors[name],displayed=seq)
            for name,seq in result.items()}


def grid_checks(q,origins,chains):
    data={}
    for plan,o in origins.items():
        spans=[]
        for (z,expected),e in q['measure']:
            if z!=plan:continue
            actual=e.get_measurement()
            check(near(actual,expected) and e.dxf.text in ('','<>'),'GRID',e.dxf.handle)
            spans.append(round(actual,4))
        labels=sorted([(s,tuple(round(t,3) for t in xy(e.dxf.align_point,o)))
                       for (z,s),e in q['grid'] if z==plan and s==e.dxf.text])
        check(labels and len(labels)==sum(z==plan for (z,_),e in q['grid']),'GRID','axis names')
        check(spans and (not chains or sorted(spans)==sorted(chains)),'GRID','dimension chains')
        data[plan]=(labels,sorted(spans))
    check(data['h']==data['v'],'GRID','axis alignment')
    return dict(axes_per_plan=len(labels),dimensions_per_plan=len(spans))


def _tubes(q, o, rooms, shafts, badges):
    lines=[]
    lengths={}
    levels=defaultdict(set)
    radii=[]
    obstacles=union_all(list(shafts.values()))
    labels=union_all(list(badges.values()))
    room_list=list(rooms.items())
    index=STRtree([p for k,p in room_list])
    for (group,circuit,kind,terminal),e in q['tube']:
        check(e.dxftype()=='LWPOLYLINE' and not e.closed and e.dxf.layer=='OV-'+circuit,
              'H3',e.dxf.handle)
        key=(group,circuit,kind,terminal)
        check(key not in lengths,'H3',key)
        path=projection(e,o)
        levels[circuit].add(e.dxf.elevation)
        for seg in e.virtual_entities():
            if seg.dxftype()=='ARC':radii.append(seg.dxf.radius)
        check(path.distance(obstacles)>=28-TOL,'H4',f'{key} in shaft')
        check(path.distance(labels)>15,'A3',f'{key} crosses label')
        for j in index.query(path):
            k,r=room_list[j]
            if flat_id(k) and str(flat_id(k))!=group:
                check(path.intersection(r).length<TOL,'H4',f'{key} enters apartment {k}')
        lengths[key]=(line_length(e)/1000,path)
        lines.append((Pipe(group,circuit,kind,[],terminal),path))
    conflicts,crossings,nearby=collisions(lines,32)
    check(not conflicts,'H3',conflicts[:5])
    check(not nearby,'H2',nearby[:5])
    check(set(levels)=={'T1','T2'} and all(len(v)==1 for v in levels.values()),
          'H4','missing or inconsistent pipe levels')
    z={k:next(iter(v)) for k,v in levels.items()}
    check(not crossings or z['T1']-z['T2']>=60-TOL,'H4',f'crossings without vertical separation {z}')
    check(not radii or min(radii)>=128-TOL,'H4','bend radius')
    return lengths,dict(polylines=len(lines),projection_crossings=len(crossings),
                         levels_mm=z,min_bend_mm=round(min(radii),5) if radii else None,
                         total_m=sum(m for m,p in lengths.values()))


def _connections(q, o, heat, rooms, swings, windows, pipes):
    radiators={r['key']:r for r in heat['radiators']}
    roster=sorted({r['model'] for r in radiators.values()},
                  key=lambda label:tuple(map(int,label.split()[1].split('-'))))
    names=rows(q['position'],lambda k,_:k)
    panels=rows(q['panel'],lambda k,*_:k)
    check(set(panels)==set(radiators)==set(names),'H1','panel inventory')
    panels_seen={}
    centers=[]
    seen_windows=set()
    for k,((_,room,width,model),block) in panels.items():
        ref=radiators[k]
        check((room,width,model)==(ref['room_id'],ref['width_mm'],ref['model']),
              'H1',k)
        node=names[k][1]
        check(node.dxf.text=='Р'+str(roster.index(model)+1) and
              rooms[room].covers(Point(xy(node.dxf.align_point,o))),'H1',f'panel label {k}')
        entities=list(block.virtual_entities())
        boxes=[poly(e,o) for e in entities if e.dxftype()=='LWPOLYLINE']
        check(len(boxes)==1 and rooms[room].covers(boxes[0]),'H1',f'panel outside {k}')
        box=boxes[0]
        panels_seen[k]=box
        check(all(s.disjoint(box) for s in swings.values()),'H1',f'door hits {k}')
        check(near(box.area,160*width,AREA),'H1',f'panel width {k}')
        if ref['window_mm']:
            matches=[]
            for w,(r,window,j) in windows.items():
                if r!=room:continue
                dx=window.bounds[2]-window.bounds[0]
                dy=window.bounds[3]-window.bounds[1]
                dim=0 if dx>dy else 1
                if (near(max(dx,dy),ref['window_mm']) and
                    near(box.centroid.coords[0][dim],window.centroid.coords[0][dim]) and
                    near(box.bounds[dim+2]-box.bounds[dim],width) and box.distance(window)<500):
                    matches.append(w)
            check(len(matches)==1 and matches[0] not in seen_windows,'H1',f'panel not at window {k}')
            seen_windows.add(matches[0])
        # Locate the actual projecting connectors, not the INSERT centre or its metadata.
        terminals=[]
        for e in entities:
            if e.dxftype()!='LINE':continue
            ln=line(e,o)
            if box.distance(Point(ln.coords[-1]))>TOL:
                check(box.boundary.distance(Point(ln.coords[0]))<TOL,'H2',k)
                terminals.append(ln.coords[-1])
        check(len(terminals)==2,'H2',f'number of ports {k}')
        centers.append(dist(*terminals))
        check(near(centers[-1],100),'H2',f'{k}: pitch {centers[-1]}')
        group=str(ref['flat'] or 'МОП-'+str(ref['section']))
        for c,goal in zip(('T2','T1'),terminals):
            key=(group,c,'tail',k)
            check(key in pipes and dist(pipes[key][1].coords[-1],goal)<TOL,
                  'H5' if not ref['flat'] else 'H2',f'unconnected {key}')
    circle_disjoint(panels_seen,'H1')
    check(len(seen_windows)==len(windows),'H1','windows without panels')
    return dict(panels=len(panels),ports=len(centers)*2,port_pitch_mm=min(centers))


def _supply(q,o,heat,pipes,walls,swings,rooms):
    ports=rows(q['port'],lambda _,i,c:(i,c))
    cabinets=rows(q['cabinet'],lambda code,*_:code)
    ids=rows(q['cabinet-id'],lambda code:code)
    design={c['code']:c for c in heat['collectors']}
    check(set(ids)==set(design),'H5','cabinet labels')
    check(set(cabinets)==set(design),'H5','cabinet list')
    check(len(ports)==2*len(heat['flats']),'H5','port count')
    for code,((_,*order),e) in cabinets.items():
        body=poly(e,o)
        check(body.intersection(walls).area<AREA and all(body.disjoint(s) for s in swings.values()),
              'H5',f'obstructed {code}')
        check(sorted(order)==sorted(design[code]['flats']),'H5',code)
        tag=ids[code][1]
        x,y=xy(tag.dxf.align_point,o)
        w=325 if len(code)>2 else 255
        footprint=box(x-w,y-160,x+w,y+160)
        check(tag.dxf.text==code and tag.dxf.halign==1 and tag.dxf.valign==2 and
              any(not flat_id(k) and g.covers(body) and g.covers(footprint) for k,g in rooms.items()) and
              35<body.distance(footprint)<1000 and all(footprint.disjoint(t) for t in swings.values()) and
              all(footprint.distance(path)>15 for _,path in pipes.values()),'A3',f'cabinet label {code}')
        for c in ('T1','T2'):
            points=[]
            for i in order:
                check((i,c) in ports and ports[i,c][0][0]==code,'H5',(code,i,c))
                pt=centre(ports[i,c][1],o)
                main=(str(i),c,'main','')
                check(body.boundary.distance(Point(pt))<TOL and main in pipes and
                      dist(pt,pipes[main][1].coords[0])<TOL,'H5',main)
                points.append(pt[0])
            check(points==sorted(points),'H5',f'port order {code}')
    risers=rows(q['riser'],lambda *fields:tuple(fields))
    expected={(group,c,t) for group,c,kind,t in pipes if not group.isdecimal()}
    check(set(risers)==expected,'H5','common risers')
    for (group,c,terminal),(_,e) in risers.items():
        pt=centre(e,o)
        check(walls.distance(Point(pt))>=e.dxf.radius and
              dist(pt,pipes[group,c,'tail',terminal][1].coords[0])<TOL,
              'H5',f'disconnected {terminal} {c}')


def _water(heat, pipes, pitch=100.):
    min_tee=float('inf')
    # Split each physical header at the measured tees. Reconstruct the served
    # terminals on both sides. Match *each* hydraulic section, not just totals.
    actual={}
    spans={}
    for (group,c,kind,k),(length,path) in pipes.items():
        if kind!='tail':continue
        side='supply' if c=='T1' else 'return'
        actual[group,side,kind,(k,)]=length
        spans[k,side]=length
    for (group,c,kind,k),(length,hdr) in pipes.items():
        if kind!='header':continue
        side='supply' if c=='T1' else 'return'
        trunk=(group,c,'main','')
        check(trunk in pipes and near(hdr.length,length*1000),'H4',trunk)
        main,tube=pipes[trunk]
        tap=Point(tube.coords[-1])
        check(hdr.distance(tap)<TOL,'H4',f'detached trunk {group}')
        start=hdr.project(tap)
        targets={}
        for (i,u,t,name),(m,p) in pipes.items():
            if (i,u,t)!=(group,c,'tail'):continue
            pt=Point(p.coords[0])
            check(hdr.distance(pt)<TOL,'H4',f'detached tail {name}')
            targets[name]=hdr.project(pt)
            spans[name,side]+=main+abs(targets[name]-start)/1000
        actual[group,side,'main',tuple(sorted(targets))]=main
        junctions=sorted([start,*targets.values()])
        check(near(junctions[0],0) and near(junctions[-1],hdr.length),'H4','unused header')
        for x,y in pairwise(junctions):
            min_tee=min(min_tee,y-x)
            check(y-x>=max(pitch,40)-TOL,'H2',f'tee pitch {group} {c} {y-x}')
            mid=(x+y)/2
            served=tuple(sorted(t for t,at in targets.items() if min(at,start)<mid<max(at,start)))
            check(served,'H4','isolated branch')
            actual[group,side,'header',served]=(y-x)/1000
    for r in heat['radiators']:
        for side in ('supply','return'):
            check(near(spans[r['key'],side],r[side+'_m'],1e-5),'H5',r['key'])
    check(len(actual)==len(heat['segments']),'H5','hydraulic section count')
    for section in heat['segments']:
        key=(str(section['flat']),section['direction'],section['kind'],
             tuple(sorted(section['terminals'])))
        check(key in actual and near(section['length_m'],actual.pop(key),1e-5),
              'H5',f'section {section["id"]} {key}')
    check(not actual and near(sum(m for m,_ in pipes.values()),
                              sum(r['length_m'] for r in heat['segments']),1e-5),
          'H5','physical pipe length')
    common=[m for (g,*_),(m,p) in pipes.items() if not g.isdecimal()]
    return dict(segments=len(heat['segments']),min_tee_mm=min_tee if spans and min_tee<float("inf") else None,common_branches=len(common),common_m=sum(common))


def heating_checks(q,o,heat,rooms,shafts,walls,badges,swings,windows):
    pipes,summary=_tubes(q,o,rooms,shafts,badges)
    summary.update(_connections(q,o,heat,rooms,swings,windows,pipes))
    _supply(q,o,heat,pipes,walls,swings,rooms)
    summary.update(_water(heat,pipes))
    return summary


def air_checks(doc,q,o,rooms,shafts,walls,loaded,swings,vent):
    supplied=rows(q['inlet'],lambda k,*_:k)
    check(set(supplied)=={k for k,r in loaded.items() if r['supply_m3_h']>0},'V2','inlet rooms')
    for k,((_,volume,diameter),e) in supplied.items():
        check(near(volume,loaded[k]['supply_m3_h']) and 0<volume<=75 and diameter==125,
              'V2',f'supply quantity {k}')
        geometry=[poly(t,o) for t in e.virtual_entities() if t.dxftype()=='LWPOLYLINE']
        check(len(geometry)==2 and wall_covers(walls,geometry[0]) and
              rooms[k].buffer(TOL).covers(geometry[1]),'V2',f'inlet outside wall or room {k}')
    stacks=rows(q['stack'],lambda i,*_:i)
    labels=rows(q['stack-id'],lambda i:i)
    outlets=rows(q['grille'],lambda i,kind,*_:(i,kind))
    marks=rows(q['grille-id'],lambda i,kind,k:(i,kind))
    check(set(marks)==set(outlets),'V2','missing grille labels')
    axes=rows(q['duct'],lambda i,j,*_:(i,j))
    steel=defaultdict(list)
    for (n,),e in q['duct-wall']:
        steel[n].append(poly(e,o))
    check(set(stacks)==set(shafts)==set(labels)==set(steel)==set(map(int,vent['systems'])),
          'V7','system inventory')
    check(len(outlets)==3*len(stacks) and len(axes)==4*len(stacks),'V4','outlet or duct count')
    # The hidden reservation is insufficient. Verify exposed casing sides on the printed plan.
    edges=[LineString([xy(p,o) for p in e.vertices_in_wcs()])
           for e in doc.modelspace().query('LWPOLYLINE[layer=="A-SHAFT"]') if not e.closed]
    casing=walls.boundary.union(union_all(edges)).buffer(TOL)
    sweeps=union_all(list(swings.values()))
    flow=0
    lengths=defaultdict(float)
    for n,((_,kd,sd,volume),block) in stacks.items():
        ref=vent['systems'][str(n)]
        names={r['kind']:k for k,r in loaded.items() if r['flat']==n}
        branch=ref['branches']
        check(near(ref['flow'],volume) and
              near(volume,sum(f[1] for k,(f,e) in supplied.items() if flat_id(k)==n)) and
              near(volume,sum(f[3] for (i,k),(f,e) in outlets.items() if i==n)),
              'V2',f'flow VE{n}')
        flow+=volume
        caption=labels[n][1]
        check(caption.dxf.text==f'ВЕ{n}' and rooms[names['kitchen']].contains(
            Point(xy(caption.dxf.align_point,o))),'V2',f'system label {n}')
        reserve=shafts[n]
        check(casing.covers(reserve.boundary),'V7',f'casing missing VE{n}')
        entities=list(block.virtual_entities())
        boxes=sorted([poly(e,o) for e in entities if e.dxftype()=='LWPOLYLINE'], key=lambda p:p.area)
        check(len(boxes)==2,'V7',f'block VE{n}')
        main,clear=boxes
        check(near(clear.area,600*1000,AREA) and near(main.area,400*500,AREA)
              and clear.contains(main) and reserve.contains(clear) and
              reserve.disjoint(sweeps),'V1',f'VE{n} niche or door conflict')
        same(clear.buffer(60,join_style='mitre'),reserve,'V7',f'niche VE{n}')
        round_ducts=[(centre(e,o),2*e.dxf.radius) for e in entities if e.dxftype()=='CIRCLE']
        check(len(round_ducts)==2,'V7',f'satellites VE{n}')
        outline=[]
        lines=[]
        for j,index in enumerate((6,2,1,4)):
            fields,e=axes[n,j]
            diameter=1000*branch[index]['dh']
            check(near(fields[-1],diameter),'V4',f'VE{n} branch {j}')
            path=line(e,o)
            check(path.is_simple and path.length>TOL,'V5',f'degenerate axis {n},{j}')
            lines.append(path)
            outline.append(path.buffer(diameter/2,cap_style='flat'))
        target=union_all(outline)
        check(near(sum(p.area for p in steel[n]),target.area,AREA),'V4',f'VE{n} duplicate or wrong width')
        same(union_all(steel[n]),target,'V4',f'VE{n} measured duct width')
        check(target.disjoint(sweeps),'V1',f'VE{n} ducts hit door')
        check(near(lines[1].length/1000,ref['common_m'],1e-6) and
              near(branch[2]['length']-branch[7]['length'],ref['common_m'],1e-6) and
              near(branch[2]['q'],branch[1]['q']+branch[4]['q']),'V5',f'shared sanitary take-off {n}')
        lengths['common']+=lines[1].length/1000
        check(dist(lines[1].coords[-1],lines[2].coords[0])<TOL and
              dist(lines[1].coords[-1],lines[3].coords[0])<TOL,
              'V5',f'disconnected tee VE{n}')
        for j,d,expected in ((0,kd,branch[7]),(1,sd,branch[2])):
            c=lines[j].coords[0]
            m=[a for point,a in round_ducts if dist(c,point)<TOL]
            check(len(m)==1 and near(m[0],d) and near(m[0],expected['dh']*1000),
                  'V7',f'satellite VE{n}/{j}')
            disk=Point(c).buffer(m[0]/2)
            check(clear.contains(disk) and disk.disjoint(main) and disk.disjoint(walls),
                  'V7',f'VE{n} satellite in wall')
        for role,idx,bidx in [('kitchen',0,6),('bath',2,1),('wc',3,4)]:
            (_,_,k,volume,diameter,grid),insert=outlets[n,role]
            measured=lines[idx].length/1000
            named,caption=marks[n,role]
            key={'kitchen':'К','wc':'У','bath':'В'}[role]+str(volume)
            loc=Point(xy(caption.dxf.align_point,o))
            check(named[2]==k and caption.dxf.text==key and rooms[k].contains(loc)
                  and loc.distance(Point(xy(insert.dxf.insert,o)))<1650,'V2',f'grille label {k}')
            lengths[role]+=measured
            expected=branch[bidx]
            check(near(measured,expected['length'],1e-6) and
                  near(measured,ref['ducts'][role],1e-6),'V5',f'VE{n} {role} {measured} m')
            check(near(expected['dh']*1000,diameter) and expected['q']==volume and
                  branch[bidx-1]['size']==f'РВ1-{grid}×{grid}','V4',f'{k} schedule')
            tip=lines[idx].coords[-1]
            arrows=[poly(e,o) for e in insert.virtual_entities()
                    if e.dxftype()=='LWPOLYLINE' and len(e)==3]
            code='V3' if role=='wc' else 'V2'
            check(len(arrows)==1 and dist(xy(insert.dxf.insert,o),tip)<TOL and
                  arrows[0].boundary.distance(Point(tip))<TOL,code,f'detached grille {k}')
            check(k==names[role] and rooms[k].buffer(TOL).covers(arrows[0]),
                  code,f'grille not in {k}')
            check(arrows[0].disjoint(sweeps),'V1',f'door hits grille {k}')
            delta=xy(arrows[0].centroid.coords[0],tip)
            u=xy(tip,lines[idx].coords[0])
            check(delta[0]*u[0]+delta[1]*u[1]>0 and abs(delta[1]*u[0]-delta[0]*u[1])<TOL,
                  code,f'grille faces wrong way {k}')
    check(flow==vent['flow_floor'],'V2','air balance')
    return dict(inlets=len(supplied),stacks=len(stacks),outlets=len(outlets),ducts=len(axes),
                air_m3_h=flow,branch_totals_m=dict(lengths),satellites=2*len(stacks))


def wall_covers(wall, sleeve):
    return sleeve.difference(wall).area<AREA


def pressure_checks(vent):
    counts=Counter()
    after=Counter()
    valve_paths=0
    worst_after=0.
    by_system={}
    worst=0.
    paths=0
    negative=0
    minimums={}
    for n,system in vent['systems'].items():
        values=system['validation']
        check(len(values)==len(system['shafts']) and len(values)*vent['flow_floor']==vent['flow_house'],
              'V6',f'height VE{n}')
        floors=[]
        branches=system['branches']
        check(len(branches)==8 and near(branches[2]['length'],branches[7]['length']+system['common_m'],1e-6)
              and near(branches[2]['q'],branches[1]['q']+branches[4]['q']),'V6',f'shared feed VE{n}')
        for e in system['shafts'][:-1]:
            s=e['size']
            dims=sorted(map(int,s.split("×"))) if '×' in s else [int(s[1:])]*2
            check(len(dims)==2 and dims[0]<=400 and dims[1]<=500,'V7',f'oversize riser VE{n}')
        for t in branches+system['shafts']:
            check(near(t['zeta'],sum(t['coefficients'].values()),1e-8) and
                  near(t['local'],t['zeta']*t['dynamic'],1e-8) and t['local']>=0,
                  'V6',f'VE{n} section {t["mark"]}')
        for j,row in enumerate(values):
            balance={}
            check(row['floor']==j+1,'V6',f'floor VE{n}')
            for name,ids in [('Ванна',(0,1,2)), ('Кухня',(5,6,7)), ('Уборная',(3,4,2))]:
                detail=row['paths'][name]
                run=[branches[i] for i in ids]+system['shafts'][j:]
                local=sum(t['dynamic']*sum(t['coefficients'].values()) for t in run)
                friction=sum(t['dp'] for t in run)
                result=row['available']-friction-local
                check(local>0 and near(detail['local'],local,1e-6) and
                      near(detail['friction'],friction,1e-6) and
                      near(detail['balance_after_local'],result,1e-6),
                      'V6',f'VE{n}, floor {j+1}, {name}: local pressure loss')
                balance[name]=result
                negative+=int(result<0)
                paths+=1
                residual=result-2*system['intake_dynamic']
                valve_paths+=int(residual<0)
                worst_after=min(worst_after,residual)
                check(near(sum(t['length'] for t in run),detail['length'],1e-6),'V5',f'path VE{n}')
                for z in ('1','2','4'):
                    value=result-float(z)*system['intake_dynamic']
                    check(near(value,detail['sensitivity'][z],1e-6),'V6',f'inlet VE{n}')
            worst=min(worst,*balance.values())
            check(near(row['minimum'],min(balance.values()),1e-6) and
                  near(row['minimum'],balance[row['critical']],1e-6),'V6','critical path')
            if min(balance.values())-2*system['intake_dynamic']<0:
                after[j+1]+=1
            if min(balance.values())<0:
                floors.append(j+1)
                counts[j+1]+=1
        check(floors==system['deficit_floors'],'V6',f'VE{n} deficit floors')
        by_system[n]=floors
        minimums[n]=max(0.,max(-r['minimum'] for r in values))
    return dict(paths=paths,negative_paths=negative,negative_flats=sum(counts.values()),
                valve_zeta=2,negative_flats_with_inlet=sum(after.values()),negative_paths_with_inlet=valve_paths,
                negative_floors_with_inlet=dict(after),max_deficit_pa_with_inlet=-worst_after,
                negative_by_floor=dict(counts),negative_floors_by_system=by_system,
                required_extra_pa_before_inlet=minimums,max_deficit_pa_before_inlet=-worst)


def air_diagram(doc,vent,*,prefix='VE95'):
    """Check that the plotted riser and the plan use identical physical feed lengths."""
    m=doc.modelspace()
    system=vent['systems'][vent['main'].removeprefix('ВЕ')]
    ducts=[line(e,(0,0)) for e in m if e.dxf.layer==prefix+'-DUCT' and e.dxftype()=='LINE']
    grilles=[e for e in m if e.dxftype()=='INSERT' and e.dxf.name==prefix+'-GRILLE']
    mains=sorted([line(e,(0,0)) for e in m if e.dxf.layer==prefix+'-MAIN' and e.dxftype()=='LINE'],
                 key=lambda x:x.bounds[1])
    check(len(grilles)==3*len(mains) and len(mains)==len(system['shafts']),'V5','diagram inventory')
    for lower,upper in pairwise(mains):
        check(lower.distance(upper)<TOL,'V5','riser discontinuity')
    by_level=defaultdict(list)
    for insert in grilles:
        face=xy(insert.dxf.insert,(0,0))
        connected=[t for t in ducts if t.boundary.distance(Point(face))<TOL]
        check(len(connected)==1,'V5',f'detached diagram grille {face}')
        run=connected[0]
        role={0:'kitchen',180:'bath',45:'wc',90:'wc',135:'wc'}.get(round(insert.dxf.rotation)%360)
        check(role is not None and near(run.length,system['ducts'][role]*1000),
              'V5',f'diagram feed {role}')
        connection=max(run.coords,key=lambda point:dist(point,face))
        by_level[round(connection[1],3)].append((role,connection))
    check(len(by_level)==len(mains),'V5','riser floor connections')
    for (level,feeds),main,section in zip(sorted(by_level.items()),mains,system['shafts'],strict=True):
        check(near(main.length,section['length']*1000),'V5','riser length')
        points=dict(feeds)
        check(set(points)=={'kitchen','bath','wc'} and dist(points['wc'],points['bath'])<TOL,
              'V5','sanitary tee')
        for role,idx in [('kitchen',7),('bath',2)]:
            p=points[role]
            shared=0.
            if role=='bath' and system['common_m']>0:
                links=[l for l in ducts if l.boundary.distance(Point(p))<TOL and
                       near(l.length,system['common_m']*1000) and near(l.bounds[3],l.bounds[1])]
                check(len(links)==1,'V5','tee to satellite')
                p=max(links[0].coords,key=lambda q:dist(q,p))
                shared=links[0].length
            riser=[l for l in ducts if l.boundary.distance(Point(p))<TOL and l.bounds[3]>level+TOL]
            check(len(riser)==1,'V5',f'satellite {role}')
            top=max(riser[0].coords,key=lambda point:point[1])
            entry=Point(main.coords[0])
            arms=[z for z in ducts if z.boundary.distance(Point(top))<TOL and z.boundary.distance(entry)<TOL]
            check(len(arms)==1 and near(arms[0].length+riser[0].length+shared,system['branches'][idx]['length']*1000),
                  'V5',f'satellite arm {role}')
    dims=[e.get_measurement() for e in m if e.dxf.layer==prefix+'-DIM' and e.dxftype()=='DIMENSION']
    check(sum(near(z,1000*vent['levels']['step']) for z in dims)==len(mains),
          'GRID','floor heights')
    return dict(levels=len(mains),grilles=len(grilles),dimensions=len(dims))


def verify(doc, geometry, heat, vent, *, origins, chains=None, diagram_prefix=None):
    """Measure paired overlaid plans at the given paper-independent WCS origins."""
    q=group_by_handle(doc)
    report,rooms,plugs,shafts,walls,loaded,badges=room_checks(q,geometry,heat,origins)
    openings,swings,windows=opening_checks(q,origins,rooms,plugs,shafts,walls,loaded,badges)
    report.update(openings)
    report.update(grid_checks(q,origins,chains))
    heating=heating_checks(q,origins['h'],heat,rooms,shafts,walls,badges,swings,windows)
    air=air_checks(doc,q,origins['v'],rooms,shafts,walls,loaded,swings,vent)
    air.update(pressure_checks(vent))
    for f in geometry['flats']:
        n=f['id']
        a=vent['flats'][n-1]
        net=sum(p.area for k,p in rooms.items() if flat_id(k)==n)/1e6
        living=sum(p.area for k,p in rooms.items() if flat_id(k)==n and loaded[k]['kind']=='living')/1e6
        check(near(net,f['total'],1e-6) and near(net,a['total'],1e-6) and
              near(living,f['living'],1e-6) and near(living,a['living'],1e-6) and
              f['flow']==a['balanced'],'A4',f'stale ventilation model {n}')
    if diagram_prefix is not None:
        air['diagram']=air_diagram(doc,vent,prefix=diagram_prefix)
    warnings=[]
    if air['negative_flats']:
        warnings.append(dict(code="VENT_DEFICIT", before_inlet=True,
                             apartments=air['negative_flats'],paths=air['negative_paths'],
                             message='Расчётное давление недостаточно. Дефицит показан до учёта притока.'))
    if air['negative_flats_with_inlet']:
        warnings.append(dict(code="VENT_INTAKE_DEFICIT",before_inlet=False,valve_zeta=air['valve_zeta'],
                         apartments=air['negative_flats_with_inlet'],paths=air['negative_paths_with_inlet'],
                         message="При заданном сопротивлении приточных клапанов есть дефицит тяги."))
    return dict(geometry=report,heating=heating,ventilation=air,warnings=warnings,
                geometry_verified=True,engineering_status='review_required' if warnings else 'calculated')
