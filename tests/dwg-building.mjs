import assert from "node:assert/strict";
import {building,roomPage,openingPage} from "../studio/dwg-building.mjs";
import {flatten} from "../studio/dwg-flatten.mjs";
const item=(handle,layer,shape,extra={})=>({layout:"Model",handle,layer,shape,...extra});
const line=(handle,p,q)=>item(handle,"Стены",["L",p,q]);
const text=(handle,layer,point,value)=>item(handle,layer,["T",point,200,0,value,1,2],{type:"TEXT"});
const insert=(handle,name,p,attributes=[])=>item(handle,"0",["I",name,p,1,1,0],{type:"INSERT",block:name,attributes});
const poly=(layer,p,closed=true)=>item("P",layer,["V",p,closed]);
const doc=(entities,insunits=4)=>({insunits,entities,layers:[],blocks:[]});
const corners=[[0,0],[4000,0],[4000,3000],[0,3000]];
const mark=text("T","Rooms",[1000,1000],"101");
const open=[line("A",corners[0],corners[1]),line("B",corners[1],corners[2]),line("C",corners[2],corners[3])];
const sides=[...open,line("D",corners[3],corners[0])];
const report=building(doc([...sides,mark]));
assert.equal(report.room_marks.count,1);
assert.equal(report.room_outlines.samples[0].number,"101");
assert.equal(report.room_outlines.samples[0].outline_m2,12);
assert.equal(report.room_outlines.samples[0].source,"wall_face");
assert.equal(building(doc([...open,mark])).room_outlines.count,0);
const b=text("U","Rooms",[3500,1000],"102");
assert.equal(building(doc([...sides,mark,b])).room_outlines.count,0);
const pair=building(doc([...sides,mark,b,line("E",[2500,0],[2500,3000])]));
assert.deepEqual(pair.room_outlines.samples.map(x=>x.outline_m2).sort(),[4.5,7.5]);
assert.equal(building(doc([...sides,text("N","Rooms",[0,0],"1")])).room_outlines.count,0);
const explicit=poly("Помещения",corners);
assert.equal(building(doc([explicit])).room_outlines.samples[0].outline_m2,12);
assert.equal(building(doc([explicit],0)).room_outlines.samples[0].outline_m2,null);
assert.equal(building(doc([poly("Rooms",[[0,0],[10,0],[10,10],[0,10]])],1)).room_outlines.samples[0].outline_m2,.065);
assert.equal(building(doc([poly("Spaces",[[0,0],[2,2],[0,3],[2,0]])])).room_outlines.count,0);
assert.equal(building(doc([poly("Rooms",corners,false)])).room_outlines.count,0);
assert.equal(building(doc([poly("Rooms",[[0,0,1],...corners.slice(1)])])).room_outlines.count,0);
assert.equal(building(doc([poly("Other",corners)])).room_outlines.count,0);
assert.equal(building(doc([poly("Walls",corners)])).room_outlines.count,0);
const floor=building(doc([
  insert("1","RMNUM",[2100,2300],[{tag:"NUMBER",text:"3201"}]),
  insert("2","GRID",[2100,2300],[{tag:"NUMBER",text:"12"}]),
  insert("3","Дверь 900",[0,0]),insert("4","Window",[30,40]),insert("5","Шахта",[0,0]),
  text("6","Notes",[100,0],"3 этаж"),text("7","Notes",[100,0],"Level 3"),
  {...mark,layout:"Paper"},{...mark,hidden:true},
]));
assert.equal(floor.room_marks.count,1);
assert.equal(floor.floor_markers.count,1);
assert.equal(floor.floor_markers.samples[0].occurrences,2);
assert.equal(floor.components.doors.count,1);
assert.equal(floor.components.windows.count,1);
assert.equal(floor.components.shafts.count,1);
assert.equal(floor.openings.doors.count,1);
assert.equal(floor.openings.windows.count,1);
const doorArc=item("DA","A-DOOR",["A",[1000,1200],800,180,90]);
const leaf=item("DL","A-DOOR",["L",[1000,400],[1000,1200]]);
const pane=(id,x,y=200)=>item(id,"A-WIND",["L",[x,y],[x,y+1350]]);
const glazing=[pane("W1",1700),pane("W2",1780),item("W3","A-WIND",["L",[1740,1550],[1740,200]]),
  item("W4","A-WIND",["L",[1700,800],[1780,800]])];
