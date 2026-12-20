// No external drawings, DOM or AutoCAD installation required.
import assert from "node:assert/strict";
import {edits,applyChange,dbxOperation,translation,points,vertexChange,validPoints,canResizeText} from "../studio/edits.mjs";
import {planEdits,checkEdits} from "../studio/autocad.mjs";
import {addition,dimensionLabel} from "../studio/additions.mjs";
import {gripAt,gripAction} from "../studio/handles.mjs";
const line={handle:"A1",type:"LINE",layer:"A",layout:"Model",shape:["L",[0,0],[5,0]],point:[0,0],end:[5,0],
  line_z:[5,6],move_anchor:[0,0],length_xy:5};
const poly={handle:"A2",type:"LWPOLYLINE",layer:"A",layout:"Model",move_anchor:[2,3],shape:["V",[[2,3,1],[8,3,0]],true],
  vertex_widths:[[4,5],[0,0]],elevation:10};
const label={handle:"A3",type:"TEXT",layer:"A",layout:"Model",move_anchor:[1,3],shape:["T",[1,3],2,0,"Text",0,0],point:[1,3],text:"Text"};
const circle={handle:"A4",type:"CIRCLE",layer:"A",layout:"Model",move_anchor:[1,0],shape:["C",[1,0],8],point:[1,0],radius:8};
const scene={entities:[line,poly,label,circle],layers:[{name:"A"},{name:"B"},{name:"Frozen",off:true},{name:"Lock",locked:true}],
  groups:[],papers:[],blocks:[],layouts:["Model"],insunits:4,review:{total:0}};
const before=structuredClone(scene);
const history=[];
function push(...items){
  items.forEach(item=>{assert.ok(item);applyChange(item,true);});
  history.push({items});
}
push(translation(line,[5,6]),translation(poly,[5,6]));
assert.deepEqual(edits(history).map(x=>x.op),["move","move"]);
push(vertexChange(line,1,[10,18]),vertexChange(poly,1,[15,9]));
assert.equal(line.length_xy,13);
assert.equal(poly.shape[1][0][2],1);
assert.ok(Math.abs(poly.area_xy-8*Math.PI)<1e-10);
assert.ok(Math.abs(poly.length_xy-(4*Math.PI+8))<1e-10);
push(translation(line,[-5,-6]),{e:line,field:"layer",value:"A",next:"B"},{e:label,field:"height",value:2,next:5});
assert.equal(translation(line,[1e10,0]),null);
assert.equal(vertexChange(line,0,line.end),null);
assert.equal(vertexChange(poly,0,[15,9]),null);
assert.equal(validPoints([[0,1],[1,1],[0,1]],true),false);
assert.equal(canResizeText({...label,shape:["T",[0,0],3,0,"x",3,0]}),false);
const view={screen:([x,y])=>[x*10,y*10]};
const grip=gripAt(view,circle,[90,3],8);
assert.ok(grip.radius);
push(gripAction({...grip,target:[11,0]}));
push(gripAction({...gripAt(view,circle,[10,0],8),target:[5,4]}));
const ops=edits(history);
assert.deepEqual(ops[0],{op:"set_line",handle:"A1",old:[[0,0],[5,0]],value:[[0,0],[5,12]]});
assert.deepEqual(dbxOperation(ops[0],line),{op:"set_line",handle:"A1",start:[0,0,5],end:[5,12,6]});
assert.deepEqual(dbxOperation(ops[1],poly).points,points(poly));
assert.deepEqual(dbxOperation(ops[2],line),{op:"set_layer",handle:"A1",layer:"B"});
assert.deepEqual(dbxOperation(ops[3],label),{op:"set_text_height",handle:"A3",height:5});
const {expected,commands}=planEdits(before,ops);
assert.ok(commands.every(s=>s.length<250&&/^[\x20-\x7e]*$/.test(s)));
checkEdits(before,scene,expected);
for(const mutate of [s=>s.entities[1].vertex_widths[0][0]++,s=>s.entities[0].line_z[1]++,
  s=>s.entities[1].shape[1][0][2]=0,s=>s.entities[1].elevation++,
  s=>s.entities[1].shape[2]=false,s=>s.entities[2].shape[2]++]){
  rejectDrift(mutate);
}
function rejectDrift(mutate){
  const bad=structuredClone(scene);mutate(bad);assert.throws(()=>checkEdits(before,bad,expected),/CORE_VERIFY/);
}
const [l,p,a,h]=ops;
for(const bad of [
  [{...l,old:[[0,0],[6,0]]}],[{...l,value:[[1,0],[1,0]]}],[{...l,value:[[0,0],[0,"4"]]}],
  [l,{op:"move",handle:"a1",old:[0,0],delta:[1,0]}],[{...p,closed:false}],[{...p,value:[[0,0],[6,0],[5,4]]}],
  [{...p,value:[[0,1],[0,1]]}],[{...p,bulge:0}],[{...h,old:8}],[{...h,value:0}],
  [{...a,value:"Frozen"}],[{...a,value:"Lock"}],[{...a,value:"Missing"}],[{...a,value:"a|b"}],[{...a,old:"stale"}]
])assert.throws(()=>planEdits(before,bad),/CORE_PATCH|CORE_STALE/);
for(const {items} of history.toReversed())for(const item of items.toReversed())applyChange(item,false);
assert.deepEqual(points(line),points(before.entities[0]));
assert.deepEqual(points(poly),points(before.entities[1]));
assert.deepEqual(circle,before.entities[3]);
assert.equal(line.layer,"A");assert.equal(label.shape[2],2);
const reverse=[];
for(const dx of [7,-7,4,-4]){
  const item=translation(line,[dx,0]);applyChange(item,true);reverse.push(item);
}
assert.deepEqual(edits(reverse),[]);
const format={precision:2,decimal:",",trim:true,suppress_leading:false};
assert.equal(dimensionLabel(12.3456,format),"12,35");
assert.equal(dimensionLabel(.125,format),"0,13");
assert.equal(dimensionLabel(.5,{...format,suppress_leading:true}),",5");
assert.equal(dimensionLabel(12,{...format,trim:false}),"12,00");
const op={op:"dimension",axis:"x",layer:"A",start:[0,0],end:[12.3456,0],at:[0,-10]};
const dim=addition({...before,additions:{dimension_format:format}},op);
assert.equal(dim.previewBlock.items.at(-1).shape[4],"12,35");
const out=structuredClone(before),newBlock=structuredClone(dim.previewBlock);
newBlock.name="*D1";out.blocks.push(newBlock);
out.entities.push({...structuredClone(dim),handle:"B1",shape:["I","*D1",[0,0],1,1,0]});
const validate=()=>checkEdits(before,out,new Map(),[dim],["B1"],2);
validate();
for(const bad of ["999","12,36","12,30","12,35 m","12,35.0","", "12,35\n999"]){
  newBlock.items.at(-1).shape[4]=bad;
  assert.throws(validate,/CORE_VERIFY/);
}
newBlock.items=newBlock.items.slice(-1);
newBlock.items[0].shape[4]="12,35";
assert.throws(validate,/CORE_VERIFY/);
console.log("XY edits, grouping, exact undo, arc length/area, Z, width, grips, script guards and DBX mapping OK");
