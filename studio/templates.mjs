// Deliberately small, independent CADBereit models. Values appear in the
// parameter form and the script, so the exported .ap can be used without Studio.
const param=/^([ \t]*param[ \t]+([a-zA-Z_]\w*)[ \t]*=[ \t]*)(-?(?:\d+(?:\.\d+)?|\.\d+))([ \t]*)(\r?)$/;
export function parameters(code) {
  const result=[];
  for(const [index,line] of code.split("\n").entries()){
    const m=param.exec(line);
    if(m)result.push({index,name:m[2],value:m[3]});
    if(result.length>=64)break;
  }
  return result;
}
export function changeParameter(code,index,text) {
  const value=text.trim().replace(",",".");
  if(!/^-?(?:\d+(?:\.\d+)?|\.\d+)$/.test(value)||!Number.isFinite(Number(value)))return null;
  const lines=code.split("\n"),m=param.exec(lines[index]);
  if(!m)return null;
  lines[index]=m[1]+value+m[4]+m[5];
  return lines.join("\n");
}
// Only bind complete string arguments in a single, flat album definition.
// Manual multiline or calculated expressions are left in the source editor.
export function titleFields(code){
  const found=[];
  for(const [index,line] of code.split("\n").entries()){
    const header=/^\s*\w+\s*=\s*album\(\s*"builtin"\s*/.exec(line);
    if(!header)continue;
    const field=/\s*,\s*(\w+)\s*=\s*("(?:[^"\\]|\\.)*"|\d+)/y;
    let start=header[0].length;
    while(start<line.length){
      field.lastIndex=start;
      const m=field.exec(line);
      if(!m)break;
      start=field.lastIndex;
      if(!m[2].startsWith('"')||!["code","object","organization","section","stage","start","total","volume"].includes(m[1]))continue;
      let value;
      try{value=JSON.parse(m[2]);}catch{return [];}
      found.push({index,name:m[1],value,start:start-m[2].length,end:start});
      if(found.length>8)return [];
    }
    if(!/^\s*\)\s*$/.test(line.slice(start)))return [];
  }
  return new Set(found.map(f=>f.name)).size===found.length?found:[];
}
export function setTitle(code,name,value){
  const pos=titleFields(code).find(f=>f.name===name);
  if(!pos||/[\u0000-\u001f]/.test(value))return null;
  const lines=code.split("\n"),row=lines[pos.index];
  lines[pos.index]=row.slice(0,pos.start)+JSON.stringify(value)+row.slice(pos.end);
  return lines.join("\n");
}

export function template(name,lang) {
  const en=lang==="en";
  const book='job = album("builtin",first=3,next=3,locale="'+(en?"en":"ru")+'",code="",object="",organization="",section="",stage="",start="01")';
  if(name==="room"||name==="album")return [
    'units("mm")',
    "param W = 6400", "param D = 4200","param H = 3000","param T = 180","param B = 1000",
    "L = level(z=0)",
    "r = rect((0,0),(W,D))",
    'w = wall_ring(r,side="outside",thickness=T,base=L,height=H)',
    "f = slab(outer(w),z0=-200,z1=0)",
    "top = slab(outer(w),z0=H,z1=H+200)",
    'entry = door(w.south,left_x=800,width=B,height=2100,sill=0,swing="in")',
    'opening = window(w.north,center_x=W/2,width=1800,height=1500,sill=900)',
    'space = room(r,level=L,name="'+(en?"Studio":"Ателье")+'",number="01")',
    'floor_plan = plan(level=L,cut=1200,title="'+(en?"Floor plan":"План этажа")+'")',
    '  | dimensions("overall","inside","openings")',
    '  | labels("rooms")',
    'cross = section(x=W/2,look="west",mark="1-1",title="'+(en?"Section 1-1":"Разрез 1-1")+'") | elevations("all")',
    book,
    ...(name==="album"?[
      'plan01 = sheet("A4",scale=50,views=[floor_plan],title="'+(en?"Floor plan":"План этажа")+'")',
      'section02 = sheet("A4",scale=50,views=[cross],title="'+(en?"Section 1-1":"Разрез 1-1")+'")'
    ]:['page = sheet("A3",scale=50,views=[floor_plan,cross],title="'+(en?"Plan and section":"План и разрез")+'")'])
  ].join("\n");
  return [
    'units("mm")',
    'param W = 240','param D = 130','param R = 24','param A = 22','param B = 6',
    'view = detail(title="'+(en?"Plate":"Пластина")+'",scale=1)',
    '  | polyline([(0,0),(W,0),(W,D),(0,D)],closed="yes")',
    '  | circle((W/2,D/2),R)',
    '  | circle((W/2,D/2),R+5)',
    '  | circle((A,A),B)',
    '  | circle((A,D-A),B)',
    '  | circle((W-A,A),B)',
    '  | circle((W-A,D-A),B)',
    '  | line((-7,D/2),(W+7,D/2),layer="grid")',
    '  | line((W/2,-7),(W/2,D+7),layer="grid")',
    '  | measure("x",(0,0),(W,0),at=-18)',
    '  | measure("y",(0,0),(0,D),at=-18)',
    '  | measure("x",(A,D-A),(W-A,D-A),at=D+17)',
    '  | measure("y",(W-A,A),(W-A,D-A),at=W+17)',
    book,
    'page = sheet("A3",scale=1,views=[view],title="'+(en?"Mounting plate":"Монтажная пластина")+'")'
  ].join("\n");
}
