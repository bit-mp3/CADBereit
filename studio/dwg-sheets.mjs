// Read-only paper-space checks. Rectangle coordinates stay in the layout's
// units. Physical scale requires two known units and assumes 1:1 paper output.
const MM=new Map([[1,25.4],[2,304.8],[4,1],[5,10],[6,1000],[7,1e6],[10,914.4]]);
const FORMATS=[["A0",841,1189],["A1",594,841],["A2",420,594],["A3",297,420],
  ["A4",210,297],["A5",148,210],["Letter",215.9,279.4],["Legal",215.9,355.6],
  ["Tabloid",279.4,431.8],["ARCH C",457.2,609.6],["ARCH D",609.6,914.4]];
const round=x=>Math.round(x*1e5)/1e5;
const rect=b=>b.map(round);
const small=s=>String(s??"").slice(0,80);
const area=b=>(b[2]-b[0])*(b[3]-b[1]);
const inside=(b,r,t=0)=>b[0]>=r[0]-t&&b[1]>=r[1]-t&&b[2]<=r[2]+t&&b[3]<=r[3]+t;
const intersects=(b,r)=>b[0]<r[2]&&b[2]>r[0]&&b[1]<r[3]&&b[3]>r[1];
const corners=([x,y,u,v])=>[[x,y],[u,y],[u,v],[x,v]];
function bounds(points){
  let x=Infinity,y=Infinity,u=-Infinity,v=-Infinity;
  for(const [a,b] of points){x=Math.min(x,a);y=Math.min(y,b);u=Math.max(u,a);v=Math.max(v,b);}
  return [x,y,u,v];
}
function rotate(x,y,angle){
  const c=Math.cos(angle),s=Math.sin(angle);
  return ([a,b])=>[x+a*c-b*s,y+a*s+b*c];
}
function label(e,measurement){
  const m=measurement?.boxes?.get(e.handle);
  if(m){
    const [x,y,l,b,r,t,a]=m;
    return {e,points:corners([l,b,r,t]).map(rotate(x,y,a)),approximate:e.type==="MTEXT"};
  }
  // The native probe excludes hidden, tilted and non-planar top-level text.
  if(measurement?.boxes&&!e.depth&&!e.parent&&e.type!=="ATTRIB")return null;
  const [,[x,y],h,a,text,ha,va]=e.shape;
  if(!h||!text?.trim()||e.mirror_x)return null;
  const lines=text.slice(0,4096).split(/\\P|\n/);
  const width=e.text_width||Math.max(...lines.map(l=>l.length))*h*.76;
  const l=ha===1?-width/2:ha===2?-width:0,b=va===3?-h:va===2?-h/2:0;
  return {e,points:corners([l,b-(lines.length-1)*h*1.35,l+width,b+h])
    .map(rotate(x,y,(a||0)*Math.PI/180)),approximate:true};
}

// Clip the actual oriented text polygon before testing paper annotations.
function crop(poly,box){
  for(let i=0;i<4&&poly.length;i++){
    const axis=i%2,side=i<2?1:-1,limit=box[i],out=[];
    let a=poly.at(-1),d=(a[axis]-limit)*side;
    for(const b of poly){
      const t=(b[axis]-limit)*side;
      if((d<0)!==(t<0))out.push(a.map((x,j)=>x+(b[j]-x)*d/(d-t)));
      if(t>=0)out.push(b);
      a=b;d=t;
    }
    poly=out;
  }
  return poly;
}
function overlap(a,b,tol){
  if(a.length<3||b.length<3)return false;
  for(const points of [a,b]){
    for(let i=0;i<points.length;i++){
      const [x,y]=points[i],[u,v]=points.at(i-1),len=Math.hypot(u-x,v-y);
      if(len<1e-10)continue;
      const project=([px,py])=>((u-x)*py-(v-y)*px)/len;
      const p=a.map(project),q=b.map(project);
      if(Math.min(Math.max(...p),Math.max(...q))-Math.max(Math.min(...p),Math.min(...q))<=tol)return false;
    }
  }
  return true;
}

