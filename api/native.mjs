// Local application adapter. Requires Node 22 or later. No npm dependencies.
import {spawn} from "node:child_process";
import {realpathSync, statSync} from "node:fs";
import {fileURLToPath} from "node:url";
import {join, resolve} from "node:path";

export const object = x => x !== null && typeof x === "object" && !Array.isArray(x);
export const problem = (status,code) => Object.assign(new Error(code),{status,code});
export const jsonrpc = (id,method,params={}) => id === undefined ? {jsonrpc:"2.0",method,params} : {jsonrpc:"2.0",id,method,params};
// serde_json rejects excessive nesting and unpaired UTF-16 surrogates.
// Keep malformed inputs from disrupting any other in-flight project.
export function checkJson(value,depth=0){
  if(depth>64)throw problem(400,"JSON_TOO_DEEP");
  if(typeof value==="number" && !Number.isFinite(value))throw problem(400,"INVALID_NUMBER");
  if(typeof value==="string" && !value.isWellFormed())throw problem(400,"INVALID_UNICODE");
  if(value!==null && typeof value==="object"){
    for(const [key,item] of Object.entries(value)){
      if(!key.isWellFormed())throw problem(400,"INVALID_UNICODE");
      checkJson(item,depth+1);
    }
  }
}
export const toolNames = ["inspect","eval","export","tx","revise"];
export function settings({root,dwg=false,exe}={}) {
  if(!root || !statSync(root).isDirectory()) throw problem(400,"WORKSPACE_REQUIRED");
  const directory=realpathSync(resolve(root));
  const win=process.platform==="win32";
  const bundled=join(fileURLToPath(new URL("../bin/",import.meta.url)),win ? "windows-x64" : process.platform+"-"+process.arch);
  const compiled=fileURLToPath(new URL("../target/release/",import.meta.url));
  const filename=win ? "cadbereit.exe" : "cadbereit";
  const candidates=[bundled,compiled].map(dir=>join(dir,filename));
  const binary=(exe ? [exe] : candidates).find(path=>statSync(path,{throwIfNoEntry:false})?.isFile());
  if(!binary) throw problem(500,"NATIVE_BINARY_NOT_FOUND");
  const args=["mcp","--root",directory];
  if(dwg) args.push("--auto-dwg");
  return {binary:realpathSync(resolve(binary)),args,directory};
}

