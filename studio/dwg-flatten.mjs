// Read-only expansion of planar block references. Composite handles are
// instance paths, never handles that can be passed to entmod.
const rad=Math.PI/180;
const identity=[1,0,0,1,0,0];
const xy=([a,b,c,d,e,f],[x,y])=>[a*x+c*y+e,b*x+d*y+f];
const vector=(m,[x,y])=>[m[0]*x+m[2]*y,m[1]*x+m[3]*y];
const det=([a,b,c,d])=>a*d-b*c;
function angle(m,a){
  const [x,y]=vector(m,[Math.cos(rad*a),Math.sin(rad*a)]);
  return Math.atan2(y,x)/rad;
}
function insert(m,s,base){
  const a=s[5]*rad,c=Math.cos(a),d=Math.sin(a);
  const x=vector(m,[s[3]*c,s[3]*d]),y=vector(m,[-s[4]*d,s[4]*c]);
  const [px,py]=xy(m,s[2]);
  return [...x,...y,px-x[0]*base[0]-y[0]*base[1],py-x[1]*base[0]-y[1]*base[1]];
}
function transform(m,s){
  if(!s)return null;
  const point=p=>xy(m,p);
  const k=Math.hypot(m[0],m[1]),j=Math.hypot(m[2],m[3]),sign=Math.sign(det(m));
  const uniform=Math.abs(j-k)<k*1e-8&&Math.abs(m[0]*m[2]+m[1]*m[3])<k*j*1e-8;
  switch(s[0]){
    case "L":case "S":case "F":case "P":return [s[0],...s.slice(1).map(point)];
    case "V":
      if(!uniform&&s[1].some(p=>p[2]))return null;
      return ["V",s[1].map(p=>[...point(p),(p[2]||0)*sign]),s[2]];
    case "T":{
      const a=s[3]*rad,scale=Math.hypot(...vector(m,[-Math.sin(a),Math.cos(a)]));
      return ["T",point(s[1]),s[2]*scale,angle(m,s[3]),...s.slice(4)];
    }
    case "I":{
      // Keep the sign of the original X scale because angle uses the
      // unscaled local X axis. A singular insertion has no planar frame.
      const t=insert(m,s,[0,0]),sx=Math.sign(s[3])*Math.hypot(t[0],t[1]);
      if(!sx||!det(t))return null;
      return ["I",s[1],point(s[2]),sx,det(t)/sx,angle(m,s[5])];
    }
    case "A":return uniform?["A",point(s[1]),s[2]*k,angle(m,sign<0?s[3]+s[4]:s[3]),s[4]]:null;
    case "C":return uniform?["C",point(s[1]),s[2]*k]:null;
    case "E":return uniform?["E",point(s[1]),vector(m,s[2]),s[3],sign<0?-s[5]:s[4],sign<0?-s[4]:s[5]]:null;
    default:return m===identity?s:null;
  }
}
export function flatten(doc){
  const flat=[],defs=new Map(doc.blocks.map(b=>[b.name.toUpperCase(),b]));
  const off=new Set(doc.layers.filter(l=>l.off).map(l=>l.name.toUpperCase()));
  const coverage={expanded:0,hidden:0,cycles:0,unresolved:0,unsupported:0,truncated:false};
  let work=0,exhausted=false;
  function walk(e,m,parent,index){
    const s=e.shape;
    work+=1+(s?.[0]==="V"?s[1].length:s?.[0]==="T"?s[4].length:0)+(e.labels?.length||0);
    if(work>1500000||flat.length>=80000){coverage.truncated=true;exhausted=true;return;}
    const layer=e.layer==="0"&&parent?parent.layer:e.layer;
    if(e.hidden||off.has(layer.toUpperCase())){coverage.hidden++;return;}
    if(e.mirror_x)m=[-m[0],-m[1],...m.slice(2)];
    const handle=parent?parent.handle+"/"+index:e.handle,layout=parent?.layout||e.layout;
    const shape=transform(m,s);
    const item={...e,layout,layer,shape,handle,root:parent?.root||handle,parent:parent?.handle||null,
      depth:parent?parent.depth+1:0,ancestors:parent?[...parent.ancestors,parent.block]:[],
      parentLayers:parent?[...parent.parentLayers,parent.layer]:[]};
    if(shape){
      if(shape[0]==="I"){
        item.block=s[1];item.point=shape[2];item.rotation_deg=shape[5];
        item.scale=shape.slice(3,5);
      }else if(shape[0]==="V")item.point=shape[1][0]?.slice(0,2);
      else if(["L","P","T","A","E","C","F","S"].includes(shape[0]))item.point=shape[1];
      if(shape[0]==="L")item.end=shape[2];
      if(shape[0]==="C"||shape[0]==="A")item.radius=shape[2];
      if(shape[0]==="T")item.text=shape[4];
    }else coverage.unsupported++;
    if(e.labels)item.labels=e.labels.map(t=>transform(m,t)).filter(Boolean);
    if(parent){
      delete item.move_anchor;
      delete item.length_xy;
      delete item.area_xy;
      if(e.text_width&&s?.[0]==="T"){
        const a=s[3]*rad;
        item.text_width=e.text_width*Math.hypot(...vector(m,[Math.cos(a),Math.sin(a)]));
      }
      coverage.expanded++;
    }
    flat.push(item);
    if(shape?.[0]!=="I")return;
    const b=defs.get(s[1].toUpperCase());
    if(!b){coverage.unresolved++;return;}
    if(!b.items.length)return;
    if(item.ancestors.some(n=>n.toUpperCase()===b.name.toUpperCase())){coverage.cycles++;return;}
    // Omit only this branch at the depth limit. Other sheets still count.
    if(item.depth>=12){coverage.truncated=true;return;}
    const child=insert(m,s,b.base);
    if(!child.every(n=>Number.isFinite(n)&&Math.abs(n)<1e14)||!det(child)){coverage.unsupported++;return;}
    for(const [i,x] of b.items.entries()){
      walk(x,child,item,i);
      if(exhausted)break;
    }
  }
  for(const e of doc.entities){
    walk(e,identity,null,0);
    if(exhausted)break;
  }
  return {flat,coverage};
}
