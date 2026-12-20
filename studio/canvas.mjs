// Two-dimensional model coordinates are kept in drawing units. Only this
// module knows about screen pixels, device scale and the inverted Y axis.
import {Crossings,inSweep,distanceToLine,labelOverlap} from "./snap.mjs";
const TAU=Math.PI*2, deg=Math.PI/180;
const palette=["#f1f5fa","#fa7d74","#ffd48b","#6fdbaa","#65dfdc","#70a7ff","#da91df","#e4ebf3","#98a7be","#bfcede"];
export function color(e){
  if(e?.rgb!=null)return "#"+(e.rgb&0xffffff).toString(16).padStart(6,"0");
  const i=e?.aci??7;
  if(i>=10&&i<250)return "hsl("+Math.floor((i-10)/10)*15+" 83% "+(i%2?75:65)+"%)";
  return palette[i]||palette[7];
}
// Adapt print RGB values only on the dark workspace. Keep the original data
// intact for paper, layer swatches and downloads.
function screenInk(ink){
  if(ink[0]!=="#")return ink;
  const c=[1,3,5].map(i=>parseInt(ink.slice(i,i+2),16));
  const luma=c[0]*.213+c[1]*.715+c[2]*.072;
  if(luma>=156)return ink;
  const goal=Math.max(...c)-Math.min(...c)<42?211:176;
  return "rgb("+c.map(x=>Math.min(255,Math.round(x+goal-luma))).join(" ")+")";
}
function paperInk(ink){
  if(ink[0]!=="#")return "#283648";
  const c=[1,3,5].map(i=>parseInt(ink.slice(i,i+2),16));
  const luma=c[0]*.213+c[1]*.715+c[2]*.072;
  if(luma<158)return ink;
  if(Math.max(...c)-Math.min(...c)<42)return "#142030";
  return "rgb("+c.map(x=>Math.max(0,Math.round(x+112-luma))).join(" ")+")";
}
const box=()=>[Infinity,Infinity,-Infinity,-Infinity];
function add(b,[x,y]){
  b[0]=Math.min(b[0],x);b[1]=Math.min(b[1],y);b[2]=Math.max(b[2],x);b[3]=Math.max(b[3],y);
}
function union(b,f){if(f[0]<=f[2]){add(b,f);add(b,[f[2],f[3]]);}}
function global(m,[x,y]){return [m.a*x+m.c*y+m.e,m.b*x+m.d*y+m.f];}
function hitBox(b,x,y,t){return x>=b[0]-t&&y>=b[1]-t&&x<=b[2]+t&&y<=b[3]+t;}
function readable(s){
  return s.replace(/\\[Pp]/g,"\n").replace(/\\U\+([A-Fa-f0-9]{4})/g,(_,n)=>String.fromCharCode(parseInt(n,16)))
    .replace(/%%[cC]/g,"Ø").replace(/%%[dD]/g,"°").replace(/%%[pP]/g,"±")
    .replace(/\\[ACcFfHhQqTtWw][^;]{0,255};/g,"").replace(/[{}]/g,"").replace(/\\~/g," ");
}
function trace(s,m,budget){
  const p=new Path2D(), bounds=box(), points=[], lines=[], snaps=[],parts=[];
  let fill=false,label=null,circle=null,pattern=null;
  function take(q,point=true){
    if(--budget.points<0)throw Error("SCENE_LIMIT");
    const v=global(m,q);
    if(!v.every(n=>Number.isFinite(n)&&Math.abs(n)<1e14))throw Error("RANGE");
    add(bounds,v);
    if(point)snaps.push(v);
    return v;
  }
  function line(q,start=false){
    const v=take(q);
    if(start)p.moveTo(...v);
    else {
      const start=points.at(-1);
      p.lineTo(...v);lines.push([start,v]);parts.push(lines.at(-1));
      snaps.push([(start[0]+v[0])/2,(start[1]+v[1])/2]);
    }
    points.push(v);
  }
  function curve(center,rx,ry,angle,start,span,connect=false){
    if(!(rx>0&&ry>0&&span!==0&&Math.abs(span)<=TAU+1e-8))throw Error("CURVE");
    const [x,y]=center,c=Math.cos(angle),d=Math.sin(angle);
    const at=a=>[x+rx*c*Math.cos(a)-ry*d*Math.sin(a),y+rx*d*Math.cos(a)+ry*c*Math.sin(a)];
    const arc=new Path2D();
    arc.ellipse(x,y,rx,ry,angle,start,start+span,span<0);
    if(connect){
      // Convert circular bulges into a single connected path with tangent
      // cubic segments. Full circles and ellipses use a native canvas arc.
      const k=Math.ceil(Math.abs(span)/(Math.PI/4)),step=span/k;
      const tangent=(a,t)=>global(m,[x+rx*(Math.cos(a)-t*Math.sin(a)),y+rx*(Math.sin(a)+t*Math.cos(a))]);
      for(let i=0;i<k;i++){
        const a=start+i*step,b=a+step,t=4/3*Math.tan(step/4);
        p.bezierCurveTo(...tangent(a,t),...tangent(b,-t),...global(m,at(b)));
      }
    }else p.addPath(arc,m);
    const worldCenter=global(m,center);
    if(worldCenter.every(n=>Number.isFinite(n)&&Math.abs(n)<1e14))snaps.push(worldCenter);
    const sx=Math.hypot(m.a,m.b),sy=Math.hypot(m.c,m.d);
    if(rx===ry&&Math.abs(sx-sy)<1e-10*sx&&Math.abs(m.a*m.c+m.b*m.d)<1e-10*sx*sy){
      const [x0,y0]=global(m,at(start));
      const a=Math.atan2(y0-worldCenter[1],x0-worldCenter[0]);
      parts.push({center:worldCenter,r:rx*sx,start:a,span:(m.a*m.d-m.b*m.c<0?-span:span)});
      if(!connect&&span===TAU)circle=[worldCenter,rx*sx];
    }
    const segments=Math.max(2,Math.ceil(Math.abs(span)*12));
    let last;
    for(let i=0;i<=segments;i++){
      const v=take(at(start+span*i/segments),i===0||i===segments);
      if(last)lines.push([last,v]);
      last=v;
    }
    // Extrema in world axes, including rotated and mirrored block inserts.
    for(const [u,v] of [[m.a,m.c],[m.b,m.d]]){
      const axis=Math.atan2(ry*(v*c-u*d),rx*(u*c+v*d));
      for(const a of [axis,axis+Math.PI])if(inSweep(a,start,span))take(at(a));
    }
    points.push(last);
  }
  switch(s[0]){
    case "L":line(s[1],true);line(s[2]);break;
    case "P":{
      const v=take(s[1]);points.push(v);break;
    }
    case "C":curve(s[1],s[2],s[2],0,0,TAU);break;
    case "A":curve(s[1],s[2],s[2],0,s[3]*deg,s[4]*deg);break;
    case "E":{
      const [x,y]=s[2],r=Math.hypot(x,y);
      curve(s[1],r,r*s[3],Math.atan2(y,x),s[4],s[5]>s[4]?s[5]-s[4]:s[5]-s[4]+TAU);
      break;
    }
    case "S": case "F":
      s.slice(1).forEach((q,i)=>line(q,!i));line(s[1]);p.closePath();fill=s[0]==="S";break;
    case "H":{
      for(const path of s[1]){
        const ring=trace(["V",path,true],m,budget);
        union(bounds,ring.bounds);p.addPath(ring.p);
        for(const v of ring.lines)lines.push(v);
        for(const v of ring.parts)parts.push(v);
        for(const v of ring.snaps)snaps.push(v);
      }
      fill=!s[2].length;
      if(!fill)pattern=s[2].map(([a,x,y,dx,dy])=>{
        const u=Math.cos(a*deg),v=Math.sin(a*deg),tx=m.a*u+m.c*v,ty=m.b*u+m.d*v;
        const len=Math.hypot(tx,ty),nx=-ty/len,ny=tx/len;
        const step=Math.abs(nx*(m.a*dx+m.c*dy)+ny*(m.b*dx+m.d*dy));
        if(!Number.isFinite(step)||step<=0)throw Error("HATCH");
        const [px,py]=global(m,[x,y]);
        return {nx,ny,step,offset:nx*px+ny*py};
      });
      break;
    }
    case "V":{
      const v=s[1];
      line(v[0],true);
      for(let i=0;i<v.length-(s[2]?0:1);i++){
        const [x,y,b]=v[i],next=v[(i+1)%v.length],dx=next[0]-x,dy=next[1]-y;
        if(!b||Math.abs(b)<1e-9||!(dx||dy)){line(next);continue;}
        const f=(1-b*b)/(4*b),cx=x+dx/2-dy*f,cy=y+dy/2+dx*f;
        const r=Math.hypot(x-cx,y-cy);
        curve([cx,cy],r,r,0,Math.atan2(y-cy,x-cx),4*Math.atan(b),true);
      }
      break;
    }
    case "T":{
      if((budget.chars-=s[4].length)<0)throw Error("SCENE_LIMIT");
      const v=take(s[1]),text=readable(s[4]),rows=text.split("\n");
      if(rows.length>2048)throw Error("SCENE_LIMIT");
      const size=s[2]*Math.hypot(m.c,m.d),a=s[3]*deg;
      const angle=Math.atan2(m.b*Math.cos(a)+m.d*Math.sin(a),m.a*Math.cos(a)+m.c*Math.sin(a));
      const width=size*Math.max(...rows.map(t=>t.length),1)*0.82;
      const dx=s[5]===1?-width/2:s[5]===2?-width:0;
      const dy=s[6]===3?-size:s[6]===2?-size/2:0;
      for(const x of [dx,dx+width])for(const y of [dy-(rows.length-1)*size*1.35,dy+size])
        add(bounds,[v[0]+x*Math.cos(angle)-y*Math.sin(angle),v[1]+x*Math.sin(angle)+y*Math.cos(angle)]);
      label={v,rows,size,angle,h:s[5],vAlign:s[6],local:[dx,dy-(rows.length-1)*size*1.35,dx+width,dy+size]};
      break;
    }
    default:return null;
  }
  return {bounds,p,lines,snaps,parts,fill,label,circle,pattern,point:s[0]==="P"?points[0]:null};
}

