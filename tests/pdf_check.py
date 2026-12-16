"""Independent PDF geometry and embedded text checks. Run with pypdf."""
from pathlib import Path
import sys
from pypdf import PdfReader

def check(path,w):
    reader=PdfReader(path,strict=True)
    assert len(reader.pages)==1
    page=reader.pages[0]
    unit=25.4/72
    wh=[float(x)*unit for x in [page.mediabox.width,page.mediabox.height]]
    assert max(abs(a-b) for a,b in zip(wh,[420,297]))<.01
    font=page['/Resources']['/Font']['/AP']
    assert '/FontFile2' in font['/DescendantFonts'][0].get_object()['/FontDescriptor']
    text=page.extract_text()
    for word in ('Кабинет','Разрез А-А','Разрез Б-Б','ОК-01','Д-01','План этажа',str(w),'24,00' if w==6000 else '28,80'):
        assert word in text,(word,text)
    lines=[]; labels=[]
    for args,op in page.get_contents().operations:
        if op==b'm': pt=[float(x)*unit for x in args]
        if op==b'l':
            end=[float(x)*unit for x in args]
            lines.append((*pt,*end));pt=end
        if op==b'Tm': labels.append(tuple(float(x)*unit for x in args[-2:]))
    # The internal dimension is horizontal in the plan, has angled ticks at
    # both ends, text just above it and sits inside the exterior dimension.
    def tick(x,y):
        return any(abs((a+c)/2-x)<.01 and abs((b+d)/2-y)<.01
                   and abs(c-a)>1 and abs((d-b)-(c-a))<.01 for a,b,c,d in lines)
    lengths=[x2-x for x,y,x2,y2 in lines if abs(y2-y)<.01 and abs(x2-x-w/50)<.1
             and x2<260 and tick(x,y) and tick(x2,y)
             and any(abs(a-(x+x2)/2)<10 and 0<b-y<4 for a,b in labels)]
    assert len(lengths)==1,lengths
    print(Path(path).name, 'A3', [round(v,3) for v in wh], 'dimension',round(lengths[0],3),'mm', 'Cyrillic and font OK')
if __name__=='__main__':
    check(sys.argv[1],6000)
    check(sys.argv[2],7200)
