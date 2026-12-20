import assert from "node:assert/strict";
import {number,coordinate,segment,moved,source,readSketch,autoScale,shapes} from "../studio/sketch.mjs";
import {setTitle} from "../studio/templates.mjs";
import {writeFileSync} from "node:fs";
import {join} from "node:path";
assert.equal(number(" (5 + 2) * 2 - 44 / 11 "),10);
assert.deepEqual(coordinate("@15*2,-20",[3,2]),[33,-18]);
assert.deepEqual(coordinate("22,5; 15,0"),[22.5,15]);
assert.deepEqual(coordinate("@30<90",[1,2]),[1,32]);
assert.deepEqual(coordinate("10<180"),[-10,0]);
for(const raw of ["@1,2","1.2e8,1","1/0,1","(2,2","a=b,2","0,eval()","0,100000000","@","12!!,1","1,"]){
  assert.throws(()=>coordinate(raw));
}
assert.throws(()=>segment("line",[[0,0],[0,0]]));
assert.throws(()=>segment("rect",[[0,0],[0,40]]));
assert.throws(()=>segment("rect",[[0,0],[.0001,20]]));
assert.throws(()=>segment("polygon",[[0,0],[10,8],[.0001,0]]));
assert.throws(()=>segment("polyline",[[0,0],[10,8],[10,8.0001]]));
const huge=[segment("line",[[0,0],[1000000,0]])];
assert.equal(autoScale(huge),null);
assert.throws(()=>source(huge,{scale:2000,title:"Huge"}),/sketchScaleLimit/);
assert.throws(()=>segment("arc",[[0,0],[0,1],[0,2]]));
assert.throws(()=>segment("note",[[5,5]],"outline","x\ny"));
const items=[
  segment("rect",[[0,0],[220,130]]),
  segment("circle",[[36,65],[56,65]]),
  segment("circle",[[36,65],[48,65]],"grid"),
  segment("arc",[[144,65],[144,37],[144,93]]),
  segment("polyline",[[144,93],[105,93],[105,37],[144,37]]),
  segment("line",[[-5,65],[225,65]],"grid"),
  segment("dimX",[[0,0],[220,0],[100,-18]]),
  segment("dimY",[[220,0],[220,130],[237,20]]),
  segment("note",[[110,113]],"outline",'A "2" (12,6)')
];
assert.equal(autoScale(items),1);
for(const n of [48,49,102,512]){
  const many=Array.from({length:n},(_,i)=>moved(items[i%items.length],i*2,0));
  const program=source(many,{title:"Repeated parts",scale:5,lang:"en"});
  assert.equal(program.includes("items=["),n>48);
  const again=readSketch(program);
  assert.deepEqual(again?.items,many);
  assert.equal(source(again.items,again.settings),program);
}
assert.equal(autoScale([segment("line",[[0,0],[1800,0]])]),10);
assert.equal(moved(items[6],12,14).at,-4);
assert.deepEqual(shapes(items[3]),[["A",[144,65],28,270,180]]);
for(const lang of ["ru","en"]){
  const settings={title:lang==="ru"?"Панель":"Panel",scale:autoScale(items),lang};
  const text=source(items,settings),parsed=readSketch(text);
  assert.deepEqual(parsed?.items,items);
  assert.equal(source(parsed.items,parsed.settings),text);
  assert.equal(readSketch(text.replace("65","H/2")),null);
  assert.equal(readSketch(text+"\n# edited"),null);
  assert.equal(readSketch(text.replace('units("mm")','units("inch")')),null);
  const fields=setTitle(text,"object","O-17");
  assert.equal(readSketch(fields).settings.album.includes("O-17"),true);
  if(process.argv[2])writeFileSync(join(process.argv[2],"sketch-"+lang+".ap"),fields,{flag:"wx"});
}
console.log("Sketch coordinates, polar, limits, transforms, dimensions, script round trip and manual edits OK");
