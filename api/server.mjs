// Optional, single-operator loopback adapter. Never starts as part of setup.
import {createServer} from "node:http";
import {createHash,randomBytes,timingSafeEqual} from "node:crypto";
import {readFileSync} from "node:fs";
import {parseArgs} from "node:util";
import {checkJson,Client,issue,object,problem,runBatch,settings} from "./native.mjs";

const {values}=parseArgs({options:{
  lang:{type:"string"},root:{type:"string"},port:{type:"string",default:"8765"},dwg:{type:"boolean"},help:{type:"boolean"},
}});
if(values.help){
  console.log("CADBereit 0.1.0. Set CADBEREIT_TOKEN to a random 64-digit hex string. Run node api/server.mjs --root Workspace [--dwg] [--port 8765] [--lang ru|en]");
  process.exit(0);
}
const language=(values.lang ?? process.env.CADBEREIT_LANG ?? "ru").toLowerCase().split(/[-_]/)[0];
if(!["ru","en"].includes(language)){
  console.error("Use --lang ru or --lang en.");
  process.exit(2);
}
process.env.CADBEREIT_LANG=language;
const port=Number(values.port);
if(!Number.isInteger(port)||port<0||port>65535||!values.root) {
  console.error("Supply --root DIR and a valid --port. See --help.");
  process.exit(2);
}
const digest=s=>createHash("sha256").update(s).digest();
const tokenName=["CADBEREIT_TOKEN","CADMIND_TOKEN","ARCHIPIPE_TOKEN"].find(key=>process.env[key]!==undefined) ?? "CADBEREIT_TOKEN";
if(!/^[a-f0-9]{64}$/i.test(process.env[tokenName]||"")){
  console.error(tokenName+" must contain 32 random bytes encoded in hexadecimal.");
  process.exit(2);
}
const expected=digest("Bearer "+process.env[tokenName]);
delete process.env.CADBEREIT_TOKEN;
delete process.env.CADMIND_TOKEN;
delete process.env.ARCHIPIPE_TOKEN;
const backend=settings(values);
const legacy=new Map(), clients=new Set();
let modern, tasks=0;
const versionKey="io.modelcontextprotocol/protocolVersion";
const modernVersion="2026-07-28", versions=[modernVersion,"2025-11-25","2025-06-18","2025-03-26","2024-11-05"];
const readJson=name=>JSON.parse(readFileSync(new URL(name,import.meta.url),"utf8"));
const tools=readJson(language==="en" ? "../schemas/tools.en.json" : "../schemas/tools.json"), openapi=readJson("./openapi.json");
function send(res,status,value,headers={}){
  if(res.destroyed || res.writableEnded)return;
  const data=value===undefined?Buffer.alloc(0):Buffer.from(JSON.stringify(value));
  res.writeHead(status,{"Content-Type":"application/json; charset=utf-8","Cache-Control":"no-store","X-Content-Type-Options":"nosniff","Content-Length":data.length,...headers});
  res.end(data);
}
function remove(client){
  client.close();
  clients.delete(client);
  for(const [id,c] of legacy)if(c===client)legacy.delete(id);
  if(client===modern)modern=undefined;
}
function expire(){
  for(const c of clients)if(c.closed||(!c.busy&&Date.now()-c.lastUsed>600000))remove(c);
}
const sweep=setInterval(expire,30000);
sweep.unref();
function fresh(){
  expire();
  if(clients.size>=5)throw problem(429,"SESSION_LIMIT");
  const c=new Client(backend);
  clients.add(c);
  return c;
}
async function body(req){
  if(!/^application\/json(\s*;\s*charset\s*=\s*"?utf-8"?)?$/i.test(req.headers["content-type"]||"") || req.headers["content-encoding"])throw problem(415,"JSON_REQUIRED");
  const max=1048576;
  if(Number(req.headers["content-length"])>max)throw problem(413,"REQUEST_TOO_LARGE");
  const chunks=[];
  let bytes=0;
  for await (const chunk of req.iterator({destroyOnReturn:false})){
    bytes+=chunk.length;
    if(bytes>max)throw problem(413,"REQUEST_TOO_LARGE");
    chunks.push(chunk);
  }
  let user;
  try{user=JSON.parse(new TextDecoder("utf-8",{fatal:true}).decode(Buffer.concat(chunks,bytes)))}
  catch{throw problem(400,"INVALID_JSON_OBJECT")}
  if(!object(user))throw problem(400,"INVALID_JSON_OBJECT");
  checkJson(user);
  return user;
}
function getSession(headers){
  const key=headers["mcp-session-id"];
  if(!key)throw problem(400,"SESSION_REQUIRED");
  const client=legacy.get(key);
  if(!client || client.closed)throw problem(404,"UNKNOWN_SESSION");
  return client;
}
async function mcp(req,res){
  const h=req.headers;
  expire();
  const version=h["mcp-protocol-version"], session=h["mcp-session-id"];
  if(version && !versions.includes(version))return send(res,400,{jsonrpc:"2.0",id:null,error:{code:-32022,message:"Unsupported protocol version",data:{supported:versions,requested:version}}});
  if(session&&!legacy.has(session))throw problem(404,"UNKNOWN_SESSION");
  if(req.method==="DELETE"){
    const client=getSession(h);
    if(client.busy)throw problem(409,"BUSY");
    remove(client);
    return send(res,204);
  }
  if(req.method!=="POST")return send(res,405,undefined,{Allow:"POST, DELETE"});
  const accepts=(h.accept||"").toLowerCase().split(",").map(x=>x.split(";")[0].trim());
  if(!accepts.includes("application/json")||!accepts.includes("text/event-stream"))throw problem(406,"ACCEPT_JSON_AND_SSE");
  const q=await body(req);
  const notify=!Object.hasOwn(q,"id");
  function rpcError(status,code,message){send(res,status,{jsonrpc:"2.0",id:typeof q.id==="string"||Number.isSafeInteger(q.id)?q.id:null,error:{code,message}})}
  if(q.jsonrpc!=="2.0"||(!notify&&!Number.isSafeInteger(q.id)&&typeof q.id!=="string")||
     typeof q.method!=="string"||("params"in q&&!object(q.params))||"error"in q||"result"in q)
    return rpcError(400,-32600,"Invalid request");
  const meta=q.params?._meta, declared=meta?.[versionKey];
  const perRequest=version===modernVersion || declared!==undefined || meta?.["io.modelcontextprotocol/clientCapabilities"]!==undefined || q.method==="server/discover";
  let client,key;
  if(perRequest){
    const name=q.method==="tools/call"||q.method==="prompts/get"?q.params?.name:q.method==="resources/read"?q.params?.uri:undefined;
    if(session || version!==modernVersion || declared!==version || h["mcp-method"]!==q.method || h["mcp-name"]!==name || Object.keys(h).some(k=>k.startsWith("mcp-param-")))
      return rpcError(400,-32020,"Header mismatch");
    if(!object(meta?.["io.modelcontextprotocol/clientCapabilities"]))return rpcError(400,-32602,"Missing capabilities");
    client=modern??=fresh();
  }else if(q.method==="initialize"){
    if(session||notify)throw problem(400,"BAD_INITIALIZATION");
    client=fresh();
    key=randomBytes(32).toString("hex");
  }else{
    client=getSession(h);
    if(version && version!==client.version)throw problem(400,"PROTOCOL_MISMATCH");
  }
  let reply;
  try {reply=await client.request(q)}
  catch(e){if(key||client.closed)remove(client);throw e}
  if(key){
    if(reply?.result?.protocolVersion && !res.destroyed){
      client.version=reply.result.protocolVersion;
      legacy.set(key,client);
    }else{remove(client);key=undefined}
  }
  if(notify)return send(res,202);
  const status=perRequest && reply.error?.code===-32601?404:reply.error?.code===-32022?400:200;
  send(res,status,reply,key?{"Mcp-Session-Id":key}:{});
}
async function handle(req,res){
  const h=req.headers;
  const host="127.0.0.1:"+server.address().port;
  if(h.host!==host || ("origin" in h && h.origin!=="http://"+host) || Object.entries(req.headersDistinct).some(([k,all])=>["authorization","host","origin","content-type"].includes(k)||k.startsWith("mcp-")?all.length!==1:false))
    return send(res,403,{error:"LOCAL_ONLY"});
  if(!timingSafeEqual(expected,digest(h.authorization||"")))return send(res,401,{error:"AUTH_REQUIRED"},{"WWW-Authenticate":'Bearer realm="CADBereit"'});
  if(req.url==="/mcp")return mcp(req,res);
  if(req.method==="GET"&&req.url==="/openapi.json")return send(res,200,{...openapi,servers:[{url:"http://"+host}]});
  if(req.method==="GET"&&req.url==="/v1/tools")return send(res,200,{tools});
  if(!["/v1/run","/v1/issue"].includes(req.url))throw problem(404,"NOT_FOUND");
  if(req.method!=="POST")return send(res,405,undefined,{Allow:"POST"});
  if(tasks>=2)throw problem(429,"LOCAL_CAPACITY");
  ++tasks;
  try {
    const data=await body(req);
    if(req.url==="/v1/run" && Object.keys(data).some(k=>k!=="calls")) throw problem(400,"INVALID_CALLS");
    const result=req.url==="/v1/run"?await runBatch(backend,data.calls):await issue(backend,data);
    send(res,result.ok?200:422,result);
  }finally{--tasks}
}
const server=createServer({maxHeaderSize:16384,headersTimeout:10000,requestTimeout:30000,keepAliveTimeout:5000},(req,res)=>{
  handle(req,res).catch(e=>{
    if(!req.complete){res.setHeader("Connection","close");req.resume()}
    send(res,e.status||500,{error:e.status?e.code:"INTERNAL_ERROR"});
  });
});
server.maxConnections=16;
server.on("error",()=>{console.error("Local HTTP server could not start. Check the port.");process.exitCode=1});
server.listen({port,host:"127.0.0.1",exclusive:true},()=>console.log("CADBereit http://127.0.0.1:"+server.address().port));
function stop(){
  server.close();
  for(const c of clients)remove(c);
  server.closeAllConnections();
}
process.once("SIGINT",stop);
process.once("SIGTERM",stop);
