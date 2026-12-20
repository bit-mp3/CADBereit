import assert from "node:assert/strict";
import {addition,creation} from "../studio/additions.mjs";
import {canRepeat,makePattern} from "../studio/pattern.mjs";
import {applyChange} from "../studio/edits.mjs";
import {planEdits} from "../studio/autocad.mjs";

const doc={additions:{model:true},layers:[{name:"A"},{name:"B"}],entities:[],blocks:[
  {name:"Fan",base:[2,3],insertable:true,items:[{shape:["L",[0,0],[4,2]]}]}
]};
const make=(op,params)=>addition(doc,{op,layer:"A",...params});
const circle=make("circle",{center:[10,0],radius:2});
const line=make("line",{start:[8,2],end:[12,2]});
const ref=make("insert",{block:"Fan",at:[10,0],degrees:315,factor:1.75});
const arc=make("arc",{center:[1,2],radius:3,start_degrees:330,end_degrees:24});
const poly=make("polyline",{points:[[0,0],[2,0],[2,4],[0,4]],closed:true});
const all=[line,ref,circle,arc,poly];
const baseline=structuredClone(all);
const row={mode:"row",n:3,dx:50,dy:-5};
const grid={mode:"rectArray",cols:3,rows:4,dx:-25,dy:8};
const polar={mode:"polarArray",n:4,center:[0,0],sweep:360,turn:true};
assert.ok(canRepeat(doc,all));
for(const bad of [{elevation:10},{line_z:[0,1]},{constant_width:1},{vertex_widths:[[0,1]]},{mirror_x:true},{thickness:2},
  {hidden:true},{layer:"missing"},{layout:"Paper"},{type:"HATCH"},{move_anchor:null}]){
  assert.ok(!canRepeat(doc,[circle,{...line,...bad}]));
}
assert.ok(!canRepeat(doc,[{...ref,scale:[1,1,2]}]));
assert.ok(!canRepeat(doc,[{...ref,attributes:[{tag:"ID",text:"A"}]}]));
const curved=structuredClone(poly);curved.shape[1][1][2]=.23;
assert.ok(!canRepeat(doc,[curved]));
const copies=makePattern(doc,all,row);
assert.equal(copies.length,15);
assert.deepEqual(copies[1].point,[60,-5]);
assert.deepEqual(copies.at(-1).shape[1][1],[152,-15,0]);
assert.deepEqual(creation(copies[1]),{op:"insert",layer:"A",at:[60,-5],block:"Fan",factor:1.75,degrees:315});
const rect=makePattern(doc,[line,circle],grid);
assert.equal(rect.length,22);
assert.deepEqual(rect.at(-1).point,[-40,24]);
const rotated=makePattern(doc,[circle,line,arc,ref],polar,[10,0]);
assert.equal(rotated.length,12);
assert.deepEqual(rotated[0].point,[0,10]);
assert.deepEqual(rotated[1].point,[-2,8]);
assert.deepEqual(rotated[2].shape,["A",[-2,1],3,60,54]);
assert.equal(rotated[3].rotation_deg,45);
assert.deepEqual(rotated[8].point,[0,-10]);
const keep=makePattern(doc,[circle,line,ref],{...polar,sweep:-180,turn:false,n:3},[10,0]);
assert.deepEqual(keep[1].point,[-2,-8]);
assert.deepEqual(keep[4].point,[-12,2]);
assert.equal(keep[5].rotation_deg,315);
assert.deepEqual(all,baseline);
assert.deepEqual(planEdits(doc,rotated.map(creation)).created,rotated);
for(const opts of [{...row,n:0},{...row,n:1.2},{...row,dx:0,dy:0},{...polar,n:1},{...polar,sweep:-361},
  {...grid,rows:0},{...grid,cols:1.5},{...grid,dx:0},{...grid,rows:1,cols:1}]){
  assert.throws(()=>makePattern(doc,[circle],opts,[0,0]),/repeatInvalid/);
}
assert.throws(()=>makePattern(doc,[circle],{...row,n:257}),/repeatLimits/);
assert.throws(()=>makePattern(doc,[circle],{...row,n:256},null,[creation(line)]),/repeatLimits/);
assert.throws(()=>makePattern(doc,[circle],{...polar,center:[10,0]},[10,0]),/arrayOverlap/);
assert.throws(()=>makePattern(doc,[line],{...polar,center:[10,2]},[10,2]),/arrayOverlap/);
assert.throws(()=>makePattern(doc,[poly],{...polar,center:[1,2]},[1,2]),/arrayOverlap/);
const steps=copies.map(e=>({e,field:"create",doc}));
for(const step of steps)applyChange(step,true);
assert.equal(doc.entities.length,copies.length);
for(const step of steps.toReversed())applyChange(step,false);
assert.deepEqual(doc.entities,[]);
console.log("Vector, rectangular and polar arrays, grouped rotation, block identity, undo, limits and duplicate checks OK");
