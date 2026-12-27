// Optional AutoCAD Core Console writer. The browser never supplies a path,
// a command, a Lisp fragment, an output filename or an invocation option.
// Work only on a fresh copy. A second process checks the saved database.
import {execFile} from "node:child_process";
import {promisify} from "node:util";
import {writeFile,readFile,stat} from "node:fs/promises";
import {join,basename,isAbsolute} from "node:path";
import {realpath} from "node:fs/promises";
import {createHash,randomBytes} from "node:crypto";
import {coord as number,xy,samePoints,points,validPoints,reshapeable,setPoints,canResizeText,canLayer,destination} from "./edits.mjs";
import {isAddition,addition} from "./additions.mjs";
import {probe,readProbe,analyze,compareText} from "./dwg-review.mjs";
import {insights} from "./dwg-understand.mjs";

const run=promisify(execFile);
const digest=b=>createHash("sha256").update(b).digest("hex");
// Only the operator can enable the adapter. Use the machine's installed
// AutoCAD locations, or validate a single explicit operator-supplied path.
export async function locateCore(requested){
  if(process.platform!=="win32"||requested&&!/^[a-zA-Z]:[\\/]/.test(requested))
    throw Error("AutoCAD Core Console needs a local Windows installation.");
  const command='$ErrorActionPreference="Stop"\n';
  const checks=command+String.raw`
    [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
    Import-Module -Name "$PSHOME\Modules\Microsoft.PowerShell.Security\Microsoft.PowerShell.Security.psd1" -ErrorAction Stop
    if($env:CADBEREIT_CORE_REQUEST){
      $paths=@($env:CADBEREIT_CORE_REQUEST)
    }else{
      $paths=Get-ChildItem "HKLM:\SOFTWARE\Autodesk\AutoCAD" -ErrorAction SilentlyContinue |
        Sort-Object PSChildName -Descending |
        ForEach-Object {Get-ChildItem -LiteralPath $_.PSPath -ErrorAction SilentlyContinue} |
        ForEach-Object {(Get-ItemProperty -LiteralPath $_.PSPath -ErrorAction SilentlyContinue).AcadLocation} |
        Where-Object {$_ -match "^[A-Za-z]:[\\/]"} |
        ForEach-Object {Join-Path $_ "accoreconsole.exe"}
    }
    foreach($path in $paths){
      if([IO.Path]::GetFileName($path) -ne "accoreconsole.exe" -or !(Test-Path -LiteralPath $path -PathType Leaf)){continue}
      $auth=Get-AuthenticodeSignature -LiteralPath $path
      if($auth.Status -eq "Valid" -and $auth.SignerCertificate.Subject -match "CN=.{0,1}Autodesk, Inc\."){
        [Console]::WriteLine($path)
        break
      }
    }
  `;
  const shell=join(process.env.SystemRoot,"System32","WindowsPowerShell","v1.0","powershell.exe");
  const {stdout}=await run(shell,["-NoLogo","-NoProfile","-NonInteractive","-Command",checks],{
    env:{...process.env,CADBEREIT_CORE_REQUEST:requested||""},windowsHide:true,timeout:30000,shell:false,encoding:"utf8"
  });
  const found=stdout.trim();
  if(!found||!isAbsolute(found))throw Error("No signed AutoCAD Core Console found. Use Studio.cmd to start without it.");
  const path=await realpath(found);
  if(!/^[a-zA-Z]:[\\/]/.test(path)||basename(path).toLowerCase()!=="accoreconsole.exe")
    throw Error("AutoCAD Core Console must be installed locally.");
  return path;
}
function demand(condition,problem="CORE_PATCH"){
  if(!condition)throw Object.assign(Error(problem),{problem});
}
const sameKeys=(o,keys)=>o&&typeof o==="object"&&!Array.isArray(o)&&
  Object.keys(o).sort().join(" ")===keys.split(" ").sort().join(" ")&&keys.split(" ").every(k=>Object.hasOwn(o,k));
