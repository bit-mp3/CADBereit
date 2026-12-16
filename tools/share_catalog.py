"""Original 2D reference symbols for the distributable edition. No external files."""
import json,sys,math
from pathlib import Path
out={}
def new(name):
    global block
    block=[]
    out[name]=block
def line(a,b,c=256):block.append([c,{"Line":[a,b]}])
def poly(points,c=256):block.append([c,{"Poly":[points,True]}])
def rect(x,y,w,h,c=256):poly([[x,y],[x+w,y],[x+w,y+h],[x,y+h]],c)
def circle(x,y,r,c=256):block.append([c,{'Circle':[[x,y],r]}])
new('ОВ_AP_Шахта')
rect(-400,-140,400,240)
for x in (-385,-193):
    rect(x,-125,178,210)
    line((x,-125),(x+178,85))
    line((x+178,-125),(x,85))
for n in (3,4,5,6,8,10):
    new('ОТ_AP_Коллектор_'+str(n))
    w=(n-1)*105+128
    for s,color in [(1,1),(-1,5)]:
        rect(-w/2,s*25-10,w,20,color)
        rect(-w/2-21,s*25-18,21,36,color)
        rect(w/2,s*25-15,11,30,color)
        for i in range(n):
            x=(i-(n-1)/2)*105
            line((x,s*35),(x,s*52),color)
            line((x,s*80),(x,s*100),color)
            poly([[x-12,s*52],[x+12,s*52],[x,s*66]],color)
            poly([[x-12,s*80],[x+12,s*80],[x,s*66]],color)
            line((x-9,s*100),(x+9,s*100),color)
for w in (300,450,600):
    new(f'ОВ_AP_Решётка_{w}')
    rect(-w/2,-80,w,160)
    rect(-w/2+12,-68,w-24,136)
    for i in range(-3,4):line((-w/2+20,i*18),(w/2-20,i*18))
    for x in (-w/2+6,w/2-6):
        for y in (-64,64):circle(x,y,2)
new('ОВ_AP_Диффузор')
for r in (250,224,172,123,74):circle(0,0,r)
for k in range(4):
    a=math.pi*(.25+.5*k)
    line((74*math.cos(a),74*math.sin(a)),(224*math.cos(a),224*math.sin(a)))
new('ВК_AP_Трап')
rect(-90,-90,180,180)
rect(-77,-77,154,154)
for i in range(-4,5):line((16*i,-68),(16*i,68))
new('ВК_AP_Стояк_110')
circle(0,0,55)
circle(0,0,48)
line((-84,0),(84,0),6)
line((0,-84),(0,84),6)
if __name__=="__main__":
    with Path(sys.argv[1]).open('x',encoding='utf-8')as f:json.dump(out,f,ensure_ascii=False,separators=(',',':'))
    print(len(out),"authored symbols",sum(map(len,out.values())),"primitives")
