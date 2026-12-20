// Screen-sized control points for existing drawing objects. A drag edits
// a preview only. The caller records a single guarded change on release.
import {prepare} from "./canvas.mjs";
import {coord,points,reshapeable,vertexChange,translation,setPoints} from "./edits.mjs";

export const handleMessages={
  ru:{vertexLabel:"Вершина",gripStart:"Начало",gripEnd:"Конец",heightText:"Высота текста",
    targetLayer:"Перенести на слой",gripTip:"Потяните синюю точку или задайте X и Y. Shift ограничивает движение по оси.",
    groupTip:"Рамка вправо выбирает объекты целиком, влево захватывает пересечения. Shift добавляет к выбору.",
    groupBlocked:"В выборке есть недоступные для правки объекты. Выберите только доступные объекты.",
    badEdge:"Проверьте координаты. У соседних вершин должны быть разные точки.",
    layerTip:"Слой должен быть включён и разблокирован.",groupControls:"Правка выбранных объектов",
    changedMany:"Изменено объектов",selectionTools:"Выделение и правка",chooseControl:"Выбрать точку",
    editTarget:"Точные координаты",gripSnap:"Привязка"},
  en:{vertexLabel:"Vertex",gripStart:"Start",gripEnd:"End",heightText:"Text height",
    targetLayer:"Move to layer",gripTip:"Drag a blue grip or enter X and Y. Hold Shift to constrain to an axis.",
    groupTip:"Drag right to enclose, left to cross. Hold Shift to add to the selection.",
    groupBlocked:"Selection contains objects that cannot be edited. Select editable objects only.",
    badEdge:"Check coordinates. Adjacent vertices must be distinct.",layerTip:"The target layer must be visible and unlocked.",
    groupControls:"Edit selected objects",changedMany:"Objects changed",selectionTools:"Selection and editing",
    chooseControl:"Choose point",editTarget:"Exact coordinates",gripSnap:"Snap"}
};
function grips(e){
  if(reshapeable(e))return points(e).map((p,index)=>({e,p,index}));
  const s=e.shape;
  if(!s||!e.move_anchor)return [];
  const center=s[0]==="I"?s[2]:s[0]==="V"?s[1][0]:s[1];
  if(!center)return [];
  const result=[{e,p:center.slice(0,2),move:true}];
  if((e.type==="CIRCLE"||e.type==="ARC")&&e.radius>0){
    const angles=s[0]==="A"?[s[3]+s[4]/2]:[0,90,180,270];
    for(const angle of angles){
      const rad=angle*Math.PI/180;
      result.push({e,p:[center[0]+e.radius*Math.cos(rad),center[1]+e.radius*Math.sin(rad)],radius:true});
    }
  }
  return result;
}
export function gripAt(view,e,q,tolerance){
  let choice=null;
  for(const g of grips(e)){
    const [x,y]=view.screen(g.p),d=Math.hypot(x-q[0],y-q[1]);
    if(d<=tolerance){choice=g;tolerance=d;}
  }
  return choice;
}
export function gripAction(g){
  const {e,target,p}=g;
  if(!target)return null;
  if(g.move)return translation(e,[target[0]-p[0],target[1]-p[1]]);
  if(g.radius){
    const [x,y]=e.shape[1],r=Math.hypot(x-target[0],y-target[1]);
    return r>0&&coord(r)&&r!==e.radius?{e,field:"radius",value:e.radius,next:r}:null;
  }
  return vertexChange(e,g.index,target.slice(0,2));
}
export function drawGrips(view,c,e,active){
  const drag=view.down?.grip,light=view.scene.paper;
  const accent=light?"#0b579f":"#68caff",line=light?"#fff":"#182c43";
  c.save();
  if(drag?.target&&drag.e===e){
    const action=gripAction(drag);
    c.strokeStyle=action?accent:"#ff796f";c.lineWidth=1.5;
    c.setLineDash([5,4]);c.beginPath();c.moveTo(...view.screen(drag.p));c.lineTo(...view.screen(drag.target));c.stroke();
    if(action){
      c.save();
      const z=view.zoom;
      c.translate(...view.origin);c.scale(z,-z);c.lineWidth=1.6/z;c.setLineDash([]);
      let items;
      if(drag.move){
        c.translate(drag.target[0]-drag.p[0],drag.target[1]-drag.p[1]);
        items=view.scene.shapes.filter(it=>it.entity===e&&view.visible(it));
      }else{
        const clone=structuredClone(e);
        if(drag.radius)clone.shape[2]=action.next;
        else setPoints(clone,action.next);
        items=prepare({layers:[],blocks:[],entities:[clone]},e.layout).shapes;
      }
      for(const item of items){
        if(item.label||item.point){
          const [x,y,u,v]=item.bounds;c.strokeRect(x,y,u-x,v-y);
        }else if(item.p)c.stroke(item.p);
      }
      c.restore();
    }
    c.setLineDash([]);
    const [x,y]=view.screen(drag.target);
    c.strokeStyle=view.activeSnap?"#54eab0":action?accent:"#ff796f";
    c.strokeRect(x-6,y-6,12,12);
  }
  c.lineWidth=1.5;c.strokeStyle=line;
  for(const g of grips(e)){
    const [x,y]=view.screen(g.p),chosen=active!=null&&g.index===active,d=chosen?5.5:4.5;
    c.fillStyle=chosen?"#ffbb58":accent;
    c.fillRect(x-d,y-d,d*2,d*2);c.strokeRect(x-d,y-d,d*2,d*2);
  }
  c.restore();
}
