// Optional: node tests/studio_core.mjs BIN ABSOLUTE_ACCORECONSOLE_EXE.
// Uses only new CADBereit outputs and never connects to a visible document.
import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {once} from "node:events";
import {fileURLToPath} from "node:url";
import {mkdtemp,rm,readdir} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join,resolve} from "node:path";
import {template,setTitle} from "../studio/templates.mjs";
import {planEdits,checkEdits} from "../studio/autocad.mjs";
import {source,segment} from "../studio/sketch.mjs";

const exe=resolve(process.argv[2]),core=resolve(process.argv[3]);
const folder=await mkdtemp(join(tmpdir(),"cadbereit-native-test-"));
const server=fileURLToPath(new URL("../studio/server.mjs",import.meta.url));
const proc=spawn(process.execPath,[server,"--exe",exe,"--core",core],{
  cwd:folder,windowsHide:true,env:{...process.env,TMP:folder,TEMP:folder},stdio:["ignore","pipe","inherit"]
});
try{
  const [message]=await once(proc.stdout,"data",{signal:AbortSignal.timeout(10000)});
  const url=new URL(message.toString().match(/http:\S+/)[0]);
  const post=async(path,file,other,status=200)=>{
    const h=Buffer.alloc(4);h.writeUInt32LE(file.length);
    const r=await fetch(url.origin+"/api/"+path,{method:"POST",
      headers:{Origin:url.origin,"X-CADBereit":"studio","Content-Type":"application/octet-stream"},
      body:Buffer.concat([h,file,Buffer.from(other)]),signal:AbortSignal.timeout(240000)});
    const result=Buffer.from(await r.arrayBuffer());
    assert.equal(r.status,status,result.subarray(0,200).toString());return result;
  };
  assert.deepEqual(await (await fetch(url.origin+"/api/capabilities")).json(),{core:true});
  const read=async file=>JSON.parse(await post("scene",file,""));
  for(const name of ["sketch","album"]){
    const code=name==="album"?setTitle(template("album","ru"),"code","TEST-17"):
      source([
        segment("rect",[[0,0],[220,130]]),
        segment("circle",[[36,65],[56,65]]),
        segment("line",[[-5,65],[225,65]],"grid"),
        segment("note",[[110,113]],"outline",'A "2" (12,6)'),
        segment("dimX",[[0,0],[220,0],[100,-18]]),
        segment("dimY",[[220,0],[220,130],[237,20]])
      ],{lang:"ru",scale:1,title:"Панель"});
    const input=await post("build",Buffer.from(code),"dwg"),before=await read(input);
    const stamps=before.entities.filter(e=>e.block?.includes("STAMP"));
    const ops=stamps.map(e=>({op:"set_attribute",handle:e.handle,tag:"CODE",
      old:e.attributes.find(a=>a.tag==="CODE").text,value:"OV-19"}));
    assert.equal(ops.length,name==="sketch"?1:2);
    if(name==="sketch"){
      const top=k=>before.entities.find(e=>e.layout==="Model"&&e.type===k);
      const c=top("CIRCLE"),text=top("TEXT"),line=top("LINE"),poly=top("LWPOLYLINE");
      const vertices=poly.shape[1].map(p=>p.slice(0,2)),next=structuredClone(vertices);
      next[1][0]+=15;
      ops.push({op:"set_radius",handle:c.handle,old:c.radius,value:24.5},
        {op:"move",handle:c.handle,old:c.point,delta:[10.5,0]},
        {op:"set_line",handle:line.handle,old:[line.point,line.end],value:[[-5,67.25],[235,67.25]]},
        {op:"set_layer",handle:line.handle,old:line.layer,value:c.layer},
        {op:"set_polyline",handle:poly.handle,old:vertices,value:next,closed:poly.shape[2]},
        {op:"set_text_height",handle:text.handle,old:text.shape[2],value:4.5},
        {op:"set_text",handle:text.handle,old:text.text,value:'Панель "Б" (3)'});
    }
    if(name==="album"){
      ops.push({op:"line",layer:"0",start:[30,-125],end:[130,-125]},
        {op:"dimension",layer:"0",start:[30,-125],end:[130,-125],axis:"x",at:[80,-140]});
    }
    const request={source_sha256:before.sha256,operations:ops,trusted:true};
    const reject=async q=>JSON.parse(await post("native",input,JSON.stringify(q),422)).error;
    assert.equal(await reject({...request,trusted:false}),"CORE_PATCH");
    assert.equal(await reject({...request,source_sha256:"0".repeat(64)}),"CORE_STALE");
    assert.equal(await reject({...request,operations:[{...ops[0],value:"x\ny"}]}),"CORE_PATCH");
    assert.equal(await reject({...request,operations:[{...ops[0],old:"stale"}]}),"CORE_STALE");
    assert.equal(await reject({...request,operations:[{...ops[0],op:"delete"}]}),"CORE_PATCH");
    assert.equal(await reject({...request,operations:[{...ops[0],handle:"ABC)"}]}),"CORE_PATCH");
    const result=await post("native",input,JSON.stringify(request));
    const after=await read(result);
    assert.notEqual(after.sha256,before.sha256);
    const {expected,created}=planEdits(before,ops);
    const oldIds=new Set(before.entities.map(e=>e.handle));
    const ids=after.entities.filter(e=>!oldIds.has(e.handle)).map(e=>e.handle);
    assert.equal(ids.length,created.length);
    checkEdits(before,after,expected,created,ids);
    for(const mutate of [
      bad=>bad.entities[0].layer="Other",
      bad=>bad.layers[0].off=!bad.layers[0].off,
      bad=>bad.layers[0].locked=!bad.layers[0].locked,
      bad=>bad.papers[0].width++,
      bad=>bad.groups.push({name:"NEW",handle:"FF00",members:["2"]}),
      bad=>bad.blocks.push({name:"*D345",items:[]}),
      bad=>bad.blocks.find(b=>b.name.startsWith("*D")).items.pop()
    ]){
      const bad=structuredClone(after);
      mutate(bad);
      assert.throws(()=>checkEdits(before,bad,expected,created,ids),/CORE_VERIFY/);
    }
    assert.deepEqual(await read(input),before);
    for(const s of stamps){
      const updated=after.entities.find(e=>e.handle===s.handle);
      assert.equal(updated.attributes.find(a=>a.tag==="CODE").text,"OV-19");
    }
    console.log(name+":",ops.length,"edits, model + title blocks, reopened DWG, AUDIT, guards, original and identity OK");
  }
  assert.equal((await readdir(folder)).filter(f=>f.startsWith("cadbereit-studio-")).length,0);
}finally{
  if(proc.exitCode===null){const end=once(proc,"exit");proc.kill();await end;}
  await rm(folder,{recursive:true,force:true,maxRetries:3});
}