const plan=building(doc([leaf,doorArc,...glazing,pane("N1",1700,1800),pane("N2",1780,1800)]));
assert.equal(plan.components.doors.count,2);
assert.equal(plan.openings.doors.count,1);
assert.deepEqual(plan.openings.doors.samples[0].handles,["DA","DL"]);
assert.equal(plan.components.windows.count,6);
assert.equal(plan.openings.windows.count,2);
assert.deepEqual(plan.openings.windows.samples[0].at,[1740,875]);
assert.equal(building(doc([doorArc])).openings.doors.count,0);
assert.equal(building(doc([doorArc,item("D","A-DOOR",["L",[1000,1200],[1000,2000]])])).openings.doors.count,0);
assert.equal(building(doc([doorArc,{...leaf,parent:"G"}])).openings.doors.count,0);
assert.equal(building(doc([pane("P",0),pane("Q",0),pane("R",1000)])).openings.windows.count,0);
assert.equal(building(doc([pane("P",0),pane("Q",80,100)])).openings.windows.count,0);
const rotated=doc([item("B","0",["I","Unit",[2000,3000],-1,1,37],{type:"INSERT",block:"Unit"})]);
rotated.blocks=[{name:"Unit",base:[0,0],items:[doorArc,leaf,...glazing]}];
const rotatedPlan=building(rotated,flatten(rotated).flat);
assert.equal(rotatedPlan.openings.windows.count,1);
assert.equal(rotatedPlan.openings.doors.count,1);
const windowInsert=doc([{...insert("WI","Window",[0,0]),layer:"A-WIND"}]);
windowInsert.blocks=[{name:"Window",base:[0,0],items:glazing}];
assert.equal(building(windowInsert,flatten(windowInsert).flat).openings.windows.count,1);
const triplet=[text("A","A-ACCENT",[700,1500],"08"),text("B","A-TEXT",[700,1100],"Приёмная"),
  text("C","A-TEXT",[700,600],"13,51 м²")];
const room=building(doc(triplet));
assert.equal(room.room_marks.count,1);
assert.equal(room.room_marks.samples[0].number,"08");
assert.equal(room.room_marks.samples[0].label,"Приёмная");
assert.equal(room.room_marks.samples[0].label_area_m2,13.51);
assert.equal(room.room_outlines.count,0);
assert.equal(building(doc(triplet.slice(0,2))).room_marks.count,0);
assert.equal(building(doc([...triplet.slice(0,2),{...triplet[2],parent:"other"}])).room_marks.count,0);
const pairEdges=[item("AB","План здания",["L",[0,0],[5000,0]]),
  item("CD","План здания",["L",[0,200],[5000,200]])];
