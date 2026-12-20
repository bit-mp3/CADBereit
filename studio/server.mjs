// Optional, local-only viewer. Browser input never selects an executable,
// a project path, a CAD command, a network address, or a CLI option.
import {createServer} from "node:http";
import {readFile, writeFile, mkdtemp, rm, realpath} from "node:fs/promises";
import {fileURLToPath} from "node:url";
import {tmpdir} from "node:os";
import {join, dirname, resolve} from "node:path";
import {nativeCopy,locateCore} from "./autocad.mjs";
import {collectIssue} from "./archive.mjs";
import {parseArgs} from "node:util";
import {execFile, spawn} from "node:child_process";
import {promisify} from "node:util";
import {createHash} from "node:crypto";
const run=promisify(execFile), here=dirname(fileURLToPath(import.meta.url));
const {values}=parseArgs({options:{
  exe:{type:"string"},port:{type:"string",default:"0"},open:{type:"boolean"},lang:{type:"string",default:"ru"},
  help:{type:"boolean"},check:{type:"boolean"},core:{type:"string"},autocad:{type:"boolean"},session:{type:"boolean"}
}});
if(values.help){
  console.log("node studio/server.mjs [--exe FILE] [--port 0] [--lang ru|en] [--open | --check] [--session] [--autocad | --core ABSOLUTE_PATH_TO_ACCORECONSOLE]");
  process.exit(0);
}
const port=Number(values.port);
if(!Number.isInteger(port)||port<0||port>65535||!["ru","en"].includes(values.lang)) throw Error("Invalid port or language");
const suffix=process.platform==="win32"?".exe":"";
const exe=await realpath(values.exe?resolve(values.exe):join(here,"..","bin","windows-x64","cadbereit"+suffix));
let core=null,coreBusy=false;
if(values.core||values.autocad)core=await locateCore(values.core);
const files=new Map([["/","index.html"],["/app.mjs","app.mjs"],["/canvas.mjs","canvas.mjs"],["/templates.mjs","templates.mjs"],
  ["/edits.mjs","edits.mjs"],["/sketch.mjs","sketch.mjs"],["/drafting.mjs","drafting.mjs"],["/snap.mjs","snap.mjs"],["/batch.mjs","batch.mjs"],
  ["/handles.mjs","handles.mjs"],["/inplace.mjs","inplace.mjs"],["/additions.mjs","additions.mjs"],["/pattern.mjs","pattern.mjs"],
  ["/construction.mjs","construction.mjs"],["/modify.mjs","modify.mjs"],["/reuse.mjs","reuse.mjs"],
  ["/floor.mjs","floor.mjs"],["/floor-editor.mjs","floor-editor.mjs"],
  ["/symbols.mjs","symbols.mjs"],["/picker.mjs","picker.mjs"],["/catalog.json","../assets/shared.json"],
  ["/reports.mjs","reports.mjs"],["/ui.css","ui.css"],["/logo.svg","logo.svg"],["/demo-a","Flange-A.dxf"],["/demo-b","Flange-B.dxf"]]);
const types={mjs:"text/javascript; charset=utf-8",css:"text/css; charset=utf-8",json:"application/json",
  html:"text/html; charset=utf-8",svg:"image/svg+xml",dxf:"application/octet-stream"};
const headers={"Content-Security-Policy":"default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' blob:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
  "X-Content-Type-Options":"nosniff","Cache-Control":"no-store","Cross-Origin-Resource-Policy":"same-origin",
  "Referrer-Policy":"no-referrer","X-Frame-Options":"DENY"};
