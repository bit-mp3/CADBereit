// Read the actual strings' extents in the drawing's text styles. Never
// interpolate drawing data in a script. Only numbers and handles leave Lisp.
// The second pass is an in-memory alignment experiment on the disposable
// probe copy. No save may follow. Keep raw boxes for checking the input.
export function probe(marker){
  return [
    '(setvar "DIMZIN" 0)',
    '(defun cbn (n) (princ " ") (princ (rtos n 2 10)))',
    '(defun cbxy (p) (cbn (car p)) (cbn (cadr p)))',
    '(defun cbget (n) (cdr (assoc n cbd)))',
    // Code 2 is reserved for CADBereit source metadata, never a free note.
    '(defun cbmeta (en / x ok t1) (setq x (cdr (assoc -3 (entget en (list "*")))))',
    '(cond ((null x) 1) ((and (= 1 (length x)) (= "CADBEREIT" (caar x)))',
    '(setq ok 2) (foreach t1 (cdar x) (if (/= 1000 (car t1)) (setq ok 0))) ok) (T 0)))',
    '(defun cbmeasure (en / cbd p b m a w h l vis ok)',
    '(setq cbd (entget en) p (cbget 10) m (= (cbget 0) "MTEXT") l (tblsearch "LAYER" (cbget 8)))',
    '(setq vis (and (/= (cbget 60) 1) l (> (cdr (assoc 62 l)) 0) (zerop (logand 1 (cdr (assoc 70 l))))))',
    '(setq ok (and vis (equal (cbget 210) (list 0.0 0.0 1.0) 0.000001) (equal (caddr p) 0.0 0.000001)))',
    '(if ok (if m (progn (setq w (cbget 42) h (cbget 43) a (1- (cbget 71)))',
    '(if (and w h) (setq b (list (list (* -0.5 w (rem a 3)) (* 0.5 h (- (fix (/ a 3)) 2))) (list (* 0.5 w (- 2 (rem a 3))) (* 0.5 h (fix (/ a 3))))))))',
    '(setq b (textbox cbd))))',
    '(if b (progn',
    '(princ "\\n'+marker+':BOX ") (princ (cbget 5)) (cbxy p) (cbxy (car b)) (cbxy (cadr b))',
    '(cbn (if m (atan (cadr (cbget 11)) (car (cbget 11))) (cbget 50)))',
    '(cbn (if (or m (assoc 102 cbd) (assoc 360 cbd) (/= (cbget 71) 0) (not (zerop (logand 4 (cdr (assoc 70 l)))))) 0 (cbmeta en))) (princ "\\n"))))',
    '(setq cbs (ssget "_X" (list (cons 0 "TEXT,MTEXT"))) cbi 0)',
    '(if cbs (repeat (sslength cbs) (cbmeasure (ssname cbs (float cbi))) (setq cbi (1+ cbi))))',
    '(if (= cbi (if cbs (sslength cbs) 0)) (princ (strcat "\\n'+marker+':COUNT " (itoa cbi) "\\n")))',
    '(defun cbalign (en / cbd p q l)',
    '(setq cbd (entget en) p (cbget 10) l (tblsearch "LAYER" (cbget 8)))',
    '(if (and (= (cbget 0) "TEXT") (assoc 11 cbd) (/= (cbget 73) 0) (member (cbget 72) (list 0 1 2))',
    '(not (assoc 102 cbd)) (not (assoc 360 cbd)) (= (cbget 71) 0) l (zerop (logand 5 (cdr (assoc 70 l))))',
    '(equal (cbget 210) (list 0.0 0.0 1.0) 0.000001) (entmod cbd))',
    '(progn (setq q (cdr (assoc 10 (entget en)))) (if (not (equal p q 0.0000001))',
    '(progn (princ "\\n'+marker+':ALIGN ") (princ (cbget 5)) (cbxy q) (princ "\\n"))))))',
    '(setq cbi 0)',
    '(if cbs (repeat (sslength cbs) (cbalign (ssname cbs (float cbi))) (setq cbi (1+ cbi))))',
    '(if (= cbi (if cbs (sslength cbs) 0)) (princ "\\n'+marker+':END\\n"))'
  ];
}