assert.equal(building(doc(pairEdges)).components.walls.samples[0].gap_mm,200);
assert.equal(building(doc(pairEdges,0)).components.walls.count,0);
const tag=doc([insert("10","RMNUM",[0,0],[{tag:"NUMBER",text:"102"}])]);
tag.blocks=[{name:"RMNUM",base:[0,0],items:[poly("RMNUM",corners)]}];
assert.equal(building(tag,flatten(tag).flat).room_outlines.count,0);
const nested=doc([insert("F","Partition plan",[5000,1000])]);
nested.blocks=[{name:"Partition plan",base:[0,0],items:[
  ...sides,text("8","Метки",[1500,1000],"51"),item("9","Метки",["C",[1500,1000],225]),
  text("10","Оси",[1250,1000],"12"),item("11","Оси",["C",[1250,1000],225])
]}];
const inside=building(nested,flatten(nested).flat);
assert.equal(inside.room_marks.count,1);
assert.deepEqual(inside.room_marks.samples[0].at,[6500,2000]);
assert.equal(inside.room_outlines.samples[0].outline_m2,12);
const huge=building(doc(Array(60001).fill(mark)));
assert.ok(huge.truncated&&Buffer.byteLength(JSON.stringify(huge))<35000);
console.log("PASS model-space floor tags, room markers, simple outlines, partitions, units, nested inserts and limits");
// Off area layers can provide evidence without making hidden geometry
// visible. A visible marker and one unambiguous outline are required.
const areaLayer="Service-NET-AREA";
const refs=(entities,insunits=4,layer=areaLayer)=>{
  const d=doc(entities,insunits);
  d.layers=[{name:layer,off:true,plot:false}];
  return d;
};
const pageOf=(d,offset=0)=>roomPage(d,flatten(d).flat,offset);
const ref={...poly(areaLayer,corners),handle:"N"};
const areaTag=text("AV","СПДС_ПЛОЩАДИ",[2500,1000],"%%u12,00%%u");
const lookup=refs([mark,areaTag,ref]);
const index=pageOf(lookup);
assert.equal(flatten(lookup).flat.length,2);
assert.equal(index.total,1);
assert.equal(index.items[0].number,"101");
assert.equal(index.items[0].layer_off,true);
assert.equal(index.items[0].source,"reference_layer");
assert.equal(index.items[0].confidence,"label_consistent");
assert.equal(index.items[0].area_m2,12);
assert.equal(index.items[0].label_area_m2,12);
assert.equal(index.items[0].area_handle,"AV");
assert.equal(index.area_summary.total_m2,12);
assert.equal(index.area_summary.reference_outlines,1);
assert.equal(index.area_summary.labels_checked,1);
assert.equal(index.area_summary.mismatches,0);
assert.deepEqual(building(lookup).area_summary,index.area_summary);
assert.equal(pageOf(refs([ref])).total,0);
for(const layer of ["Hidden","Walls","A-AREA-GROSS","Old-Room-Areas","Архив_Площади","Площади по осям"]){
  const r=pageOf(refs([{...ref,layer},mark],4,layer));
  assert.equal(r.items[0].source,"marker_only");
  assert.equal(r.area_summary.total_m2,null);
}
for(const bad of [{hidden:true},{layout:"Paper"},{elevation:200},{line_z:[1,0]},{mirror_x:true},
  {shape:["V",corners,false]},{shape:["V",[[0,0,1],...corners.slice(1)],true]},
  {shape:["V",[corners[1],corners[3],corners[2],corners[0]],true]}]){
  assert.equal(pageOf(refs([mark,{...ref,...bad}])).area_summary.measured,0);
}
assert.equal(pageOf(refs([mark,b,ref])).marks_without_outline,2);
const conflict=pageOf(refs([mark,ref,{...ref,handle:"NN"}]));
assert.equal(conflict.items[0].confidence,"ambiguous");
assert.equal(conflict.area_summary.ambiguous,1);
assert.equal(conflict.area_summary.measured,0);
const preferred=pageOf(refs([mark,ref,poly("Rooms",[[0,0],[6000,0],[6000,3000],[0,3000]])]));
assert.equal(preferred.items[0].area_m2,18);
assert.equal(preferred.items[0].layer_off,false);
assert.equal(preferred.area_summary.reference_outlines,0);
const wrong=pageOf(refs([mark,ref,text("A","Annotations",[2000,1100],"11,8 м²")]));
assert.equal(wrong.area_summary.mismatches,1);
assert.equal(wrong.items[0].confidence,"conflicting");
assert.equal(pageOf(refs([mark,ref,areaTag,text("B","Area",[2200,1400],"11.0")])).items[0].area_check,"ambiguous_labels");
assert.equal(pageOf(refs([mark,ref,areaTag],0)).items[0].area_check,"unknown_units");
assert.equal(pageOf(refs([mark,ref],0)).area_summary.total_m2,null);
assert.equal(pageOf(refs([mark,ref],5)).items[0].area_m2,1200);
assert.equal(pageOf(refs([mark,ref],6)).items[0].area_m2,12000000);
assert.ok(Math.abs(pageOf(refs([mark,ref],1)).items[0].area_m2-7741.92)<1e-8);
const precise=refs([mark,{...ref,shape:["V",[[0,0],[4000,0],[4000,3001],[0,3001]],true]},areaTag]);
assert.equal(pageOf(precise).items[0].area_check,"within_rounding");
assert.equal(pageOf(precise).items[0].area_m2,12.004);
const many=refs(Array.from({length:53},(_,i)=>[
  {...ref,handle:"A"+i,shape:["V",corners.map(([x,y])=>[5000*i+x,y]),true]},
  text("N"+i,"Rooms",[5000*i+1000,1000],"101")
]).flat());
const first=pageOf(many),second=pageOf(many,first.next),last=pageOf(many,second.next);
assert.equal(first.total,53);
assert.equal(first.next,25);
assert.equal(second.next,50);
assert.equal(last.next,null);
assert.equal(last.items.length,3);
assert.equal(last.area_summary.total_m2,636);
assert.equal(new Set([...first.items,...second.items,...last.items].map(r=>r.mark)).size,53);
assert.deepEqual(pageOf(many,55).items,[]);
assert.throws(()=>pageOf(many,-1),RangeError);
assert.throws(()=>pageOf(many,1.5),RangeError);
const frame=doc([insert("A","Window",[0,0]),insert("B","Window",[780,0]),pane("J1",700,0),pane("J2",780,0)]);
frame.blocks=[{name:"Window",base:[0,0],items:[poly("0",[[0,500],[700,500],[700,700],[0,700]])]}];
assert.equal(building(frame,flatten(frame).flat).openings.windows.count,2);
console.log("PASS auxiliary area evidence, text rounding, ambiguity, units, room pagination and frame jambs");
// Typed views carry identities, not trusted measurements. Read the actual
// room ring once even when the heating plan and ventilation plan coexist.
const typed=(e,...fields)=>({...e,view:JSON.stringify(fields)});
const roomShape=(handle,layer,points,...fields)=>typed({...poly(layer,points),type:"LWPOLYLINE",handle,
  area_xy:999999999},...fields);
