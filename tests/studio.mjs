// Public, synthetic inputs only. No desktop, CAD process or browser required.
import assert from "node:assert/strict";
import {spawn} from "node:child_process";
import {mkdtemp,readdir,rm} from "node:fs/promises";
import {createHash} from "node:crypto";
import {join,resolve} from "node:path";
import {tmpdir} from "node:os";
import {fileURLToPath} from "node:url";
import {once} from "node:events";
import {changeParameter,parameters,template,titleFields,setTitle} from "../studio/templates.mjs";
import {attributes,cell,register,summarize,groupFiles,inventoryCSV} from "../studio/reports.mjs";
import {availableSymbols,autoScale,placement,readSketch,source as sketchSource,updateProject} from "../studio/sketch.mjs";
import {builtins,extractSymbols} from "../studio/symbols.mjs";
import {copyGeometry} from "../studio/reuse.mjs";
import {newFloor,floorSource,readFloor,floorGeometry,splitRoom,addOpening} from "../studio/floor.mjs";

const dwg=process.argv.includes("--dwg");
const source=resolve(process.argv[2]);
const server=fileURLToPath(new URL("../studio/server.mjs",import.meta.url));
const root=await mkdtemp(join(tmpdir(),"studio-contract-"));
const proc=spawn(process.execPath,[server,"--exe",source,"--port","0"],{
  cwd:root,windowsHide:true,env:{...process.env,TMP:root,TEMP:root,TMPDIR:root},stdio:["ignore","pipe","inherit"]
});
try{
  const [data]=await once(proc.stdout,"data",{signal:AbortSignal.timeout(12000)});
  const url=new URL(data.toString().match(/http:\S+/)[0]);
  assert.equal(url.hostname,"127.0.0.1");
  const get=async path=>Buffer.from(await (await fetch(new URL(path,url))).arrayBuffer());
  const html=await fetch(url);
  assert.equal(html.status,200);
  assert.match(html.headers.get("content-security-policy"),/frame-ancestors 'none'/);
  assert.equal(html.headers.get("cache-control"),"no-store");
  assert.match(await html.text(),/CADBereit Studio/);
  assert.equal((await fetch(new URL("/server.mjs",url))).status,404);
  assert.equal((await fetch(new URL("/autocad.mjs",url))).status,404);
  assert.equal((await fetch(new URL("/archive.mjs",url))).status,404);
  assert.deepEqual(JSON.parse(await get("/api/capabilities")),{core:false});
  const a=await get("/demo-a"),b=await get("/demo-b");
  const request=async(path,file,extra="",status=200,overrides={})=>{
    const f=Buffer.from(file),head=Buffer.alloc(4);
    head.writeUInt32LE(f.length);
    const r=await fetch(new URL("/api/"+path,url),{
      method:"POST",headers:{"X-CADBereit":"studio","Origin":url.origin,
        "Content-Type":"application/octet-stream",...overrides},
      body:Buffer.concat([head,f,Buffer.from(extra)]),signal:AbortSignal.timeout(65000)
    });
    const data=Buffer.from(await r.arrayBuffer());
    assert.equal(r.status,status,data.subarray(0,200).toString());
    return data;
  };
  const scene=async(...args)=>JSON.parse(await request("scene",...args));
  await request("scene",a,"",403,{"Origin":"https://example.invalid"});
  await request("scene",a,"",403,{"X-CADBereit":""});
  await request("scene",a,"",403,{"Content-Type":"text/plain"});
  assert.equal(JSON.parse(await request("native","AC1032","{}",422)).error,"CORE_DISABLED");
  await request("scene","not a drawing","",422);
  await request("build","invalid","dxf",422);
  await request("build","invalid","zip",422);
  await request("build","invalid","../../test.pdf",422);
  await request("build",Buffer.alloc(262145),"dxf",422);
  const after=await scene(b,a);
  assert.equal(after.comparison.entities.added,4);
  assert.equal(after.comparison.entities.removed,2);
  assert.equal(after.comparison.entities.modified,4);
  assert.equal(after.sha256,createHash("sha256").update(b).digest("hex"));
  const doc=await scene(a);
  assert.equal(doc.review.total,0);
  const copied=copyGeometry(doc,doc.entities);
  assert.equal(copied.accepted,87);
  assert.equal(copied.items.length,113);
  assert.equal(copied.skipped.size,0);
  const dimensions=rows=>rows.filter(e=>e.type==="DIMENSION").map(e=>e.measurement).sort((a,b)=>a-b);
  const notes=rows=>rows.filter(e=>e.type==="TEXT").map(e=>e.text).sort();
  assert.deepEqual(dimensions(doc.entities),[24,88,204,260,306,364,420]);
  assert.equal(notes(doc.entities).length,4);
  const geo=sketchSource(copied.items,{lang:"ru",scale:autoScale(copied.items),title:"Деталь"});
  const restored=JSON.parse(await request("build",geo,"aproj"));
  assert.equal(readSketch(restored.source).items.length,113);
  for(const format of dwg?["dxf","dwg"]:["dxf"]){
    const saved=await scene(await request("build",geo,format));
    const model=saved.entities.filter(e=>e.layout==="Model");
    assert.equal(model.filter(e=>e.type==="INSERT").length,4);
    assert.equal(model.length,113);
    assert.deepEqual(dimensions(model),dimensions(doc.entities));
    assert.deepEqual(notes(model),notes(doc.entities));
    for(const e of model.filter(e=>e.type==="TEXT"))assert.ok(Math.abs(e.shape[2]-6.2)<1e-6);
    const roundTrip=copyGeometry(saved,model);
    assert.equal(roundTrip.accepted,113);
    assert.deepEqual(roundTrip.items.filter(i=>i.type==="symbol").map(i=>i.sym.tag),Array(4).fill("COUNTERBORE"));
    const ref=model.find(e=>e.type==="INSERT");
    for(const incompatible of [
      {...ref,sources:[]}, {...ref,role:"equipment"}, {...ref,labels:[["T"]]},
      {...ref,attributes:[...ref.attributes,{tag:"EXTRA",text:"hidden"}]}
    ])assert.equal(copyGeometry(saved,[incompatible]).accepted,0);
    assert.equal(saved.review.total,0);
  }
  const lib=builtins(JSON.parse(await get("/catalog.json")));
  assert.equal(lib.length,13);
  lib.forEach(s=>availableSymbols.set(s.name,s));
  const nested=extractSymbols(doc).symbols.find(s=>s.name==="COUNTERBORE");
  assert.ok(nested&&nested.parts.length>=4);
  const pieces=[placement(lib[0],[0,0]),placement(nested,[250,0],90),placement(nested,[350,0])];
  const symCode=sketchSource(pieces,{scale:autoScale(pieces),lang:"en",title:"Assembly"});
  const symProj=JSON.parse(await request("build",symCode,"aproj"));
  assert.equal(readSketch(symProj.source).items.length,3);
  assert.strictEqual(updateProject(symProj,symProj.source),symProj);
  const added=[...pieces,placement(lib[2],[740,0])];
  const edited=updateProject(symProj,sketchSource(added,{scale:5,lang:"en",title:"Assembly"}));
  const reloaded=JSON.parse(await request("project",JSON.stringify(edited),"aproj"));
  assert.equal(reloaded.rev,symProj.rev+1);
  assert.equal(reloaded.ids.length,symProj.ids.length+1);
  assert.deepEqual(reloaded.assets,symProj.assets);
  assert.deepEqual(reloaded.style,symProj.style);
  const removed=updateProject(reloaded,symCode);
  assert.deepEqual(JSON.parse(await request("project",JSON.stringify(removed),"aproj")).ids,symProj.ids);
  for(const format of dwg?["dxf","dwg"]:["dxf"]){
    const symbols=await scene(await request("build",symCode,format));
    const inserts=symbols.entities.filter(e=>e.type==="INSERT"&&e.layout==="Model");
    assert.equal(inserts.length,3);
    assert.ok(inserts.some(e=>e.rotation_deg===90));
    assert.equal(new Set(inserts.map(e=>e.block)).size,2);
  }
  const summaries=[summarize(doc,"A.dxf"),summarize(after,"B.dxf")];
  const rows=groupFiles(summaries,"model",false);
  assert.equal(rows.reduce((n,r)=>n+r.count,0),176);
  assert.ok(groupFiles(summaries,"model",true,"circle").every(r=>r.byFile.size===2));
  assert.equal(groupFiles([summaries[0],summarize({...doc,insunits:1},"inches.dxf")],"model",true).length,0);
  const sheet={...doc,entities:[{...doc.entities[0],layout:"Sheet"}],papers:[],paper_units:{}};
  const sheets=[{}, {sheet:1}, {sheet:4}].map((paper_units,i)=>summarize({...sheet,paper_units},"S"+i));
  assert.deepEqual(groupFiles(sheets,"sheets",false).map(v=>v.units).sort(),[0,1,4]);
  assert.match(await inventoryCSV(rows,summaries).text(),/"A.dxf";"B.dxf"/);
  assert.equal(cell(" =SUM(1,2)"),'"\' =SUM(1,2)"');
  const c=doc.entities.find(e=>e.type==="CIRCLE");
  const patch=(source,operations)=>JSON.stringify({source_sha256:source.sha256,operations});
  assert.deepEqual(c.move_anchor,c.point);
  const edit={op:"set_radius",handle:c.handle,old:c.radius,value:c.radius+1};
  const rev=await request("revise",a,patch(doc,[edit,{op:"move",handle:c.handle,old:c.move_anchor,delta:[1.5,-2]}]));
  const result=await scene(rev,a);
  assert.equal(result.comparison.total,1);
  assert.deepEqual(result.entities.find(item=>item.handle===c.handle).point,[c.point[0]+1.5,c.point[1]-2]);
  assert.equal(JSON.parse(await request("revise",rev,patch(doc,[edit]),422)).error,"SOURCE_CHANGED");
  await request("revise",rev,patch(result,[edit]),422);
  await request("revise",a,patch(doc,[{...edit,op:"erase"}]),422);
  for(const lang of ["en","ru"]){
    const data=newFloor(lang);
    const code=setTitle(setTitle(floorSource(data),"start","07"),"code","F-29");
    const first=JSON.parse(await request("build",code,"aproj"));
    assert.equal(first.style.language??"ru",lang);
    assert.deepEqual(readFloor(first.source).ids,first.ids);
    const split=splitRoom(readFloor(first.source).data,"r10","y",4000);
    const edited=addOpening(split,"r10","door");
    edited.rooms.r101.name=lang==="en"?"Archive":"Архив";
    edited.labels="room_numbers";
    const revised=updateProject(first,floorSource(edited));
    const reopened=JSON.parse(await request("project",JSON.stringify(revised),"aproj"));
    assert.deepEqual(reopened.ids,revised.ids);
    assert.deepEqual(readFloor(reopened.source).data,edited);
    assert.equal(reopened.rev,first.rev+1);
    assert.deepEqual(reopened.style,first.style);
    assert.deepEqual(reopened.assets,first.assets);
    for(const format of dwg?["dxf","dwg"]:["dxf"]){
      const bytes=await request("project",JSON.stringify(reopened),format);
      const plan=await scene(bytes);
      assert.equal(plan.review.total,0,JSON.stringify(plan.review));
      assert.equal(plan.papers.length,3);
      const notes=plan.entities.filter(e=>e.type==="TEXT").map(e=>e.text);
      for(const row of floorGeometry(edited).rooms){
        assert.ok(notes.includes(row.name));
        assert.ok(notes.includes(lang==="en"?row.area.toFixed(2):row.area.toFixed(2).replace(".",",")));
      }
      assert.ok(notes.includes(lang==="en"?"Width × height":"Ширина × высота"));
      assert.equal(plan.entities.filter(e=>e.type==="DIMENSION").length,18);
      const stamps=plan.entities.filter(e=>e.block?.includes("STAMP")).map(e=>Object.fromEntries(e.attributes.map(a=>[a.tag,a.text])));
      assert.deepEqual(stamps.map(e=>e.NUMBER).sort(),["07","08","09"]);
      assert.ok(stamps.every(e=>e.CODE==="F-29"));
    }
    assert.equal((await request("project",JSON.stringify(reopened),"pdf")).subarray(0,5).toString(),"%PDF-");
  }
  for(const name of ["plate","room","album"])for(const lang of ["en","ru"]){
    let code=template(name,lang);
    const params=parameters(code);
    assert.equal(params.length,5);
    assert.equal(changeParameter(code,params[0].index,"1\nline"),null);
    assert.match(changeParameter(code,params[0].index,"234,50"),/param W = 234\.50/);
    const label=lang==="en"?'Part "A"':'Узел "А"';
    code=setTitle(setTitle(setTitle(code,"code","TEST-17"),"object",label),"start","07");
    assert.equal(titleFields(code).find(f=>f.name==="object").value,label);
    const headers={"X-CADBereit-Lang":lang};
    const outputs=dwg?["dxf","dwg"]:["dxf"];
    for(const format of outputs){
      const bytes=await request("build",code,format,200,headers);
      const built=await scene(bytes);
      assert.equal(built.source_type,format.toUpperCase());
      if(format==="dwg")assert.equal(built.source_sha256,createHash("sha256").update(bytes).digest("hex"));
      const stamps=built.entities.filter(e=>e.block?.includes("STAMP")).map(e=>
        Object.fromEntries(e.attributes.map(a=>[a.tag,a.text])));
      assert.equal(built.review.total,0,JSON.stringify(built.review));
      assert.equal(built.papers.length,name==="album"?2:1);
      assert.ok(built.entities.some(e=>e.shape?.[0]==="W"));
      if(name!=="plate")assert.ok(built.entities.some(e=>e.shape?.[0]==="H"));
      assert.deepEqual(stamps.map(s=>s.NUMBER).sort(),name==="album"?["07","08"]:["07"]);
      for(const row of stamps){
        assert.equal(row.ROLE_1,lang==="en"?"Drawn":"Разраб.");
        assert.equal(row.CODE,"TEST-17");assert.equal(row.OBJECT,label);
      }
      if(name==="album"&&lang==="ru"){
        const fileName="Два листа."+format;
        const group=attributes(built,fileName)[0];
        assert.equal(group.rows.length,2);
        if(format==="dxf"){
          const literal=Buffer.from(bytes.toString("utf8").replaceAll("TEST-17","=A1+1"));
          const registerCSV=await register(attributes(await scene(literal),fileName)[0],false).text();
          assert.ok(registerCSV.includes("'=A1+1"));
          const again=JSON.parse(await request("register",literal,JSON.stringify({name:fileName,csv:registerCSV})));
          assert.equal(again.change_count,0);
        }
        assert.match(await register(group,true).text(),/"DRAWING";"LAYOUT";"BLOCK";"HANDLE"/);
        const csv=(await register(group,false).text()).replaceAll("TEST-17","TEST-18");
        const plan=JSON.parse(await request("register",bytes,JSON.stringify({name:fileName,csv})));
        assert.equal(plan.change_count,2);assert.equal(plan.drawing,fileName);
        assert.equal(plan.source_sha256,built.sha256);
        assert.equal(plan.proposal.operations[0].old,"TEST-17");
        await request("register",bytes,JSON.stringify({name:"../"+fileName,csv}),422);
        await request("register",bytes,JSON.stringify({name:fileName,csv:csv.replaceAll("TEST-18","%<x>%")}),422);
        if(format==="dxf"){
          const revised=await request("revise",bytes,patch(built,plan.proposal.operations));
          assert.equal((await scene(revised,bytes)).comparison.entities.modified,2);
        }
      }
    }
    const pdf=await request("build",code,"pdf",200,headers);
    assert.ok(pdf.subarray(0,5).equals(Buffer.from("%PDF-")));
    const project=await request("build",code,"aproj",200,headers);
    assert.ok(project.length>500);
    if(name==="room"){
      const snap=JSON.parse(project);
      snap.source=setTitle(snap.source,"code","TEST-18");
      snap.rev++;
      const saved=JSON.parse(await request("project",JSON.stringify(snap),"aproj",200,headers));
      assert.deepEqual(saved.assets,snap.assets);
      assert.deepEqual(saved.style,snap.style);
      assert.equal(saved.rev,snap.rev);
      assert.match(saved.source,/TEST-18/);
      await request("project",JSON.stringify({...snap,ids:[]}),"dxf",422,headers);
    }
  }
  assert.deepEqual((await readdir(root)).filter(name=>name.startsWith("cadbereit-studio-")),[]);
  console.log("Studio loopback, isolation, limits, revision, overlay, 3 templates, floor editor, 2 languages, title blocks, PDF, APROJ, DXF and cleanup OK. DWG:",dwg);
}finally{
  if(proc.exitCode===null){
    const ended=once(proc,"exit");proc.kill();await ended;
  }
  await rm(root,{recursive:true,force:true,maxRetries:3});
}