export function readProbe(lines,marker){
  const boxes=new Map(), prefix=marker+":BOX ", count=marker+":COUNT ";
  const alignments=new Map(),align=marker+":ALIGN ";
  const total=Number(lines.find(l=>l.startsWith(count))?.slice(count.length));
  const fail=()=>{throw Object.assign(Error("Incomplete measurement"),{problem:"CORE_VERIFY"});};
  if(!Number.isSafeInteger(total)||total<0||!lines.includes(marker+":END"))fail();
  for(const line of lines){
    if(line.startsWith(align)){
      const [handle,...xy]=line.slice(align.length).trim().split(/\s+/);
      if(!/^[A-F0-9]+$/i.test(handle)||xy.length!==2||!xy.map(Number).every(Number.isFinite)||alignments.has(handle))fail();
      if(boxes.has(handle))alignments.set(handle,xy.map(Number));
      continue;
    }
    if(!line.startsWith(prefix))continue;
    const [handle,...values]=line.slice(prefix.length).trim().split(/\s+/);
    const numbers=values.map(Number);
    if(!/^[A-F0-9]+$/i.test(handle)||numbers.length!==8||!numbers.every(Number.isFinite)||boxes.has(handle))fail();
    boxes.set(handle,numbers);
  }
  if(boxes.size>total)fail();
  return {boxes,total,alignments};
}

// AutoCAD logs missing fonts even for unused styles. Compare the requested
// name (not the fallback) to the base and bigfont of each referenced style.
const fontKey=name=>name.trim().split(/[\\/]/).at(-1).replace(/\.(ttf|shx|otf)$/i,"").toLowerCase();
export function fontUsage(doc,log){
  const missing=new Set();
  let unmatched=0;
  for(const line of log){
    const match=line.match(/(?:вместо|for)\s+\[([^\]]+)\]/i);
    if(match)missing.add(fontKey(match[1]));
    else unmatched++;
  }
  const definitions=new Map(),used=new Map();
  for(const style of doc.text_styles||[]){
    const key=style.name.toLowerCase();
    definitions.set(key,definitions.has(key)?null:style);
  }
  let inline=0;
  function record(e,field){
    if(!["TEXT","MTEXT","ATTDEF","ATTRIB"].includes(e.type))return;
    if(e.type==="MTEXT"&&/\\f/i.test(e.text||e.shape?.[4]||""))inline++;
    const name=e.text_style||"Standard",key=name.toLowerCase();
    if(!used.has(key)){
      const def=definitions.get(key);
      const files=[def?.font,def?.bigfont].filter(Boolean);
      const substituted=files.filter(s=>missing.has(fontKey(s)));
      used.set(key,{name,files,substituted,top_level:0,block_members:0});
    }
    used.get(key)[field]++;
  }
  for(const e of doc.entities)record(e,"top_level");
  for(const block of doc.blocks)for(const e of block.items)record(e,"block_members");
  const styles=[...used.values()];
  const affected=styles.filter(s=>s.substituted.length);
  const referenced=new Set(affected.flatMap(s=>s.substituted.map(fontKey)));
  return {styles:styles.slice(0,64),style_count:styles.length,
    referenced_substitutions:referenced.size,other_substitutions:missing.size-referenced.size,
    affected_top_level:affected.reduce((n,s)=>n+s.top_level,0),
    affected_block_members:affected.reduce((n,s)=>n+s.block_members,0),
    unknown_styles:styles.filter(s=>!s.files.length).length,unparsed_warnings:unmatched,
    inline_mtext: inline,scope:"declared_text_styles_and_block_definitions"};
}

