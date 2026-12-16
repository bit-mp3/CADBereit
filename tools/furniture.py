"""Create original, editable 2D furniture blocks. Writes only to a new file."""
from math import cos,sin,pi
from pathlib import Path
import sys
import ezdxf

def fixtures(path):
    d=ezdxf.new('R2018',units=4)
    def box(b,center,w,h,r=0):
        x,y=center
        x1,x2=x-w*.5,x+w*.5
        y1,y2=y-h*.5,y+h*.5
        if not r:
            b.add_lwpolyline([(x1,y1),(x2,y1),(x2,y2),(x1,y2)], close=True)
            return
        assert min(h,w)>2*r
        b.add_line((x1+r,y1),(x2-r,y1))
        b.add_line((x2,y1+r),(x2,y2-r))
        b.add_line((x2-r,y2),(x1+r,y2))
        b.add_line((x1,y2-r),(x1,y1+r))
        for x,y,a in [(x2-r,y2-r,0),(x1+r,y2-r,90),(x1+r,y1+r,180),(x2-r,y1+r,270)]:
            b.add_arc((x,y),r,a,a+90)
    b=d.blocks.new("Стол")
    box(b,(0,0),1400,700,25)
    box(b,(0,145),260,155,25)
    box(b,(0,125),540,48,15)
    b.add_line((-230,108),(230,108))
    box(b,(0,-160),410,135,12)
    for j in range(3):b.add_line((-180,-193+33*j),(105,-193+33*j))
    b.add_line((124,-213),(124,-105))
    box(b,(325,-153),98,167,47)
    b.add_line((282,-130),(368,-130))
    b.add_line((325,-130),(325,-70))
    b.add_circle((-555,211),28)
    b=d.blocks.new("Кресло")
    box(b,(0,35),466,380,70)
    for x in [-260,260]:
        box(b,(x,-3),46,240,20)
    b.add_lwpolyline([(-253,-151),(-230,-195),(-125,-224),(0,-238),(125,-224),(230,-195),(253,-151),(244,-125),(130,-156),(0,-170),(-130,-156),(-244,-125)],close=True)
    b=d.blocks.new("Стол_круглый")
    b.add_circle((0,0),560)
    b.add_circle((0,0),535)
    b.add_circle((0,0),65)
    b=d.blocks.new("Стеллаж")
    box(b,(0,0),1200,420)
    box(b,(0,6),1164,372)
    for x in [-200,200]:box(b,(x,6),18,372)
    b=d.blocks.new("Кашпо")
    b.add_circle((0,0),216)
    b.add_circle((0,0),185)
    for j in range(9):
        a=j*2*pi/9
        length=300+(j%4)*18
        def xy(d,w):
            return cos(a)*d-sin(a)*w,sin(a)*d+cos(a)*w
        b.add_lwpolyline([xy(65,0),xy(130,38),xy(216,47),xy(length,10),xy(196,-48),xy(128,-39)],close=True)
        b.add_line(xy(65,0),xy(length-35,5))
    b.add_circle((0,0),49)
    if path.exists(): raise FileExistsError(path)
    d.saveas(path)
if __name__=="__main__": fixtures(Path(sys.argv[1]))
