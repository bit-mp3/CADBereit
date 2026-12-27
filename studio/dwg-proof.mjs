// Plots use allowlisted paper formats and hex handles, never client-supplied
// layout names in script text. Resolve the name inside the DWG by handle.
import {execFile} from "node:child_process";
import {promisify} from "node:util";
import {readFile,writeFile,stat,realpath} from "node:fs/promises";
import {randomBytes,createHash} from "node:crypto";
import {basename,join,isAbsolute,dirname} from "node:path";
import {fileURLToPath} from "node:url";
const run=promisify(execFile),MiB=1048576;
const hash=b=>createHash("sha256").update(b).digest("hex");
function requireThat(b,problem="CORE_PLOT"){
  if(!b)throw Object.assign(Error(problem),{problem});
}
const media=[[1189,841],[841,594],[594,420],[420,297],[297,210]];
export function selectLayouts(doc,names){
  const list=names??doc.layouts.filter(s=>s.toLowerCase()!=="model").sort();
  requireThat(Array.isArray(list)&&list.length>=1&&list.length<=6&&new Set(list).size===list.length,"CORE_PAPER");
  return list.map(name=>{
    const candidates=doc.papers.filter(p=>p.name===name);
    const p=candidates[0];
    requireThat(candidates.length===1&&p.units===4&&/^[a-f0-9]{1,16}$/i.test(p.handle)&&
      typeof p.handle==="string"&&name.toLowerCase()!=="model","CORE_PAPER");
    const landscape=p.width>=p.height;
    const i=media.findIndex(([a,b])=>Math.abs(p.width-(landscape?a:b))<.2&&Math.abs(p.height-(landscape?b:a))<.2);
    requireThat(i>=0,"CORE_PAPER");
    return {id:p.handle.toUpperCase(),name,format:"A"+i,mm:landscape?media[i]:[...media[i]].reverse(),landscape};
  });
}
async function renderer(){
  const cfg=join(dirname(fileURLToPath(import.meta.url)),"..","adapters","cad","renderer.path");
  const file=process.env.CADBEREIT_PDFTOPPM||(await readFile(cfg,"utf8").catch(()=>"")).trim();
  const options=file?[file]:(process.env.PATH||"").split(";").filter(isAbsolute).map(p=>join(p,"pdftoppm.exe"));
  for(const name of options){
    if(!/^[a-z]:[\\/]/i.test(name)||basename(name).toLowerCase()!=="pdftoppm.exe")continue;
    const resolved=await realpath(name).catch(()=>null);
    if(resolved&&basename(resolved).toLowerCase()==="pdftoppm.exe"&&/^[a-z]:[\\/]/i.test(resolved))return resolved;
  }
  requireThat(false,"CORE_RENDER");
}
function script(pages,marker,en){
  const cmd=['(setvar "FILEDIA" 0)','(setvar "BACKGROUNDPLOT" 0)',"_.AUDIT","_No"];
  for(const [i,p] of pages.entries()){
    const [w,h]=p.mm.map(n=>n.toFixed(2));
    const size=en?"ISO full bleed "+p.format+" ("+w+" x "+h+" MM)":"ISO без полей "+p.format+" ("+w+" x "+h+" мм)";
    cmd.push('(setq cbtab (cdr (assoc 1 (reverse (entget (handent "'+p.id+'"))))))',
      '(setvar "CTAB" cbtab)','_.PSPACE','_.REGENALL',
      '(if (and (= cbtab (getvar "CTAB")) (= 1 (getvar "CVPORT"))) (princ "\\n'+marker+i+'\\n"))',
      "_.-PLOT","_Yes","","DWG To PDF.pc3",size,"_Millimeters",p.landscape?"_Landscape":"_Portrait",
      "_No","_Layout","1:1","0,0","_No",".","_Yes","_No","_No","_No","page"+i+".pdf","_No","_Yes");
  }
  cmd.push('(princ "\\n'+marker+'END\\n")',"_.QUIT","_Yes","");
  // CP1251 for the fixed Russian paper size strings. No other non-ASCII input.
  return Buffer.from(Array.from(cmd.join("\r\n"),ch=>{
    const v=ch.charCodeAt(0);
    requireThat(v<128||(v>=1040&&v<=1103));
    return v<128?v:v-1040+192;
  }));
}
export async function proofCopy({core,temp,file,request,readScene,verified}){
  requireThat(request.trusted===true&&hash(file)===request.source_sha256,"CORE_STALE");
  const doc=await readScene("input.dwg");
  requireThat(doc.source_sha256===request.source_sha256,"CORE_STALE");
  const pages=selectLayouts(doc,request.layouts),render=await renderer();
  const marker="CBP"+randomBytes(12).toString("hex");
  const path=join(temp,"proof.scr");
  await writeFile(path,script(pages,marker,process.env.CADBEREIT_PLOT_LANG==="en"),{flag:"wx"});
  const opts={cwd:temp,encoding:"buffer",shell:false,windowsHide:true,maxBuffer:12*MiB,timeout:206000};
  const result=await run(core,["/i",join(temp,"input.dwg"),"/s",path],opts).catch(()=>{requireThat(false)});
  const log=result.stdout.toString("utf16le").split(/[\r\n]+/).map(x=>x.trim());
  requireThat(log.includes(marker+"END")&&pages.every((_,i)=>log.includes(marker+i)));
  const audit=log.map(s=>s.match(/(?:Всего найдено ошибок|Total errors found)\s*:?\s*(\d+)/i)).filter(Boolean);
  requireThat(audit.length>0,"CORE_AUDIT");
  let size=0;
  const chunks=[];
  for(const [i,p] of pages.entries()){
    const stem=join(temp,"page"+i);
    await run(render,["-singlefile","-scale-to","1800","-png",stem+".pdf",stem],{...opts,timeout:15000})
      .catch(()=>{requireThat(false,"CORE_RENDER")});
    for(const ext of ["pdf","png"]){
      const f=stem+"."+ext;
      const n=(await stat(f)).size;
      size+=n;
      requireThat(n>100&&n<=32*MiB&&size<=64*MiB,"CORE_LIMIT");
      const data=await readFile(f);
      if(ext==="png"){
        const w=data.readUInt32BE(16),h=data.readUInt32BE(20);
        requireThat(Math.abs(w/h-p.mm[0]/p.mm[1])<.01);
      }else{
        const box=data.toString("latin1").match(/\/MediaBox\s*\[\s*0(?:\.0*)?\s+0(?:\.0*)?\s+([\d.]+)\s+([\d.]+)/);
        requireThat(box&&p.mm.every((mm,j)=>Math.abs(+box[j+1]*25.4/72-mm)<1));
      }
      p[ext]={bytes:data.length,sha256:hash(data)};
      chunks.push(data);
    }
  }
  const bytes=Buffer.concat(chunks);
  verified({pages,source_sha256:doc.source_sha256,sha256:hash(bytes),audit_errors:Math.max(...audit.map(m=>Number(m[1]))),
    profile:"DWG To PDF.pc3 / ISO full bleed / 1:1 / 1800px",rendered:true});
  return bytes;
}
