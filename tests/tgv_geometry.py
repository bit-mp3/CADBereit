"""Regression cases for reusable TGV modules. No user files or CAD session required."""
from pathlib import Path
import copy
from functools import partial
import math
import sys
import unittest

import ezdxf
from shapely import box, Point
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'tools'))

from cadbereit_tgv.floor import Floor
from cadbereit_tgv.labels import LabelField,block_edges
from cadbereit_tgv.district import branch_counts,select_pipes
from cadbereit_tgv.dimensioning import fit
from cadbereit_tgv.routing import pair_tree
from cadbereit_tgv.ventilation import Air,evaluate_stack
from cadbereit_tgv.heating import (
    allocate_heat, heat_load, measured_rooms, pipe, resolve_circuit, select_radiator,
)
WATER = partial(pipe, d_mm=11.6, density=977.8, viscosity=.000404, roughness=.000007)
PARAMS = dict(state=WATER, density=977.8, available_kpa=25, valves_kpa=10, fixed_kpa=5,
              min_spacing_m=.016, losses=dict(main=2, header=1, tail=3))


def room(key, q, adjacent=None):
    return dict(room_id=key, flat=1, section=1, q_w=q, adjacent=adjacent or {})

def line(network):
    return dict(supply_m_branches=network, return_m_branches=copy.deepcopy(network))


class LoadTests(unittest.TestCase):
    def test_net_vs_actual_contour(self):
        source = dict(net=8, axes=9, adjacent={},
                      points=[[0,0],[0,3000],[2000,3000],[2000,2000],[3000,2000],[3000,0]])
        self.assertEqual(measured_rooms({'a':source})['a']['net'],8)
        source['net'] = 8.15
        with self.assertRaisesRegex(ValueError,'net vs contour'):
            measured_rooms({'a':source})

    def test_A4_two_different_areas(self):
        measure = measured_rooms({"1.1": dict(net=3.700*4.470, axes=3.770*4.540, adjacent={})})
        r = heat_load(measure["1.1"], height_m=3.1, t_room=20, t_outside=-19,
                      k_w_m3k=.205281, air_m3_h=67.5, household_w_m2=17, living=True)
        self.assertAlmostEqual(r["area_m2"], 16.539)
        self.assertAlmostEqual(r["area_axes_m2"], 17.1158)
        self.assertAlmostEqual(r["q_tr_w"], 424.79, 2)
        self.assertAlmostEqual(r["q_house_w"], 281.163)
        self.assertAlmostEqual(r["q_w"], r["q_tr_w"] + r["q_vent_w"] - r["q_house_w"])

    def test_geometry_rejects_bad_edges_and_non_numeric_areas(self):
        for net in [float('nan'), math.inf, 0, -1, 200, True]:
            with self.assertRaises(ValueError):
                measured_rooms({'a':dict(net=net, axes=10, adjacent={})})
        a = dict(net=5, axes=10, adjacent={'b':1})
        with self.assertRaises(ValueError):
            measured_rooms({'a':a})
        with self.assertRaises(ValueError):
            measured_rooms({'a':a,'b':dict(net=5, axes=10, adjacent={'a':2})})
        out = measured_rooms({'a':a,'b':dict(net=5, axes=10, adjacent={})})
        self.assertEqual(out['b']['adjacent'],{'a':1})

    def test_corridor_includes_kitchen_and_integral_closet(self):
        rows = [room('1.1', 400), room('1.2', 100), room('1.3', 85.91),
                room('1.4', 21), room('1.5', 98.5),
                room('1.6', 185.12, {'1.1':1.13,'1.2':2.82,'1.3':1.75,'1.4':3,'9.6':1.6}),
                room('1.7', 30, {'1.6':1.2})]
        allocate_heat(rows, ['1.1','1.2','1.3'], {'1.4':'1.3','1.5':'1.3'})
        self.assertAlmostEqual(rows[2]["q_emit_w"], 205.41 + 215.12*1.75/5.70)
        self.assertEqual(rows[-1]['transfer_via'], ['1.6'])
        self.assertAlmostEqual(rows[2]['emit_weights']['1.6'], 1.75/5.70)
        self.assertAlmostEqual(sum(r['q_w'] for r in rows), sum(r['q_emit_w'] for r in rows))
        self.assertEqual(rows[3]["q_emit_w"], 0)

    def test_cannot_invent_missing_adjacent_emitter(self):
        with self.assertRaises(ValueError):
            allocate_heat([room('a',1), room('b',2,{'c':1}),room('c',1,{'b':1})],['a'],{})
        with self.assertRaises(ValueError):
            allocate_heat([room('a',1),{**room('b',1),'flat':2}],['a'],{'b':'a'})

    def test_undersized_panel_rejected(self):
        panels = [dict(width_mm=800,nominal_w=416),dict(width_mm=900,nominal_w=468),
                  dict(width_mm=1000,nominal_w=520)]
        self.assertEqual(select_radiator(panels,required_w=482.69/1.1, window_mm=1500,
                                         reserve=.10)['nominal_w'],520)
        with self.assertRaises(ValueError):
            select_radiator(panels,required_w=820, window_mm=1500,reserve=.1)