function equal(a,b){
  if(typeof a==="number"&&typeof b==="number")return Math.abs(a-b)<=1e-7+Number.EPSILON*4*Math.abs(a);
  if(a===b)return true;
  if(!a||!b||typeof a!=="object"||typeof b!=="object"||Array.isArray(a)!==Array.isArray(b))return false;
  const keys=Object.keys(a);
  return keys.length===Object.keys(b).length&&keys.every(k=>Object.hasOwn(b,k)&&equal(a[k],b[k]));
}
function literal(s){
  return typeof s==="string"&&s.length<=255&&!/[\u0000-\u001f\u007f-\u009f\ud800-\udfff]|%<|>%/.test(s);
}
function setString(name,s){
  // Restrict script data to decimal integers. Keep every generated SCR
  // command short, including lines containing a full Unicode caption.
  demand(literal(s));
  const result=['(setq '+name+' "")'];
  for(let i=0;i<s.length;i+=18){
    const digits=Array.from(s.slice(i,i+18),c=>c.charCodeAt(0)).join(" ");
    result.push("(setq "+name+" (strcat "+name+" (apply 'strcat (mapcar 'chr '("+digits+")))))");
  }
  return result;
}
const finiteLiteral=n=>{
  demand(number(n));
  // Locale-independent decimal points, including small offsets returned
  // by a snap calculation. Never emit exponent tokens into a script.
  const s=n.toString().replace(/^(-?)(\d)(?:\.(\d+))?e-(\d+)$/,(_,sign,d,rest,power)=>{
    demand(Number(power)<=24);return sign+"0."+"0".repeat(Number(power)-1)+d+(rest||"");
  });
  demand(/^-?\d+(?:\.\d+)?$/.test(s));
  return s.includes(".")?s:s+".0";
};
function indexOf(doc){
  const entities=new Map();
  for(const e of doc.entities){
    const key=e.handle?.toUpperCase();
    demand(/^[0-9A-F]{1,16}$/.test(key||"")&&!entities.has(key),"CORE_IDENTITY");
    entities.set(key,e);
  }
  return entities;
}
const unique=new Set(["LINE","POINT","CIRCLE","ARC","TEXT","LWPOLYLINE","ELLIPSE","MTEXT","INSERT"]);
function move(e,delta){
  demand(xy(delta)&&delta.some(x=>x!==0)&&e.move_anchor&&unique.has(e.type)&&
    !(e.type==="INSERT"&&e.attributes?.length)&&!e.mirror_x);
  const translate=point=>{
    point[0]+=delta[0];point[1]+=delta[1];demand(number(point[0])&&number(point[1]));
  };
  if(e.point)translate(e.point);
  if(e.end)translate(e.end);
  const s=e.shape;
  if(s[0]==="I")translate(s[2]);
  else if(s[0]==="V")s[1].forEach(translate);
  else{translate(s[1]);if(s[0]==="L")translate(s[2]);}
}
function makeEntity(e){
  // All nonconstant strings are sent as decimal character codes. Every
  // command is short, including a polyline with many vertices.
  const kind=({LINE:"Line",LWPOLYLINE:"Polyline",ARC:"Circle",CIRCLE:"Circle",INSERT:"BlockReference",TEXT:"Text",DIMENSION:"Dimension"})[e.type];
  demand(kind);
  const result=[...setString("cblay",e.layer),
    '(setq cbd (list (cons 0 "'+e.type+'") (cons 100 "AcDbEntity") (cons 8 cblay) (cons 62 256) (cons 6 "BYLAYER") (cons 100 "AcDb'+kind+'")))'];
  const n=finiteLiteral;
  const field=(k,expression)=>result.push("(setq cbd (cons (cons "+k+" "+expression+") cbd))");
  // Reverse once so the following cons operations append in linear time.
  result.push("(setq cbd (reverse cbd))");
  const point=(k,p)=>field(k,"(list "+p.slice(0,2).map(n).join(" ")+(e.type==="LWPOLYLINE"?"":" 0.0")+")");
  const radians=a=>n(a*Math.PI/180);
  if(e.type==="DIMENSION"){
    const {a,b,base,axis}=e.linear_dimension;
    const mid=base.slice(),i=axis==="x"?0:1;
    mid[i]=(a[i]+b[i])/2;
    point(10,base);point(11,mid);field(70,32);field(71,5);field(1,'"<>"');field(3,'(getvar "DIMSTYLE")');
    field(100,'"AcDbAlignedDimension"');point(13,a);point(14,b);field(50,radians(i*90));field(100,'"AcDbRotatedDimension"');
    if(e.dimension_height){
      result.push('(setq cbscale (getvar "DIMSCALE"))',
        '(if (<= cbscale 0.0) (setq cbscale 1.0 cbprec -1))');
      field(-3,'(list (list "ACAD" (cons 1000 "DSTYLE") (cons 1002 "{") (cons 1070 140) (cons 1040 (/ '+n(e.dimension_height)+' cbscale)) (cons 1002 "}")))');
    }
  }else if(e.type==="LWPOLYLINE"){
    field(90,e.shape[1].length);field(70,e.shape[2]?1:0);
    for(const p of e.shape[1])point(10,p);
  }else{
    point(10,e.point);
    if(e.type==="LINE")point(11,e.end);
    if(e.type==="CIRCLE"||e.type==="ARC")field(40,n(e.radius));
    if(e.type==="ARC"){
      field(100,'"AcDbArc"');field(50,radians(e.shape[3]));field(51,radians((e.shape[3]+e.shape[4])%360));
    }
    if(e.type==="TEXT"){
      result.push(...setString("cbval",e.text));
      field(40,n(e.shape[2]));field(1,"cbval");field(50,radians(e.shape[3]));field(7,'"Standard"');
    }
    if(e.type==="INSERT"){
      result.push(...setString("cbblock",e.block));
      field(2,"cbblock");for(const i of [41,42,43])field(i,n(e.scale[0]));
      field(50,radians(e.rotation_deg));
    }
  }
  result.push("(cbmake (reverse cbd))");
  return result;
}
export function planEdits(before,ops){
  demand(Array.isArray(ops)&&ops.length>=1&&ops.length<=256);
  const source=indexOf(before),expected=new Map(),commands=[],seen=new Set(),created=[];
  const locked=new Set(before.layers.filter(l=>l.locked).map(l=>l.name.toUpperCase()));
  const writable=l=>typeof l==="string"&&!l.includes("|")&&!locked.has(l.toUpperCase());
  let total=0;
  for(const op of ops){
    if(isAddition(op)){
      const e=addition(before,op);
      total+=e.type==="LWPOLYLINE"?e.shape[1].length:1;
      demand(total<=8192,"CORE_LIMIT");
      created.push(e);commands.push(...makeEntity(e));continue;
    }
    demand(op&&typeof op.handle==="string"&&/^[\da-fA-F]{1,16}$/.test(op.handle)&&!/^0+$/.test(op.handle));
    const key=op.handle.toUpperCase(),orig=source.get(key);
    demand(orig&&writable(orig.layer)&&!orig.block?.includes("|"));
    if(!expected.has(key))expected.set(key,structuredClone(orig));
    const e=expected.get(key);
    let id=key+"."+op.op;
    if(op.op==="set_attribute"||op.op==="set_text"){
      const attr=op.op==="set_attribute";
      demand(sameKeys(op,attr?"op handle old value tag":"op handle old value"));
      demand(literal(op.value)&&literal(op.old)&&op.old!==op.value&&op.value.trim());
      if(attr){
        demand(orig.type==="INSERT"&&literal(op.tag)&&op.tag.trim());
        const tags=e.attributes?.filter(a=>a.tag.toUpperCase()===op.tag.toUpperCase())||[];
        demand(tags.length===1&&!tags[0].constant&&writable(tags[0].layer));
        demand(tags[0].text===op.old,"CORE_STALE");
        id+="."+tags[0].tag.toUpperCase();
        tags[0].text=op.value;
        for(const label of e.labels||[])if(label[7]===tags[0].tag)label[4]=op.value;
        commands.push(...setString("cbtag",tags[0].tag));
      }else{
        demand(orig.type==="TEXT"&&e.shape?.[0]==="T");
        demand(orig.text===op.old,"CORE_STALE");
        e.text=op.value;e.shape[4]=op.value;
      }
      commands.push(...setString("cbval",op.value),...setString("cbold",op.old),
        '(cbtext "'+key+'" '+(attr?"cbtag":"nil")+' cbold cbval)');
    }else if(op.op==="set_layer"){
      demand(sameKeys(op,"op handle old value")&&canLayer(orig)&&literal(op.value));
      demand(op.old===orig.layer,"CORE_STALE");
      const matches=before.layers.filter(l=>l.name.toUpperCase()===op.value.toUpperCase());
      demand(matches.length===1&&matches[0].name===op.value&&destination(matches[0])&&op.old.toUpperCase()!==op.value.toUpperCase());
      e.layer=op.value;
      commands.push(...setString("cbval",op.value),'(cblayer "'+key+'" cbval)');
    }else if(op.op==="set_line"||op.op==="set_polyline"){
      const poly=op.op==="set_polyline";
      id=key+".geometry";
      demand(sameKeys(op,poly?"op handle old value closed":"op handle old value")&&
        orig.type===(poly?"LWPOLYLINE":"LINE")&&reshapeable(orig));
      const original=points(orig);
      demand(Array.isArray(op.old)&&op.old.every(xy)&&samePoints(op.old,original)&&
        (!poly||op.closed===orig.shape[2]),"CORE_STALE");
      demand(validPoints(op.value,poly&&op.closed)&&op.value.length===original.length&&!samePoints(op.value,original));
      setPoints(e,op.value);
      commands.push("(setq cbpts nil)");
      for(let i=op.value.length-1;i>=0;i--)
        commands.push("(setq cbpts (cons (list "+op.value[i].map(finiteLiteral).join(" ")+") cbpts))");
      commands.push('(cbshape "'+key+'" cbpts)');
    }else if(op.op==="set_radius"||op.op==="set_text_height"){
      const height=op.op==="set_text_height";
      demand(sameKeys(op,"op handle old value")&&(height?canResizeText(orig):["ARC","CIRCLE"].includes(orig.type)&&orig.shape));
      demand(op.old===(height?orig.shape[2]:orig.radius),"CORE_STALE");
      demand(number(op.value)&&op.value>0&&op.value!==op.old);
      if(!height)e.radius=op.value;
      e.shape[2]=op.value;
      commands.push('(cbsize "'+key+'" '+finiteLiteral(op.old)+" "+finiteLiteral(op.value)+")");
    }else if(op.op==="move"){
      id=key+".geometry";
      demand(sameKeys(op,"op handle old delta")&&xy(op.old)&&equal(orig.move_anchor,op.old),"CORE_STALE");
      move(e,op.delta);
      commands.push('(cbmove "'+key+'" '+op.delta.map(finiteLiteral).join(" ")+")");
    }else demand(false);
    demand(!seen.has(id));seen.add(id);
  }
  demand(commands.join("\n").length<1024*1024,"CORE_LIMIT");
  if(created.length){
    if(created.some(e=>e.type==="DIMENSION")){
      // Only a decimal, unscaled style can be verified against a model
      // distance without parsing a user's unit or tolerance convention.
      commands.unshift(
        '(setq cbprec (getvar "DIMDEC"))',
        '(if (not (and (= (getvar "DIMLFAC") 1.0) (= (getvar "DIMLUNIT") 2) (zerop (getvar "DIMRND")) (<= 0 cbprec 8))) (setq cbprec -1))',
        '(if (not (and (zerop (getvar "DIMALT")) (zerop (getvar "DIMTOL")) (zerop (getvar "DIMLIM")) (member (getvar "DIMPOST") (list "" "<>")))) (setq cbprec -1))'
      );
    }
    commands.unshift('(setq cbtile (getvar "TILEMODE") cbtab (getvar "CTAB") cbvp (getvar "CVPORT"))',
      '(if (= cbtile 0) (setvar "TILEMODE" 1))');
    commands.push('(if (= cbtile 0) (progn (setvar "TILEMODE" 0) (setvar "CTAB" cbtab)))',
      '(if (and (= cbtile 0) (> cbvp 1)) (progn (command "_.MSPACE") (setvar "CVPORT" cbvp)))',
      '(if (not (and (= cbtile (getvar "TILEMODE")) (= cbtab (getvar "CTAB")) (= cbvp (getvar "CVPORT")))) (setq cbok nil))');
  }
  return {expected,commands,created};
}
// Omit derived display metrics. AutoCAD can renumber the anonymous *D
// drawing blocks behind native dimensions and recalculate aligned TEXT
// insertion points. Keep the actual alignment, measurement and text.
function comparable(obj){
  const e={...obj};
  delete e.length_xy;delete e.area_xy;delete e.move_anchor;delete e.text_width;
  if(e.type==="VIEWPORT"&&e.shape?.[0]==="W"&&Array.isArray(e.shape[8]))
    e.shape=[...e.shape.slice(0,8),e.shape[8].toSorted()];
  if(e.type==="TEXT"&&e.shape?.[0]==="T"&&(e.shape[5]||e.shape[6]))delete e.point;
  if(e.type==="DIMENSION"&&/^\*D\d+$/i.test(e.shape?.[1]))e.shape=["I","*D",...e.shape.slice(2)];
  return e;
}
function dimensionGraphic(block,measurement,precision,height){
  if(!block?.items?.some(item=>item.type==="LINE"&&item.shape?.[0]==="L"&&!item.hidden))return false;
  const labels=block.items.filter(item=>item.type==="TEXT"||item.type==="MTEXT");
  if(labels.length!==1||labels[0].hidden||labels[0].shape?.[0]!=="T")return false;
  if(height&&!equal(labels[0].shape[2],height))return false;
  const text=labels[0].shape[4]?.trim().replace(",",".");
  if(!text||!/^(?:\d+(?:\.\d*)?|\.\d+)$/.test(text))return false;
  const tolerance=0.5*10**(-precision)+4*Number.EPSILON*Math.max(1,measurement);
  return Math.abs(Number(text)-measurement)<=tolerance;
}
export function checkEdits(before,after,expected,created=[],ids=[],precision=0){
  const fail=(condition)=>demand(condition,"CORE_VERIFY");
  const actual=indexOf(after);
  const ordered=list=>list.toSorted((a,b)=>a.name.localeCompare(b.name));
  const groups=doc=>doc.groups.map(g=>({...g,members:g.members.toSorted()})).toSorted((a,b)=>a.handle.localeCompare(b.handle));
  const dimensions=created.filter(e=>e.type==="DIMENSION").length;
  const addedDefpoints=dimensions>0&&!before.layers.some(l=>l.name.toLowerCase()==="defpoints");
  const keptLayers=after.layers.filter(l=>!(addedDefpoints&&l.name.toLowerCase()==="defpoints"&&l.plot===false));
  fail(after.layers.length-keptLayers.length<=1);
  fail(actual.size===before.entities.length+created.length&&equal(before.insunits,after.insunits)&&
    equal(before.layouts.toSorted(),after.layouts.toSorted())&&equal(before.paper_units,after.paper_units)&&
    equal(ordered(before.layers),ordered(keptLayers))&&equal(ordered(before.papers),ordered(after.papers))&&
    equal(groups(before),groups(after)));
  const definitions=doc=>new Map(doc.blocks.map(b=>[b.name,b]));
  const prior=indexOf(before);
  const first=definitions(before),second=definitions(after),renamed=new Map(),used=new Set();
  fail(first.size===before.blocks.length&&second.size===after.blocks.length&&first.size+dimensions===second.size);
  fail(ids.length===created.length&&new Set(ids).size===ids.length);
  for(const [i,e] of created.entries()){
    const handle=ids[i],found=actual.get(handle);
    fail(found&&!prior.has(handle)&&found.layout==="Model"&&found.type===e.type&&found.layer===e.layer);
    if(e.type==="DIMENSION"){
      const block=found.shape?.[1];
      fail(found.shape?.[0]==="I"&&/^\*D\d+$/i.test(block)&&!used.has(block)&&
        dimensionGraphic(second.get(block),e.measurement,precision,e.dimension_height));
      fail(!found.hidden&&(!found.text||found.text==="<>")&&equal(found.measurement,e.measurement)&&
        equal(found.linear_dimension,e.linear_dimension));
      used.add(block);continue;
    }
    fail(equal(found.shape,e.shape)&&!found.hidden&&!found.mirror_x&&!found.line_z&&!found.elevation&&
      !found.constant_width&&!found.vertex_widths&&!found.thickness&&!found.attributes?.length);
    if(e.type==="INSERT")fail(equal(found.scale,e.scale)&&equal(found.normal,e.normal));
  }
  for(const orig of before.entities){
    const key=orig.handle.toUpperCase();
    const found=actual.get(key);
    fail(found&&equal(comparable(expected.get(key)||orig),comparable(found)));
    if(expected.has(key))fail(!equal(comparable(orig),comparable(found)));
    if(orig.type==="DIMENSION"&&/^\*D\d+$/i.test(orig.shape?.[1])){
      const old=orig.shape[1],name=found.shape?.[1];
      fail(first.has(old)&&second.has(name));
      if(renamed.has(old))fail(renamed.get(old)===name);
      else{
        fail(!used.has(name)&&equal({...first.get(old),name},second.get(name)));
        renamed.set(old,name);used.add(name);
      }
    }
  }
  for(const [name,block] of first){
    if(!renamed.has(name))fail(!used.has(name)&&equal(block,second.get(name)));
  }
  fail(after.review.total<=before.review.total);
}
// On first save of a generated drawing AutoCAD may retain every original
// dimension block and generate a second, native set. Validate both sets.
// The general-purpose edit verifier stays strict for external dimensions.
export function checkReviewEdits(before,after,expected,preserve,priorRegeneration=0){
  const extra=after.blocks.length-before.blocks.length;
  if(!preserve||extra<0||(extra===0&&!priorRegeneration)){
    checkEdits(before,after,expected);
    return 0;
  }
  const fail=b=>demand(b,"CORE_VERIFY");
  const dims=before.entities.filter(e=>e.type==="DIMENSION");
  const purged=extra===0&&priorRegeneration===dims.length;
  fail((purged||extra===dims.length)&&dims.length<=512);
  const anon=name=>/^\*D\d+$/i.test(name);
  const refs=indexOf(after),old=new Map(before.blocks.map(b=>[b.name,b]));
  const next=new Map(after.blocks.map(b=>[b.name,b])),generated=new Set();
  fail(next.size===after.blocks.length&&old.size===before.blocks.length);
  const ends=([,a,b])=>[a,b].toSorted(([x,y],[u,v])=>equal(x,u)?y-v:x-u);
  const midpoint=([,a,b])=>[(a[0]+b[0])/2,(a[1]+b[1])/2];
  for(const d of dims){
    const ld=d.linear_dimension,src=old.get(d.shape?.[1]),found=refs.get(d.handle);
    const dest=next.get(found?.shape?.[1]);
    fail(ld&&d.role==="dimension"&&d.sources?.length&&src&&dest&&anon(src.name)&&anon(dest.name)&&
      !generated.has(dest.name)&&src.items.length===6&&dest.items.length===9&&
      equal(src.base,dest.base)&&!dest.insertable&&dimensionGraphic(dest,d.measurement,0));
    const a=src.items,b=dest.items;
    fail(a.every(e=>!e.hidden&&e.layer==="0")&&b.every((e,i)=>!e.hidden&&e.aci===0&&
      e.layer===(i<6?d.layer:"Defpoints")&&!e.line_z&&!e.thickness));
    for(const [i,j] of [[0,2],[4,0],[5,1]]){
      fail(a[i].type==="LINE"&&b[j].type==="LINE"&&equal(ends(a[i].shape),ends(b[j].shape)));
    }
    for(const [i,j] of [[1,4],[2,3]]){
      fail(a[i].type==="LINE"&&b[j].type==="LINE"&&equal(midpoint(a[i].shape),midpoint(b[j].shape)));
      const [x,y]=ends(a[i].shape),[u,v]=ends(b[j].shape);
      const dx=y[0]-x[0],dy=y[1]-x[1],du=v[0]-u[0],dv=v[1]-u[1];
      fail(dx>0&&equal(dx,Math.abs(dy))&&equal(du,Math.abs(dv))&&dy*dv>0&&du>=dx&&du<=dx*1.42);
    }
    const t=a[3],u=b[5];
    fail(t.type==="TEXT"&&u.type==="MTEXT"&&t.text_style===u.text_style&&
      equal(t.shape.slice(2),u.shape.slice(2))&&Math.hypot(t.shape[1][0]-u.shape[1][0],
        t.shape[1][1]-u.shape[1][1])<=t.shape[2]*.03);
    for(const [i,p] of [ld.a,ld.b,ld.base].entries())fail(b[i+6].type==="POINT"&&equal(b[i+6].shape,["P",p]));
    generated.add(dest.name);
  }
  const blocks=after.blocks.filter(b=>!generated.has(b.name)),retained=blocks.filter(b=>anon(b.name));
  const aliases=new Map();
  for(const d of dims){
    const src=old.get(d.shape[1]);
    if(purged){
      fail(!blocks.some(b=>b.name===src.name));
      blocks.push(src);
      aliases.set(d.handle,src.name);
      continue;
    }
    const i=retained.findIndex(b=>equal({...src,name:b.name},b));
    fail(i>=0);
    aliases.set(d.handle,retained.splice(i,1)[0].name);
  }
  // Only the just-verified duplicate graphics may disappear from the
  // comparison. The retained definitions and every other entity still pass
  // the normal bijective check, including the dimension's own definition.
  const entities=after.entities.map(e=>aliases.has(e.handle)?
    {...e,shape:[e.shape[0],aliases.get(e.handle),...e.shape.slice(2)]}:e);
  const hasDef=before.layers.some(l=>l.name.toLowerCase()==="defpoints");
  const layers=hasDef?after.layers:after.layers.filter(l=>l.name!=="Defpoints"||l.plot!==false);
  fail(hasDef||layers.length+1===after.layers.length);
  checkEdits(before,{...after,blocks,entities,layers},expected);
  return generated.size;
}
const preamble=[
  "(setq cbok T cbcount 0 cbids nil)",
  '(defun cbmake (d / r) (if (and (= (getvar "TILEMODE") 1) (tblsearch "LAYER" cblay) (entmake d)) (setq cbids (cons (cdr (assoc 5 (entget (entlast)))) cbids) cbcount (1+ cbcount)) (setq cbok nil)) (princ))',
  '(defun cbwrite (d / l) (setq l (tblsearch "LAYER" (cdr (assoc 8 d)))) (and l (zerop (logand 4 (cdr (assoc 70 l)))) (entmod d)))',
  '(defun cbsuccess (h ok) (if ok (progn (entupd (handent h)) (setq cbcount (1+ cbcount))) (setq cbok nil)) (princ))',
  '(defun cbtagof (x tag / n a r) (setq n 0) (while (and (setq x (entnext x)) (= "ATTRIB" (cdr (assoc 0 (setq a (entget x)))))) (if (= tag (cdr (assoc 2 a))) (setq r a n (1+ n)))) (if (= n 1) r nil))',
  '(defun cbtext (h tag old val / x d p) (setq x (handent h) d (if tag (cbtagof x tag) (entget x)) p (assoc 1 d)) (cbsuccess h (and p (= (cdr p) old) (cbwrite (subst (cons 1 val) p d)))))',
  '(defun cbsize (h r n / d p) (setq d (entget (handent h)) p (assoc 40 d)) (cbsuccess h (and p (equal (cdr p) r 0.0000001) (cbwrite (subst (cons 40 n) p d)))))',
  '(defun cblayer (h name / d p) (setq d (entget (handent h)) p (assoc 8 d)) (cbsuccess h (and p (tblsearch "LAYER" name) (cbwrite (subst (cons 8 name) p d)))))',
  '(defun cbv (a / v) (if (or (= (car a) 10) (and cbline (= (car a) 11))) (progn (setq v (car cbq) cbq (cdr cbq)) (if v (append (list (car a)) v (cdddr a)) (progn (setq cbvalid nil) a))) a))',
  '(defun cbshape (h cbq / d cbline cbvalid) (setq d (entget (handent h)) cbline (= "LINE" (cdr (assoc 0 d))) cbvalid T d (mapcar (quote cbv) d)) (cbsuccess h (and cbvalid (null cbq) (cbwrite d))))',
  "(defun cbadd (a v) (cons (car a) (mapcar '+ (cdr a) v)))",
  '(defun cbmove (h x y / d v k) (setq d (entget (handent h)) v (list x y 0.0) k (cdr (assoc 0 d))) (cbsuccess h (cbwrite (mapcar (function (lambda (a) (if (cbpos a k) (cbadd a v) a))) d))))',
  '(defun cbpos (a k) (or (= 10 (car a)) (and (= 11 (car a)) (member k (list "LINE" "TEXT")))))'
];
async function consoleRun(core,temp,commands,measure=false,repair=false){
  // Measurement includes a transient text alignment pass. It must never
  // share a process with a write, and QUIT must discard the probe edits.
  demand(!measure||(!commands&&!repair),"CORE_VERIFY");
  const id=randomBytes(16).toString("hex");
  const marker="CADBEREIT_OK_"+id;
  const script=join(temp,id+".scr");
  const lines=commands?[...preamble,...commands.lines,
    ...(commands.dimension?['(princ (strcat "\\n'+marker+':PREC:" (itoa cbprec) "\\n"))']:[]),
    '(foreach cbid (reverse cbids) (princ (strcat "\\n'+marker+'_" cbid "\\n")))',
    '(if (and cbok (= cbcount '+commands.count+')) (princ "\\n'+marker+'\\n"))',
    "_.QSAVE"]:["_.AUDIT","_No",'(princ "\\n'+marker+'\\n")'];
  if(repair){
    lines[1]="_Yes";
    lines.push("_.QSAVE");
  }
  if(measure)lines.push(...probe(marker));
  lines.push("_.QUIT","_Yes","");
  demand(lines.every(s=>s.length<250&&/^[\x20-\x7e]*$/.test(s)));
  await writeFile(script,lines.join("\r\n"),{encoding:"ascii",flag:"wx",mode:0o600});
  let result;
  try{
    result=await run(core,["/i",join(temp,"native.dwg"),"/s",script],{
      cwd:temp,encoding:"buffer",maxBuffer:12*1024*1024,timeout:95000,windowsHide:true,shell:false
    });
  }catch{demand(false,"CORE_RUN");}
  const out=result.stdout.toString("utf16le").replaceAll("\r","\n");
  demand(out.split("\n").some(s=>s.trim()===marker),"CORE_RUN");
  let audit;
  if(!commands){
    const totals=Array.from(out.matchAll(/(?:Всего найдено ошибок\s*:?\s*|Total errors found\s*:?\s*)(\d+)/gi),m=>Number(m[1]));
    demand(totals.length>0&&(repair||measure||totals.every(n=>n===0)),"CORE_AUDIT");
    audit=Math.max(...totals);
    if(repair)demand(!/(?:Стерто|Стёрто)\s+[1-9]|[1-9]\d*\s+objects?\s+erased/i.test(out),"CORE_VERIFY");
  }
  const log=out.split("\n").map(s=>s.trim());
  const ids=log.filter(s=>s.startsWith(marker+"_")).map(s=>s.slice(marker.length+1).toUpperCase());
  const tag=marker+":PREC:",digits=log.find(s=>s.startsWith(tag))?.slice(tag.length);
  if(commands?.dimension)demand(/^[0-8]$/.test(digits||""),"CORE_DIMSTYLE");
  const fonts=log.filter(l=>/^(Подстановка |Substituting )/i.test(l)).map(l=>l.slice(0,200));
  const audited=[...new Set(Array.from(out.matchAll(/AcDb\w+\([A-F0-9]+\)/gi),m=>m[0]))].slice(0,64);
  return {ids,precision:Number(digits||0),measurement:measure?{...readProbe(log,marker),audit,fonts,audited}:null};
}
export async function measureCopy(core,temp,file){
  await writeFile(join(temp,"native.dwg"),file,{flag:"wx",mode:0o600});
  return (await consoleRun(core,temp,null,true)).measurement;
}
export async function healCopy(core,temp){
  await consoleRun(core,temp,null,false,true);
  const result=(await consoleRun(core,temp,null,true)).measurement;
  demand(result.audit===0,"CORE_AUDIT");
  return result;
}
export async function nativeCopy({core,temp,file,request,readScene,verified}){
  demand(core&&basename(core).toLowerCase()==="accoreconsole.exe","CORE_DISABLED");
  demand(sameKeys(request,"source_sha256 operations trusted")&&request.trusted===true);
  demand(request.source_sha256===digest(file),"CORE_STALE");
  const before=await readScene("input.dwg");
  demand(before.source_sha256===request.source_sha256,"CORE_STALE");
  const {commands,expected,created}=planEdits(before,request.operations);
  const dst=join(temp,"native.dwg");
  await writeFile(dst,file,{flag:"wx",mode:0o600});
  const {ids,precision}=await consoleRun(core,temp,{lines:commands,count:request.operations.length,
    dimension:created.some(e=>e.type==="DIMENSION")});
  demand((await stat(dst)).size<=8*1024*1024,"CORE_LIMIT");
  await consoleRun(core,temp,null);
  const after=await readScene("native.dwg");
  checkEdits(before,after,expected,created,ids,precision);
  const data=await readFile(dst);
  demand(digest(data)===after.source_sha256,"CORE_VERIFY");
  verified?.({handles:[...expected.keys(),...ids].sort(),created:ids,audit_errors:0,sha256:after.source_sha256});
  return data;
}

