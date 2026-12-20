import assert from "node:assert/strict";
import {writeFileSync} from "node:fs";
import {join} from "node:path";
import {defineBlock,explodeBlocks,sketchBlocks,translateSelection,windowSelection} from "../studio/batch.mjs";
import {readSketch,source,segment,placement,shapes} from "../studio/sketch.mjs";
import {symbol} from "../studio/symbols.mjs";

const plate=segment("rect",[[30,10],[130,60]]),hole=segment("circle",[[55,35],[65,35]]);
const groove=segment("arc",[[95,35],[95,25],[95,45]]);
const dim=segment("dimY",[[30,10],[30,60],[15,30]]);
const label=segment("note",[[80,75]],"outline","A1");
const originals=[plate,hole,dim,groove,label],before=structuredClone(originals);
const selection=[3,0,1,1];
const block=defineBlock(originals,selection,[55,35],"Планка_1");
assert.deepEqual(block.indices,[0]);
assert.equal(block.items.length,3);
assert.deepEqual(block.items[1],dim);
assert.deepEqual(block.items[0].sym.size,[100,50]);
assert.deepEqual(block.items[0].sym.parts[1],["C",[0,0],10]);
assert.deepEqual(explodeBlocks(block.items,[0]).items,[plate,hole,groove,dim,label]);
const moved=translateSelection(block.items,[1,0,2],-10,15,false);
assert.deepEqual(moved.items[0].points,[[45,50]]);
assert.deepEqual(moved.items[2].points,[[70,90]]);
assert.equal(moved.items[1].at,5);
const copied=translateSelection(block.items,[2,0,1,0],140,0,true);
assert.deepEqual(copied.indices,[3,4,5]);
assert.deepEqual(copied.items[3].points,[[195,35]]);
assert.deepEqual(copied.items[5].points,[[220,75]]);
assert.equal(copied.items[4].at,155);
const insert=placement(block.items[0].sym,[95,130],180);
const items=[...copied.items,insert];
assert.equal(sketchBlocks(items).length,1);
const result=explodeBlocks(items,[6]);
assert.deepEqual(result.indices,[6,7,8]);
assert.deepEqual(result.items[6].points,[[120,155],[20,155],[20,105],[120,105]]);
assert.deepEqual(shapes(result.items[8])[0],["A",[55,130],10,90,180]);
const ap=source(items,{title:"Сборка",scale:1,lang:"ru"});
assert.ok(ap.includes("part1_Планка_1"));
assert.equal(ap.match(/block\(/g).length,1);
assert.equal(ap.match(/place\(/g).length,3);
const restored=readSketch(ap);
assert.equal(sketchBlocks(restored.items).length,1);
assert.deepEqual(restored.items.map(i=>shapes(i)),items.map(i=>shapes(i)));
assert.throws(()=>defineBlock(originals,[0,2],[0,0],"A"),/blockTypes/);
assert.throws(()=>defineBlock([segment("line",[[0,0],[1,1]],"grid")],[0],[0,0],"A"),/blockTypes/);
assert.throws(()=>defineBlock(originals,[1],[0,0],"a=b"),/blockTag/);
assert.throws(()=>defineBlock([...block.items,hole],[3],[0,0],"планка_1"),/blockExists/);
assert.throws(()=>defineBlock(Array(129).fill(plate),Array.from({length:129},(_,i)=>i),[0,0],"A"),/blockTypes/);
assert.throws(()=>translateSelection(originals,[0,1],1e7,0,false),/badPoint/);
assert.throws(()=>translateSelection(originals,[0,6],1,1,false),/chooseShape/);
assert.throws(()=>translateSelection(originals,[0],0,0,true),/zeroShape/);
assert.throws(()=>translateSelection(Array(512).fill(hole),[1,2],0,1,true),/sketchSize/);
assert.throws(()=>explodeBlocks(Array(512).fill(insert),[2]),/sketchSize/);
assert.throws(()=>explodeBlocks([label],[0]),/unsupportedSymbol/);
assert.deepEqual(originals,before);
const tiny=translateSelection([segment("line",[[0,0],[.001,0]])],[0],1,0,false).items;
assert.ok(readSketch(source(tiny,{lang:"ru",title:"1",scale:1})));
assert.deepEqual(explodeBlocks(defineBlock(tiny,[0],[0,0],"A").items,[0]).items,tiny);
assert.throws(()=>segment("line",[[1,0],[1.000999,0]]),/zeroShape/);
for(const n of [257,480]){
  const points=Array.from({length:n},(_,i)=>[i,i%2]);
  const block=placement(symbol("P",[["V",points,false]]),[0,0]);
  const unpacked=explodeBlocks([block],[0]);
  assert.deepEqual(unpacked.items[0].points,points);
  assert.ok(readSketch(source(unpacked.items,{lang:"ru",title:"P",scale:2})));
  assert.throws(()=>defineBlock([...unpacked.items,...unpacked.items],[0,1],[0,0],"B"),/blockVertices/);
}
const draw=(index,bounds,parts,label=false)=>({entity:{index},bounds,parts,label});
const scene=[
  draw(0,[-10,-10,10,10],[{center:[0,0],r:10,start:0,span:2*Math.PI}]),
  draw(1,[-5,0,5,0],[[[-5,0],[5,0]]]),
  draw(2,[8,5,10,7],[],{angle:0,v:[9,6],local:[-1,-1,1,1]}),
  draw(2,[15,0,15,12],[[[15,0],[15,12]]]),
  draw(3,[20,-10,30,10],[{center:[20,0],r:10,start:-Math.PI/2,span:Math.PI}]),
  draw(4,[30,0,40,10],[[[30,0],[40,10]]])
];
assert.deepEqual(windowSelection(scene,[-10,10],[10,-10]),[0,1]);
assert.deepEqual(windowSelection(scene,[-6,-1],[6,1]),[1]);
assert.deepEqual(windowSelection(scene,[1,1],[-1,-1]),[1]); // inside circle
assert.deepEqual(windowSelection(scene,[10.5,10.5],[9.5,9.5]),[]); // empty corner
assert.deepEqual(windowSelection(scene,[1,11],[-1,10]),[0]); // tangent
assert.deepEqual(windowSelection(scene,[15.1,10],[14.9,8]),[2]); // a single component
assert.deepEqual(windowSelection(scene,[8,0],[15,12]),[2]);
assert.deepEqual(windowSelection(scene,[21,5],[19,-5]),[]); // not the chord
assert.deepEqual(windowSelection(scene,[31,2],[29,-2]),[3,4]);
assert.deepEqual(windowSelection(scene,[30,3],[29,2]),[3]);
assert.deepEqual(windowSelection(scene,[40,0],[38,3]),[]);
assert.deepEqual(windowSelection(scene,[32,4],[31,2]),[4]);
assert.deepEqual(windowSelection(scene,[0,0],[0,0]),[]);
const rotated=[draw(0,[-24.61,-24.61,24.61,24.61],[],{angle:Math.PI/4,v:[0,0],local:[-32.8,-2,32.8,2]})];
assert.deepEqual(windowSelection(rotated,[-20,20],[-21,21]),[]);
assert.deepEqual(windowSelection(rotated,[21,20],[20,21]),[0]);
if(process.argv[2])writeFileSync(join(process.argv[2],"assembly.ap"),ap,{flag:"wx"});
console.log("Window, crossing, batch edits, custom blocks, rotated geometry, Cyrillic IDs and AP round trip OK");
