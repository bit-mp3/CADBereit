// Compare the plan editor's clear rectangles to independent wall unions and
// clipping in the Rust engine. Only local scratch data and public input code.
import assert from "node:assert/strict";
import {writeFileSync,readFileSync,mkdtempSync,rmSync} from "node:fs";
import {tmpdir} from "node:os";
import {join,resolve} from "node:path";
import {spawnSync} from "node:child_process";
import {newFloor,floorSource,readFloor,floorGeometry,splitRoom,addOpening} from "../studio/floor.mjs";

const exe=resolve(process.argv[2]);
const cases=[];
for(const [w,d,h,t,p] of [
  [2000,2000,2300,80,60],[4000,3000,6000,800,400],[6700,4900,3000,200,120],
  [7400,6300,3050,200,125],[7300,6500,5400,175,121],[11400,7800,3050,210,90],
  [12900,9400,3300,270,115],[17800,12800,3100,230,97],[24000,16000,6000,800,400]
]){
  let data={...newFloor("ru",true),W:w,D:d,H:h,T:t,P:p,CX:Math.floor(w*.4)};
  cases.push(data);
  for(let i=0;i<7;i++){
    const r=floorGeometry(data).rooms.toSorted((a,b)=>b.area-a.area)[0];
    const axis=r.u-r.x>r.v-r.y?"x":"y";
    if(Math.max(r.u-r.x,r.v-r.y)<1650+p)break;
    data=splitRoom(data,r.id,axis);
    if([0,2,6].includes(i))cases.push(data);
  }
}
let long=newFloor();
for(const side of ["west","east","south","south","r1","r11"])long=addOpening(long,side,"window");
cases.push(long);
const root=mkdtempSync(join(tmpdir(),"cadbereit-floor-"));
const failures=[];
try{
  for(const [i,d] of cases.entries()){
    const src=floorSource(d),geo=floorGeometry(d);
    const filename="case"+i;
    assert.deepEqual(readFloor(src).data,d);
    writeFileSync(join(root,filename+".ap"),src);
    const command=spawnSync(exe,["eval",filename+".ap","--out",filename+".json"],{cwd:root,windowsHide:true,encoding:"utf8",timeout:20000});
    if(command.status!==0){
      const err=JSON.parse(command.stdout||command.stderr).error;
      failures.push([i,d.W,d.D,d.H,geo.rooms.length,err?.message??"failure"]);continue;
    }
    const result=JSON.parse(readFileSync(join(root,filename+".json"),"utf8"));
    assert.equal(result.summary.rooms,geo.rooms.length);
    assert.equal(result.summary.openings,geo.holes.length);
    assert.equal(result.summary.sheets.length,3);
    assert.ok(Math.abs(result.summary.room_area_m2-geo.area)<1e-6,i);
    for(const r of geo.rooms){
      const room=result.rooms["space_"+r.id];
      assert.equal(room.number,r.number);
      assert.ok(Math.abs(room.area_m2-r.area)<1e-6,JSON.stringify([i,room.area_m2,r.area]));
    }
    assert.equal(result.schedules.room_list.rows.length,geo.rooms.length);
    assert.equal(result.schedules.opening_list.rows.length,geo.holes.length);
  }
  assert.deepEqual(failures,[]);
  console.log("Room areas, table counts and three-sheet layout across",cases.length,"generated floor plans OK");
}finally{
  rmSync(root,{recursive:true,force:true});
}
