import assert from "node:assert/strict";
import {readFileSync,writeFileSync} from "node:fs";
import {join} from "node:path";
import {builtins,extractSymbols,placed} from "../studio/symbols.mjs";
import {source,readSketch,autoScale,placement,availableSymbols} from "../studio/sketch.mjs";
const names=builtins(JSON.parse(readFileSync(new URL("../assets/shared.json",import.meta.url))));
assert.equal(names.length,13);
names.forEach(item=>availableSymbols.set(item.name,item));
const active={insunits:5,blocks:[
  {name:"Small",base:[1,1],items:[{shape:["L",[0,1],[2,1]]},{shape:["C",[1,1],2]}]},
  {name:"Fixture",base:[50,5],items:[{shape:["I","Small",[51,5],2,2,90]},{shape:["A",[50,5],4,350,20]}]},
  {name:"Circle",base:[0,0],items:[{shape:["I","Circle",[0,0],1,1,0]}]},
  {name:"Unknown",base:[0,0],items:[{shape:null}]},
  {name:"Distorted",base:[0,0],items:[{shape:["I","Small",[0,0],2,3,0]}]},
  {name:"Thick",base:[0,0],items:[{shape:["V",[[0,0,1],[3,0,0]],false]}]}
]};
assert.throws(()=>extractSymbols(active,0),/symbolUnits/);
const {symbols,omitted}=extractSymbols(active);
assert.equal(omitted.length,4);
assert.equal(symbols.length,2);
assert.deepEqual(symbols[1].parts,[["L",[10,-20],[10,20]],["C",[10,0],40],["A",[0,0],40,350,20]]);
assert.deepEqual(placed(symbols[1],[10,10],90)[0],["L",[30,20],[-10,20]]);
const parts=[placement(names[0],[0,0]),placement(symbols[1],[400,0],90),placement(symbols[1],[600,0],180)];
const settings={lang:"ru",title:"Условные обозначения",scale:autoScale(parts)};
const program=source(parts,settings);
assert.equal(program.split(' = block("custom"').length,2);
const result=readSketch(program);
assert.deepEqual(result?.items,parts);
assert.equal(source(result.items,result.settings),program);
assert.equal(readSketch(program.replace('catalog("','catalog("!')),null);
for(const [name,n] of [["12345678901234567890123456789_x",4],["Long",257],["Limit",480]]){
  const points=Array.from({length:n},(_,i)=>[i,i%2]);
  const block={name,base:[0,0],items:[{shape:["V",points,false]}]};
  const item=extractSymbols({blocks:[block],insunits:4}).symbols[0];
  const text=source([placement(item,[0,0])],{...settings,scale:2});
  const reopened=readSketch(text);
  assert.ok(reopened,"Failed to restore block "+name);
  assert.equal(source(reopened.items,reopened.settings),text);
}
if(process.argv[2])writeFileSync(join(process.argv[2],"symbols.ap"),program,{flag:"wx"});
console.log("13 catalog definitions, flattened imports, base, scale, rotation, unsupported blocks and AP round trip OK");
