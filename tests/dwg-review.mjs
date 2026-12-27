import assert from "node:assert/strict";
import {analyze,readProbe,fontUsage,compareText,probe} from "../studio/dwg-review.mjs";
const text=(handle,text,layout="Model")=>({type:"TEXT",handle,text,layout,shape:["T"],layer:"Notes",move_anchor:[0,0]});
const a=text("A","FIRST"),b=text("B","SECOND");
const box=[0,0,0,0,10,2,0,1];
const base={entities:[a,b],layers:[{name:"Notes"}],layouts:["Model"],blocks:[],groups:[]};
function check(changes={},boxes=[["A",box],["B",box]],audit=0){
  return analyze({...base,...changes},{boxes:new Map(boxes),total:boxes.length,audit,fonts:[]},["Notes"]).report;
}
const one=check({entities:[a]},[["A",box]]);
assert.equal(one.status,"awaiting_visual_check");
assert.equal(one.releasable,false);
assert.deepEqual(one.blocking_reasons,[]);
assert.deepEqual(one.next_checks,["compare_plots"]);
const blank={...b,text:"",shape:["T",[3,3],2,0,""]};
const diagnosed=check({entities:[a,blank],review:{total:1,counts:{empty_text:1}}},[["A",box]],2);
assert.equal(diagnosed.issue_count,0);
assert.equal(diagnosed.status,"needs_review");
assert.equal(diagnosed.releasable,false);
assert.equal(diagnosed.next_checks[0],"repair_database_on_copy");
assert.deepEqual(diagnosed.blocking_reasons,["database_audit","incomplete_text_coverage","geometry_findings"]);
assert.deepEqual(diagnosed.unmeasured_by_reason,{empty_text:1});
assert.deepEqual(diagnosed.unmeasured_examples,[{handle:"B",layout:"Model",reason:"empty_text"}]);
assert.equal(diagnosed.operations.length,0);
assert.equal(check({entities:[a,{...b,handle:"A"}]}).text_coverage_complete,false);
assert.deepEqual(check().blocking_reasons,["drawing_conflicts"]);
assert.equal(check().text_pairs,1);
assert.deepEqual(check().operations[0].delta,[0,2.6]);
assert.equal(check({entities:[a,{...b,layout:"Paper"}]}).text_pairs,0);
assert.equal(check({entities:[a,{...b,text:a.text}]}).operations.length,0);
assert.equal(check({groups:[{members:["A","B"]}]}).operations.length,0);
assert.equal(check({layers:[{name:"Notes",locked:true}]}).operations.length,0);
assert.equal(check({},undefined,1).operations.length,0);
assert.equal(check({entities:[a,{...b,type:"MTEXT"}]}).issues[0].kind,"mtext_envelope");
assert.equal(check({entities:[a,{...b,type:"MTEXT"}]}).operations.length,0);
const third=text("C","THIRD");
assert.equal(check({entities:[a,b,third]},[["A",box],["B",box],["C",[0,2.6,...box.slice(2)]]]).operations[0].delta[1],-2.6);
const line={type:"LINE",layer:"Notes",handle:"D",layout:"Model",shape:["L",[-1,1],[11,1]]};
const blocked=check({entities:[a,b,line,{...line,handle:"E",shape:["L",[11,1],[-1,1]]}]});
assert.equal(blocked.operations.length,0);
assert.equal(blocked.line_through_text,4);
assert.equal(blocked.coincident_lines,1);

