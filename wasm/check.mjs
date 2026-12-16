import fs from 'node:fs';
import {spawnSync} from 'node:child_process';
import assert from 'node:assert/strict';
import {load} from './index.mjs';
const [bin,wasm,folder]=process.argv.slice(2);
const ap=await load(fs.readFileSync(wasm));
for (const name of ['room','two_storey','services','ventilation','underlay','workshop','studio','grille','album']) {
 const share=process.argv.includes('--share');
 const source=(name==='album'?'agents/share/':(['workshop','studio'].includes(name) && share?'agents/share/':'examples/'))+name+'.ap';
 const req={code:fs.readFileSync(source,'utf8')};
 if(name==='grille') req.assets={'examples/grille.dxf':fs.readFileSync('examples/grille.dxf','utf8')};
 if(name==='studio') req.assets={'examples/furniture.dxf':fs.readFileSync('examples/furniture.dxf','utf8')};
 if(name==='underlay') req.assets={'examples/survey.dxf':fs.readFileSync('examples/survey.dxf','utf8')};
 const check=ap.validate(req);assert.equal(check.valid,true,JSON.stringify(check));
 const output=folder+'/'+name;
 // WASM has no system font directory. Use the same portable styles for this comparison.
 const r=spawnSync(bin,['eval',source,'--out',output+'.json','--out',output+'.dxf'],{
  encoding:'utf8', env:{...process.env,CADBEREIT_PORTABLE_FONTS:'1'}
 });
 assert.equal(r.status,0,r.stderr+r.stdout);
 const round=v=>JSON.parse(JSON.stringify(v,(_,t)=>typeof t==='number'?Math.round(t*10000)/10000:t));
 const report=ap.calculate(req);
 assert.deepEqual(round(report),round(JSON.parse(fs.readFileSync(output+'.json'))));
 const bytes=ap.exportBytes({...req,format:'dxf'});
 const tags=buf=>new TextDecoder().decode(buf).split(/\r?\n/).map((v,i)=>i%2===1&&v.trim()&&isFinite(+v)?Math.round(+v*10000):v);
 const a=tags(bytes),b=tags(fs.readFileSync(output+'.dxf'));
 assert.equal(a.length,b.length);
 for(let i=0;i<a.length;i++) assert.equal(a[i],b[i],name+' DXF tag line '+i+': '+a[i]+' vs '+b[i]);
 assert.ok(Buffer.from(bytes).equals(fs.readFileSync(output+'.dxf')), name+' DXF differs at byte level');
 console.log(name,bytes.length,'bytes, native/WASM report and byte-identical DXF OK');
}
assert.equal(ap.validate({code:'x=7/0'}).error.code,'DIV_ZERO');
