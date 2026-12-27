// Read-only indices over one scene. No AutoCAD or writes required.
import {flatten} from "./dwg-flatten.mjs";
import {building,roomPage,openingPage} from "./dwg-building.mjs";
import {networks} from "./dwg-networks.mjs";
import {sheets} from "./dwg-sheets.mjs";
const key=s=>String(s??"").toLowerCase();
const short=s=>s?.slice(0,200);
function find(flat,q){
  const offset=q.offset||0,items=[];
  const filters=["layout","handle","layer"].filter(k=>q[k]).map(k=>[k,key(q[k])]);
  const needle=key(q.query);
  let total=0;
  for(const e of flat){
    if(filters.some(([k,v])=>key(e[k])!==v))continue;
    const values=[e.text,e.block,e.layer,e.type,...e.ancestors,...(e.labels||[]).map(t=>t[4])];
    if(needle&&!values.some(v=>key(v).includes(needle)))continue;
    if(total++<offset||items.length>=25)continue;
    const {handle,root,parent,point,end,radius,rotation_deg,scale,type}=e;
    items.push({handle,root,parent,point,end,radius,rotation_deg,scale,type,
      layer:short(e.layer),layout:short(e.layout),block:short(e.block),text:short(e.text),
      labels:e.labels?.slice(0,5).map(t=>short(t[4])),within:e.ancestors.slice(-3).map(short)});
  }
  return {total,items,next:total>offset+items.length?offset+items.length:null};
}
export function insights(doc,measurement,section="summary",filter={}){
  const {flat,coverage}=flatten(doc);
  const result={section,entities:doc.entities.length,visible_entries:flat.length,coverage,insunits:doc.insunits,
    nested_labels:flat.filter(e=>e.depth&&e.shape?.[0]==="T").length,
    requires_review:true,nested_handles_read_only:true};
  if(section==="find")return {...result,...find(flat,filter)};
  if(section==="openings")return {...result,...openingPage(doc,flat,filter.offset||0)};
  if(section==="rooms")return {...result,...roomPage(doc,flat,filter.offset||0)};
  if(section==="building")return {...result,building:building(doc,flat)};
  if(section==="networks")return {...result,networks:networks(doc,flat)};
  if(section==="sheets")return {...result,sheets:sheets(doc,flat,measurement)};
  const b=building(doc,flat),n=networks(doc,flat),s=sheets(doc,flat,measurement);
  if(section==="all")return {...result,building:b,networks:n,sheets:s};
  return {...result,building:{scope:b.scope,components:Object.fromEntries(Object.entries(b.components).map(([k,v])=>[k,v.count])),
      openings:{doors:b.openings.doors.count,windows:b.openings.windows.count,passages:b.openings.passages.count},room_links:b.room_links,conflicting_doors:b.conflicting_doors,
      floor_markers:b.floor_markers.count,room_marks:b.room_marks.count,room_outlines:b.room_outlines.count,area_summary:b.area_summary,
      marks_without_outline:b.marks_without_outline,truncated:b.truncated},
    networks:{scope:n.scope,findings:n.findings,graphs:n.graphs.length,mark_count:n.mark_count,truncated:n.truncated},
    sheets:measurement?s:{layout_count:s.layout_count,truncated:s.truncated,pages:s.pages.map(
      ({name,format,issue_count,frame,stamp})=>({name,format,issue_count,frame:!!frame,stamp:!!stamp}))}};
}
export async function understandCopy({file,request,readScene,verified}){
  const doc=await readScene("input.dwg");
  if(doc.source_sha256!==request.source_sha256)throw Object.assign(Error(),{problem:"CORE_STALE"});
  verified({...insights(doc,undefined,request.section,request),sha256:doc.source_sha256});
  return file;
}