const label=typed(text("L1","Designation",[1000,1300],"R1"),"label","R1");
const net=roomShape("N1","Net geometry",corners,"room","R1",1);
const gross=roomShape("G1","Floor areas",[[0,0],[4200,0],[4200,3200],[0,3200]],"gross","R1");
const lift=roomShape("LF","Net geometry",corners,"lift","E1",0);
const duct=roomShape("VD","Net geometry",corners,"void","R1");
const typedDoc=entities=>({...doc(entities),layers:["Net geometry","Floor areas"].map(name=>({name,off:true}))});
const noise=[item("RC","Route",["C",[9100,1010],225]),text("RT","Route",[9100,1010],"5")];
const pin=(handle,view,at,kind="window",id=0)=>kind==="window"?
  typed(insert(handle,"W150",at),"window",view,"R1",id,1500):
  typed(insert(handle,"DOOR_900",at),"door",view,id,"R1","L1",900,"L1");
const pins=[pin("1","h",[0,0]),pin("2","v",[0,14500]),pin("3","h",[4000,0],"door"),pin("4","v",[4000,14500],"door")];
const scene=typedDoc([gross,net,lift,duct,label,...noise,...pins]);
const summary=building(scene,flatten(scene).flat);
assert.equal(summary.room_marks.count,1);
assert.equal(summary.room_outlines.count,1);
assert.equal(summary.area_summary.total_m2,12);
assert.equal(summary.area_summary.incomplete,false);
assert.equal(summary.openings.windows.count,1);
assert.equal(summary.openings.windows.samples[0].secondary_handle,"2");
assert.equal(summary.openings.doors.count,1);
assert.equal(summary.components.windows.count,2);
assert.equal(summary.components.doors.count,2);
assert.equal(pageOf(scene).items[0].tagged,true);
assert.deepEqual(pageOf(scene).items[0].handles,["N1"]);
assert.equal(pageOf(scene).items[0].area_m2,12);
assert.equal(pageOf(doc([label,net,gross,lift,duct])).items[0].layer_off,false);
assert.equal(pageOf(doc([label,net,gross,lift,duct])).items[0].area_m2,12);
assert.equal(pageOf(typedDoc([net,label,text("M","Areas",[2200,1400],"11.00")])).items[0].area_check,"mismatch");
assert.equal(pageOf(typedDoc([net,label,text("M","Areas",[2200,1400],"11.00")])).items[0].area_m2,12);
for(const partial of [
  [net], [label], [label,gross,lift,duct], [label,gross,{...net,hidden:true}],
  [label,{...net,shape:["V",corners,false]}], [label,{...net,view:"["}],
  [label,{...net,view:'["room","R1","1"]'}], [net,{...label,view:'["label","R2"]'}],
  [net,typed(text("T","Notes",[6600,1200],"R1"),"label","R1")],
  [label,net,{...net,handle:"N2"}],[net,label,{...label,handle:"L2"}],
]){
  const area=pageOf(typedDoc(partial)).area_summary;
  assert.equal(area.total_m2,null);
  assert.equal(area.incomplete,true);
}
const shifted=[roomShape("N2","Net geometry",corners.map(([x,y])=>[5000+x,y]),"room","R1",1),
  typed(text("L2","Designation",[6200,1300],"R1"),"label","R1")];
assert.equal(pageOf(typedDoc([net,label,...shifted])).area_summary.total_m2,24);
const solo=building(doc([pins[1]]));
assert.equal(solo.openings.windows.count,1);
assert.equal(solo.openings.windows.samples[0].evidence,"single_plan_insert");
const notCopies=building(doc([pins[0],pin("5","h",[4000,0]),pin("6","v",[8000,14500],"window",9)]));
assert.equal(notCopies.openings.windows.count,3);
console.log("PASS tagged clean room geometry, plan pairing, labels, invalid and incomplete references");
const mix=typedDoc([net,label,...noise,
  poly("Unclassified",corners.map(([x,y])=>[5000+x,y])),
  item("C8","Notes",["C",[6200,1400],200]),text("N8","Notes",[6200,1400],"24")]);