class CircuitTests(unittest.TestCase):
    def setUp(self):
        self.terms = {'a':dict(g_kg_h=80), 'b':dict(g_kg_h=50)}
        self.group = dict(flat=1, g_kg_h=130)
        self.data = line({'a':dict(main=1, offset=1.1, tail=2.2),
                          'b':dict(main=1, offset=1.6, tail=1.2)})
        self.segments = []

    def solve(self, **kw):
        resolve_circuit(self.group, self.data, self.terms, self.segments, **{**PARAMS, **kw})

    def test_shared_segments(self):
        self.solve()
        self.assertEqual(len(self.segments),10)
        self.assertAlmostEqual(sum(s["length_m"] for s in self.segments),2*(1+1.6+2.2+1.2))
        self.assertEqual([s['g_kg_h'] for s in self.segments[:5]],[130,130,50,80,50])
        for r in self.terms.values():
            self.assertAlmostEqual(r["pipe_kpa"]+r["valve_kpa"]+5+self.group["balance_kpa"],25)

    def test_H5_independent_branches(self):
        self.data = line({'a':dict(main=0, offset=0, tail=4.2),
                          'b':dict(main=0, offset=0, tail=1.4)})
        self.data["return_m_branches"]["b"]["tail"]=1.56
        self.solve(independent=True)
        self.assertEqual(len(self.segments),4)
        self.assertEqual([s["g_kg_h"] for s in self.segments],[80,50,80,50])
        self.assertAlmostEqual(self.terms['b']["length_m"],2.96)
        self.assertNotEqual(self.terms['a']["pipe_kpa"], self.terms['b']["pipe_kpa"])
        self.assertAlmostEqual(1000*self.terms['b']["pipe_kpa"],
                               2.96*WATER(50)["r_pa_m"] + 6*WATER(50)["dyn_pa"])

    def test_H2_close_taps_on_return(self):
        self.data["return_m_branches"]["a"]["offset"] = 2.861
        self.data["return_m_branches"]["b"]["offset"] = 2.871
        with self.assertRaisesRegex(ValueError, '10.00 mm'):
            self.solve()
        self.assertEqual(self.segments, [])
        self.assertNotIn("pipe_kpa", self.terms["a"])

    def test_invalid_length_or_pressure(self):
        with self.assertRaisesRegex(ValueError, 'deficit'):
            self.solve(available_kpa=5)
        with self.assertRaisesRegex(ValueError, 'independent'):
            self.solve(independent=True)
        self.data['return_m_branches']['b']['tail'] = 0
        with self.assertRaises(ValueError):
            self.solve()
        del self.data['return_m_branches']['a']
        with self.assertRaisesRegex(ValueError, 'missing'):
            self.solve()
        self.assertEqual(self.segments, [])

def old_case():
    return dict(
        ducts={"kitchen": 1.60, "bath": 1.25, "wc": .55},
        bends=dict(kitchen=0, bath=0, wc=0),
        flows=dict(kitchen=75, bath=50, wc=25),
        feed_mm=dict(kitchen=140, bath=125, wc=100),
        sanitary_mm=140, kitchen_mm=140,
        grilles=dict(kitchen=(200, .0233), bath=(175, .0174), wc=(125, .0082)),
        shaft_mm=[160, 225, (200, 300), (200, 400), (250, 400),
                  (300, 400), (300, 400), (300, 500), (300, 600),
                  (400, 500), (400, 500), (400, 500), (600, 1000)],
        coefficients=dict(grille=2, tee=1, satellite=1.5, through=.15, outlet=1, bend=.5),
        floor_height=3.1, grille_level=2.3, rise=2.8, offset=.4, outlet_level=44.3,
        valves=3, valve_diameter_mm=125,
    )


