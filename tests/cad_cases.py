"""Headless end-to-end coverage of the original CAD tools over MCP stdio.

Run python tests/cad_cases.py EXE to exercise CADBereit with --cad-full.
Use --reference for the original AutoCAD MCP Pro 1.7 installation.
All drawings live in a temporary directory, using the ezdxf engine only.
"""
import base64
import hashlib
from io import BytesIO
import json
import math
from pathlib import Path
import sys
import tempfile

import ezdxf
from PIL import Image

from cad_inventory import connection, require


def check_dxf(path):
    doc = ezdxf.readfile(path)
    require(doc.header['$INSUNITS'] == 4, f'{path.name} lost millimetre units')
    audit = doc.audit()
    require(not audit.errors and not audit.fixes, f'{path.name}: {audit.errors} {audit.fixes}')
    return doc


def check_png(source):
    with Image.open(source) as image:
        require(image.format == 'PNG' and min(image.size) >= 100, 'Malformed PNG')
        low, high = image.convert('L').getextrema()
        require(high > low, 'Blank preview')
        return dict(width=image.width, height=image.height)


def exercise(rpc, root):
    methods = set()
    calls = 0

    def file(name):
        return str(root / name)

    def c(tool, **kw):
        nonlocal calls
        raw = rpc('tools/call', dict(name=tool, arguments=kw))
        require(not raw.get('isError'), f'{tool}: {str(raw.get("content"))[:400]}')
        if tool in {'view_screenshot', 'view_zoom_and_screenshot'}:
            img = raw['content'][0]
            require(img['type'] == 'image', tool)
            ans = check_png(BytesIO(base64.b64decode(img['data'], validate=True)))
        else:
            ans = raw.get('structuredContent')
            require(isinstance(ans, dict), f'{tool}: missing structured result')
            require(ans.get('ok') is not False and ans.get('success') is not False
                    and ans.get('applied') is not False
                    and not any(ans.get(k) for k in ('error', 'errors', 'refused', 'failed')),
                    f'{tool}: {str(ans)[:400]}')
        calls += 1
        methods.add(tool)
        return ans

    def add(tool, **kw):
        return c(tool, **kw)['handle']

    def new():
        c('drawing_new')
        c('drawing_settings', settings={'units': 'mm'})

    def line(x1, y1, x2, y2):
        return add('entity_create_line', x1=x1, y1=y1, x2=x2, y2=y2)

    def circle(x, y, r):
        return add('entity_create_circle', cx=x, cy=y, radius=r)

    status = c('system_status')
    require(status['backend'] == 'ezdxf', 'These tests require a headless ezdxf session')
    c('system_about')
    c('system_capabilities')
    new()
    c('drawing_info')
    c('template_list')
    c('drawing_template_list')
    c('drawing_settings', settings=dict(units='mm', linear_precision=3))
    c('drawing_properties_set', custom={'REV': '01'})
    c('drawing_properties_get')
    c('template_apply_layers', template='piping')
    c('drawing_apply_iso_layers')
    c('drawing_apply_standard', standard='iso')
    c('linetype_load', name='HIDDEN')
    c('linetype_list')
    c('layer_create', name='Discard')
    c('layer_delete', name='Discard')
    layer = 'Вентиляция'
    c('layer_create', name=layer, color=2)
    c('layer_modify', name=layer, color=4)
    for op in ('state_save', 'state_list', 'hide', 'show', 'freeze', 'thaw', 'lock', 'unlock',
               'isolate', 'state_restore', 'state_delete', 'set_current', 'list'):
        name = 'state_1' if op.startswith('state') else layer
        c('layer_' + op, **({} if op.endswith('list') else {'name': name}))
    c('textstyle_create', name='Drawing', font='arial.ttf')
    c('textstyle_set_current', name='Drawing')
    c('textstyle_list')
    c('dimstyle_create', name='Detail', preset='iso-25')
    c('dimstyle_modify', name='Detail', overrides={'DIMTXT': 3.5})
    c('dimstyle_set_current', name='Detail')
    c('dimstyle_list')
    c('mleaderstyle_create', name='Callout', preset='iso')
    c('mleaderstyle_list')
    c('ucs_set', name='Offset', origin=[5, 5, 0], x_axis=[1, 0, 0], y_axis=[0, 1, 0])
    c('ucs_list')
    c('ucs_restore', name='Offset')

    # Exercise selection and geometry against connected lines with known endpoints.
    base = line(0, 0, 120, 0)
    c('entity_set_properties', handle=base, color=3, layer=layer)
    c('entity_set_xdata', handle=base, app_name='CADBEREIT', values=['Приток', 12, 4.5])
    payload = c('entity_get_xdata', handle=base, app_name='CADBEREIT')['xdata']
    require(payload['CADBEREIT'] == ['Приток', 12, 4.5], 'XDATA round trip')
    c('entity_edit_geometry', handle=base, x2=100)
    require(c('point_from_snap', handle=base, snap='mid') == dict(x=50, y=0), 'midpoint')
    offset = add('entity_offset', handle=base, distance=15, side_x=40, side_y=10)
    cutter = line(60, -10, 60, 10)
    cross = c('point_intersection', handle1=base, handle2=cutter)
    require(cross['on_both'] and (cross['x'], cross['y']) == (60, 0), 'intersection')
    c('entity_trim', target_handle=base, cutter_handle=cutter, keep_x=30, keep_y=0)
    extended = add('entity_extend', target_handle=line(0, 5, 40, 5), boundary_handle=cutter, end_x=40, end_y=5)
    arc = add('entity_fillet', handle1=line(110, 0, 180, 0), handle2=line(180, 0, 180, 60), radius=12)
    bevel = add('entity_chamfer', handle1=line(110, 80, 180, 80), handle2=line(180, 80, 180, 140), dist1=10)
    disk = circle(25, 50, 20)
    c('point_tangent', circle_handle=disk, from_x=90, from_y=50)
    c('entity_create_arc', cx=225, cy=25, radius=30, start_angle=45, end_angle=180)
    c('entity_create_ellipse', cx=290, cy=25, major_x=20, major_y=0, ratio=0.5)
    c('entity_create_spline', fit_points=[[0, 100], [20, 120], [40, 110], [80, 130]])
    c('entity_create_rectangle', x1=5, y1=150, x2=75, y2=165)
    point = add('entity_create_point', x=7, y=8)
    c('entity_move', handle=point, dx=2, dy=3)
    c('entity_rotate', handle=point, base_x=0, base_y=0, angle_deg=90)
    c('entity_scale', handle=point, base_x=0, base_y=0, factor=2)
    c('entity_copy', handle=point, dx=7, dy=9)
    c('entity_mirror', handle=point, x1=0, y1=0, x2=0, y2=1)
    c('entity_delete', handle=point)
    c('entity_delete_many', handles=[circle(1, 1, 1), circle(3, 3, 1)])
    seed = circle(220, 100, 2)
    c('entity_array_rectangular', handle=seed, rows=2, cols=4, row_spacing=10, col_spacing=10)
    c('entity_array_polar', handle=seed, count=4, fill_angle=360, center_x=205, center_y=100)
    c('entity_batch_create', entities=[dict(type='line', x1=7, y1=9, x2=9, y2=11)])
    c('entity_batch_modify', operations=[dict(handle=seed, action='move', dx=1, dy=2)])
    batch = c('cad_batch', steps=[dict(tool='entity_create_line', args=dict(x1=0, y1=200, x2=10, y2=200), bind='s'),
                          dict(tool='entity_move', args=dict(handle='$s', dx=5, dy=2))])
    require(batch['succeeded'] == 2, 'batch bindings')
    c('transaction_begin')
    line(0, -30, 50, -30)
    c('transaction_rollback')
    c('transaction_begin')
    line(0, -35, 50, -35)
    c('transaction_commit')
    c('drawing_undo')
    undone = c('analysis_find_in_region', x1=-2, y1=-36, x2=52, y2=-34)
    require(not undone['result'], 'undo should remove only the committed line')
    c('drawing_redo')
    c('entity_get', handle=base)
    c('entity_list', compact=True)
    c('entity_select_smart', predicate={'type': 'LINE', 'layer': layer})
    distance = c('analysis_measure_distance', x1=0, y1=0, x2=30, y2=40)
    require(distance['distance'] == 50, 'distance')
    zone = [[200, 150], [300, 150], [300, 220], [200, 220]]
    require(c('analysis_measure_area', points=zone)['area'] == 7000, 'rectangle area')
    area = c('analysis_measure_entity', handle=disk)['area']
    require(math.isclose(area, math.pi * 20**2), 'circle area')
    c('analysis_list_properties', handle=disk)
    c('analysis_select_by_layer', layer_name=layer)
    c('analysis_select_by_type', entity_type='CIRCLE')
    c('analysis_find_in_region', x1=-5, y1=-5, x2=125, y2=60)
    c('analysis_bounding_box')
    c('analysis_entity_stats')
    c('analysis_layer_stats')
    c('selection_window', x1=-5, y1=-5, x2=125, y2=60)
    c('selection_polygon', points=[[0, 25], [100, 25], [100, 100], [0, 100]])
    require(disk in c('selection_filter', entity_type='CIRCLE')['handles'], 'circle selection')

    c('entity_create_polyline', points=zone, closed=True)
    corners = [[315, 0], [385, 0], [385, 50], [315, 50]]
    sides = [add('entity_create_line', x1=x, y1=y, x2=u, y2=v, layer=layer)
             for (x, y), (u, v) in zip(corners, corners[1:] + corners[:1])]
    c('boundary_from_entities', handles=sides)
    require(c('boundary_trace', x=330, y=10, layer=layer)['area'] == 3500, 'boundary trace')
    fill = add('entity_create_hatch', pattern='ANSI31', boundary_points=zone)
    c('hatch_edit', handle=fill, scale=2, angle=45)
    hole = [[210, 160], [210, 180], [250, 180], [250, 160]]
    c('hatch_add_boundary', handle=fill,
      edges=[dict(type='line', start=p, end=q) for p, q in zip(hole, hole[1:] + hole[:1])])
    c('hatch_material', material='steel', boundary=hole)
    fade = add('entity_create_hatch', pattern='SOLID', boundary_points=[[0, 210], [50, 210], [0, 250]])
    c('hatch_set_gradient', handle=fade, color1=[255, 0, 0], color2=[0, 160, 255])
    c('entity_create_revcloud', points=zone, segment_length=10)
    c('entity_create_wipeout', points=[[220, 230], [250, 230], [250, 240], [220, 240]])
    c('construction_xline', x=0, y=0, angle_deg=30)
    c('construction_clear')
    c('view_named_save', name='Main', center=[150, 100], height=400, width=500)
    c('view_named_list')
    c('view_named_restore', name='Main')

    # Move a Cyrillic label to paper space. Preserve the editable model and attributes.
    tag = add('entity_create_text', text='В1', x=10, y=180, height=3.5)
    c('entity_edit_text', handle=tag, text='В2', height=5)
    c('text_find_replace', find='В2', replace='В3', dry_run=False)
    memo = add('entity_create_mtext', text='Воздуховод', x=35, y=185, width=45, height=2.5)
    c('text_set_background', handle=memo, enabled=True)
    c('entity_create_table', headers=['Tag', 'Qty'], rows=[['В3', '2']], x=330, y=160)
    c('leader_create_mleader', points=[[180, 60], [190, 70], [210, 70]], text='R12')
    c('dimension_aligned', x1=0, y1=0, x2=60, y2=0, dim_x=30, dim_y=-15)
    c('dimension_linear', x1=0, y1=0, x2=100, y2=15, dim_x=50, dim_y=-25)
    c('dimension_angular', vertex_x=60, vertex_y=0, x1=0, y1=0, x2=60, y2=10, text_x=55, text_y=5)
    c('dimension_diameter', x1=5, y1=50, x2=45, y2=50)
    c('dimension_radius', center_x=25, center_y=50, chord_x=25, chord_y=70)
    c('dimension_auto', handles=sides)
    c('centre_marks', handles=[disk])
    c('block_define', name='Fan', entities=[dict(type='circle', cx=0, cy=0, r=8)],
      attdefs=[dict(tag='ID', x=0, y=10, height=2.5, default='')])
    fan = add('block_insert', name='Fan', x=330, y=200, attributes={'ID': 'В3'})
    c('block_set_attributes', handle=fan, attributes={'ID': 'В4'})
    require(c('block_get_attributes', handle=fan)['ID'] == 'В4', 'fan attribute')
    c('block_create_from_entities', name='Box', handles=sides, base_x=315)
    clone = add('entity_create_block_ref', name='Box', x=310, y=280)
    c('block_find_references', name='Box')
    c('block_list')
    c('block_explode', handle=clone)
    c('layout_create', name='Sheet01')
    c('layout_copy', source='Sheet01', new_name='Sheet02')
    c('layout_rename', old_name='Sheet02', new_name='Draft')
    c('layout_delete', name='Draft')
    c('layout_set_current', name='Sheet01')
    c('layout_list')
    c('page_setup_apply', layout='Sheet01', paper='A3')
    c('page_setup_list')
    vp = add('viewport_create', layout='Sheet01', center_x=180, center_y=160, width=300,
             height=210, view_center_x=170, view_center_y=110, scale=0.5)
    c('viewport_set_scale', handle=vp, scale=0.6)
    c('viewport_lock', handle=vp)
    c('entity_change_space', handles=[tag], viewport_handle=vp)
    c('viewport_list', layout='Sheet01')
    vp2 = add('viewport_create', layout='Sheet01', center_x=340, center_y=150, width=10,
              height=20, view_center_x=170, view_center_y=110, scale=0.25)
    c('viewport_delete', handle=vp2)
    c('titleblock_apply', layout='Sheet01', title='Узел', drawing_no='В-1', size='A3')
    c('revision_add', layout='Sheet01', rev='A', description='Initial', date='2026-01-01')
    c('layout_set_current', name='Model')
    c('drawing_audit')
    c('drawing_topology_check', layers=[layer])
    c('drawing_understand')
    c('validation_check', checks=['zero_length'])
    c('drawing_critique')
    c('drawing_refine', max_rounds=1, dry_run=True)
    c('drawing_template_save', path=file('template.dxf'))
    c('drawing_save_as', path=file('first.dxf'), format='dxf')
    line(0, -50, 80, -50)
    c('drawing_save', path=file('second.dxf'))
    diff = c('drawing_diff', old_path=file('first.dxf'), new_path=file('second.dxf'))['summary']
    require((diff['added'], diff['removed'], diff['changed']) == (1, 0, 0), 'revision diff')
    c('drawing_export_dxf', path=file('export.dxf'))
    c('drawing_close')
    c('drawing_open', path=file('second.dxf'))
    require(c('entity_get', handle=base)['properties']['length'] == 60, 'trim after reopening')
    require(c('block_get_attributes', handle=fan)['ID'] == 'В4', 'fan attribute')
    new()
    c('document_list')
    c('document_activate', name_or_path=file('second.dxf'))
    c('document_close', name_or_path=file('second.dxf'), discard=True)
    new()
    c('xref_attach', path=file('first.dxf'))
    c('xref_manage', action='list')
    c('drawing_purge')

    # Check what actually reached the files independently of wire acknowledgements.
    for path in (root / 'second.dxf', root / 'export.dxf'):
        doc = check_dxf(path)
        db = doc.entitydb
        require(db[base].dxf.end == (60, 0, 0) and db[base].dxf.layer == layer, 'trim and layer')
        require([v.value for v in db[base].get_xdata('CADBEREIT')] == payload['CADBEREIT'], 'XDATA')
        require(db[offset].dxf.start == (0, 15, 0), 'offset')
        require(db[extended].dxf.end == (60, 5, 0), 'extend')
        require(db[arc].dxf.radius == 12 and db[arc].dxf.center.isclose((168, 12, 0)), 'fillet')
        require(db[bevel].dxf.start == (170, 80, 0) and db[bevel].dxf.end == (180, 90, 0), 'chamfer')
        require(len(db[fill].paths) == 2 and db[fade].gradient is not None, 'hatch island and gradient')
        require(db[fan].get_attrib_text('ID') == 'В4', 'persisted fan tag')
        require(len(doc.modelspace().query('DIMENSION')) >= 5, 'dimension entities')
        paper = doc.layouts.get('Sheet01')
        require(db[tag] in paper and db[tag].dxf.text == 'В3', 'paper text')
        require(db[vp] in paper and db[vp].dxf.flags & 16384, 'locked viewport')
        ys = {e.dxf.start.y for e in doc.modelspace().query('LINE')}
        require(-30 not in ys and -35 in ys, 'rollback and redo')


    new()
    # Mechanical assembly, item balloons, section, gears and projected plate.
    c('sheet_frame', size='A3')
    c('datum_feature', letter='A', x=100, y=100)
    c('gd_frame', symbol='flatness', tolerance=0.1, x=70, y=130)
    c('surface_texture', x=75, y=140, ra=3.2)
    c('weld_symbol', x=100, y=150)
    c('section_line', x1=0, y1=20, x2=100, y2=20, label='A')
    c('std_part_list', standard='ISO 4014')
    c('std_part_insert', designation='ISO 4014 - M12x60', x=90, y=130)
    c('std_feature_draw', kind='thread', x=125, y=160, params={'d': 8, 'length': 15, 'size': 'M8'})
    c('balloon_add', item=1, x=130, y=150, leader_x=100, leader_y=130)
    require(c('bom_extract')['rows'][0]['designation'] == 'ISO 4014 - M12x60', 'parts list')
    c('data_extract', path=file('inventory.csv'))
    c('bom_table', at_x=180, at_y=220)
    c('drawing_save', path=file('parts.dxf'))
    new()
    gear = c('gear_draw_spur_front_view', module=2, teeth=24, bore_diameter=16)
    section = c('gear_draw_section_aa', gear_metadata=gear['metadata'], x_offset=70, face_width=16)
    c('gear_draw_helical_front_view', module=2, teeth=26, helix_angle=15, center_x=160)
    c('keyway_draw_keyed_bore', center_x=220, center_y=0, bore_diameter=24)
    c('keyway_draw_section', center_x=270, center_y=0, bore_diameter=24, face_width=32)
    c('mech_hole_pattern', pattern='linear', x=20, y=80, diameter=8, count=4, spacing=20)
    c('drawing_save', path=file('gear.dxf'))
    gears = check_dxf(root / 'gear.dxf')
    require(gears.entitydb[section['hatch']].dxftype() == 'HATCH', 'section hatch')
    new()
    plate = dict(kind='prismatic', name='Plate', material='steel', thickness=10,
                 outline=[[0, 0], [100, 0], [100, 60], [0, 60]])
    c('mech_part_draw', spec=plate, dimension=False)
    c('mech_part_inspect')
    require(c('mech_dimension_part')['count'] == 2, 'plate dimensions')
    top = c('mech_view_add', kind='top')['view']['bbox']
    require(top[2] - top[0] == 100 and top[3] - top[1] == 10, 'top view thickness')
    c('drawing_save', path=file('plate.dxf'))
    new()
    c('mech_part_from_spec', spec={'parts': [{'part': plate, 'at': [20, 200]}]})
    c('titleblock_apply_iso_a3', title='Plate', drawing_no='P-1')

    new()
    # Connect two equipment ports and verify graph extraction, scale and takeoffs.
    require(c('pid_symbol_list', family='rotating')['symbols'], 'pump catalogue')
    c('pid_tag_parse', tag='P-101')
    pump = add('pid_symbol_insert', symbol='centrifugal_pump', x=20, y=50, tag='P-101')
    c('pid_symbol_insert', symbol='instrument', x=80, y=100, tag='FIC-101')
    vessel = add('pid_symbol_insert', symbol='vertical_vessel', x=240, y=72, tag='V-101')
    c('pid_line_draw', from_=dict(handle=pump, port='discharge'), to=dict(handle=vessel, port='N3'), line_number='01',
      service='product', size='DN50')
    c('pid_equipment_list', csv_path=file('equipment.csv'))
    pipe = c('pid_line_list', csv_path=file('pipes.csv'))['rows'][0]
    require((pipe['from_tag'], pipe['to_tag'], pipe['size']) == ('P-101', 'V-101', 'DN50'), 'pipe endpoints')
    c('pid_instrument_index', csv_path=file('instruments.csv'))
    c('pid_graph')
    c('drawing_save', path=file('pid.dxf'))
    new()
    for layer_name in ('PRODUCT', 'TAGS', 'E_power'):
        c('layer_create', name=layer_name)
    for i, label in enumerate(['M31', 'M32', 'M33', 'M34']):
        c('entity_create_text', text=label, x=i * 5000, y=0, height=180, layer='TAGS')
        circle(i * 5000, 0, 350)
    c('entity_create_mtext', text='Насос P = 4,5 кВт\\P3 ф. 400 В + N + PE', x=1000, y=-500,
      height=175, width=3500, layer='E_power')
    c('entity_create_line', x1=350, y1=0, x2=4650, y2=0, layer='PRODUCT')
    c('entity_create_text', text='DN25', x=2000, y=250, height=180)
    c('drawing_save', path=file('systems.dxf'))
    c('entity_create_text', text='CP1', x=0, y=7000, height=180, layer='TAGS')
    c('entity_create_text', text='Wiring to CP1', x=0, y=850, height=180)
    c('drawing_save', path=file('layout.dxf'))
    require(c('drawing_scale_check', reference=file('systems.dxf'))['factor'] == 1, 'millimetre scale')
    tube = c('pipe_takeoff', layers=['PRODUCT'], lang='ru')['rows'][0]
    require(tube['diameter'] == 'DN25' and tube['net_m'] == 4.3, 'pipe length')
    cable = c('cable_takeoff', pid_path=file('systems.dxf'), layout_path=file('layout.dxf'), lang='ru')['rows'][0]
    require((cable['panel'], cable['kw'], cable['length_m']) == ('CP-1', 4.5, 7), 'cable takeoff')
    new()
    pid = dict(equipment=[dict(id='pump', symbol='centrifugal_pump', tag='P-102', x=20, y=80)])
    require(c('pid_from_spec', spec=pid)['handles']['pump'], 'P&ID from specification')

    new()
    # 6 x 5 m centreline footprint, 200 mm walls. Floor area = 5.8 x 4.8 m.
    walls = [dict(id='WA', axis=[[0, 0], [6000, 0], [6000, 5000], [0, 5000]],
                  thickness=200, material='brick', closed=True)]
    door = dict(wall='WA', offset=1200, width=900, kind='door')
    c('arch_wall', walls=walls)
    c('arch_opening', **door)
    require(c('arch_rooms_detect')['count'] == 1, 'detect enclosed room')
    c('arch_room', name='Office', x=3000, y=2200, number='01')
    rooms = c('arch_schedule', kind='rooms', x=8500, y=4000)['rows']
    require(rooms[-1]['total'] and rooms[-1]['area_mm2'] == 27840000, 'room schedule')
    c('arch_dimension_chains', sides=['bottom', 'left'])
    c('arch_grid', x_axes=[0, 6000], y_axes=[0, 5000])
    c('arch_stair', stair_id='S1', start_x=8000, start_y=0, width=1000, risers=14, riser_height=170, going=280)
    c('arch_symbol', kind='north_arrow', x=7400, y=6000)
    c('arch_catalogue_list', query='wc')
    c('arch_catalogue_insert', name='wc', x=550, y=550)
    c('drawing_save', path=file('plan.dxf'))
    new()
    spec = c('arch_plan_from_spec', spec=dict(walls=walls, openings=[dict(door, id='D1')], lang='en',
        rooms=[dict(id='R1', name='Office', number='01', at=[3100, 2500])]))
    require(spec['rooms'][0]['room']['area_m2'] == 27.84, 'plan from specification')
    c('drawing_save', path=file('spec.dxf'))
    model = check_dxf(root / 'plan.dxf').modelspace()
    require(any(b.dxf.name == 'ARCH_WC' for b in model.query('INSERT')), 'sanitary block')
    require(model.query('ARC') and model.query('DIMENSION') and model.query('HATCH'), 'plan components')

    new()
    # Store, verify and deliver one measurable requirement.
    bore = dict(id='Bo1', quantity='diameter', target=dict(nominal=12),
                features=[dict(kind='predicate', type='circle')], provenance='explicit')
    requirements = dict(units='mm', part_type='plate', tolerance_policy='ISO 2768-m', items=[bore])
    plan = dict(intent='Rectangular profile', requirements=requirements)
    preflight = c('drawing_preflight', **plan, allow_assumptions=True)
    require(preflight['ready'], 'preflight')
    c('drawing_plan', **plan, spec_hash=preflight['spec_hash'], persist_requirements=True)
    c('entity_create_rectangle', x1=0, y1=0, x2=100, y2=60)
    circle(50, 30, 6)
    result = c('drawing_verify_requirements', use_stored=True)
    require(result['accepted'] and result['counts']['pass'] == 1, 'diameter acceptance')
    c('drawing_finalize', save_path=file('checked.dxf'), requirements=requirements)
    delivery = c('drawing_deliver', output_dir=file('delivery'), formats=['dxf', 'pdf', 'png'], requirements=requirements)
    c('drawing_export_pdf', path=file('view.pdf'))
    c('view_screenshot')
    c('view_zoom_and_screenshot', x1=-50, y1=-50, x2=150, y2=100)
    plots = c('batch_plot', output_dir=file('plots'), layouts=['Model'], format='pdf')
    c('plot_style_list')
    c('system_get_variable', name='INSUNITS')
    c('system_set_variable', name='INSUNITS', value=4)
    c('system_variable_describe', name='INSUNITS')
    Image.new('RGB', (32, 24), 'navy').save(file('logo.png'))
    c('image_attach', path=file('logo.png'), x=130, y=10)
    c('drawing_save', path=file('image.dxf'))
    require(check_dxf(root / 'image.dxf').modelspace().query('IMAGE'), 'raster attachment')
    require(delivery['status'] == 'success', 'delivery')
    folder = root / 'delivery'
    manifest = json.loads((folder / 'manifest.json').read_text('utf-8'))
    require({a['format'] for a in manifest['artifacts']} == {'pdf', 'png', 'dxf'}, 'manifest')
    for item in manifest['artifacts']:
        content = (folder / item['filename']).read_bytes()
        require(hashlib.sha256(content).hexdigest() == item['sha256'], item['filename'])
        if item['format'] == 'png':
            check_png(BytesIO(content))
    for pdf in (root / 'view.pdf', Path(plots['sheets'][0]['path']), folder / 'drawing.pdf'):
        require(pdf.read_bytes().startswith(b'%PDF-'), pdf)
    for csv in ('inventory', 'equipment', 'pipes', 'instruments'):
        require((root / (csv + '.csv')).stat().st_size > 0, csv)
    for dxf in root.rglob('*.dxf'):
        check_dxf(dxf)
    require(len(methods) >= 231, 'Missing functional coverage')
    print(f'{len(methods)} distinct CAD tools, {calls} calls, {len(list(root.rglob("*.dxf")))} DXF audits OK')
    return dict(tools=sorted(methods), calls=calls, audited_dxf=len(list(root.rglob("*.dxf"))))


if __name__ == '__main__':
    if len(sys.argv) not in (2,3):
        raise SystemExit('Usage: python tests/cad_cases.py EXE|--reference [NEW_REPORT.json]')
    exe = None if sys.argv[1] == '--reference' else str(Path(sys.argv[1]).resolve(strict=True))
    with tempfile.TemporaryDirectory() as name:
        root = Path(name) / 'cad'
        with connection(exe, root) as rpc:
            result = exercise(rpc, root)
    if len(sys.argv) == 3:
        with Path(sys.argv[2]).open("x", encoding="utf8") as report:
            json.dump(result,report,indent=2)