function frameCandidates(objects,w,h,tol){
  const boxes=[],sides=[];
  for(const e of objects){
    const s=e.shape;
    if(s?.[0]==="V"&&s[1].length>=4&&s[1].length<=5){
      const p=s[1],b=bounds(p);
      if(!s[2]&&Math.hypot(p[0][0]-p.at(-1)[0],p[0][1]-p.at(-1)[1])>tol)continue;
      if(p.some((q,i)=>q[2]||Math.min(Math.abs(q[0]-p.at(i-1)[0]),Math.abs(q[1]-p.at(i-1)[1]))>tol))continue;
      if(corners(b).every(([x,y])=>p.some(q=>Math.hypot(x-q[0],y-q[1])<=tol)))boxes.push({id:e.handle,b});
    }else if(s?.[0]==="L"){
      const b=bounds([s[1],s[2]]);
      if((b[2]-b[0]>.75*w&&b[3]-b[1]<tol)||(b[3]-b[1]>.75*h&&b[2]-b[0]<tol))sides.push({b,id:e.handle});
    }
  }
  // Four separate border segments must meet at all four corners.
  if(sides.length<=64){
    const has=b=>sides.find(line=>b.every((v,i)=>Math.abs(line.b[i]-v)<tol));
    for(const line of sides){
      const [x,y,u,t]=line.b;
      if(t-y>tol||y>h*.25)continue;
      const left=sides.find(({b})=>Math.abs(b[0]-x)<tol&&Math.abs(b[1]-y)<tol&&b[3]-y>.75*h);
      if(!left)continue;
      const v=left.b[3],top=has([x,v,u,v]),right=has([u,y,u,v]);
      if(top&&right)boxes.push({b:[x,y,u,v],id:line.id,segments:[line.id,left.id,top.id,right.id]});
    }
  }
  // A full-size trim rectangle can surround the printed frame.
  const frame=boxes.filter(({b})=>inside(b,[0,0,w,h],tol)&&b[2]-b[0]>=.75*w&&b[3]-b[1]>=.75*h&&
    (b[0]>tol||b[1]>tol||w-b[2]>tol||h-b[3]>tol)).sort((a,b)=>area(b.b)-area(a.b))[0];
  return {boxes,frame};
}

const fieldTags=new Map([["SHEET","NUMBER"],["SHEET_NO","NUMBER"],["ЛИСТ","NUMBER"],["ЛИСТОВ","TOTAL"],
  ["SHEETS","TOTAL"],["NUMBER","NUMBER"],["TOTAL","TOTAL"],["STAGE","STAGE"],["СТАДИЯ","STAGE"],
  ["TITLE","TITLE"],["НАИМЕНОВАНИЕ","TITLE"],["CODE","CODE"],["OBJECT","OBJECT"],["SECTION","SECTION"]]);
function titleBlock(objects,labels,boxes,r,mm){
  const attrs=objects.find(e=>e.type==="INSERT"&&e.attributes?.length&&
    (/штамп|title[ _-]?block|stamp|основн.*надпис/i.test((e.block||e.shape?.[1]||"").slice(0,200))||
     e.attributes.filter(a=>fieldTags.has(a.tag?.toUpperCase())).length>=3));
  const fields={};
  function add(tag,handle,val){
    const v=String(val??"").trim(),number=/^\d{1,5}$/.test(v)&&["NUMBER","TOTAL"].includes(tag);
    fields[tag]={handle:small(handle),filled:v.length>0,...(number?{value:Number(v)}:{})};
  }
  if(attrs){
    for(const a of attrs.attributes){
      const key=fieldTags.get(a.tag?.toUpperCase());
      if(key)add(key,attrs.handle,a.text);
    }
  }
  // Only interpret cells of a 185 x 55 grid with its characteristic header
  // row. An arbitrary rectangle in the lower right is not a title block.
  const candidate=mm&&boxes.find(({b})=>Math.abs((b[2]-b[0])*mm-185)<=1&&Math.abs((b[3]-b[1])*mm-55)<=1&&
    Math.abs(b[2]-r[2])*mm<=12&&Math.abs(b[1]-r[1])*mm<=12);
  let grid=false;
  if(candidate){
    const [x,y]=candidate.b;
    const notes=labels.filter(l=>inside(l.box,candidate.b,.25/mm)).map(l=>({e:l.e,
      x:((l.box[0]+l.box[2])*.5-x)*mm,y:((l.box[1]+l.box[3])*.5-y)*mm}));
    const headers=[[142.5,/стадия|stage/i],[157.5,/^лист$|^sheet$/i],[175,/листов|sheets/i]];
    grid=headers.filter(([cx,re])=>notes.some(n=>Math.abs(n.x-cx)<6&&Math.abs(n.y-27.5)<2.6&&re.test(n.e.shape[4].trim()))).length>=2;
    if(grid){
      for(const [tag,l,b,u,t] of [["CODE",65,45,185,55],["OBJECT",65,30,185,45],["SECTION",65,15,135,30],
        ["TITLE",65,7,135,15],["STAGE",135,15,150,25],["NUMBER",150,15,165,25],["TOTAL",165,15,185,25]]){
        if(fields[tag])continue;
        const n=notes.find(n=>n.x>l&&n.x<u&&n.y>b&&n.y<t);
        if(n)add(tag,n.e.handle,n.e.shape[4]);
        else fields[tag]={filled:false,window:rect([x+l/mm,y+b/mm,x+u/mm,y+t/mm])};
      }
    }
  }
  if(!grid&&!attrs)return null;
  return {handle:small(attrs?.handle||candidate.id),source:grid?"grid_185x55":"block_attributes",
    ...(grid?{window:rect(candidate.b)}:{}),fields,empty:Object.keys(fields).filter(k=>!fields[k].filled)};
}