class StackTests(unittest.TestCase):
    def test_previously_ignored_exhaust_losses(self):
        stack = evaluate_stack(**old_case())
        self.assertEqual(stack["status"], "deficit")
        top = stack["validation"][-1]
        kitchen = top["paths"]["Кухня"]
        self.assertAlmostEqual(kitchen["balance_before_local"], 1.90090230589865)
        self.assertAlmostEqual(kitchen["local"], 4.35019873057430)
        self.assertAlmostEqual(kitchen["balance_after_local"], -2.44929642467565)
        for floor, expected in zip(stack["validation"][-4:],
                                   (.7427836701, -.4741394288, -1.5423425215, -2.4492964247)):
            self.assertAlmostEqual(floor["paths"]["Кухня"]["balance_after_local"], expected)
        self.assertNotIn("13", kitchen["losses"])
        self.assertEqual(set(kitchen["losses"]), {"1а", "1б", "1в", "14"})

    def test_tee_only_on_sanitary_path(self):
        result = evaluate_stack(**old_case())
        top = result["validation"][-1]["paths"]
        branches = result["branches"]
        for path, i in [("Ванна", 1), ("Уборная", 4)]:
            check = top[path]
            self.assertAlmostEqual(check["losses"]["В3"], 2.5 * branches[2]["dynamic"])
            self.assertAlmostEqual(check["local"], 2 * branches[i]["dynamic"]
                                   + check["losses"]["В3"] + result["shafts"][-1]["dynamic"])
            self.assertNotIn("1в", check["losses"])
        self.assertNotIn("В3", top["Кухня"]["losses"])

    def test_geometry_controls_length_and_bend_charge(self):
        args = old_case()
        previous = evaluate_stack(**args)
        args["bends"]["wc"] = 2
        args["ducts"]["kitchen"] -= .58
        new = evaluate_stack(**args)
        for a, b in zip(previous["validation"], new["validation"]):
            a, b = a["paths"], b["paths"]
            self.assertAlmostEqual(a["Кухня"]["length"] - b["Кухня"]["length"], .58)
            self.assertGreater(a["Кухня"]["friction"], b["Кухня"]["friction"])
            self.assertAlmostEqual(a["Ванна"]["balance_after_local"], b["Ванна"]["balance_after_local"])
            self.assertEqual(new["primary"], "bath")
            self.assertEqual(new["branches"][2]["mark"], "1в")
            self.assertAlmostEqual(b["Уборная"]["local"] - a["Уборная"]["local"],
                                   previous["branches"][4]["dynamic"])
        self.assertEqual(previous["bends"]["wc"], 0)

    def test_sensitivity_and_climate(self):
        warm = evaluate_stack(**old_case(), air=Air(outdoor=20))
        self.assertEqual(len(warm["deficit_floors"]), 13)
        for p in warm["validation"]:
            self.assertEqual(p["available"], 0.)
            for path in p["paths"].values():
                for z in (1, 2, 4):
                    self.assertAlmostEqual(path["sensitivity"][str(z)],
                                           path["balance_after_local"] - z * warm["intake_dynamic"])
        no_losses = old_case()
        no_losses["coefficients"] = dict.fromkeys(no_losses["coefficients"], 0)
        self.assertEqual(evaluate_stack(**no_losses)["status"], "unconfirmed")

    def test_bad_inputs(self):
        for k, v in (("valves", 0), ("rise", 1.9), ("outlet_level", 41), ("ducts", {}),
                     ("coefficients", {}), ("grilles", {}), ("offset", math.nan),
                     ("bends", dict(kitchen=-1, wc=0, bath=0)), ("shaft_mm", []),
                     ("ducts", dict(kitchen=11, wc=.4, bath=.5)),
                     ("shaft_mm", [(200, 200)] * 13)):
            with self.subTest(field=k), self.assertRaises(ValueError):
                evaluate_stack(**(old_case() | {k: v}))


    def test_sanitary_tee_loss_on_both_paths_exactly_once(self):
        before=evaluate_stack(**old_case())
        after=evaluate_stack(**old_case(),common_m=.68)
        for group in ('Ванна','Уборная','Кухня'):
            a,b=(r['validation'][0]['paths'][group] for r in (before,after))
            self.assertAlmostEqual(b['length']-a['length'],0 if group=='Кухня' else .68)
            self.assertEqual(b['friction']>a['friction'],group!='Кухня')
        with self.assertRaisesRegex(ValueError,'housing'):
            evaluate_stack(**old_case(),housing_mm=(400,500))