// A single long, free stroke through an unbound model note. Repeat the
// measurement without a whitelist, just as reviewCopy does after reopening.
const stroke={...line,layer:"Drawing",shape:["L",[-10,1],[20,1]]};
function crossed({note=a,bar=stroke,extra=[],layers=[{name:"Notes"},{name:"Drawing"}],
    groups=[],free=["Notes"],bounds=box,more=[],probe={}}={}){
  return analyze({...base,entities:[note,bar,...extra],layers,groups},{
    boxes:new Map([["A",bounds],...more]),total:1+more.length,audit:0,fonts:[],...probe
  },free);
}
const first=crossed();
assert.equal(first.report.text_pairs,0);
assert.equal(first.report.line_through_text,1);
assert.deepEqual(first.report.operations,[{op:"move",handle:"A",old:[0,0],delta:[0,2.6]}]);
assert.deepEqual([...first.keys],["A/D"]);
assert.deepEqual(crossed({free:[]}).keys,first.keys);
const reopen=crossed({free:[],bounds:[0,2.6,...box.slice(2)]});
assert.equal(reopen.keys.size,0);
assert.equal(reopen.report.line_through_text,0);
const top={...stroke,handle:"E",shape:["L",[-3,4],[12,4]]};
const bottom={...top,handle:"F",shape:["L",[-3,-2],[12,-2]]};
assert.deepEqual(crossed({extra:[top]}).report.operations[0].delta,[0,-2.6]);
assert.deepEqual(crossed({bar:{...stroke,shape:["L",[20,1.5],[-10,1.5]]}}).report.operations[0].delta,[0,-2.6]);
for(const opts of [
  {free:[]},{free:["Drawing"]},{groups:[{members:["A"]}]},{groups:[{members:["D"]}]},
  {layers:[{name:"Notes",locked:true},{name:"Drawing"}]},
  {note:{...a,layer:"A-DIMS"},layers:[{name:"A-DIMS"},{name:"Drawing"}],free:["A-DIMS"]},
  {bar:{...stroke,layer:"Выноски"},layers:[{name:"Notes"},{name:"Выноски"}]},
  {note:{...a,layer:"X|Notes"},layers:[{name:"X|Notes"},{name:"Drawing"}],free:["X|Notes"]},
  {note:{...a,layout:"Paper"},bar:{...stroke,layout:"Paper"}},
  {note:{...a,text:"%<Field>%"}},{note:{...a,move_anchor:null}},
  {bar:{...stroke,shape:["L",[-10,1],[9,1]]}},{bar:{...stroke,shape:["L",[-10,1],[10.2,1]]}},
  {bar:{...stroke,shape:["L",[5,10],[5,-10]]}},{bar:{...stroke,shape:["L",[-10,0],[20,2]]}},
  {extra:[{...stroke,handle:"E"}]},{extra:[top,bottom]},
  {extra:[{...stroke,handle:"E",shape:["L",[-10,1],[-20,20]]}]},
  {extra:[{...stroke,handle:"F",shape:["L",[20,-2],[20,5]]}]},
  {extra:[{type:"MLEADER",handle:"F",layout:"Model",layer:"Drawing"}]},
  {extra:[b],more:[["B",[12,0,0,0,4,2,0,1]]]},
  {extra:[{...b,type:"MTEXT"}],more:[["B",box]]},
  {extra:[b],more:[["B",[1,0,...box.slice(2)]]]},
  {bounds:[...box.slice(0,7),0]},{bounds:[...box.slice(0,6),.02,1]},
  {probe:{audit:1}},{probe:{total:2}},{probe:{alignments:new Map([["A",[0,3]]])}},
  {probe:{fonts:["Unknown font issue"]}}
]){
  const {report}=crossed(opts);
  assert.ok(report.line_through_text,JSON.stringify(opts));
  assert.deepEqual(report.operations,[],JSON.stringify(opts));
}
assert.equal(crossed({note:{...a,type:"MTEXT"}}).report.operations.length,0);
assert.equal(crossed({bar:{...stroke,line_z:[0,5]}}).report.line_through_text,0);
const rotated=[0,0,0,0,10,1,Math.PI/4,1];
assert.equal(check({},[["A",rotated],["B",[0,3,...rotated.slice(2)]]]).text_pairs,0);
assert.equal(check({entities:[a,b,third]}).text_coverage_complete,false);
assert.throws(()=>readProbe(["CB:COUNT 1","CB:BOX 22 NaN"],"CB"));
assert.throws(()=>readProbe([],"CB"));
const samples=["CB:BOX 22 0 0 0 0 10 2 0 1","CB:COUNT 1","CB:ALIGN 22 -5 -1","CB:END"];
const original=readProbe(samples,"CB");
assert.deepEqual(original.alignments.get("22"),[-5,-1]);
assert.throws(()=>readProbe(samples.slice(0,-1),"CB"));
assert.throws(()=>readProbe([...samples,"CB:ALIGN 22 4 5"],"CB"));
assert.throws(()=>readProbe([...samples,"CB:ALIGN 22 NaN 5"],"CB"));
assert.ok(probe("CB").every(s=>!s.toLowerCase().includes("save")));
const aligned={...a,handle:"22",shape:["T",[0,0],2,0,"FIRST",1,2],text_style:"Narrow"};
const drawing={...base,entities:[aligned],blocks:[{items:[aligned]}],text_styles:[{name:"NARROW",font:"ARIALN.TTF"}]};
const usage=fontUsage(drawing,["Подстановка [simplex.shx] вместо [OpenSans-Regular]."]);
assert.equal(usage.other_substitutions,1);
assert.equal(usage.affected_top_level,0);
const risk=fontUsage(drawing,["Substituting [simplex.shx] for [ArialN]."]);
assert.equal(risk.affected_top_level,1);
assert.equal(risk.affected_block_members,1);
const compare=values=>compareText(drawing,original,{boxes:new Map([["22",values]])},new Map(),
    (x,y)=>JSON.stringify(x)===JSON.stringify(y));
assert.equal(compare([-5,-1,...box.slice(2)]).realigned_text,1);
assert.equal(compare([-5,-1,0,0,12,2,0,1]).unexplained_changes,1);
assert.equal(compare([-6,-1,...box.slice(2)]).unexplained_changes,1);
assert.equal(compare(box).changed_text_extents,0);
console.log("PASS review geometry, layouts, obstacles, missing data and native measurement parser");
