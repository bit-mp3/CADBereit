// Write-only, bounded ZIP for a completed local "issue". No archive reader,
// glob, uploaded path, executable or user-provided ZIP entry name is used.
import {createHash} from "node:crypto";
import {crc32,deflateRaw} from "node:zlib";
import {promisify} from "node:util";
import {lstat,readFile,readdir} from "node:fs/promises";
import {join} from "node:path";
import {csv} from "./reports.mjs";
const compress=promisify(deflateRaw);
const hash=data=>createHash("sha256").update(data).digest("hex");
const maxSize=64*1024*1024;
const literal=["model.ap","model.aproj","model.dxf","sheets.pdf","report.json"];
function requireSet(ok){
  if(!ok)throw Object.assign(Error("Incomplete or oversized drawing set."),{problem:"ISSUE_SET"});
}
const serial=n=>String(n+1).padStart(2,"0");

// Single-volume ZIP32. Keep all filenames fixed or sequential ASCII.
// Local and central headers contain sizes and CRCs, no data descriptor.
async function zip(files){
  const blocks=[],directory=[];
  let offset=0,bytes=0;
  const now=new Date(),date=(Math.min(127,Math.max(0,now.getFullYear()-1980))<<9)|((now.getMonth()+1)<<5)|now.getDate();
  const time=(now.getHours()<<11)|(now.getMinutes()<<5)|(now.getSeconds()>>1);
  for(const [name,data] of files){
    const key=Buffer.from(name,"ascii");
    const compressed=data.length>1024&&!name.endsWith(".png")?await compress(data,{level:5}):data;
    const deflated=compressed.length<data.length,body=deflated?compressed:data;
    const local=Buffer.alloc(30),index=Buffer.alloc(46);
    local.writeUInt32LE(0x04034b50,0);
    local.writeUInt16LE(20,4);
    local.writeUInt16LE(deflated?8:0,8);
    local.writeUInt16LE(time,10);local.writeUInt16LE(date,12);
    local.writeUInt32LE(crc32(data),14);
    local.writeUInt32LE(body.length,18);local.writeUInt32LE(data.length,22);
    local.writeUInt16LE(key.length,26);
    index.writeUInt32LE(0x02014b50,0);
    index.writeUInt16LE(20,4);
    local.copy(index,6,4,30);
    index.writeUInt32LE(offset,42);
    blocks.push(local,key,body);directory.push(index,key);
    offset+=local.length+key.length+body.length;
    bytes+=index.length+key.length;
  }
  const end=Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50,0);
  end.writeUInt16LE(files.size,8);end.writeUInt16LE(files.size,10);
  end.writeUInt32LE(bytes,12);end.writeUInt32LE(offset,16);
  return Buffer.concat([...blocks,...directory,end]);
}

export async function collectIssue(folder,report){
  const files=new Map(),outputs=report.files;
  const sheets=report.summary?.sheets;
  requireSet(Array.isArray(sheets)&&sheets.length<=16&&Array.isArray(outputs)&&outputs.length<=24);
  const pages=sheets.length?sheets:["preview"];
  const directory=await readdir(folder,{withFileTypes:true});
  const names=new Set(directory.map(d=>d.name));
  const dwg=names.has("model.dwg");
  const required=[...literal,...(dwg?["model.dwg"]:[]),...(names.has("requirements.md")?["requirements.md"]:[])];
  const images=pages.map((key,i)=>({sheet:sheets[i]??null,source:key+".png",file:"sheets/"+serial(i)+".png"}));
  requireSet([...required,...images.map(p=>p.source)].every(name=>names.has(name))&&
    required.length+images.length===directory.length&&directory.length===outputs.length);
  requireSet(directory.every(d=>d.isFile()&&!d.isSymbolicLink()&&!/[\x00-\x1f/\\:]/.test(d.name)));
  let sum=0;
  function add(name,body){
    sum+=body.length;
    requireSet(!files.has(name)&&body.length>0&&sum<=maxSize);
    files.set(name,body);
  }
  async function load(name,as=name){
    const row=outputs.find(f=>f.path.replaceAll("\\","/")==="issue/"+name);
    requireSet(row?.status==="ok"&&Number.isSafeInteger(row.bytes)&&row.bytes>0&&sum+row.bytes<=maxSize);
    const file=join(folder,name),st=await lstat(file);
    requireSet(st.isFile()&&!st.isSymbolicLink()&&st.size===row.bytes);
    const body=await readFile(file);
    requireSet(body.length===row.bytes);add(as,body);
  }
  for(const name of required)await load(name);
  for(const p of images)await load(p.source,p.file);
  const model=JSON.parse(files.get("report.json").toString("utf8"));
  requireSet(JSON.stringify(model.summary?.sheets)===JSON.stringify(sheets));
  const tables=[];
  for(const [id,table] of Object.entries(model.schedules||{})){
    requireSet(tables.length<32&&Array.isArray(table.columns)&&Array.isArray(table.rows));
    const file="tables/"+serial(tables.length)+".csv";
    add(file,Buffer.from(await csv([table.columns,...table.rows]).arrayBuffer()));
    tables.push({id,file,units:table.units});
  }
  const warnings=model.warnings?.length??0;
  const info={format:"CADBereit.issue.1",revision:model.rev,project:"model.aproj",drawing:dwg?"model.dwg":"model.dxf",
    sheets:images.map(({sheet,file})=>({sheet,file})),tables,warnings,summary:model.summary};
  add("manifest.json",Buffer.from(JSON.stringify(info,null,2)+"\n"));
  add("SHA256SUMS",Buffer.from(Array.from(files,([k,v])=>hash(v)+"  "+k+"\n").join("")));
  return {bytes:await zip(files),dwg,warnings};
}