const mixedIndex=pageOf(mix);
assert.equal(mixedIndex.total,2);
assert.equal(mixedIndex.area_summary.total_m2,24);
assert.equal(mixedIndex.area_summary.tagged,1);
assert.deepEqual(mixedIndex.items.map(r=>r.number),["R1","24"]);
assert.equal(solo.openings.windows.unpaired_views,1);
assert.equal(pageOf({...scene,insunits:0}).area_summary.incomplete,true);
console.log("PASS mixed tagged and ordinary plans, independent visible-only outlines and unitless warnings");
{
// Jambs on a dedicated layer, then a passage inferred only from the
// supported wall return and two distinct numbered rooms. Rotate 45 degrees.
const jambDoc=(theta=0,layer="Door openings",scale=1,units=4)=>{
  const rotate=([x,y])=>[(x*Math.cos(theta)-y*Math.sin(theta))*scale,(x*Math.sin(theta)+y*Math.cos(theta))*scale];
  const wall=(k,p,q,name="Walls")=>item(k,name,["L",rotate(p),rotate(q)],{type:"LINE"});
  const a=[wall("1",[0,-50],[0,50],layer),wall("2",[800,50],[800,-50],layer)];
  for(const z of [-50,50])a.push(wall("3"+z,[0,z],[-1300,z]),wall("4"+z,[1800,z],[800,z]));
  for(const [n,s] of [["101",1],["102",-1]]){
    a.push(text("M"+n,"Rooms",rotate([420,s*1200]),n),{
      ...poly("Rooms",[[-1300,s*50],[1800,s*50],[1800,s*1900],[-1300,s*1900]].map(rotate)),handle:"R"+n});
  }
  return doc(a,units);
};
const openList=d=>openingPage(d,d.entities,0);
for(const angle of [0,Math.PI/4,Math.PI/2]){
  const named=jambDoc(angle);
  const rec=openList(named);
  assert.equal(rec.total,1);
  assert.equal(rec.items[0].kind,"doors");
  assert.equal(rec.items[0].evidence,"door_layer_jambs");
  assert.equal(rec.items[0].width_mm,800);
  assert.equal(rec.items[0].wall_depth_mm,100);
  assert.deepEqual(rec.items[0].rooms.sort(),["101","102"]);
  const under=jambDoc(angle,"Перегородки",.001,6);
  assert.equal(openList(under).items[0].kind,"passages");
  assert.equal(openList(under).items[0].width_mm,800);
  assert.equal(openList({...under,entities:under.entities.slice(0,6)}).total,0);
  assert.equal(openList({...under,insunits:0}).total,0);
  named.entities.splice(4,1);
  assert.equal(openList(named).items[0].faces_supported,3);
  assert.equal(openList({...named,entities:named.entities.slice(0,5)}).total,0);
}
const obstructed=jambDoc();
obstructed.entities.push(line("BAR",[200,-190],[200,100]));
assert.equal(openList(obstructed).total,0);
const existing=jambDoc();
existing.entities.push(insert("A","Door",[0,0]));
assert.equal(openList(existing).total,1);
const geom=jambDoc();
geom.entities=geom.entities.slice(6);
geom.entities.push(typed(insert("H","Door",[0,0]),"door","h",0,"101","102",800,"101"),
  item("H/L","0",["L",[0,0],[0,800]],{parent:"H"}),item("H/A","0",["A",[0,0],800,0,90],{parent:"H"}));
assert.equal(openList(geom).items[0].adjacency_check,"consistent");
assert.equal(openList(geom).items[0].width_check,"consistent");
geom.entities[4]=typed(insert("H","Door",[0,0]),"door","h",0,"101","103",900,"101");
const conflict=openList(geom);
assert.equal(conflict.room_links,0);
assert.equal(conflict.conflicting_doors,1);
assert.deepEqual(conflict.items[0].rooms.sort(),["101","102"]);
assert.equal(conflict.items[0].width_check,"mismatch");
assert.equal(conflict.items[0].adjacency_check,"mismatch");
const manyDoors=doc(Array.from({length:31},(_,i)=>insert("D"+i,"Door",[1000*i,0])));
assert.equal(openList(manyDoors).next,25);
assert.equal(openingPage(manyDoors,manyDoors.entities,25).items.length,6);
assert.throws(()=>openingPage(manyDoors,manyDoors.entities,-1),RangeError);
assert.equal(openList(jambDoc(0,"Doors",1e20)).total,0);
console.log("PASS rotated wall returns, passages, door swings, conflicting metadata and opening pages");
}
