"""Reproducible, unrelated mechanical test drawing for CADBereit Studio.

Run with ezdxf 1.4.5 from the project root. No external files or fonts.
"""
from pathlib import Path
from math import cos, sin, radians, tan, pi
import ezdxf
from ezdxf.enums import TextEntityAlignment

TARGET = Path(__file__).resolve().parents[1] / "studio"
ezdxf.options.write_fixed_meta_data_for_testing = True

def fixture():
    doc = ezdxf.new("R2018",units=4)
    for name,color in [("Contour",7),("Bores",4),("Axes",1),("Dims",151),("Recess",8),("Notes",2)]:
        doc.layers.add(name,color=color)
    doc.linetypes.add("CENTER",pattern=[19,12,-2,3,-2],description="Center line")
    doc.layers.get("Axes").dxf.linetype="CENTER"
    doc.styles.get("Standard").dxf.font="Arial.ttf"
    m=doc.modelspace()
    def opts(layer):
        return dict(layer=layer)
    def line(a,b,layer="Axes"):
        return m.add_line(a,b,dxfattribs=opts(layer))
    def circle(p,r,layer="Contour"):
        return m.add_circle(p,r,dxfattribs=opts(layer))
    def rounded(x,y,w,h,r,layer):
        b=tan(pi/8)
        return m.add_lwpolyline([(x+r,y,0),(x+w-r,y,b),(x+w,y+r,0),(x+w,y+h-r,b),
                                 (x+w-r,y+h,0),(x+r,y+h,b),(x,y+h-r,0),(x,y+r,b)],
                                 format="xyb",close=True,dxfattribs=opts(layer))
    def dim(a,b,base,vertical=False):
        d=m.add_linear_dim(base=base,p1=a,p2=b,angle=90 if vertical else 0,
            override=dict(dimtxt=6.5,dimasz=4.5,dimexo=2,dimexe=3,dimgap=2.2,dimdec=0,
                          dimtad=1,dimclrd=256,dimclre=256,dimclrt=256),
            dxfattribs=opts("Dims"))
        d.render()
    def leader(a,b,length,label,left=False):
        c=(b[0]+(-length if left else length),b[1])
        ray=line(a,b,"Dims")
        line(b,c,"Dims")
        dot=circle(a,1.1,"Dims")
        tag=m.add_text(label,height=6.2,dxfattribs=opts("Notes")).set_placement(
            ((b[0]+c[0])/2,b[1]+2.4),align=TextEntityAlignment.BOTTOM_CENTER)
        return ray,dot,tag
    rounded(0,0,420,260,18,"Contour")
    rounded(5,5,410,250,14,"Recess")
    # Counterbores are native named blocks, including the block base and nested cross.
    cross=doc.blocks.new("CENTER_MARK")
    for a,b in [((-15,0),(15,0)),((0,-15),(0,15))]:
        cross.add_line(a,b,dxfattribs=opts("Axes"))
    block=doc.blocks.new("COUNTERBORE")
    block.add_circle((0,0),11,dxfattribs=opts("Contour"))
    block.add_circle((0,0),6,dxfattribs=opts("Bores"))
    block.add_blockref("CENTER_MARK",(0,0))
    for p in [(28,28),(392,28),(28,232),(392,232)]:
        m.add_blockref("COUNTERBORE",p,dxfattribs=opts("Bores"))
    line((-12,130),(432,130))
    line((210,-12),(210,272))
    circle((210,130),110)
    circle((210,130),106,"Recess")
    circle((210,130),90,"Axes")
    circle((210,130),69)
    circle((210,130),65,"Recess")
    bore=circle((210,130),44,"Bores")
    for i in range(8):
        a=radians(22.5+45*i)
        x,y=210+90*cos(a),130+90*sin(a)
        circle((x,y),7,"Bores")
        circle((x,y),10,"Contour")
        line((x-13*cos(a),y-13*sin(a)),(x+13*cos(a),y+13*sin(a)))
    for x in [57,363]:
        line((x,65),(x,195))
        line((x-22,86),(x+22,86))
        line((x-22,174),(x+22,174))
        for r,layer in [(17,"Contour"),(12,"Bores")]:
            m.add_lwpolyline([(x-r,86,1),(x+r,86,0),(x+r,174,1),(x-r,174,0)],
                format="xyb",close=True,dxfattribs=opts(layer))
    pilots=[circle((x,130),4,"Bores") for x in [88,332]]
    for x in [88,332]:
        line((x,100),(x,160))
    for x in [100,320]:
        for y in [28,232]:
            circle((x,y),5,"Contour")
            line((x-8,y),(x+8,y))
            line((x,y-8),(x,y+8))
    dim((0,242),(420,242),(0,307))
    dim((28,232),(392,232),(28,284))
    dim((18,0),(18,260),(-47,0),True)
    dim((28,28),(28,232),(-24,28),True)
    dim((57,86),(363,86),(57,-26))
    dim((363,86),(363,174),(446,86),True)
    dim((351,174),(375,174),(351,210))
    ray,dot,tag=leader((241.112698,161.112698),(302,202),35,"Ø88")
    leader((293.149158,95.558491),(306,49),50,"8 × Ø14")
    leader((20.22,20.22),(-1,-18),44,"4 × Ø12",True)
    leader((407.728,4.272),(426,-14),28,"R18")
    doc.set_modelspace_vport(410,(199.5,136))
    # Stable handles between the two files make an exact revision test possible.
    for rev in ("A","B"):
        if rev=="B":
            bore.dxf.radius=52
            ray.dxf.start=dot.dxf.center=(246.769553,166.769553)
            tag.dxf.text="Ø104"
            for e in pilots:
                m.delete_entity(e)
            for x in [88,332]:
                for y in [110,150]:
                    circle((x,y),5.5,"Bores")
        result=doc.audit()
        assert not result.errors, result.errors
        path=TARGET/f"Flange-{rev}.dxf"
        doc.saveas(path)
        check=ezdxf.readfile(path)
        assert not check.audit().errors
        print(path.name,len(check.modelspace()),path.stat().st_size)

if __name__=="__main__":
    TARGET.mkdir(exist_ok=True)
    fixture()