class TestSizing(unittest.TestCase):
    def test_tree(self):
        rows = [dict(id=i,start=a,end=b) for i,(a,b) in enumerate(("RA","AB","AC"))]
        self.assertEqual(branch_counts(rows, "R", ["B","C"]),{0:2,1:1,2:1})
        for extra in (["AC"],["AR"],["XY","YX"],["AX"]):
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                bad = rows + [dict(id=i,start=a,end=b) for i,(a,b) in enumerate(extra,10)]
                branch_counts(bad, "R", ["B","C"])

    def test_no_feasible_size(self):
        with self.assertRaisesRegex(ValueError, "No compatible"):
            select_pipes([1e6],[(57,3,125)], density=970, reference_speeds=(1.8,2),
                         speed_limits=(1,3.5))



class TestBoundaries(unittest.TestCase):
    def setUp(self):
        self.envelope=box(0,0,6000,4000)
        self.cells={'1.1':box(0,0,3000,4000),'1.2':box(3000,0,6000,4000)}
        self.f=Floor(self.envelope,self.cells)

    def test_partitions_are_continuous_without_double_count(self):
        self.assertAlmostEqual(self.f.net['1.1'].area,2750*3600)
        self.assertEqual(self.f.axes['1.1'].area,2800*3600)
        for x in (2960,3080):
            with self.assertRaises(ValueError):
                Floor(self.envelope,{**self.cells,'1.2':box(x,0,6000,4000)})
        with self.assertRaises(ValueError):self.f.window('1.1',2900,4000,950,0)
        self.f.window('1.1',1500,4000,950,0)
        with self.assertRaises(ValueError):self.f.window('1.1',1700,4000,950,0)
        with self.assertRaises(ValueError):self.f.reserve('1.1',box(2600,1000,3100,1600))

    def test_room_number_and_load_clear_wall_and_riser(self):
        obstacle=box(200,1200,1320,1920)
        self.f.reserve('1.1',obstacle)
        self.f.refresh()
        field=LabelField(self.f)
        x,y,r,u,v=field.paired('1.1',540,230)
        circle=Point(x,y).buffer(r)
        text=box(u-270,v-115,u+270,v+115)
        self.assertTrue(circle.disjoint(text))
        for item in (circle,text):
            self.assertTrue(self.f.net['1.1'].covers(item))
            self.assertTrue(obstacle.disjoint(item))

    def test_scaled_nested_block_at_sheet_position(self):
        d=ezdxf.new('R2018')
        b=d.blocks.new('a');b.add_line((0,0),(4,0))
        c=d.blocks.new('b');c.add_blockref('a',(5,0))
        ref=d.modelspace().add_blockref('b',(100,50),dxfattribs={'rotation':90,'xscale':10,'yscale':10})
        [(start,end)]=list(block_edges(ref,origin=(100,50),scale=10))
        self.assertLess(math.dist(start,(0,5)),1e-6)
        self.assertLess(math.dist(end,(0,9)),1e-6)
        with self.assertRaises(ValueError):list(block_edges(ref,scale=0))

    def test_fit_never_moves_fixed_dimension_or_exceeds_bound(self):
        xx=fit(lambda x:{'a':x['ref']*x['d']/1e6},{'ref':(4200,4200,4200),'d':(3000,2950,3200)},
               {'a':(16.,1.)})
        self.assertEqual(xx,{'ref':4200.,'d':3200.})
        with self.assertRaises(ValueError):fit(lambda x:{'a':1},{'d':(0,2,1)},{'a':(2,1)})

    def test_return_and_supply_teed_at_pitch(self):
        def build(offset):
            return pair_tree(1,[(0,0),(0,1000)],
                {'a':([(1200,1000),(1200,2200)],1),
                 'b':([(1200+offset,1000),(1200+offset,2200)],1)})
        for gap in (10,45,95):
            with self.assertRaisesRegex(ValueError,"close header taps"):build(gap)
        self.assertEqual(len(build(145)[0]),8)

if __name__=='__main__':unittest.main()