const limit=16*1024*1024;
const hash=bytes=>createHash("sha256").update(bytes).digest("hex");
function fail(code,message){throw Object.assign(new Error(message),{problem:code})}
async function collect(req){
  const max=2*limit+1024*1024+4;
  if(Number(req.headers["content-length"])>max)fail("LIMIT","Files are too large");
  const chunks=[];let n=0;
  for await (const chunk of req){
    if((n+=chunk.length)>max)fail("LIMIT","Files are too large");
    chunks.push(chunk);
  }
  return Buffer.concat(chunks);
}
async function engine(folder,args,language){
  try{
    const {stdout}=await run(exe,["--lang",language,...args],{cwd:folder,windowsHide:true,
      timeout:55000,maxBuffer:48*1024*1024,encoding:"utf8",shell:false});
    return JSON.parse(stdout);
  }catch(e){
    let info;
    try{info=JSON.parse(e.stdout||e.stderr).error}catch{}
    fail(info?.code||"ENGINE",(info?.line>1?"#"+info.line+" · ":"")+(info?.message||"CADBereit could not read the file."));
  }
}
async function processFile(path,bytes,language){
  if(bytes.length<5)fail("INPUT","Choose a DXF or DWG file");
  const pos=bytes.readUInt32LE(0);
  if(pos===0||pos>limit||pos+4>bytes.length)fail("LIMIT","DXF up to 16 MiB, DWG up to 8 MiB");
  const file=bytes.subarray(4,4+pos), extra=bytes.subarray(4+pos);
  const temp=await mkdtemp(join(tmpdir(),"cadbereit-studio-"));
  async function store(name,buf){
    const dwg=buf.subarray(0,4).toString("ascii")==="AC10";
    if(buf.length>(dwg?limit/2:limit))fail("LIMIT","DXF up to 16 MiB, DWG up to 8 MiB");
    const filename=name+(dwg?".dwg":".dxf");
    await writeFile(join(temp,filename),buf,{flag:"wx",mode:0o600});
    return filename;
  }
  try{
    if(path==="/api/build"||path==="/api/project"){
      const format=extra.toString("utf8");
      const project=path==="/api/project";
      if(!project&&file.length>262144||!["dxf","dwg","pdf","aproj","zip"].includes(format))fail("INPUT","Invalid output format or model size.");
      const out="result."+format,source=project?"model.aproj":"model.ap";
      await writeFile(join(temp,source),file,{flag:"wx",mode:0o600});
      const args=format==="zip"?["issue",source,"--dir","issue","--pixels","1600","--auto-dwg"]:["eval",source,"--out",out];
      // The client language controls messages only. Use the packaged style
      // for Studio's English album declaration, even in a Russian tab.
      // Saved projects already carry their own Style and must retain it.
      if(!project&&/^job = album\("builtin",first=3,next=3,locale="en",/m.test(file.toString("utf8"))){
        const style=await readFile(join(here,"..","styles","en-arch.json"));
        await writeFile(join(temp,"paper.json"),style,{flag:"wx",mode:0o600});
        args.push("--style","paper.json");
      }
      if(format==="dwg")args.push("--dwg");
      const result=await engine(temp,args,language);
      if(format==="zip"){
        const {bytes,dwg,warnings}=await collectIssue(join(temp,"issue"),result);
        return ["application/zip",bytes,{"X-CADBereit-Drawing":dwg?"dwg":"dxf","X-CADBereit-Warnings":String(warnings)}];
      }
      return ["application/octet-stream",await readFile(join(temp,out))];
    }
    const source=await store("input",file);
    if(path==="/api/native"){
      if(!core||source!=="input.dwg")fail("CORE_DISABLED","AutoCAD Core Console is disabled");
      if(coreBusy)fail("CORE_BUSY","An AutoCAD check is in progress");
      if(!extra.length||extra.length>1024*1024)fail("CORE_LIMIT","Invalid edit list size");
      let request;
      try{request=JSON.parse(extra.toString("utf8"));}catch{fail("CORE_PATCH","Invalid edit list");}
      const readScene=name=>engine(temp,["scene",name,"--dwg"],language);
      coreBusy=true;
      try{return ["application/octet-stream",await nativeCopy({core,temp,file,request,readScene})];}
      finally{coreBusy=false;}
    }
    if(path==="/api/register"){
      if(extra.length>1048576)fail("LIMIT","CSV up to 256 KiB");
      let payload;
      try{payload=JSON.parse(extra.toString("utf8"));}catch{fail("INPUT","Expected a CSV register");}
      const {name,csv}=payload||{};
      if(typeof name!=="string"||name.length>255||/[\\/:*?"<>|\u0000-\u001f]/.test(name)||
        !name.toLowerCase().endsWith(source.slice(-4))||typeof csv!=="string"||Buffer.byteLength(csv)>262144)
        fail("INPUT","Expected a drawing name and a CSV register");
      await writeFile(join(temp,"attributes.csv"),csv,{flag:"wx",mode:0o600});
      const args=["inspect",source,"--query",'attributes(csv="attributes.csv",alias='+JSON.stringify(name)+')'];
      if(source.endsWith(".dwg"))args.push("--dwg");
      const plan=await engine(temp,args,language);
      if(plan.committed!==false||plan.register_alias!==name||
        source.endsWith(".dwg")&&plan.source_sha256!==hash(file))fail("SOURCE_CHANGED","Drawing identity mismatch");
      return ["application/json",Buffer.from(JSON.stringify({...plan,drawing:name,source_sha256:hash(file)}))];
    }
    if(path==="/api/revise"){
      if(source!=="input.dxf"||!extra.length||extra.length>1024*1024)fail("PATCH","Expected a DXF and edit list");
      let payload;
      try{payload=JSON.parse(extra.toString("utf8"));}catch{fail("PATCH","Invalid edit list");}
      if(!Array.isArray(payload?.operations))fail("PATCH","Expected operations");
      if(payload.source_sha256!==hash(file))fail("SOURCE_CHANGED","Drawing identity mismatch");
      await writeFile(join(temp,"edits.json"),JSON.stringify(payload.operations),{flag:"wx"});
      await engine(temp,["revise",source,"--patch","edits.json","--out","revised.dxf"],language);
      return ["application/octet-stream",await readFile(join(temp,"revised.dxf"))];
    }
    const args=["scene",source];
    if(extra.length)args.push("--against",await store("base",extra));
    if(args.some(v=>v.endsWith(".dwg")))args.push("--dwg");
    const scene=await engine(temp,args,language);
    if(scene.format!=="CADBereit.scene.1")fail("ENGINE","Unexpected response");
    scene.sha256=hash(file);
    if(source==="input.dwg"&&scene.sha256!==scene.source_sha256) fail("SOURCE_CHANGED","Drawing identity mismatch");
    scene.source_type=source==="input.dwg"?"DWG":"DXF";
    return ["application/json",Buffer.from(JSON.stringify(scene))];
  }finally{
    await rm(temp,{recursive:true,force:true,maxRetries:3});
  }
}
if(values.check){
  for(const name of files.values())if(!(await readFile(join(here,name))).length)throw Error("Missing "+name);
  const demo=await readFile(join(here,"Flange-A.dxf"));
  const length=Buffer.alloc(4);length.writeUInt32LE(demo.length);
  const [,bytes]=await processFile("/api/scene",Buffer.concat([length,demo]),values.lang);
  const doc=JSON.parse(bytes);
  if(doc.sha256!==hash(demo)||!doc.entities?.length)throw Error("Studio self-test failed");
  console.log("CADBereit Studio OK · "+values.lang+" · "+doc.entities.length+" · Node "+process.versions.node+(core?" · AutoCAD":""));
  process.exit(0);
}
let origin,active=0;
// In the desktop launcher, keep a connection per tab. Allow a reload and
// finish any pending file operation before shutting down a windowless host.
const tabs=new Set();
let idleTimer;
function shutdown(){
  clearTimeout(idleTimer);
  server.close();
  for(const tab of tabs)tab.end();
}
function idleAfter(ms,code=0){
  clearTimeout(idleTimer);
  idleTimer=setTimeout(()=>{
    if(tabs.size)return;
    if(active){idleAfter(3000,code);return;}
    process.exitCode=code;
    shutdown();
  },ms);
}
const server=createServer({maxHeaderSize:8192,requestTimeout:60000,headersTimeout:12000},async(req,res)=>{
  function send(status,type,body,extra={}){
    res.writeHead(status,{...headers,...extra,"Content-Type":type,"Content-Length":Buffer.byteLength(body)});
    res.end(body);
  }
  try{
    if(!origin||"http://"+req.headers.host!==origin) return send(403,"text/plain","Invalid host");
    const path=req.url.split("?",1)[0];
    if(req.method==="GET"&&files.has(path)){
      const name=files.get(path);
      const data=await readFile(join(here,name));
      return send(200,types[name.split(".").pop()],data);
    }
    if(req.method==="GET"&&path==="/api/capabilities")
      return send(200,"application/json",JSON.stringify({core:!!core,...values.session?{session:true}:{}}));
    if(values.session&&req.method==="GET"&&req.url==="/api/session"){
      if(req.headers["sec-fetch-site"]!=="same-origin"||req.headers.origin&&req.headers.origin!==origin)
        return send(403,"text/plain","Local session only");
      clearTimeout(idleTimer);tabs.add(res);
      res.writeHead(200,{...headers,"Content-Type":"text/event-stream","Connection":"keep-alive"});
      res.write("retry: 1000\n: ready\n\n");
      const heartbeat=setInterval(()=>res.write(": connected\n\n"),15000);
      res.once("close",()=>{
        clearInterval(heartbeat);tabs.delete(res);
        if(!tabs.size&&server.listening)idleAfter(12000);
      });
      return;
    }
    if(req.method!=="POST"||!["/api/scene","/api/revise","/api/build","/api/project","/api/register","/api/native"].includes(req.url))return send(404,"text/plain","Not found");
    if(req.headers.origin!==origin||req.headers["x-cadbereit"]!=="studio"||
       req.headers["content-type"]!=="application/octet-stream")return send(403,"text/plain","Local studio requests only");
    if(active>=2)return send(429,"text/plain","Busy");
    active++;
    try{
      const requested=req.headers["x-cadbereit-lang"];
      const [type,body,extra]=await processFile(req.url,await collect(req),["ru","en"].includes(requested)?requested:values.lang);
      send(200,type,body,extra);
    }finally{active--;}
  }catch(e){
    if(!res.headersSent)send(e.problem?422:500,"application/json",JSON.stringify({
      error:e.problem||"STUDIO_IO",message:e.problem?e.message:"Cannot open the local workspace."}));
  }
});
server.maxConnections=16;
server.listen(port,"127.0.0.1",()=>{
  origin="http://127.0.0.1:"+server.address().port;
  const url=origin+"/?lang="+values.lang;
  console.log("CADBereit Studio  "+url);
  if(values.session)idleAfter(90000,1);
  if(values.open&&process.platform==="win32"){
    const child=spawn(join(process.env.WINDIR,"explorer.exe"),[url],{windowsHide:true,stdio:"ignore"});
    child.on("error",()=>console.warn("Open the address above in your browser."));
    child.unref();
  }
});
for(const event of ["SIGINT","SIGTERM"])process.once(event,shutdown);
