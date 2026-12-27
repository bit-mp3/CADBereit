import assert from "node:assert/strict";
import {flatten} from "../studio/dwg-flatten.mjs";

const row=(shape,props={})=>({shape,layer:"0",...props});
const insert=(name,x=0,y=0,sx=1,sy=1,angle=0)=>row(["I",name,[x,y],sx,sy,angle]);
const block=(name,items,base=[0,0])=>({name,items,base});
const text=(angle=0)=>row(["T",[2,3],2,angle,"ABC",0,0],{text_width:10});
const doc=(entities,blocks=[],layers=[])=>({entities:entities.map((e,i)=>({
  handle:"A"+i,layout:"Model",...e})),blocks,layers});
const near=(a,b)=>assert.ok(Math.abs(a-b)<1e-8,`${a} != ${b}`);
const at=(p,x,y)=>{near(p[0],x);near(p[1],y);};

// Width follows the baseline, height follows the local text normal.
const labels=flatten(doc([insert("T",0,0,4,1)],[
  block("T",[text(),text(90),text(45),text(-90)])
])).flat;
for(const [i,width,height,angle] of [
  [1,40,2,0],[2,10,8,90],[3,10*Math.sqrt(8.5),2*Math.sqrt(8.5),Math.atan(.25)*180/Math.PI],[4,10,8,-90]
]){
  near(labels[i].text_width,width);
  near(labels[i].shape[2],height);
  near(labels[i].shape[3],angle);
}

// Compose rotations about the two block bases and inherit layer 0.
const nested=doc([{...insert("outer",100,200,2,2,90),layout:"Sheet",layer:"Walls"}],[
  block("OUTER",[{...insert("inner",5,6,3,1,-90),layer:"Doors",
    labels:[["T",[6,6],1,0,"ID",0,0,"TAG","0"]]}],[3,4]),
  block("inner",[row(["L",[1,2],[3,5]],{area_xy:1,length_xy:2,move_anchor:[1,2]}),text(90)],[1,2])
]);
const prior=structuredClone(nested);
const {flat,coverage}=flatten(nested);
assert.deepEqual(nested,prior);
assert.equal(coverage.expanded,3);
const line=flat[2];
assert.deepEqual([line.handle,line.root,line.parent,line.depth,line.layout,line.layer],
  ["A0/0/0","A0","A0/0",2,"Sheet","Doors"]);
assert.deepEqual(line.ancestors,["outer","inner"]);
assert.deepEqual(line.parentLayers,["Walls","Doors"]);
at(line.point,96,204);
at(line.end,108,210);
assert.ok(!("area_xy" in line||"length_xy" in line||"move_anchor" in line));
at(flat[1].labels[0][1],96,206);
near(flat[1].labels[0][3],90);
assert.equal(flat[1].labels[0][7],"TAG");
near(flat[3].shape[2],12);
near(flat[3].text_width,20);

// Preserve the reflected insertion axis and reverse bulges and arc sweep.
const shapes=block("B",[row(["V",[[1,0,.5],[3,0,0]],false]),
  row(["A",[1,2],3,0,90]),row(["C",[1,2],3]),row(["P",[1,2]])]);
const mirrored=flatten(doc([insert("B",10,8,-2,2)],[shapes])).flat;
assert.deepEqual(mirrored[0].scale,[-2,2]);
at(mirrored[1].shape[1][0],8,8);
assert.equal(mirrored[1].shape[1][0][2],-.5);
near(mirrored[2].shape[3],90);
near(mirrored[2].shape[4],90);
assert.equal(mirrored[3].radius,6);
at(mirrored[4].point,8,12);
const stretched=flatten(doc([insert("B",0,0,4,1)],[shapes]));
assert.equal(stretched.coverage.unsupported,3);
assert.ok(stretched.flat.slice(1,4).every(e=>e.shape===null));
at(stretched.flat[4].point,4,2);
const singular=flatten(doc([insert("B",0,0,0,1)],[shapes]));
assert.equal(singular.flat.length,1);
assert.equal(singular.flat[0].shape,null);
assert.equal(singular.coverage.unsupported,1);

const loop=flatten(doc([insert("A"),insert("missing"),insert("A")],[
  block("A",[insert("b"),text(),row(["P",[0,0]],{hidden:true})]),
  block("B",[insert("a"),row(["P",[0,0]],{layer:"Invisible"})])
],[{name:"INVISIBLE",off:true}]));
assert.deepEqual(loop.coverage,{expanded:6,hidden:4,cycles:2,unresolved:1,unsupported:0,truncated:false});
assert.equal(loop.flat.at(-1).handle,"A2/1");

// A depth limit is local to one branch. Exhausting the work budget is global.
const chain=Array.from({length:13},(_,i)=>block("B"+i,i===12?[]:[insert("B"+(i+1))]));
chain[0].items.push(text());
const deep=doc([insert("B0"),{...text(),layout:"Sheet"}],chain);
assert.equal(flatten(deep).coverage.truncated,false);
chain[12].items.push(text());
const limited=flatten(deep);
assert.equal(limited.coverage.truncated,true);
assert.deepEqual(limited.flat.slice(-2).map(e=>e.handle),["A0/1","A1"]);
assert.equal(Math.max(...limited.flat.map(e=>e.depth)),12);
const large=row(["T",[0,0],2,0,"x".repeat(15000),0,0]);
const exhausted=flatten(doc([insert("Large"),text()],[block("Large",Array(150).fill(large))]));
assert.ok(exhausted.coverage.truncated);
assert.equal(exhausted.flat.length,100);
assert.ok(!exhausted.flat.some(e=>e.handle==="A1"));
console.log("PASS block transforms, rotated labels, reflections, visibility, cycles, depth and work limits");