// Exclude every viewport in full. An unmodelled paper entity makes all
// suggestions unsafe. Reserve the complete stamp, including blank cells.
function freeSpace(objects,labels,frame,stamp,views,mm){
  if(!frame||!mm||objects.length>6000)return [];
  const [x,y,u,v]=frame.b,stepX=(u-x)/32,stepY=(v-y)/24;
  const grid=Array.from({length:24},()=>new Uint8Array(32));
  const border=new Set(frame.segments||[frame.id]);
  function mark(b){
    const gap=2/mm,i=Math.max(0,Math.floor((b[0]-gap-x)/stepX)),j=Math.ceil((b[2]+gap-x)/stepX);
    for(let k=Math.max(0,Math.floor((b[1]-gap-y)/stepY));k<Math.min(24,Math.ceil((b[3]+gap-y)/stepY));k++){
      if(i<32&&j>0)grid[k].fill(1,i,j);
    }
  }
  if(stamp?.window)mark(stamp.window);
  for(const view of views)mark(view.window);
  for(const l of labels)mark(l.box);
  for(const e of objects){
    if(border.has(e.handle))continue;
    const s=e.shape;
    if(!s)return [];
    if(s[0]==="L")mark(bounds(s.slice(1)));
    else if(s[0]==="V"&&!s[1].some(p=>p[2]))mark(bounds(s[1]));
    else if(["C","A","E"].includes(s[0])){
      const r=s[0]==="E"?Math.hypot(...s[2]):s[2];
      mark([s[1][0]-r,s[1][1]-r,s[1][0]+r,s[1][1]+r]);
    }else if(!["T","W","Z"].includes(s[0]))return [];
  }
  let best=null,score=0;
  for(let i=1;i<23;i++){
    const mask=new Uint8Array(32);
    for(let j=i;j<23;j++){
      let start=1;
      for(let k=1;k<31;k++){
        if(mask[k]|=grid[j][k]){start=k+1;continue;}
        const w=k-start+1,h=j-i+1;
        if(w*h>score&&w*stepX*mm>=35&&h*stepY*mm>=12){
          best=rect([x+stepX*start,y+stepY*i,x+stepX*(k+1),y+stepY*(j+1)]);
          score=w*h;
        }
      }
    }
  }
  return best?[best]:[];
}

