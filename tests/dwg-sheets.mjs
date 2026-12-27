import assert from "node:assert/strict";
import {sheets} from "../studio/dwg-sheets.mjs";
import {flatten} from "../studio/dwg-flatten.mjs";

const page="Sheet A";
const text=(handle,x,y,t,layout=page)=>({handle,shape:["T",[x,y],2,0,t,0,0],layer:"Text",layout,type:"TEXT"});
const poly=(handle,x,y,u,v)=>({handle,shape:["V",[[x,y],[u,y],[u,v],[x,v]],true],layout:page,type:"LWPOLYLINE",layer:"Border"});
const frame=poly("1",20,5,415,292);
const stamp=poly("2",230,5,415,60);
const fields=[text("3",368,31,"Стадия"),text("4",385,31,"Лист"),text("5",401,31,"Листов"),
  text("6",368,23,"Р"),text("7",385,23,"3"),text("8",401,23,"2")];
const vp={type:"VIEWPORT",layer:"OffPlot",handle:"9",layout:page,
  shape:["W",[200,150],90,60,[5000,5000],.01,[10,20],0,[]]};
const model=text("A",5010,5020,"A","Model");
const paper=text("B",200,150,"B");
const insert={type:"INSERT",handle:"C",layout:"Model",layer:"Parent",shape:["I","Note",[5010,5020],1,1,0]};
const block={name:"Note",base:[0,0],items:[{...text(null,0,0,"child"),shape:["T",[0,0],200,0,"child",0,0]}]};
const drawing={layouts:["Model",page],papers:[{name:page,width:420,height:297,units:4}],insunits:4,
  layers:[{name:"Text",handle:"DD"},{name:"Border"},{name:"OffPlot",plot:false},{name:"Parent",handle:"FE"}],
  blocks:[block]};
const boxes=new Map([["A",[5010,5020,0,0,200,200,0,1]],["B",[200,150,0,0,5,3,0,1]]]);
function scan(entities,measurement,changes={}){
  const d={...drawing,entities,...changes};
  return sheets(d,flatten(d).flat,measurement).pages[0];
}
const checked=scan([frame,stamp,...fields]);
assert.equal(checked.format,"A3");
assert.deepEqual(checked.frame.margins_mm,[20,5,5,5]);
assert.equal(scan([poly("TRIM",0,0,420,297),frame]).frame.handle,"1");
assert.equal(scan([frame,paper],{boxes:new Map()}).free_candidates.length,0);
assert.equal(checked.stamp.fields.NUMBER.value,3);
assert.equal(checked.stamp.fields.TOTAL.value,2);
assert.ok(checked.stamp.empty.includes("TITLE"));
assert.ok(checked.issues.some(f=>f.kind==="sheet_number_exceeds_total"));
assert.ok(checked.free_candidates.length);
assert.equal(scan([frame,stamp]).stamp,null);
assert.equal(scan([frame,{...insert,layout:page,block:"TitleBlock",shape:["I","STAMP",[200,0],1,1,0],
  attributes:[{tag:"NUMBER",text:""},{tag:"TITLE",text:"Plan"}]}]).stamp.empty[0],"NUMBER");
const sides=frame.shape[1].map((p,i,all)=>({type:"LINE",layer:"Border",handle:"L"+i,layout:page,
  shape:["L",p,all[(i+1)%4]]}));
assert.deepEqual(scan(sides).frame.window,[20,5,415,292]);
assert.equal(scan(sides.slice(1)).frame,null);
const outside=scan([frame,text("D",418,30,"Crossing"),text("E",15,30,"A")]);
assert.equal(outside.issues[0].kind,"outside_paper");
assert.equal(outside.issues[1].kind,"outside_frame");
const cross=scan([vp,paper,model],{boxes});
assert.equal(cross.viewports[0].scale_denominator,100);
assert.equal(cross.viewports[0].projected_labels,1);
assert.deepEqual(cross.issues,[{kind:"viewport_text_overlap",viewport:"9",model:"A",paper:"B",
  window:[200,150,202,152],approximate:false}]);
assert.equal(scan([vp,paper,insert],{boxes}).issues[0].model,"C/0");
const freeze=n=>({...vp,shape:[...vp.shape.slice(0,8),[n]]});
assert.equal(scan([freeze("dd"),paper,model],{boxes}).viewports[0].projected_labels,0);
assert.equal(scan([freeze("FE"),paper,insert],{boxes}).viewports[0].projected_labels,0);
const turned={...vp,shape:["W",[200,150],90,60,[-5000,5000],.01,[10,20],90,[]]};
assert.equal(scan([turned,paper,model],{boxes}).issue_count,0);
const clipped={...vp,shape:["W",[200,150],90,60,[600,5000],.01,[10,20],0,[]]};
assert.equal(scan([clipped,model],{boxes}).issues[0].kind,"viewport_clips_text");
assert.equal(scan([vp],null,{insunits:0}).viewports[0].scale_denominator,null);
assert.equal(scan([vp],null,{insunits:6}).viewports[0].scale_denominator,100000);
assert.equal(scan([vp],null,{papers:[]}).issues[0].kind,"paper_size_unknown");
assert.equal(scan([{...vp,shape:null}]).unsupported_viewports,1);
const stress=sheets({...drawing,layouts:Array.from({length:500},(_,i)=>"AA"+i)},[],{boxes});
assert.ok(stress.truncated&&Buffer.byteLength(JSON.stringify(stress))<30000);
console.log("PASS sheet formats, borders, stamps, clipping, viewport geometry, nested frozen layers and limits");
