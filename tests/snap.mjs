import assert from "node:assert/strict";
import {intersections,Crossings,inSweep,distanceToLine} from "../studio/snap.mjs";

const near=(p,q,eps=1e-8)=>Math.hypot(p[0]-q[0],p[1]-q[1])<eps;
const c=(x,y,r,start=0,span=2*Math.PI)=>({center:[x,y],r,start,span});
const test=(a,b,points)=>{
  for(const [x,y] of [[a,b],[b,a]]){
    const cuts=intersections(x,y);
    assert.equal(cuts.length,points.length);
    assert.ok(points.every(p=>cuts.some(q=>near(q,p))));
  }
};
const h=[[-2,4],[12,4]],v=[[3,1],[3,12]],circ=c(0,0,5);
test(h,v,[[3,4]]);
test(h,[[3,5],[3,10]],[]);
test(h,[[3,4],[3,8]],[[3,4]]);
test(h,[[2,4],[5,4]],[]);
test(h,[[1,4],[1,4]],[]);
test(h,circ,[[3,4]]);
test([[-10,4],[10,4]],circ,[[-3,4],[3,4]]);
test([[5,-10],[5,10]],circ,[[5,0]]);
test([[-12,-5.01],[12,-5.01]],circ,[]);
test(circ,c(6,0,5),[[3,4],[3,-4]]);
test(circ,c(10,0,5),[[5,0]]);
test(circ,c(2,0,3),[[5,0]]);
test(circ,c(2,0,2.9),[]);
test(circ,circ,[]);
test(circ,c(10.001,0,5),[]);
test(circ,c(6,0,5,0,Math.PI),[[3,4]]);
test(circ,c(6,0,5,0,-Math.PI),[[3,-4]]);
test([[0,0],[10,0]],c(0,0,5,Math.PI*1.7,Math.PI/2),[[5,0]]);
test([[0,0],[10,0]],c(0,0,5,3*Math.PI/2,-Math.PI),[]);
assert.ok(inSweep(0,Math.PI*2-0.1,0.2)&&inSweep(0,0.1,-0.2));
assert.equal(distanceToLine([-4,4],h),2);
const region=new Crossings([3.2,4.2]);
region.add([h,v],undefined,2);
assert.ok(near(region.closest(2),[3,4]));
assert.equal(region.closest(.1),null);
const sheet=new Crossings([3.2,4.2]);
sheet.add([h],[3.1,-10,5,20],2);
sheet.add([v],null,2);
assert.equal(sheet.closest(2),null);
const dense=new Crossings([0,0]);
dense.add(Array(50000).fill([[-20,0],[20,0]]),null,5);
assert.equal(dense.parts.length,64);
assert.equal(dense.closest(5),null);
// A rotated line cut by a circle, including an offset base, at many scales.
for(const scale of [.001,1,1e5]){
  for(let i=0;i<60;i++){
    const u=Math.cos(i),v=Math.sin(i);
    const pt=(x,y)=>[25+scale*(u*x-v*y),43+scale*(v*x+u*y)];
    const hits=intersections([pt(-10,4),pt(10,4)],c(25,43,5*scale));
    assert.equal(hits.length,2);
    assert.ok(near(hits[0],pt(-3,4))&&near(hits[1],pt(3,4)));
  }
}
console.log("Analytic segment, circle, arc, tangency, viewport clipping and dense snaps OK");
