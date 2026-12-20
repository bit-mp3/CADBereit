// Guarded XY edits shared by Studio and its local AutoCAD writer.
// Store the original data separately from the rendered scene. Undo rebuilds
// exact coordinates even when several independent changes affect one item.
export const coord=n=>typeof n==="number"&&Number.isFinite(n)&&Math.abs(n)<=1e9;
export const xy=q=>Array.isArray(q)&&q.length===2&&q.every(coord);
export const samePoints=(a,b)=>a.length===b.length&&a.every(([x,y],i)=>x===b[i][0]&&y===b[i][1]);
export function points(e){
  if(e.type==="LINE"&&e.shape?.[0]==="L")return e.shape.slice(1,3).map(p=>p.slice(0,2));
  if(e.type==="LWPOLYLINE"&&e.shape?.[0]==="V")return e.shape[1].map(p=>p.slice(0,2));
  return null;
}
export function reshapeable(e){
  return !!e.move_anchor&&((e.type==="LINE"&&e.shape?.[0]==="L")||
    (e.type==="LWPOLYLINE"&&e.shape?.[0]==="V"&&e.shape[1].length<=1024));
}
export function validPoints(list,closed=false){
  if(!Array.isArray(list)||list.length<2||list.length>1024||!list.every(xy))return false;
  for(let i=closed?0:1;i<list.length;i++){
    const [x,y]=list[i],[u,v]=list[(i+list.length-1)%list.length];
    if(Math.hypot(u-x,v-y)<=1e-7)return false;
  }
  return true;
}
export function canResizeText(e){
  return !!e.move_anchor&&e.type==="TEXT"&&e.shape?.[0]==="T"&&![3,5].includes(e.shape[5]);
}
export function canLayer(e){
  return !!e.move_anchor&&!e.implicit_layer&&!e.block?.includes("|")&&!e.layer.includes("|");
}
export function destination(l){
  return l?.name?.trim()&&!l.implicit&&!l.off&&!l.locked&&!l.name.includes("|")&&!/[\u0000-\u001f\u007f-\u009f]/.test(l.name);
}
const write=(a,p)=>{a[0]=p[0];a[1]=p[1];};
export function setPoints(e,list){
  if(e.type==="LINE"){
    write(e.shape[1],list[0]);write(e.shape[2],list[1]);
    if(e.point)write(e.point,list[0]);if(e.end)write(e.end,list[1]);
    e.length_xy=Math.hypot(list[1][0]-list[0][0],list[1][1]-list[0][1]);
    return;
  }
  const v=e.shape[1],closed=e.shape[2];
  list.forEach((p,i)=>write(v[i],p));
  const [x0,y0]=v[0];
  let length=0,area=0;
  for(let i=0;i<v.length-(closed?0:1);i++){
    const [x,y,b=0]=v[i],[u,w]=v[(i+1)%v.length],d=Math.hypot(u-x,w-y);
    area+=((x-x0)*(w-y0)-(u-x0)*(y-y0))/2;
    if(!b){length+=d;continue;}
    const angle=4*Math.atan(b),radius=d*(1+b*b)/(4*b);
    length+=radius*angle;
    area+=Math.abs(b)<1e-4?d*d*b*(1/3+b*b/15):radius*radius*(angle-Math.sin(angle))/2;
  }
  e.length_xy=length;if(closed)e.area_xy=Math.abs(area);
}
const locations=new WeakMap();
function locationState(e){
  if(locations.has(e))return locations.get(e);
  const s=e.shape;
  const refs=[e.point,e.end,...(e.labels||[]).map(l=>l[1])];
  if(s[0]==="I")refs.push(s[2]);
  else if(s[0]==="V")refs.push(...s[1]);
  else{refs.push(s[1]);if(s[0]==="L")refs.push(s[2]);}
  const result={coords:refs.filter(Boolean).map(p=>[p,p[0],p[1]]),offset:[0,0]};
  locations.set(e,result);return result;
}
export function vertexChange(e,index,point){
  if(!reshapeable(e)||!xy(point))return null;
  const value=points(e),next=value.slice();
  if(!Number.isInteger(index)||index<0||index>=next.length)return null;
  next[index]=point;
  return validPoints(next,e.shape[0]==="V"&&e.shape[2])&&!samePoints(value,next)?{e,field:"points",value,next}:null;
}
export function translation(e,delta){
  if(!e.move_anchor||!xy(delta)||!delta.some(Boolean))return null;
  if(reshapeable(e)){
    const value=points(e),next=value.map(([x,y])=>[x+delta[0],y+delta[1]]);
    return validPoints(next,e.shape[0]==="V"&&e.shape[2])&&!samePoints(value,next)?{e,field:"points",value,next}:null;
  }
  const state=locationState(e),value=state.offset,next=value.map((n,i)=>n+delta[i]);
  if(!xy(next)||next.every((v,i)=>v===value[i])||
    state.coords.some(([,x,y])=>!coord(x+next[0])||!coord(y+next[1])))return null;
  return {e,field:"move",value,next};
}
export function applyChange({e,field,value,next,doc},forward){
  const v=forward?next:value;
  if(field==="create"){
    if(forward)doc.entities.push(e);
    else{
      const i=doc.entities.indexOf(e);if(i<0)throw Error("CORE_PATCH");
      doc.entities.splice(i,1);
    }
  }else if(field==="points")setPoints(e,v);
  else if(field==="move"){
    const state=locationState(e);state.offset=v;
    for(const [p,x,y] of state.coords){p[0]=x+v[0];p[1]=y+v[1];}
  }else if(field==="radius"){
    e.radius=v;
    if(e.shape)e.shape[2]=v;
    if(e.length_xy!=null)e.length_xy=v*(e.type==="ARC"?e.shape[4]*Math.PI/180:2*Math.PI);
    if(e.area_xy!=null)e.area_xy=Math.PI*v*v;
  }else if(field==="text"){
    e.text=v;
    if(e.shape)e.shape[4]=v;
  }else if(field==="height")e.shape[2]=v;
  else if(field==="layer")e.layer=v;
  else{
    const a=e.attributes[field];
    const label=e.labels?.find(l=>l[7]===a.tag);if(label)label[4]=v;
    a.text=v;
  }
}
function geometryOp(e,old,value){
  if(samePoints(old,value))return null;
  const handle=e.handle,delta=value[0].map((n,i)=>n-old[0][i]);
  if(xy(delta)&&delta.some(Boolean)&&old.every((p,i)=>p.every((n,j)=>n+delta[j]===value[i][j])))
    return {op:"move",handle,old:e.move_anchor,delta};
  return e.type==="LINE"?{op:"set_line",handle,old,value}:
    {op:"set_polyline",handle,old,value,closed:e.shape[2]};
}
export function edits(history){
  const changes=new Map();
  for(const step of history)for(const action of step.items||[step]){
    if(action.e.proposed)continue;
    const {e,field,value,next}=action,key=e.handle+"."+field;
    const old=changes.get(key)?.old??value;
    changes.set(key,{e,field,old,next});
  }
  const ops=[];
  for(const {e,field,old,next} of changes.values()){
    const handle=e.handle;
    if(field==="points"){
      const op=geometryOp(e,old,next);if(op)ops.push(op);
    }else if(field==="move"){
      if(next.some(n=>n!==0))ops.push({op:"move",handle,old:e.move_anchor,delta:next});
    }else if(old!==next){
      const op=({radius:"set_radius",text:"set_text",height:"set_text_height",layer:"set_layer"})[field]||"set_attribute";
      const item={handle,op,old,value:next};
      if(op==="set_attribute")item.tag=e.attributes[field].tag;
      ops.push(item);
    }
  }
  return ops;
}
export function dbxOperation(op,entity){
  const base={op:op.op,handle:op.handle};
  switch(op.op){
    case "set_line":{
      const [a,b]=entity.line_z||[0,0];return {...base,start:[...op.value[0],a],end:[...op.value[1],b]};
    }
    case "set_polyline":return {...base,points:op.value,closed:op.closed};
    case "set_text_height":return {...base,height:op.value};
    case "set_layer":return {...base,layer:op.value};
    case "set_radius":return {...base,radius:op.value};
    case "move":return {...base,delta:[...op.delta,0]};
    default:return op;
  }
}