export function prepare(doc,layout){
  const shapes=[],bounds=box(),layers=new Map(doc.layers.map(l=>[l.name,l]));
  const blocks=new Map(doc.blocks.map(b=>[b.name.toUpperCase(),b]));
  const issues=new Map(),index=new Map(),extents=new Map(),budget={items:100000,points:1200000,chars:2000000};
  const warn=k=>issues.set(k,(issues.get(k)||0)+1);
  const paper=doc.papers?.find(p=>p.name===layout);
  const model=layout==="Model"?[]:doc.entities.filter(e=>e.layout==="Model");
  let projection=null;
  function visit(e,m,layer,entity,depth,ancestors,parentLayers){
    if(--budget.items<0)throw Error("SCENE_LIMIT");
    if(e.hidden||e.type==="POINT"&&e.layer.toLowerCase()==="defpoints")return;
    const s=e.shape;
    if(!s){warn(e.type);return;}
    const name=e.layer==="0"?layer:e.layer;
    const layerSpec=layers.get(name);
    if(s[0]==="Z")return;
    if(s[0]==="W"){
      if(projection||depth||layout==="Model"){warn("VIEWPORT");return;}
      const [,[x,y],w,h,[cx,cy],scale,[tx,ty],angle,frozen]=s;
      const rect=[x-w/2,y-h/2,x+w/2,y+h/2];
      if(!rect.every(n=>Number.isFinite(n)&&Math.abs(n)<1e14)){warn("VIEWPORT");return;}
      const matrix=m.translate(x,y).scale(scale).translate(-cx,-cy).rotate(angle).translate(-tx,-ty);
      projection={rect,frozen:new Set(frozen.map(n=>n.toUpperCase()))};
      union(extents.get(entity),rect);union(bounds,rect);
      const path=[name];
      for(const q of model){
        if(q.type==="VIEWPORT")continue;
        projection.member=q;
        visit(q,matrix,q.layer,entity,0,[],path);
      }
      projection=null;
      return;
    }
    if(projection&&(layerSpec?.plot===false||projection.frozen.has(layerSpec?.handle?.toUpperCase())))return;
    if(paper&&layerSpec?.plot===false)return;
    const mat=e.mirror_x?m.scale(-1,1):m;
    if(s[0]==="I"){
      const key=s[1].toUpperCase(),block=e.previewBlock||blocks.get(key);
      if(depth>=12||ancestors.includes(key)){warn("CYCLE");return;}
      if(!block){warn(e.type);return;}
      const t=mat.translate(...s[2]).rotate(s[5]).scale(s[3],s[4]).translate(-block.base[0],-block.base[1]);
      const chain=[...ancestors,key],lineage=parentLayers.includes(name)?parentLayers:[...parentLayers,name];
      for(const item of block.items)visit(item,t,name,entity,depth+1,chain,lineage);
      for(const text of e.labels||[])visit({shape:text,layer:text[8]||name,type:"ATTRIB"},m,name,entity,depth+1,chain,lineage);
      return;
    }
    let item;
    try{item=trace(s,mat,budget);}catch(error){
      if(error.message==="SCENE_LIMIT")throw error;
      warn(e.type);return;
    }
    if(!item){warn(e.type);return;}
    if(projection){
      item.clip=projection.rect;
      const [x,y,a,b]=item.clip,bb=item.bounds;
      if(bb[0]>a||bb[2]<x||bb[1]>b||bb[3]<y)return;
      item.member=projection.member;
      item.snaps=item.snaps.filter(q=>hitBox(item.clip,...q,0));
    }
    // Arc centres can fall outside their extents. Keep them eligible for
    // snapping without expanding the fit rectangle or selecting empty space.
    item.snapBounds=item.bounds.slice();
    for(const q of item.snaps)add(item.snapBounds,q);
    item.ink=color(e.rgb!=null||e.aci>0&&e.aci<256?e:layerSpec);
    item.color=paper?paperInk(item.ink):screenInk(item.ink);
    item.weight=e.weight??layerSpec?.weight??25;
    item.dash=/CENTER|DASH|HIDDEN|CHAIN|ОСЕВ|ШТРИХ/i.test(e.line_type||layerSpec?.line_type||"");
    item.layer=name;item.entity=entity;
    item.ancestors=ancestors;item.parentLayers=parentLayers;
    shapes.push(item);
    if(!projection){union(bounds,item.bounds);union(extents.get(entity),item.bounds);}
  }
  const entities=doc.entities.filter(e=>e.layout===layout);
  for(const e of entities){
    if(e.handle)index.set(e.handle.toUpperCase(),e);
    extents.set(e,box());
    visit(e,new DOMMatrix(),e.layer,e,0,[],[]);
  }
  const locked=new Set(doc.layers.filter(l=>l.locked).map(l=>l.name.toLowerCase()));
  if(paper)union(bounds,[0,0,paper.width,paper.height]);
  const key=layout.toLowerCase();
  const units=layout==="Model"?doc.insunits:paper?.units??(Object.hasOwn(doc.paper_units||{},key)?doc.paper_units[key]:0);
  return {doc,layout,paper,units,shapes,bounds,layers,locked,issues,index,extents,entities};
}