// QSAVE can recalculate group 10 of justified TEXT even with no change to
// group 11. Only compensate an independently predicted, exactly measured
// recalculation. Validate the original baseline after another cold reopen.
export function restoreBaselines(before,original,measured,expected){
  const index=indexOf(before),lines=[],byLayout=new Map();
  for(const [h,box] of original.boxes){
    const now=measured.boxes.get(h);
    if(equal(box.slice(0,7),now?.slice(0,7)))continue;
    const e=index.get(h);
    const own=box[7]===2&&e?.role==="label"&&e.view&&e.sources?.length;
    demand(e?.type==="TEXT"&&e.shape?.[0]==="T"&&e.shape[6]&&(box[7]===1||own)&&now?.[7]===box[7]&&
      !e.mirror_x&&!e.text.includes("%<")&&e.move_anchor&&!expected.has(h)&&
      equal(now.slice(0,2),original.alignments.get(h))&&equal(box.slice(2,7),now.slice(2,7))&&
      lines.length<2048,"CORE_VERIFY");
    const delta=[box[0]-now[0],box[1]-now[1]];
    const target=structuredClone(e);
    move(target,delta);
    expected.set(h,target);
    lines.push('(cbmove "'+h+'" '+delta.map(finiteLiteral).join(" ")+")");
    byLayout.set(e.layout,(byLayout.get(e.layout)||0)+1);
  }
  return {lines,count:lines.length,byLayout:Object.fromEntries(byLayout)};
}
export async function reviewCopy({core,temp,file,request,readScene,verified,preserve=false}){
  demand(sameKeys(request,"mode source_sha256 trusted free_layers offset")&&request.trusted===true);
  const {mode,free_layers:free,offset}=request;
  demand(["scan","repair_database","fix_labels"].includes(mode)&&Array.isArray(free));
  const before=await readScene("input.dwg");
  demand(digest(file)===request.source_sha256&&before.source_sha256===request.source_sha256,"CORE_STALE");
  const original=await measureCopy(core,temp,file);
  const initial=analyze(before,original,free,offset);
  const {operations}=initial.report;
  if(mode==="fix_labels")demand(original.audit===0,"CORE_AUDIT");
  const alignOnly=preserve&&!original.audit&&initial.report.predicted_realignment>0;
  if(mode==="scan"||(mode==="fix_labels"?!operations.length:!original.audit&&!alignOnly)){
    verified({...initial.report,mode,sha256:before.source_sha256,audit_objects:original.audited,
      understanding:insights(before,original)});
    return file;
  }
  let measured,expected=new Map();
  if(mode==="repair_database"){
    measured=await healCopy(core,temp);
  }else{
    const plan=planEdits(before,operations);
    expected=plan.expected;
    await consoleRun(core,temp,{lines:plan.commands,count:operations.length});
    measured=(await consoleRun(core,temp,null,true)).measurement;
    demand(measured.audit===0,"CORE_AUDIT");
  }
  const dst=join(temp,"native.dwg");
  demand((await stat(dst)).size<=8*1024*1024,"CORE_LIMIT");
  let after=await readScene("native.dwg");
  const viewportCorrections=[];
  if(mode==="repair_database"){
    const actual=indexOf(after);
    for(const e of before.entities){
      // AUDIT can return a paper space system viewport to the required layer 0.
      if(e.type==="VIEWPORT"&&e.layout!=="Model"&&e.shape?.[0]==="Z"&&e.layer!=="0"&&
          original.audited.includes("AcDbViewport("+e.handle+")")&&actual.get(e.handle)?.layer==="0"){
        expected.set(e.handle,{...e,layer:"0"});
        viewportCorrections.push(e.handle);
      }
    }
  }
  const regenerated=checkReviewEdits(before,after,expected,preserve);
  let restored;
  if(preserve&&mode==="repair_database"){
    demand(original.boxes.size===measured.boxes.size&&
      [...original.boxes.keys()].every(h=>measured.boxes.has(h)),"CORE_VERIFY");
    const change=compareText(before,original,measured,expected,equal);
    demand(!change.unexplained_changes,"CORE_VERIFY");
    if(change.changed_text_extents){
      demand(initial.report.text_coverage_complete&&!initial.report.automatic_text_moves_blocked_by_fonts&&
        original.total===measured.total,"CORE_VERIFY");
      restored=restoreBaselines(before,original,measured,expected);
      await consoleRun(core,temp,restored);
      measured=(await consoleRun(core,temp,null,true)).measurement;
      demand(measured.audit===0&&!measured.alignments.size,"CORE_VERIFY");
      for(const [h,box] of original.boxes)demand(equal(box.slice(0,7),measured.boxes.get(h)?.slice(0,7)),"CORE_VERIFY");
      demand((await stat(dst)).size<=8*1024*1024,"CORE_LIMIT");
      after=await readScene("native.dwg");
      demand(checkReviewEdits(before,after,expected,preserve,regenerated)===regenerated,"CORE_VERIFY");
    }
    demand(!measured.alignments.size,"CORE_VERIFY");
  }
  const final=analyze(after,measured);
  demand(!initial.report.truncated&&!final.report.truncated&&original.total===measured.total&&
    original.boxes.size===measured.boxes.size&&[...original.boxes.keys()].every(h=>measured.boxes.has(h))&&
    [...final.keys].every(k=>initial.keys.has(k)),"CORE_VERIFY");
  if(mode==="fix_labels")demand(final.report.text_coverage_complete&&final.keys.size<initial.keys.size&&
    [...final.keys].every(k=>k.split("/").every(h=>!expected.has(h))),"CORE_VERIFY");
  const data=await readFile(dst);
  demand(digest(data)===after.source_sha256&&after.source_sha256!==before.source_sha256,"CORE_VERIFY");
  const delta=compareText(before,original,measured,expected,equal);
  demand(!delta.unexplained_changes&&equal(initial.report.font_usage,final.report.font_usage),"CORE_VERIFY");
  if(delta.changed_text_extents)demand(mode==="repair_database"&&!initial.report.automatic_text_moves_blocked_by_fonts,"CORE_VERIFY");
  verified({...final.report,...delta,mode,sha256:after.source_sha256,verified_reopen:true,
    predicted_before:initial.report.predicted_realignment,
    restored_baselines:restored?.count||0,restored_by_layout:restored?.byLayout||{},
    regenerated_dimensions:regenerated,
    audit_before:original.audit,audit_objects:original.audited,viewport_corrections:viewportCorrections,
    understanding:insights(after,measured),pairs_before:initial.report.text_pairs,
    line_through_text_before:initial.report.line_through_text,applied:operations});
  return data;
}