export class Client {
  #child;
  #partial="";
  #active;
  #last=Promise.resolve();
  #pending=0;
  #seq=0;
  closed=false;
  lastUsed=Date.now();
  constructor({binary,args,directory}){
    // Use absolute paths and limit what the subprocess can inherit.
    const env={};
    for (const k of ["SystemRoot","SystemDrive","ProgramFiles","WINDIR","TEMP","TMP","TMPDIR","LANG","LC_ALL","CADBEREIT_LANG"]) {
      if(process.env[k]) env[k]=process.env[k];
    }
    const p=this.#child=spawn(binary,args,{cwd:directory,env,stdio:["pipe","pipe","ignore"],shell:false,windowsHide:true});
    p.once("error",()=>this.close("START_FAILED"));
    p.once("close",()=>this.close("SERVER_STOPPED"));
    p.stdin.on("error",()=>this.close("STREAM_CLOSED"));
    p.stdout.on("error",()=>this.close("STREAM_CLOSED"));
    p.stdout.setEncoding("utf8");
    p.stdout.on("data",chunk=>{
      this.#partial+=chunk;
      if(this.#partial.length>24*1024*1024) return this.close("RESPONSE_TOO_LARGE");
      const end=this.#partial.indexOf("\n");
      if(end<0)return;
      const active=this.#active;
      if(!active || end!==this.#partial.length-1)return this.close("BAD_SERVER_FRAME");
      let reply;
      try{reply=JSON.parse(this.#partial)}catch{return this.close("BAD_SERVER_FRAME")}
      if(reply?.id===null && reply.error?.code===-32700){
        this.#active=undefined;
        this.#partial="";
        clearTimeout(active.timer);
        return active.reject(problem(400,"INVALID_JSON"));
      }
      if(reply?.id!==active.id || reply.jsonrpc!=="2.0")return this.close("BAD_SERVER_FRAME");
      this.#active=undefined;
      this.#partial="";
      clearTimeout(active.timer);
      active.resolve(reply);
    });
  }
  get busy(){return this.#pending!==0}
  close(reason="SESSION_CLOSED"){
    if(this.closed)return;
    this.closed=true;
    const active=this.#active;
    this.#active=undefined;
    if(active){clearTimeout(active.timer);active.reject(problem(502,reason))}
    const child=this.#child;
    child.stdin.end();
    if(child.exitCode===null && child.signalCode===null) {
      const t=setTimeout(()=>{if(child.exitCode===null && child.signalCode===null)child.kill()},1500);
      t.unref();
      child.once("close",()=>clearTimeout(t));
    }
  }
  async request(message){
    if(this.closed)throw problem(410,"SESSION_CLOSED");
    if(this.#pending>=8)throw problem(429,"QUEUE_FULL");
    checkJson(message);
    const line=JSON.stringify(message)+"\n";
    if(Buffer.byteLength(line)>1048576)throw problem(413,"FRAME_TOO_LARGE");
    ++this.#pending;
    const fn=()=>new Promise((resolve,reject)=>{
      if(this.closed)return reject(problem(410,"SESSION_CLOSED"));
      if(Object.hasOwn(message,"id")){
        const timer=setTimeout(()=>this.close("SERVER_TIMEOUT"),55000);
        this.#active={resolve,reject,timer,id:message.id};
      }
      this.#child.stdin.write(line);
      if(!Object.hasOwn(message,"id")) resolve(undefined);
    });
    const result=this.#last.then(fn);
    this.#last=result.catch(()=>{});
    try{return await result}finally{--this.#pending;this.lastUsed=Date.now()}
  }
  async initialize(){
    const reply=await this.request(jsonrpc(++this.#seq,"initialize",{protocolVersion:"2025-11-25",capabilities:{},clientInfo:{name:"cadbereit-local",version:"0.4.0"}}));
    if(!reply?.result?.serverInfo) throw problem(502,"INITIALIZATION_FAILED");
    await this.request(jsonrpc(undefined,"notifications/initialized"));
    return reply.result;
  }
  async tool(name,args={}){
    if(!toolNames.includes(name) || !object(args))throw problem(400,"BAD_TOOL");
    const reply=await this.request(jsonrpc(++this.#seq,"tools/call",{name,arguments:args}));
    if(reply.error)throw problem(400,"BAD_TOOL_ARGUMENTS");
    return reply.result.structuredContent;
  }
}

// One batch uses one native process. There is no implicit state between batches.
export async function runBatch(cfg,calls){
  if(!Array.isArray(calls)||!calls.length||calls.length>32||
     calls.some(c=>!object(c)||!toolNames.includes(c.name)||!object(c.arguments)||Object.keys(c).some(k=>!["name","arguments"].includes(k))))
    throw problem(400,"INVALID_CALLS");
  const client=new Client(cfg), results=[];
  let size=0;
  const timer=setTimeout(()=>client.close("BATCH_TIMEOUT"),120000);
  try{
    await client.initialize();
    for(const c of calls){
      let value;
      try{value=await client.tool(c.name,c.arguments)}
      catch(e){
        if(!e.status) throw e;
        value={error:{code:e.code}};
      }
      size+=Buffer.byteLength(JSON.stringify(value));
      if(size>16*1024*1024)throw problem(413,"RESPONSE_TOO_LARGE");
      results.push(value);
      if(value.error)return {ok:false,failed:results.length-1,results};
    }
    return {ok:true,results};
  }finally{clearTimeout(timer);client.close()}
}

export async function issue(cfg,body){
  if(!object(body)||Object.keys(body).some(k=>!["source","code","edit","pixels","bundle"].includes(k))||
    ["source","code"].filter(k=>Object.hasOwn(body,k)).length!==1||
    typeof (body.source??body.code)!=="string"||!(body.source??body.code).trim()||
    typeof body.bundle!=="string"||!body.bundle.trim()||
    ("edit"in body && (typeof body.edit!=="string"||!body.edit.trim()))||
    ("pixels"in body && (!Number.isInteger(body.pixels)||body.pixels<200||body.pixels>4000)))
      throw problem(400,"INVALID_ISSUE");
  const client=new Client(cfg);
  const timer=setTimeout(()=>client.close("ISSUE_TIMEOUT"),120000);
  try{
    await client.initialize();
    const env=await client.tool("inspect",{topic:"environment"});
    let model=await client.tool("eval",body.source?{source:body.source}:{code:body.code});
    if(model.error)return {ok:false,phase:"eval",...model};
    if(body.edit){
      model=await client.tool("eval",{code:body.edit,expect_rev:model.rev});
      if(model.error)return {ok:false,phase:"edit",...model};
    }
    const checks=await client.tool("inspect",{query:"checks"});
    const lint=await client.tool("inspect",{lint:true});
    if(!checks.ready||!lint.valid)return {ok:false,phase:"checks",checks,lint};
    const out=await client.tool("export",{bundle:body.bundle,expect_rev:model.rev,...(body.pixels?{pixels:body.pixels}:{})});
    return {ok:!out.error,phase:"export",dwg:env.dwg,lint,checks,...out};
  }finally{clearTimeout(timer);client.close()}
}