// DXF 10 is the rendered baseline start. For justified TEXT, DXF 11 is the
// author's anchor. A changed baseline is observable on paper even when the
// anchor survives. Only accept an exact independent AutoCAD prediction.
export function compareText(doc,original,measured,expected,equal){
  const predicted=original.alignments||new Map();
  const shifts=[],realigned=[],unknown=[],byHandle=new Map(doc.entities.map(e=>[e.handle,e]));
  for(const [handle,box] of original.boxes){
    if(expected.has(handle))continue;
    const now=measured.boxes.get(handle);
    if(equal(box.slice(0,7),now.slice(0,7)))continue;
    shifts.push(handle);
    const e=byHandle.get(handle);
    if(e?.type==="TEXT"&&e.shape?.[0]==="T"&&e.shape[6]&&
       equal(predicted.get(handle),now.slice(0,2))&&equal(box.slice(2,7),now.slice(2,7))){
      realigned.push(handle);
    }else unknown.push(handle);
  }
  return {changed_text_extents:shifts.length,review_text_handles:shifts.slice(0,30),
    realigned_text:realigned.length,unexplained_changes:unknown.length,
    realigned_by_layout:Object.fromEntries(count(realigned.map(h=>byHandle.get(h).layout)).slice(0,64))};
}

// Oriented boxes, in drawing coordinates. A rotated label's axis-aligned
// envelope is only used to find candidates, never to declare a collision.
function label(e,[x,y,l,b,r,t,a,movable]){
  const c=Math.cos(a),s=Math.sin(a),w=Math.abs(r-l)/2,h=Math.abs(t-b)/2;
  const cx=x+(l+r)*c/2-(b+t)*s/2,cy=y+(l+r)*s/2+(b+t)*c/2;
  const rx=Math.abs(w*c)+Math.abs(h*s),ry=Math.abs(w*s)+Math.abs(h*c);
  if(!(w>0&&h>0&&Number.isFinite(cx+cy+rx+ry)))return null;
  return {e,c,s,w,h,cx,cy,x0:cx-rx,x1:cx+rx,y0:cy-ry,y1:cy+ry,movable};
}
function overlaps(p,q,pad=0){
  if(p.x1+pad<=q.x0||q.x1+pad<=p.x0||p.y1+pad<=q.y0||q.y1+pad<=p.y0)return false;
  const u=Math.abs(p.c*q.c+p.s*q.s),v=Math.abs(p.s*q.c-p.c*q.s);
  const dx=p.cx-q.cx,dy=p.cy-q.cy;
  return [p,q].every((k,i)=>{
    const other=i?p:q;
    return Math.abs(dx*k.c+dy*k.s)<k.w+other.w*u+other.h*v+pad &&
      Math.abs(dx*k.s-dy*k.c)<k.h+other.w*v+other.h*u+pad;
  });
}
function role(name){
  for(const [kind,re] of [
    ["walls",/стен|перегород|wall|partition/],["openings",/двер|окон|окна|door|window/],
    ["axes",/оси|axis|grid/],["ventilation",/вент|воздуховод|^ве[_-]|duct|hvac/],
    ["heating",/отопл|радиатор|^со[_-]|heat/],["plumbing",/канализ|водосн|^[кв][1-4][_-]|plumb|drain/],
    ["annotation",/выноск|надпис|текст|размер|text|dim|note/],["sheet",/рамк|штамп|titleblock/]
  ])if(re.test(name.toLowerCase()))return kind;
  return "unknown";
}
function count(list){
  const values=new Map();
  for(const n of list)values.set(n,(values.get(n)||0)+1);
  return [...values].sort((a,b)=>b[1]-a[1]);
}
function segment(box,a,b,pad){
  let lo=0,hi=1;
  for(const [c,s,r] of [[box.c,box.s,box.w+pad],[-box.s,box.c,box.h+pad]]){
    const from=(a[0]-box.cx)*c+(a[1]-box.cy)*s,d=(b[0]-a[0])*c+(b[1]-a[1])*s;
    if(Math.abs(d)<1e-10){if(Math.abs(from)>r)return false;continue;}
    const i=(-r-from)/d,j=(r-from)/d;
    lo=Math.max(lo,Math.min(i,j));hi=Math.min(hi,Math.max(i,j));
    if(lo>hi)return false;
  }
  return true;
}
// Build conservative envelopes for nested blocks. Unknown geometry disallows
// a move rather than silently treating that part of the drawing as empty.
function envelope(e,defs,cache,depth=0){
  const a=e.shape;
  if(!a||depth>12||e.attributes?.length>(e.labels?.length||0))return null;
  const around=([x,y],r)=>[x-r,y-r,x+r,y+r];
  if(a[0]==="C"||a[0]==="A")return around(a[1],a[2]);
  if(a[0]==="E")return around(a[1],Math.hypot(...a[2]));
  const box=[Infinity,Infinity,-Infinity,-Infinity];
  function add([x,y,u=x,v=y]){
    box[0]=Math.min(box[0],x);box[1]=Math.min(box[1],y);
    box[2]=Math.max(box[2],u);box[3]=Math.max(box[3],v);
  }
  if(a[0]==="I"){
    const b=defs.get(a[1]);
    if(!b||!b.items.length)return null;
    if(!cache.has(b)){
      cache.set(b,null);
      for(const item of b.items){
        const bounds=envelope(item,defs,cache,depth+1);
        if(!bounds)return null;
        add(bounds);
      }
      cache.set(b,box.slice());
      box.splice(0,4,Infinity,Infinity,-Infinity,-Infinity);
    }
    const bb=cache.get(b);
    if(!bb)return null;
    const c=Math.cos(a[5]*Math.PI/180),s=Math.sin(a[5]*Math.PI/180);
    for(const i of [0,2])for(const j of [1,3]){
      const x=(bb[i]-b.base[0])*a[3],y=(bb[j]-b.base[1])*a[4];
      add([a[2][0]+x*c-y*s,a[2][1]+x*s+y*c]);
    }
  }else if(a[0]==="L"||a[0]==="V"){
    const pts=a[0]==="V"?a[1]:a.slice(1);
    for(const [i,p] of pts.entries()){
      const next=pts[(i+1)%pts.length];
      add(around(p,Math.abs(p[2]||0)*Math.hypot(next[0]-p[0],next[1]-p[1])/2+(e.constant_width||0)));
    }
  }else return null;
  if(e.mirror_x)[box[0],box[2]]=[-box[2],-box[0]];
  for(const s of e.labels||[]){
    if(s[0]!=="T"||!s[2])return null;
    add(around(s[1],(2+2*s[4].length)*s[2]));
  }
  return box.every(Number.isFinite)?box:null;
}
function blocksMove(q,e,blocks){
  if(e.layout!==q.e.layout||e.hidden)return false;
  const a=e.shape,pad=q.h*.35+(e.constant_width||0);
  if(a?.[0]==="I"||a?.[0]==="E"){
    const bb=blocks.get(e);
    return !bb||!(q.cx+q.w+pad<bb[0]||q.cy+q.h+pad<bb[1]||q.cx-q.w-pad>bb[2]||q.cy-q.h-pad>bb[3]);
  }
  if(e.mirror_x||e.vertex_widths)return true;
  if(a?.[0]==="T")return false;
  if(a?.[0]==="L")return segment(q,a[1],a[2],pad);
  if(a?.[0]==="V"){
    const pts=a[1];
    return pts.some((p,i)=> (i||a[2])&&segment(q,pts.at(i-1),p,pad+Math.abs(p[2]||0)*Math.hypot(p[0]-pts.at(i-1)[0],p[1]-pts.at(i-1)[1])/2));
  }
  if(a?.[0]==="C"||a?.[0]==="A")return Math.hypot(q.cx-a[1][0],q.cy-a[1][1])<=a[2]+Math.hypot(q.w,q.h)+pad;
  return true;
}
function overlapsKey(a,b){return [a.e.handle,b.e.handle].sort().join("/");}
function propose(doc,labels,pairs,through,free){
  const groups=new Set(doc.groups.flatMap(g=>g.members));
  const protectedName=/выноск|полк[аи]|стрелк|штамп|рамк|марк[аи]|ос[ьи]|размер|отметк|leader|callout|arrow|dim|titleblock|axis|grid/i;
  const layers=new Set(doc.layers.filter(l=>!l.off&&!l.locked&&l.plot!==false&&!l.name.includes("|")&&
    !protectedName.test(l.name)).map(l=>l.name));
  const updated=new Map(),ops=[];
  const pinned=new Set(pairs.filter(([p,q])=>p.e.type==="TEXT"&&q.e.type==="TEXT"&&p.e.text===q.e.text).flat());
  const model=doc.entities.filter(e=>e.layout==="Model");
  const defs=new Map(doc.blocks.map(b=>[b.name,b])),cache=new Map(),blocks=new Map();
  for(const e of model)if(["I","E"].includes(e.shape?.[0]))blocks.set(e,envelope(e,defs,cache));
  let budget=2e6;
  function eligible(k){
    const e=k.e;
    return free.includes(e.layer)&&layers.has(e.layer)&&e.layout==="Model"&&!groups.has(e.handle)&&
      e.type==="TEXT"&&e.move_anchor&&!e.mirror_x&&!e.hidden&&!e.implicit_layer&&
      e.text?.trim()&&!e.text.includes("%<")&&k.movable===1&&k.c>=.99999999&&Math.abs(k.s)<=1e-8;
  }
  function place(k,multipliers,line){
    const e=k.e;
    for(const mul of multipliers){
      if((budget-=model.length+labels.length)<0)return false;
      const dy=mul*k.h;
      const target={...k,cy:k.cy+dy,y0:k.y0+dy,y1:k.y1+dy};
      const swept={...k,cy:k.cy+dy/2,h:k.h+Math.abs(dy)/2,
        y0:Math.min(k.y0,target.y0),y1:Math.max(k.y1,target.y1)};
      // Only the single verified crossing may touch the sweep. The destination
      // must clear even that stroke. Never jump over a second note to escape.
      if(labels.some(other=>other!==k&&other.e.layout===e.layout&&
           overlaps(line?swept:target,updated.get(other)||other,k.h*.35))||
         model.some(x=>blocksMove(x===line?target:swept,x,blocks)))continue;
      ops.push({op:"move",handle:e.handle,old:e.move_anchor,delta:[0,dy]});
      updated.set(k,target);
      return true;
    }
    return false;
  }
  for(const [p,q] of pairs){
    if(budget<0||ops.length>=64)return ops;
    if(p.e.type!=="TEXT"||q.e.type!=="TEXT"||updated.has(p)||updated.has(q))continue;
    for(const k of [q,p]){
      if(!pinned.has(k)&&!through.has(k)&&eligible(k)&&place(k,[2.6,-2.6,4,-4,6,-6]))break;
    }
  }
  const touching=new Set(pairs.flat());
  for(const [k,line] of through){
    if(budget<0||ops.length>=64)break;
    if(!line||touching.has(k)||!eligible(k)||!layers.has(line.layer)||groups.has(line.handle)||
       line.implicit_layer||line.mirror_x||line.thickness||line.constant_width||line.vertex_widths||
       k.e.thickness||[3,5].includes(k.e.shape?.[5]))continue;
    const [,a,b]=line.shape;
    // Both ends must extend beyond the note, away from any leader elbow,
    // arrowhead, extension line or other geometry. Short shelves stay put.
    if(a[1]!==b[1]||Math.min(a[0],b[0])>k.x0-k.h||Math.max(a[0],b[0])<k.x1+k.h)continue;
    if((budget-=2*(model.length+labels.length))<0)break;
    if([a,b].some(([cx,cy])=>{
      const r=k.h/2,tip={...k,cx,cy,w:r,h:r,x0:cx-r,x1:cx+r,y0:cy-r,y1:cy+r};
      return model.some(x=>x!==line&&blocksMove(tip,x,blocks))||
        labels.some(other=>other!==k&&other.e.layout===k.e.layout&&overlaps(tip,updated.get(other)||other));
    }))continue;
    place(k,a[1]>k.cy?[-2.6,2.6]:[2.6,-2.6],line);
  }
  return ops;
}