export function sheets(doc,flat,measurement){
  const layers=new Map(doc.layers.map(l=>[l.name.toUpperCase(),l]));
  const papers=new Map((doc.papers||[]).map(p=>[p.name,p]));
  const entries=new Map(),model=[],pages=[],seenNumbers=new Map();
  const names=new Set([...(doc.layouts||[]),...papers.keys()]);
  names.delete("Model");
  let truncated=false,work=2_000_000,remaining=27000;
  const bytes=new TextEncoder();
  const plotted=e=>![e.layer,...(e.parentLayers||[])].some(n=>{
    const l=layers.get(n?.toUpperCase());return l?.off||l?.plot===false;
  });
  function note(e){
    const result=label(e,measurement);
    if(!result)return null;
    result.box=bounds(result.points);
    return result.box.every(Number.isFinite)&&area(result.box)>0?result:null;
  }
  for(const e of flat){
    if(--work<0){truncated=true;break;}
    if(e.hidden||e.type!=="VIEWPORT"&&!plotted(e))continue;
    const isModel=e.layout==="Model";
    if(!isModel){
      names.add(e.layout);
      if(!entries.has(e.layout))entries.set(e.layout,{objects:[],labels:[],unmeasured:0});
      entries.get(e.layout).objects.push(e);
    }
    const list=isModel?model:entries.get(e.layout).labels;
    if(e.shape?.[0]==="T"){
      const l=note(e);
      if(l)list.push(l);
      else if(!isModel)entries.get(e.layout).unmeasured++;
    }
    for(const [index,s] of (e.labels||[]).entries()){
      if(--work<0){truncated=true;break;}
      if(s?.[0]!=="T")continue;
      const item={...e,shape:s,type:"ATTRIB",handle:e.handle+"#"+index,layer:s[9]&&s[9]!=="0"?s[9]:e.layer};
      const l=plotted(item)&&note(item);if(l)list.push(l);
    }
  }
  for(const name of names){
    if(pages.length>=32||work<0){truncated=true;break;}
    const p=papers.get(name),mm=MM.get(p?.units);
    const {objects,labels,unmeasured}=entries.get(name)||{objects:[],labels:[],unmeasured:0};
    const page={name:small(name),units:p?.units??null,labels:labels.length,unmeasured,issues:[],issue_count:0};
    const issue=(kind,data={})=>{
      page.issue_count++;
      if(page.issues.length<10)page.issues.push({kind,...data});
    };
    if(!mm||!(p.width>0&&p.height>0)){
      issue("paper_size_unknown");
    }else{
      const w=p.width,h=p.height,paper=[0,0,w,h],tol=.1/mm;
      page.size_mm=rect([w*mm,h*mm]);
      page.format=FORMATS.find(([,a,b])=>Math.abs(a-Math.min(w,h)*mm)<1&&Math.abs(b-Math.max(w,h)*mm)<1)?.[0]??null;
      const {frame,boxes}=frameCandidates(objects,w,h,tol);
      page.frame=frame?{handle:small(frame.id),window:rect(frame.b),margins_mm:rect([
        frame.b[0]*mm,frame.b[1]*mm,(w-frame.b[2])*mm,(h-frame.b[3])*mm])}:null;
      page.stamp=titleBlock(objects,labels,boxes,frame?.b||paper,mm);
      if(page.stamp){
        const {empty,fields}=page.stamp;
        if(empty.length)issue("empty_stamp_fields",{fields:empty});
        if(fields.NUMBER?.value){
          const number=fields.NUMBER.value;
          if(seenNumbers.has(number))issue("repeated_sheet_number",{number,other:seenNumbers.get(number)});
          else seenNumbers.set(number,page.name);
          if(fields.TOTAL?.value!=null&&number>fields.TOTAL.value)issue("sheet_number_exceeds_total",{number});
        }
      }
      for(const q of labels){
        const kind=!inside(q.box,paper,tol)?"outside_paper":
          frame&&!inside(q.box,frame.b,tol)?"outside_frame":null;
        if(kind)issue(kind,{handle:small(q.e.handle),window:rect(q.box),approximate:q.approximate});
      }
      page.viewports=[];
      let unsupported=0;
      vps:for(const e of objects){
        if(e.type!=="VIEWPORT"||e.shape?.[0]==="Z")continue;
        if(e.shape?.[0]!=="W"){unsupported++;continue;}
        if(page.viewports.length>=12){truncated=true;page.truncated=true;break;}
        const [,[x,y],width,height,[cx,cy],scale,[tx,ty],angle,frozen]=e.shape;
        const box=[x-width/2,y-height/2,x+width/2,y+height/2];
        const view={handle:small(e.handle),window:rect(box),zoom:scale,scale_denominator:MM.has(doc.insunits)?
          round(MM.get(doc.insunits)/(mm*scale)):null,projected_labels:0,clipped_labels:0,overlap_risks:0};
        page.viewports.push(view);
        const excluded=new Set(frozen.map(n=>n.toUpperCase())),rot=rotate(0,0,angle*Math.PI/180);
        for(const q of model){
          if(--work<0){page.truncated=truncated=true;break vps;}
          if([q.e.layer,...(q.e.parentLayers||[])].some(n=>excluded.has(layers.get(n?.toUpperCase())?.handle?.toUpperCase())))continue;
          const poly=q.points.map(([a,b])=>{
            const [sx,sy]=rot([a-tx,b-ty]);
            return [x+scale*(sx-cx),y+scale*(sy-cy)];
          });
          const ext=bounds(poly);
          if(!intersects(box,ext))continue;
          const clipped=crop(poly,box),bb=bounds(clipped);
          if(clipped.length<3||area(bb)<=tol*tol)continue;
          view.projected_labels++;
          if(!inside(ext,box,tol)){
            view.clipped_labels++;
            issue("viewport_clips_text",{viewport:view.handle,handle:small(q.e.handle),
              window:rect(ext),approximate:q.approximate});
          }
          for(const l of labels){
            if(--work<0){page.truncated=truncated=true;break vps;}
            if(!intersects(bb,l.box)||!overlap(clipped,l.points,tol))continue;
            view.overlap_risks++;
            issue("viewport_text_overlap",{viewport:view.handle,model:small(q.e.handle),paper:small(l.e.handle),
              window:rect(bb),approximate:q.approximate||l.approximate});
          }
        }
      }
      page.unsupported_viewports=unsupported;
      page.free_candidates=unsupported||unmeasured||page.truncated?[]:freeSpace(objects,labels,frame,page.stamp,page.viewports,mm);
    }
    if(page.issue_count>page.issues.length)page.more_issues=page.issue_count-page.issues.length;
    remaining-=bytes.encode(JSON.stringify(page)).length;
    if(remaining<0){truncated=true;break;}
    pages.push(page);
  }
  return {layout_count:names.size,pages,truncated,units:"paper_space",
    assumptions:["1:1 paper output at origin","rectangular planar viewports","block and MTEXT extents estimated",
      "frame, stamp and free areas are candidates","confirm on plot"]};
}
