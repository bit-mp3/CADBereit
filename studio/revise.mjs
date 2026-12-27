// Private stdio bridge for the native CLI. Inputs are bytes and a typed
// edit request, never a project path, external script or command string.
import {execFile} from "node:child_process";
import {promisify} from "node:util";
import {mkdtemp,rm,writeFile,realpath} from "node:fs/promises";
import {join,dirname,basename} from "node:path";
import {tmpdir} from "node:os";
import {fileURLToPath} from "node:url";
import {locateCore,nativeCopy,reviewCopy} from "./autocad.mjs";
import {proofCopy} from "./dwg-proof.mjs";
import {understandCopy} from "./dwg-understand.mjs";

const MiB=1024*1024;
async function revise(){
  const bin=join(dirname(fileURLToPath(import.meta.url)),"..","bin","windows-x64");
  const exe=await realpath(join(bin,"cadbereit.exe"));
  if(process.argv.length!==3||await realpath(process.argv[2])!==exe||basename(exe).toLowerCase()!=="cadbereit.exe")throw Error();
  const parts=[];
  let size=0;
  for await(const part of process.stdin){
    size+=part.length;
    if(size>9*MiB+4)throw Error();
    parts.push(part);
  }
  const bytes=Buffer.concat(parts),length=bytes.readUInt32LE(0);
  if(length<6||length>8*MiB||size-length-4>MiB)throw Error();
  const file=bytes.subarray(4,length+4),request=JSON.parse(bytes.subarray(length+4).toString("utf8"));
  const core=request.mode==="understand"?null:await locateCore().catch(()=>{throw Object.assign(Error(),{problem:"CORE_DISABLED"});});
  const temp=await mkdtemp(join(tmpdir(),"cadbereit-revise-"));
  let report;
  async function invoke(file,request,temp,preserve=false){
    await writeFile(join(temp,"input.dwg"),file,{flag:"wx",mode:0o600});
    const readScene=async name=>{
      const {stdout}=await promisify(execFile)(exe,["scene",name,"--dwg"],{
        cwd:temp,shell:false,windowsHide:true,encoding:"utf8",timeout:55000,maxBuffer:48*MiB
      });
      return JSON.parse(stdout);
    };
    const operation=request.mode==="understand"?understandCopy:request.mode==="proof"?proofCopy:request.mode?reviewCopy:nativeCopy;
    return operation({core,temp,file,request,readScene,preserve,verified:r=>{report=r;}});
  }
  try{
    let data;
    if(request.mode==="repair"){
      data=await invoke(file,{...request,mode:"repair_database",free_layers:[]},temp,true);
      const db=report;
      if(request.free_layers.length){
        const second=await mkdtemp(join(temp,"notes-"));
        data=await invoke(data,{...request,mode:"fix_labels",source_sha256:db.sha256},second);
      }
      report={...report,mode:"repair",audit_before:db.audit_before??db.audit_errors,
        audit_objects:db.audit_objects,viewport_corrections:db.viewport_corrections||[],
        database_changed:db.sha256!==request.source_sha256,labels_changed:db.sha256!==report.sha256,
        predicted_before:db.predicted_before??db.predicted_realignment,
        regenerated_dimensions:db.regenerated_dimensions||0,
        restored_baselines:db.restored_baselines||0,restored_by_layout:db.restored_by_layout||{},
        realigned_text:db.realigned_text||0,unexplained_changes:db.unexplained_changes||report.unexplained_changes||0,
        verified_reopen:!!(db.verified_reopen||report.verified_reopen),applied:report.applied||[]};
    }else data=await invoke(file,request,temp);
    const meta=Buffer.from(JSON.stringify(report));
    if(meta.length>MiB)throw Error();
    const prefix=Buffer.alloc(4);prefix.writeUInt32LE(meta.length);
    return Buffer.concat([prefix,meta,data]);
  }finally{await rm(temp,{recursive:true,force:true,maxRetries:3});}
}
try{process.stdout.write(await revise());}
catch(error){
  process.stderr.write(/^CORE_[A-Z]+$/.test(error.problem)?error.problem:"CORE_RUN");
  process.exitCode=1;
}
