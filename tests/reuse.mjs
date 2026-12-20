import assert from "node:assert/strict";
import {copyGeometry} from "../studio/reuse.mjs";
import {readSketch,source,autoScale,shapes,label} from "../studio/sketch.mjs";
import {rotate,polar} from "../studio/construction.mjs";

const row=(type,shape,extra={})=>({type,shape,layout:"Model",layer:"A",...extra});
const rows=[
  row("LINE",["L",[1,0],[4.5,2]]),row("CIRCLE",["C",[0,0],.25]),row("ARC",["A",[0,1],.75,350,40]),
  row("LWPOLYLINE",["V",[[0,0,1],[2,0,0],[3,0,-1],[5,0,0]],false]),
  row("LWPOLYLINE",["V",[[0,0],[2,0],[2,2],[0,2]],true]),
  row("INSERT",["I","bolt",[0,0],1,1,45]),row("INSERT",["I","bolt",[3,0],2,2,45]),
  row("INSERT",["I","bolt",[0,0],1,1,0],{attributes:[{tag:"ID",text:"X"}]}),
  row("DIMENSION",["I","*D1",[0,0],1,1,0]),row("TEXT",["T",[1,2],2,0,"text"]),
  row("LINE",["L",[1,2],[1,2]]),row("LINE",["L",[2,0],[3,0]],{layout:"Page"}),
  row("LEADER",["V",[[1,2],[3,4]],false]),row("HATCH",null)
];
const doc={insunits:1,layers:[{name:"A",line_type:"CENTER"}],entities:rows,
  blocks:[{name:"Bolt",base:[1,1],items:[row("CIRCLE",["C",[1,1],.25])]}]};
const before=JSON.stringify(doc),copy=copyGeometry(doc,rows);
assert.equal(JSON.stringify(doc),before);
assert.equal(copy.accepted,6);
assert.equal(copy.items.length,8);
assert.equal(copy.split,1);
assert.equal(copy.skipped.get("INSERT"),2);
assert.equal([...copy.skipped.values()].reduce((a,b)=>a+b),rows.length-copy.accepted);
assert.deepEqual(copy.items[0].points,[[25.4,0],[114.3,50.8]]);
assert.equal(copy.items[0].layer,"grid");
assert.equal(copy.items[1].r,6.35);
assert.equal(copy.items[2].end,30);
assert.deepEqual(shapes(copy.items[3])[0],["A",[25.4,0],25.4,180,180]);
assert.deepEqual(shapes(copy.items[5])[0],["A",[101.6,0],25.4,0,180]);
assert.equal(copy.items[6].type,"polygon");
assert.deepEqual(shapes(copy.items[7])[0],["C",[0,0],6.35]);
const code=source(copy.items,{title:"Sample",scale:autoScale(copy.items),lang:"en"});
assert.deepEqual(readSketch(code).items.map(p=>shapes(p)),copy.items.map(p=>shapes(p)));
assert.throws(()=>copyGeometry(doc,rows,0),/symbolUnits/);
assert.throws(()=>copyGeometry(doc,Array(513).fill(rows[0])),/reuseLimit/);
const imported=copyGeometry(doc,[
  row("DIMENSION",null,{linear_dimension:{axis:"x",a:[0,1],b:[2,1],base:[0,3]}}),
  row("DIMENSION",null,{linear_dimension:{axis:"y",a:[0,1],b:[2,2],base:[-1,3]}}),
  row("TEXT",["T",[1,0],.1,90,"Вал",1,1],{text_width:.25}),
  row("TEXT",["T",[0,0],.2,0,"Ø12",0,0],{text_width:.4}),
  row("TEXT",["T",[1,1],.2,180,"L",2,3],{text_width:.2}),
  row("TEXT",["T",[0,0],.2,0,"%<abc>%",1,1],{text_width:.4}),
  row("TEXT",["T",[0,0],.2,0,"NO",1,1]),
  row("TEXT",["T",[0,0],.2,0,"FIT",5,0],{text_width:.2}),
  row("DIMENSION",["I","*D", [0,0],1,1,0],{text:"100"}),
]);
assert.equal(imported.accepted,5);
assert.equal(imported.skipped.get("TEXT"),3);
assert.equal(imported.skipped.get("DIMENSION"),1);
const [dx,dy,caption,base,right]=imported.items;
assert.deepEqual(dx,{type:"dimX",points:[[0,25.4],[50.8,25.4]],at:76.2});
assert.deepEqual(dy,{type:"dimY",points:[[0,25.4],[50.8,50.8]],at:-25.4});
assert.deepEqual(caption,label([24.13,0],"Вал",2.54,90));
assert.deepEqual(shapes(base),[["T",[5.08,2.54],5.08,0,"Ø12",1,2]]);
assert.deepEqual(right,label([27.94,27.94],"L",5.08,180));
assert.deepEqual(rotate(caption,[0,0],-90),label([0,-24.13],"Вал",2.54));
assert.deepEqual(polar(caption,[0,0],2,180,true),[label([-24.13,0],"Вал",2.54,270)]);
assert.throws(()=>label([0,0],"A",1),/badLabelSize/);
assert.throws(()=>label([0,0],"A",21),/badLabelSize/);
const printed=source(imported.items,{title:"Annotations",scale:1,lang:"en"});
assert.deepEqual(readSketch(printed).items,imported.items);
console.log("New sketch from geometry, units, arcs, native inserts, annotations and omission counts OK");