function hatching(c,item,z,screen){
  const [a,b,u,v]=item.bounds;
  const l=Math.max(a,screen[0]),r=Math.min(u,screen[2]),bot=Math.max(b,screen[1]),top=Math.min(v,screen[3]);
  if(l>=r||bot>=top)return;
  const x=(l+r)/2,y=(top+bot)/2,rad=Math.hypot(r-l,top-bot)/2;
  c.save();c.clip(item.p,"evenodd");c.setLineDash([]);
  for(const {nx,ny,offset,step} of item.pattern){
    if(step*z<1.6){
      const alpha=c.globalAlpha;c.globalAlpha*=.38;c.fill(item.p,"evenodd");c.globalAlpha=alpha;continue;
    }
    const base=nx*x+ny*y-offset;
    const first=Math.ceil((base-rad)/step),last=Math.floor((base+rad)/step);
    const count=Math.min(last-first+1,4096);
    c.beginPath();
    for(let i=0;i<count;i++){
      const n=(first+i)*step-base,px=x+nx*n,py=y+ny*n;
      c.moveTo(px+ny*rad,py-nx*rad);c.lineTo(px-ny*rad,py+nx*rad);
    }
    c.stroke();
  }
  c.restore();
}

const changeColors={added:"#60e3ac",removed:"#fc7878",modified:"#ffcc66"};
export class Viewer{
  constructor(canvas,events){
    this.canvas=canvas;this.ctx=canvas.getContext("2d");this.events=events;
    this.zoom=1;this.origin=[0,0];this.tool="pick";this.hidden=new Set();
    this.snap=true;this.grid=true;this.selection=new Set();this.marks=[];this.pointers=new Map();
    this.mode="current";this.changes=new Map();this.frame=0;
    this.install();
    this.observer=new ResizeObserver(()=>this.resize());this.observer.observe(canvas);this.resize();
  }
  load(scene,other=null,fit=true){
    this.down=null;this.scene=scene;this.other=other;this.selection.clear();this.hover=null;this.anchor=null;this.marks=[];
    this.changes=new Map();this.defs=new Set();this.pointer=null;
    for(const c of scene.doc.comparison?.changes||[]){
      if(c.handle)this.changes.set(c.handle,c.change);
      else if(c.definition)this.defs.add(c.definition);
    }
    this.mode=other?"overlay":"current";
    if(fit)this.fit();
    this.paint();
  }
  resize(){
    const w=this.canvas.clientWidth,h=this.canvas.clientHeight;
    this.dpr=Math.min(devicePixelRatio||1,2.5);
    this.canvas.width=Math.round(w*this.dpr);this.canvas.height=Math.round(h*this.dpr);
    if(this.w&&this.h){this.origin[0]+=(w-this.w)/2;this.origin[1]+=(h-this.h)/2;}
    this.w=w;this.h=h;
    if(this.scene&&this.fitted)this.fit();
    this.paint();
  }
  fit(items){
    const b=box();
    for(const scene of this.sources()){
      if(!items)union(b,scene.bounds);
      else for(const e of items){const bounds=scene.extents.get(e);if(bounds)union(b,bounds);}
    }
    if(b[0]>b[2])return;
    this.fitted=!items;
    const [x,y,x2,y2]=b,w=x2-x||1,h=y2-y||1;
    const compact=!!this.events.compact;
    const padding=compact?44:this.w<600?30:82;
    const inset=this.events.bottomInset?.()||0,top=this.w<540?116:76;
    const height=compact?Math.max(60,this.h-44):inset?Math.max(42,this.h-top-inset):Math.max(100,this.h-150);
    this.zoom=Math.min(1e7,Math.max(1e-8,Math.min(Math.max(100,this.w-padding)/w,height/h)*(items?.length?0.76:0.94)));
    this.origin=[this.w/2-(x+x2)/2*this.zoom,(compact?this.h/2:inset?top+height/2:this.h/2+12)+(y+y2)/2*this.zoom];
    this.paint();
  }
  sources(){return this.other&&this.mode!=="current"?this.mode==="old"?[this.other]:[this.other,this.scene]:this.scene?[this.scene]:[];}
  screen([x,y]){return [this.origin[0]+x*this.zoom,this.origin[1]-y*this.zoom];}
  world([x,y]){return [(x-this.origin[0])/this.zoom,(this.origin[1]-y)/this.zoom];}
  zoomAt(factor,q=[this.w/2,this.h/2]){
    this.fitted=false;
    const z=Math.min(1e7,Math.max(1e-8,this.zoom*factor)),gain=z/this.zoom;
    this.origin=this.origin.map((o,k)=>q[k]+(o-q[k])*gain);this.zoom=z;this.paint();
  }
  select(list,fit=false){this.selection=new Set(list);if(fit)this.fit(list);this.paint();}
  setTool(id){
    if(this.down?.box||this.down?.grip)this.down=null;
    this.tool=id;this.marks=[];this.pointer=null;this.hover=null;this.activeSnap=null;
    this.canvas.dataset.tool=id;this.paint();
  }
  visible(item){
    if(this.isolated!=null)return item.layer===this.isolated||item.parentLayers.includes(this.isolated);
    return !this.hidden.has(item.layer)&&!item.parentLayers.some(name=>this.hidden.has(name));
  }
  overlayHidden(scene,item){
    if(this.mode!=="overlay"||scene!==this.other)return false;
    const status=this.change(item);
    return !status||item.label&&status==="modified";
  }
  change(item){
    return this.changes.get(item.entity.handle?.toUpperCase())||this.changes.get(item.member?.handle?.toUpperCase())||
      (item.ancestors.some(n=>this.defs.has(n))?"modified":null);
  }
  pick(q,nearest=false,exclude=null){
    let best=(nearest?12:7)/this.zoom,hit=null;
    for(const scene of this.sources()){
      const crossings=nearest?new Crossings(q):null;
      for(const it of scene.shapes){
        if(it.entity===exclude)continue;
        if(!hitBox(nearest?it.snapBounds:it.bounds,q[0],q[1],best)||!this.visible(it)||it.clip&&!hitBox(it.clip,...q,0))continue;
        if(this.overlayHidden(scene,it))continue;
        if(nearest){
          for(const pt of it.snaps){
            const d=Math.hypot(pt[0]-q[0],pt[1]-q[1]);
            if(d<=best){best=d;hit=pt;}
          }
          if(best)crossings.add(it.parts,it.clip,best);
        }else{
          if(it.label&&hitBox(it.bounds,...q,0)&&labelOverlap(it.label,[...q,...q])){best=0;hit=it.entity;}
          if(it.point&&Math.hypot(it.point[0]-q[0],it.point[1]-q[1])<=best)hit=it.entity;
          if(it.circle){
            const [[x,y],r]=it.circle,d=Math.abs(Math.hypot(q[0]-x,q[1]-y)-r);
            if(d<=best){best=d;hit=it.entity;}
            continue;
          }
          for(const segment of it.lines){
            const d=distanceToLine(q,segment);
            if(d<=best){best=d;hit=it.entity;}
          }
        }
      }
      const cross=crossings?.closest(best);
      if(cross){hit=cross;best=Math.hypot(q[0]-cross[0],q[1]-cross[1]);}
    }
    return hit;
  }
  install(){
    const el=this.canvas;
    const pos=e=>{const r=el.getBoundingClientRect();return [e.clientX-r.left,e.clientY-r.top];};
    const pinch=()=>{const [a,b]=this.pointers.values();return [Math.hypot(b[0]-a[0],b[1]-a[1]),[(a[0]+b[0])/2,(a[1]+b[1])/2]];};
    el.addEventListener("wheel",e=>{if(e.ctrlKey&&Math.abs(e.deltaY)>60)return;e.preventDefault();this.zoomAt(Math.exp(Math.max(-1,Math.min(1,-e.deltaY*.0016))),pos(e));},{passive:false});
    el.addEventListener("dblclick",()=>{if(this.tool==="pick")this.fit();});
    el.addEventListener("pointerdown",e=>{
      if(!this.scene||e.button>1)return;
      el.focus({preventScroll:true});el.setPointerCapture(e.pointerId);
      const q=pos(e);this.pointers.set(e.pointerId,q);
      if(this.pointers.size>=2){this.pinch=pinch();this.down=null;this.paint();return;}
      const picking=this.tool==="pick"&&e.button===0;
      const grip=picking&&this.events.grip?.(q,e.pointerType==="touch"?14:8);
      const box=picking&&!grip&&!!this.events.box&&(this.events.canBox?.()??true);
      this.down={q,o:[...this.origin],pan:e.button===1||this.tool==="pan",moved:false,box,grip,
        add:e.shiftKey||e.ctrlKey||e.metaKey};
    });
    el.addEventListener("pointermove",e=>{
      if(!this.scene)return;
      const q=pos(e);
      if(this.pointers.has(e.pointerId))this.pointers.set(e.pointerId,q);
      if(this.pointers.size===2){
        const [dist,p]=pinch();
        this.zoomAt(dist/(this.pinch[0]||1),this.pinch[1]);
        this.origin=this.origin.map((n,k)=>n+p[k]-this.pinch[1][k]);this.pinch=[dist,p];
        return;
      }
      if(this.down){
        const d=q.map((v,i)=>v-this.down.q[i]);
        if(Math.hypot(...d)>4)this.down.moved=true;
        if(this.down.grip){
          const a=this.down.grip;
          if(this.down.moved){
            const w=this.world(q);
            this.activeSnap=this.snap?this.pick(w,true,a.e):null;
            a.target=this.activeSnap||w;
            if(e.shiftKey&&!this.activeSnap){
              const axis=Math.abs(w[0]-a.p[0])>Math.abs(w[1]-a.p[1])?1:0;
              a.target[axis]=a.p[axis];
            }
            this.events.move(a.target);this.hover=null;this.paint();
          }
          return;
        }
        if(this.down.box&&this.down.moved){
          this.down.end=q;this.hover=null;this.events.move(this.world(q));this.paint();return;
        }
        if(this.down.pan||this.down.moved){
          this.fitted=false;this.origin=this.down.o.map((v,i)=>v+d[i]);this.paint();return;
        }
      }
      const w=this.world(q);
      if(this.tool==="draw"){
        this.events.draft(w,false,e.shiftKey);this.paint();return;
      }
      this.hover=this.tool==="pick"?this.pick(w):null;
      this.activeSnap=this.measuring&&this.snap?this.pick(w,true):null;
      this.pointer=this.activeSnap||w;this.events.move(this.pointer);this.paint();
    });
    el.addEventListener("pointerup",e=>{
      this.pointers.delete(e.pointerId);
      const d=this.down;this.down=null;
      if(d?.grip){
        this.activeSnap=null;this.paint();
        if(!this.pointers.size)this.events.release?.(d.grip);
        return;
      }
      if(d?.box&&d.moved){
        this.paint();
        if(!this.pointers.size)this.events.box(this.world(d.q),this.world(pos(e)),d.add);
        return;
      }
      if(!d||d.moved||d.pan||this.pointers.size)return;
      const w=this.world(pos(e));
      if(this.tool==="pick")this.events.pick(this.pick(w),d.add);
      else if(this.tool==="draw")this.events.draft(w,true,e.shiftKey);
      else if(this.measuring){
        const q=(this.snap&&this.pick(w,true))||w;
        if(this.tool==="distance"&&this.marks.length===2||this.finished){this.marks=[];this.finished=false;}
        if(this.tool==="area"&&this.marks.length>=3&&Math.hypot(...q.map((v,i)=>v-this.marks[0][i]))*this.zoom<10){this.finish();return;}
        this.marks.push(q);this.pointer=null;this.events.measure(this.marks,false);this.paint();
      }
    });
    el.addEventListener("pointercancel",e=>{this.pointers.delete(e.pointerId);this.down=null;this.paint();});
    el.addEventListener("pointerleave",()=>{this.hover=this.pointer=this.activeSnap=null;this.events.leave?.();this.paint();});
    el.addEventListener("keydown",e=>{
      if(e.key.startsWith("Arrow")){
        e.preventDefault();this.fitted=false;
        this.origin[0]+=e.key==="ArrowLeft"?40:e.key==="ArrowRight"?-40:0;
        this.origin[1]+=e.key==="ArrowUp"?40:e.key==="ArrowDown"?-40:0;this.paint();
      }
    });
  }
  get measuring(){return this.tool==="distance"||this.tool==="area";}
  finish(){if(this.tool==="area"&&this.marks.length>=3){this.finished=true;this.events.measure(this.marks,true);this.paint();}}
  paint(){if(!this.frame)this.frame=requestAnimationFrame(()=>{this.frame=0;this.render();});}
  render(){
    const c=this.ctx,z=this.zoom,[ox,oy]=this.origin,w=this.w,h=this.h,d=this.dpr;
    c.setTransform(d,0,0,d,0,0);c.clearRect(0,0,w,h);
    const unit=10**Math.floor(Math.log10(110/z)),space=unit*z;
    const step=space<22?space*5:space<50?space*2:space;
    if(this.grid){
      c.strokeStyle="#2a3746";c.lineWidth=1;c.beginPath();
      for(let x=ox%step;x<w;x+=step){const vx=Math.floor(x)+.5;c.moveTo(vx,0);c.lineTo(vx,h);}
      for(let y=oy%step;y<h;y+=step){const vy=Math.floor(y)+.5;c.moveTo(0,vy);c.lineTo(w,vy);}
      c.stroke();
    }
    const paper=(this.mode==="old"?this.other:this.scene)?.paper;
    const light=paper&&this.mode!=="overlay";
    if(light){
      c.fillStyle="#fff";c.fillRect(ox,oy-paper.height*z,paper.width*z,paper.height*z);
    }
    const selected=[],screen=[-ox/z,(oy-h)/z,(w-ox)/z,oy/z];
    const paintItem=(item,highlight,isOld)=>{
      const change=this.change(item),both=this.mode==="overlay";
      const hue=highlight?(light?(this.selection.has(item.entity)?"#b32424":"#1857ac"):(this.selection.has(item.entity)?"#fff197":"#91c6ff")):
        both?(change?changeColors[isOld?"removed":change]:"#738194"):item.color;
      c.globalAlpha=highlight?1:both?(change?1:.64):1;
      c.fillStyle=c.strokeStyle=hue;
      if(item.label){
        const {v,rows,size,angle,h,vAlign}=item.label,px=size*z*1.24;
        if(px<2||px>4000)return;
        c.setTransform(d,0,0,d,0,0);c.translate(...this.screen(v));c.rotate(-angle);
        c.textBaseline=vAlign===2?"middle":vAlign===3?"top":"alphabetic";
        c.textAlign=h===1?"center":h===2?"right":"left";
        c.font=px+'px "Arial",sans-serif';
        rows.forEach((s,i)=>c.fillText(s,0,i*px*1.14));
        return;
      }
      c.setTransform(d*z,0,0,-d*z,d*ox,d*oy);
      c.lineJoin="round";c.lineCap="round";
      const width=highlight?2.65:both&&change?2.25:item.dash?.9:
        item.entity.type==="DIMENSION"?1.07:item.entity.type==="LWPOLYLINE"?1.65:1.26;
      c.lineWidth=light&&!highlight?Math.max(.7/z,item.weight/100/(paper.units===1?25.4:1)):width/z;
      c.setLineDash(item.dash?[11/z,3/z,2/z,3/z]:[]);
      if(item.point)c.fillRect(item.point[0]-2/z,item.point[1]-2/z,4/z,4/z);
      else if(item.pattern)hatching(c,item,z,screen);
      else if(item.fill)c.fill(item.p,"evenodd");
      else c.stroke(item.p);
    };
    const draw=(item,highlight,isOld)=>{
      if(!item.clip)return paintItem(item,highlight,isOld);
      const [x,y,a,b]=item.clip;
      c.save();c.setTransform(d*z,0,0,-d*z,d*ox,d*oy);c.beginPath();
      c.rect(x,y,a-x,b-y);c.clip();paintItem(item,highlight,isOld);c.restore();
    };
    for(const scene of this.sources()){
      for(const item of scene.shapes){
        if(!this.visible(item))continue;
        const [a,b,u,v]=item.bounds;
        if(ox+u*z<0||ox+a*z>w||oy-b*z<0||oy-v*z>h)continue;
        if(this.overlayHidden(scene,item))continue;
        if(this.selection.has(item.entity)||item.entity===this.hover)selected.push(item);
        else draw(item,false,scene===this.other);
      }
    }
    for(const it of selected)draw(it,true,false);
    c.setTransform(d,0,0,d,0,0);c.setLineDash([]);c.globalAlpha=1;
    if(this.measuring){
      let pts=this.marks.map(v=>this.screen(v));
      const pending=this.pointer&&!this.finished&&(this.tool==="area"||this.marks.length===1);
      if(pending&&pts.length)pts.push(this.screen(this.pointer));
      c.strokeStyle="#ffcf70";c.lineWidth=1.75;c.fillStyle="#ffcf7026";c.beginPath();
      pts.forEach((v,i)=>i?c.lineTo(...v):c.moveTo(...v));
      if(this.tool==="area"&&pts.length>2){c.closePath();c.fill();}
      c.stroke();c.fillStyle="#ffcf70";
      pts.forEach(([x,y])=>{c.beginPath();c.arc(x,y,4,0,TAU);c.fill();});
      if(this.activeSnap){const [x,y]=this.screen(this.activeSnap);c.strokeStyle="#70efbd";c.strokeRect(x-6,y-6,12,12);}
    }
    this.events.overlay?.(c);
    if(this.down?.box&&this.down.end){
      const [x,y]=this.down.q,[i,j]=this.down.end,crossing=i<x;
      c.save();c.lineWidth=1.5;
      c.strokeStyle=crossing?"#6aebbb":"#7dbaff";c.fillStyle=crossing?"#39dd9a2c":"#569bff30";
      if(crossing)c.setLineDash([6,4]);
      c.fillRect(x,y,i-x,j-y);c.strokeRect(x,y,i-x,j-y);c.restore();
    }
    this.events.scale(step,step/z);
  }
}
