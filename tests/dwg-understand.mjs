import assert from "node:assert/strict";
import {selectLayouts} from "../studio/dwg-proof.mjs";
import {insights,understandCopy} from "../studio/dwg-understand.mjs";
import {restoreBaselines,checkReviewEdits} from "../studio/autocad.mjs";
const text={type:"TEXT",layer:"0",shape:["T",[3,4],2,0,"Шкаф 15"]};
const doc={insunits:4,layouts:["Model","Лист 1"],papers:[
  {name:"Лист 1",units:4,handle:"7a",width:297,height:420}
],layers:[],blocks:[{name:"Office",base:[1,1],items:[text]}],
entities:Array.from({length:28},(_,i)=>({handle:"A"+i,type:"INSERT",layer:"Этаж",layout:"Model",shape:["I","Office",[i,0],1,1,0]}))};
const result=insights(doc,undefined,"find",{query:"шКАФ",layout:"model",layer:"этаж"});
assert.equal(result.total,28);
assert.equal(result.items.length,25);
assert.equal(result.next,25);
assert.deepEqual(result.items[0].point,[2,3]);
assert.equal(result.items[0].parent,"A0");
const last=insights(doc,undefined,"find",{query:"шкаф",offset:result.next});
assert.equal(last.next,null);
assert.equal(last.items.length,3);
assert.equal(insights(doc,undefined,"find",{handle:"a27/0",query:"office"}).total,1);
assert.equal(insights(doc,undefined,"find",{layer:"0"}).total,0);
assert.equal(insights(doc).nested_labels,28);
assert.equal(insights(doc,undefined,"all").sheets.pages[0].format,"A3");
await assert.rejects(understandCopy({readScene:async()=>doc,request:{source_sha256:"invalid"}}),{problem:"CORE_STALE"});
assert.deepEqual(selectLayouts(doc,null),[{id:"7A",name:"Лист 1",mm:[297,420],landscape:false,format:"A3"}]);
for(const names of [[],["Model"],["Лист 1","Лист 1"],["unknown"]])
  assert.throws(()=>selectLayouts(doc,names),{problem:"CORE_PAPER"});
for(const bad of [{width:360},{handle:'7a")'},{units:1}]){
  assert.throws(()=>selectLayouts({...doc,papers:[{...doc.papers[0],...bad}]}),{problem:"CORE_PAPER"});
}
console.log("PASS nested search, paging, source hash, eligible metric sheets");
const anchor={type:"TEXT",text:"AA",layout:"Лист",handle:"AA",point:[4,3],move_anchor:[4,3],
  shape:["T",[8,4],2,0,"AA",1,2]};
const input={entities:[anchor]},changes=new Map();
const box=[4,3,0,0,8,2,0,1];
const probe={boxes:new Map([["AA",box]]),alignments:new Map([["AA",[5,2]]])};
const reopened={boxes:new Map([["AA",[5,2,...box.slice(2)]]])};
const adjustment=restoreBaselines(input,probe,reopened,changes);
assert.deepEqual(adjustment.byLayout,{"Лист":1});
assert.deepEqual(changes.get("AA").shape[1],[7,5]);
assert.deepEqual(anchor.shape[1],[8,4]);
assert.deepEqual(adjustment.lines,['(cbmove "AA" -1.0 1.0)']);
for(const bad of [[6,2,0,0,8,2,0,1],[5,2,0,0,7,2,0,1],[5,2,0,0,8,2,0,0]]){
  const measured={boxes:new Map([["AA",bad]])};
  assert.throws(()=>restoreBaselines(input,probe,measured,new Map()),{problem:"CORE_VERIFY"});
}
console.log("PASS confirmed justified TEXT recalculation, protected and unexpected changes");
const line=(a,b)=>({type:"LINE",layer:"0",shape:["L",a,b]});
const items=[line([0,5],[10,5]),line([-1,4],[1,6]),line([9,4],[11,6]),
  {layer:"0",type:"TEXT",shape:["T",[5,7],2,0,"10",1,2]},
  line([0,1],[0,6]),line([10,1],[10,6])];
const d={handle:"F",type:"DIMENSION",layer:"D",role:"dimension",sources:["wall"],measurement:10,
  linear_dimension:{axis:"x",a:[0,0],b:[10,0],base:[10,5]},shape:["I","*D1",[0,0],1,1,0]};
const src={name:"*D1",items,base:[0,0]};
const native={name:"*D2",base:[0,0],items:[4,5,0,2,1,3].map(i=>({...items[i],
  type:i===3?"MTEXT":"LINE",layer:"D",aci:0})).concat([[0,0],[10,0],[10,5]].map(p=>
    ({type:"POINT",layer:"Defpoints",aci:0,shape:["P",p]})))};
const before={layouts:["Model"],layers:[{name:"D"}],papers:[],groups:[],entities:[d],blocks:[src],review:{total:0}};
const after={...before,blocks:[{...src,name:"*D0"},native],layers:[...before.layers,{name:"Defpoints",plot:false}],
  entities:[{...d,shape:["I","*D2",[0,0],1,1,0]}]};
assert.equal(checkReviewEdits(before,after,new Map(),true),1);
assert.equal(checkReviewEdits(before,{...after,blocks:[native]},new Map(),true,1),1);
assert.throws(()=>checkReviewEdits(before,{...after,blocks:[native]},new Map(),true),{problem:"CORE_VERIFY"});
assert.throws(()=>checkReviewEdits(before,after,new Map(),false),{problem:"CORE_VERIFY"});
for(const change of [
  x=>x.entities[0].measurement++,
  x=>x.blocks[1].items[5].shape[4]="20",
  x=>x.blocks[1].items[4].shape[1][0]++,
  x=>x.blocks[1].items[6].shape[1][1]++,
  x=>x.blocks[0].items[3].shape[2]++,
  x=>x.layers[1].plot=true
]){
  const alt=structuredClone(after);change(alt);
  assert.throws(()=>checkReviewEdits(before,alt,new Map(),true),{problem:"CORE_VERIFY"});
}
console.log("PASS retained dimension definitions, regenerated display and unsafe changes");
