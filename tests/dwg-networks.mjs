import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {networks} from "../studio/dwg-networks.mjs";
import {flatten} from "../studio/dwg-flatten.mjs";

const item=(type,handle,layer,shape)=>({type,handle,layer,shape,layout:"Model"});
const line=(handle,a,b,layer="_К1")=>item("LINE",handle,layer,["L",a,b]);
const insert=(handle,layer,name,at)=>item("INSERT",handle,layer,["I",name,at,1,1,0]);
const inspect=(flat,options={})=>networks({insunits:4,...options},flat);

const trunk=line("1",[0,0],[100,0]);
assert.equal(inspect([trunk,line("2",[50,0],[50,100])]).graphs[0].components_xy,1);
assert.equal(inspect([trunk,line("2",[50,-100],[50,100])]).graphs[0].components_xy,2);
const gap=[trunk,line("2",[102,0],[170,0])];
assert.deepEqual(inspect(gap).examples,[{kind:"possible_gap",system:"sewer",handles:["1","2"],at:[100,0],other:[102,0],gap_mm:2}]);
assert.equal(inspect(gap,{insunits:0}).examples.length,0);
assert.equal(inspect(gap,{insunits:1}).examples.length,0);
assert.equal(inspect([trunk,line("2",[102,0],[170,0],"_К2")]).graphs.length,2);
assert.equal(inspect([trunk,line("2",[102,0],[170,0],"_В1")]).examples.length,0);
assert.equal(inspect([trunk,line("2",[100,0],[0,0])]).findings.coincident_segment,1);
assert.equal(inspect([line("2",[50,0],[50,0])]).findings.zero_length,1);
assert.equal(inspect([{...trunk,layout:"Sheet"}, {...trunk,line_z:[0,1]}, {...trunk,hidden:true}]).graphs.length,0);
assert.equal(inspect([trunk],{layers:[{name:"_К1",off:true}]}).graphs.length,0);
assert.equal(inspect([item("LWPOLYLINE","8","_К1",["V",[[0,0,1],[1,1,0]],false])]).omitted_curves_or_nonplanar,1);

const block=insert("6","СО_Коллекторы","К1 - 1 контур",[0,0]);
const radiator=insert("7","СО_Приборы","Радиатор",[200,0]);
const supply=line("8",[0,0],[200,0],"СО_Подача");
const ret=line("9",[200,20],[0,20],"СО_Обратка");
const heating=inspect([block,{...line("6/1",[0,0],[0,30],"СО_Обратка"),parent:"6"},radiator,
  {...line("7/1",[200,0],[200,30],"СО_Подача"),parent:"7"},supply,ret],
  {groups:[{members:["8","9"],name:"loop"}]});
assert.equal(heating.heating_pairs.same_terminal_hints,1);
assert.equal(heating.graphs.length,2);
assert.deepEqual(heating.heating_pairs.manifolds,[{handle:"6",paired:1,marked:1}]);
assert.ok(heating.graphs.every(g=>g.entities===1&&g.unmatched_ends===0));

const named=inspect([insert("A","К1","Стояк",[300,0]),insert("B","ХВС","Счётчик",[0,0]),
  item("TEXT","C","Аннотации",["T",[20,20],2,0,"Ст. В1-1"]),
  {...insert("D","0","A$1",[0,0]),attributes:[{text:"Vent shaft"}]},
  line("E",[0,0],[5,5],"ВЕ_Выноски"),{...trunk,parentLayers:["Схема"]}]);
assert.deepEqual(named.equipment.map(e=>e.kind),["riser","meter","shaft"]);
assert.equal(named.marks[0].kind,"riser_note");
assert.equal(named.graphs.length,0);
assert.equal(inspect(Array.from({length:34},(_,i)=>({...trunk,layer:"К"+i}))).truncated,true);

// Optional local scenes test format and consistency only, not project rules.
for(const file of process.argv.slice(2)){
  const doc=JSON.parse(readFileSync(file)),{flat}=flatten(doc),result=networks(doc,flat);
  assert.ok(Buffer.byteLength(JSON.stringify(result))<30000);
  for(const g of result.graphs){
    if(g.incomplete)continue;
    assert.ok(g.components_via_symbol_hints<=g.components_xy&&g.components_xy<=g.straight_segments);
    assert.ok(g.projected_length>=0&&g.unmatched_ends<=2*g.straight_segments);
  }
  assert.ok(result.heating_pairs.same_terminal_hints<=result.heating_pairs.groups);
  assert.ok(result.examples.every(issue=>issue.at.every(Number.isFinite)));
}
console.log("PASS model network recognition, connectivity, scoped gaps, symbols, grouped circuits and bounds");