export function analyze(doc,probeResult,free=[],offset=0){
  const {audit,fonts,total,boxes}=probeResult;
  const labels=[],byLayout=new Map(),duplicates=[],lines=new Map();
  for(const e of doc.entities){
    const raw=boxes.get(e.handle);
    if(raw&&["TEXT","MTEXT"].includes(e.type)){
      const k=label(e,raw);
      if(!k)continue;
      labels.push(k);
      if(!byLayout.has(e.layout))byLayout.set(e.layout,[]);
      byLayout.get(e.layout).push(k);
    }
    if(e.type==="LINE"&&e.shape?.[0]==="L"&&!e.hidden&&!e.line_z){
      const key=JSON.stringify([e.layout,e.layer,...e.shape.slice(1).map(p=>JSON.stringify(p)).sort()]);
      if(lines.has(key))duplicates.push({kind:"coincident_lines",layout:e.layout,handles:[lines.get(key),e.handle],at:e.shape[1]});
      else lines.set(key,e.handle);
    }
  }
  const pairs=[],keys=new Set();
  let budget=3e6,truncated=false;
  outer:for(const group of byLayout.values()){
    group.sort((a,b)=>a.x0-b.x0);
    for(const [i,p] of group.entries()){
      for(let j=i+1;j<group.length&&group[j].x0<p.x1;j++){
        if(--budget<0||pairs.length>=10000){truncated=true;break outer;}
        const q=group[j];
        if(overlaps(p,q,-.02*Math.min(p.h,q.h))){
          pairs.push([p,q]);keys.add(overlapsKey(p,q));
        }
      }
    }
  }
  const crossings=[],through=new Map(),crossedBy=new Map();
  const strokes=doc.entities.filter(e=>e.type==="LINE"&&e.shape?.[0]==="L"&&!e.hidden&&!e.line_z);
  const visible=new Set(doc.layers.filter(l=>!l.off&&l.plot!==false).map(l=>l.name));
  let tested=0,partial=false;
  crossing:for(const p of labels){
    if(p.e.type!=="TEXT"||!visible.has(p.e.layer))continue;
    for(const line of strokes){
      if(++tested>3000000||crossings.length>=2000){partial=true;break crossing;}
      if(p.e.layout!==line.layout||!visible.has(line.layer))continue;
      if(segment(p,line.shape[1],line.shape[2],-0.18*Math.min(p.h,p.w))){
        // reviewCopy checks these identities on reopen, even without free layers.
        keys.add([p.e.handle,line.handle].sort().join("/"));
        // A shared stroke may belong to a table or a chain of dimensions.
        const previous=crossedBy.get(line);
        if(previous)through.set(previous,null);
        through.set(p,previous||through.has(p)?null:line);
        crossedBy.set(line,p);
        crossings.push({kind:"line_through_text",layout:p.e.layout,handles:[p.e.handle,line.handle],
          layers:[p.e.layer,line.layer],window:[p.x0,p.y0,p.x1,p.y1]});
      }
    }
  }
  const issues=pairs.map(([p,q])=>({kind:p.e.text===q.e.text?"similar_text":
    p.e.type==="MTEXT"||q.e.type==="MTEXT"?"mtext_envelope":"text_overlap",
    layout:p.e.layout,handles:[p.e.handle,q.e.handle],layers:[p.e.layer,q.e.layer],
    text:[p.e,q.e].map(e=>String(e.text||"").slice(0,90)),
    window:[Math.min(p.x0,q.x0),Math.min(p.y0,q.y0),Math.max(p.x1,q.x1),Math.max(p.y1,q.y1)]})).concat(crossings,duplicates);
  const complete=!truncated&&labels.length===total&&boxes.size===total&&
    new Set(labels.map(p=>p.e.handle)).size===total&&doc.entities.filter(e=>["TEXT","MTEXT"].includes(e.type)).length===total;
  const font_usage=fontUsage(doc,fonts);
  const pending=probeResult.alignments||new Map();
  const fontRisk=font_usage.referenced_substitutions||font_usage.unparsed_warnings||
    (fonts.length&&(font_usage.inline_mtext||font_usage.unknown_styles));
  const operations=complete&&!partial&&!audit&&!fontRisk&&!pending.size&&free.length?
    propose(doc,labels,pairs,through,free):[];
  const predicted=doc.entities.filter(e=>pending.has(e.handle));
  const blockDefs=new Map(doc.blocks.map(b=>[b.name,b]));
  const inserts=count(doc.entities.filter(e=>e.type==="INSERT").map(e=>e.block));
  const layouts=count(doc.entities.map(e=>e.layout));
  // A page of zero collision items says nothing about database health,
  // coverage or plotted output. Keep issue_count for existing page clients.
  const textEntities=doc.entities.filter(e=>e.type==="TEXT"||e.type==="MTEXT");
  const checked=new Set(labels.map(p=>p.e));
  function reason(e){
    const value=e.text??e.shape?.[4];
    if(typeof value==="string"&&!value.trim())return "empty_text";
    if(e.hidden||!visible.has(e.layer))return "hidden_or_nonplot";
    if(!boxes.has(e.handle))return "no_autocad_extents";
    return "invalid_extents";
  }
  const skipped=textEntities.filter(e=>!checked.has(e));
  const blockers=[];
  if(audit!==0)blockers.push("database_audit");
  if(fontRisk)blockers.push("font_substitution");
  if(pending.size)blockers.push("text_realignment");
  if(!complete)blockers.push("incomplete_text_coverage");
  if(truncated||partial)blockers.push("truncated_search");
  if(doc.review?.total)blockers.push("geometry_findings");
  if(issues.length)blockers.push("drawing_conflicts");
  const next=[];
  if(audit)next.push("repair_database_on_copy");
  if(fontRisk)next.push("resolve_fonts_and_rescan");
  if(pending.size)next.push("compare_text_baselines");
  if(!complete)next.push("inspect_unmeasured_text");
  if(truncated||partial)next.push("inspect_remaining_regions");
  if(doc.review?.total)next.push("inspect_geometry");
  if(issues.length)next.push("inspect_conflicts");
  next.push("compare_plots");
  const report={scope:"top_level_2d_model_and_paper_separately",plot_verified:false,
    status:blockers.length?"needs_review":"awaiting_visual_check",releasable:false,
    blocking_reasons:blockers,next_checks:next,
    unmeasured_by_reason:Object.fromEntries(count(skipped.map(reason))),
    unmeasured_examples:skipped.slice(0,12).map(e=>({handle:e.handle,layout:e.layout,reason:reason(e)})),
    unmeasured_text:skipped.length,text_entities:textEntities.length,
    geometry_by_rule:doc.review?.counts||{},
    font_usage,automatic_text_moves_blocked_by_fonts:!!fontRisk,
    predicted_realignment:predicted.length,
    predicted_by_layout:Object.fromEntries(count(predicted.map(e=>e.layout)).slice(0,64)),
    alignment_examples:predicted.slice(0,12).map(e=>({handle:e.handle,layout:e.layout,
      style:e.text_style,anchor:e.shape?.[1],before:boxes.get(e.handle).slice(0,2),predicted:pending.get(e.handle)})),
    audit_errors:audit,font_substitutions:fonts.slice(0,32),font_substitution_count:fonts.length,
    insunits:doc.insunits,entities:doc.entities.length,types:Object.fromEntries(count(doc.entities.map(e=>e.type))),
    layout_count:doc.layouts.length,layouts:layouts.slice(0,64).map(([name,entities])=>({name,entities,labels:byLayout.get(name)?.length||0})),
    layers:doc.layers.length,layer_hints:count(doc.entities.map(e=>e.layer)).slice(0,32).map(([name,entities])=>({name,entities,inferred:role(name)})),
    common_blocks:inserts.slice(0,24),
    block_hints:inserts.slice(0,24).map(([name,instances])=>({name,instances,inferred:role(name),members:blockDefs.get(name)?.items.length})),
    geometry_findings:doc.review?.total,text_objects:total,measured:labels.length,text_coverage_complete:complete,truncated:truncated||partial,
    line_through_text:crossings.length,requires_visual_review:true,
    text_pairs:pairs.length,coincident_lines:duplicates.length,issue_count:issues.length,
    issues:issues.slice(offset,offset+30),next:issues.length>offset+30?offset+30:null,operations};
  return {keys,report};
}
