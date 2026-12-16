"""Validate the gallery DXF and a separate LibreDWG read-back of its DWG."""
import sys
from pathlib import Path
import ezdxf


def check(source, reread):
    a, b = [ezdxf.readfile(path) for path in (source, reread)]
    for doc in (a, b):
        audit = doc.audit()
        assert not audit.errors and not audit.fixes
        assert doc.units == 4 and len(doc.layouts) == 5
        assert doc.styles.get("AP").dxf.font == "GOST_B_Italic.ttf"
        assert doc.styles.get("AP_GOST_A").dxf.font == "GOST2304A.ttf"
        for i, count in enumerate([2, 2, 3, 1], 1):
            page = doc.layouts.get(f"s0{i}")
            assert len(page.query("VIEWPORT")) == count+1
            stamps = page.query('INSERT[name=="AP_STAMP_F3"]')
            assert len(stamps) == 1
            assert stamps.first.get_attrib_text("NUMBER") == str(i)
            assert stamps.first.get_attrib_text("TOTAL") == ("4" if i == 1 else "")
        m = doc.modelspace()
        names = [e.dxf.name for e in m.query("INSERT")]
        assert not m.query('LINE[layer=="A-GRID"]')
        assert not any(name.startswith("AP_AXIS_") for name in names)
        assert len(m.query('CIRCLE[layer=="CM-MARK"]')) == 14
        assert not any("ISO_" in name for name in names)
        assert names.count("CM-VE-GRILLE") == 3 and names.count("CM-VE-ELBOW") == 2
        assert names.count("CM-VE-SHAFT") == names.count("CM-VE-TEE") == 1
        assert names.count("CM-K1-RISER-110") == 1 and names.count("CM-K1-OUTLET") == 2
        assert names.count("CM-OT-RADIATOR-1000") == 4
        origin = m.query('INSERT[name=="CM-OT-DISTRIBUTOR-4"]').first.dxf.insert
        for layer, off in [("OT-T1", 0), ("OT-T2", 50)]:
            routes = m.query(f'LWPOLYLINE[layer=="{layer}"]')
            assert len(routes) == 4
            ends = set()
            for i, route in enumerate(routes):
                points = list(route.vertices())
                assert tuple(points[0]) == (origin.x+290, origin.y+90+140*i+off)
                for x, y in zip(points, points[1:]):
                    dx, dy = abs(y[0]-x[0]), abs(y[1]-x[1])
                    assert dx+dy > 0 and (dx == 0 or dy == 0 or abs(dx-dy) < .001)
                ends.add(tuple(points[-1]))
            assert ends == {(origin.x-50+x+65+off, 260) for x in [550, 3500]} | {
                (origin.x-50+x+115-off, 7040) for x in [2200, 7200]}
    checked = 0
    for src in a.entitydb.values():
        if src.dxftype() not in ("TEXT", "ATTRIB", "ATTDEF"):
            continue
        dst = b.entitydb[src.dxf.handle]
        assert dst.dxftype() == src.dxftype()
        for key in ("text", "halign", "valign", "style"):
            assert getattr(src.dxf, key) == getattr(dst.dxf, key), (src.dxf.handle, key)
        assert src.dxf.insert.isclose(dst.dxf.insert, abs_tol=.001)
        if src.dxf.halign or src.dxf.valign:
            assert src.dxf.align_point.isclose(dst.dxf.align_point, abs_tol=.001)
        checked += 1
    assert checked > 0
    print(f"Four layouts, four heating pairs and {checked} text objects verified")


if __name__ == "__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]))
