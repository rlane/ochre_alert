// Bakes the reference layouts into engine-space JSON, then re-reads each file and validates it with the engine's own placement rules.
// usage: node export.js <outDir> [name part ...]   e.g. node export.js /tmp/maps farmland_4t _192
require('./layouts.js');require('./layouts2.js');require('./layouts3.js');const fs=require('fs'),[,,out,...parts]=process.argv;const H=Math.hypot,r3=x=>Math.round(x*1000)/1000;let N=256;
const W=p=>toW(p).map(r3);
const KIND={S:'CivilianSmall',L:'CivilianLarge',M:'CivilianBlock',T:'CivilianTower',D:'OilDerrick'},FPN=Object.fromEntries(Object.entries(KIND).map(([k,v])=>[v,FP[k]]));
const RK={dirt:'DirtTrack',brick:'BrickStreet',avenue:'Highway',street:'UrbanStreet'};
// uv angle -> world angle (the uv basis is a reflection, so transform the direction)
const wa=a=>{const c=Math.cos(a),s=Math.sin(a);return r3(Math.atan2(-.70710678*(c+s),.70710678*(c-s)))};
const X=(a,b,c,d)=>{const x1=b[0]-a[0],y1=b[1]-a[1],x2=d[0]-c[0],y2=d[1]-c[1],k=x1*y2-y1*x2;if(Math.abs(k)<1e-6)return null;const t=((c[0]-a[0])*y2-(c[1]-a[1])*x2)/k,u=((c[0]-a[0])*y1-(c[1]-a[1])*x1)/k;return t>-.001&&t<1.001&&u>-.001&&u<1.001?t:null};
const runs=f=>{const o=[];let n=0;for(let z=0;z<N;z++){let s=-1;for(let x=0;x<=N;x++){const v=x<N&&f(x,z);if(v&&s<0)s=x;if(!v&&s>=0){o.push([z,s,x-s]);n+=x-s;s=-1}}}return{o,n}};
for(const M of MAPS){if(parts.length&&!parts.some(p=>M.file.includes(p)))continue;N=M.size;setSize(N);let l;try{l=M.make()}catch(e){console.log(M.file,'FAILED',e.message);process.exitCode=1;continue}const o=l.o,{c}=raster(o);
 // share a vertex wherever two paved centrelines cross, so compute_road_junctions() can see the junction
 const roads=o.roads.map(r=>({kind:RK[r.kind]||'DirtTrack',width:r3(r.w*2),points:r.map(p=>[p[0],p[1]])}));const pv=roads.filter(r=>r.kind!=='DirtTrack');
 const add=pv.map(()=>[]);pv.forEach((a,i)=>pv.forEach((b,j)=>{if(i===j)return;for(let s=0;s<a.points.length-1;s++)for(let t=0;t<b.points.length-1;t++){const k=X(a.points[s],a.points[s+1],b.points[t],b.points[t+1]);if(k!==null)add[i].push([s+Math.max(0,Math.min(1,k)),[a.points[s][0]+(a.points[s+1][0]-a.points[s][0])*k,a.points[s][1]+(a.points[s+1][1]-a.points[s][1])*k]])}}));
 pv.forEach((r,i)=>{const q=[...r.points.map((p,s)=>[s,p]),...add[i]].sort((a,b)=>a[0]-b[0]).map(e=>e[1]);r.points=q.filter((p,s)=>!s||H(p[0]-q[s-1][0],p[1]-q[s-1][1])>.3)});
 const forest=runs((x,z)=>c[z*N+x]===2),kinds=['grain','corn'];const crops=o.crop?kinds.map(k=>runs((x,z)=>{if(c[z*N+x]!==0)return false;const e=o.crop(toUV(x+.5,z+.5));return e&&e[0]===k})):null;
 const d={schema:1,name:M.file,teams:o.bases.length,size:N,
  rivers:o.rivers.map(r=>r.map(p=>[...W(p),r3(p[2])])),
  bridges:o.bridges.map(([u,v,a,len,w])=>{const k=[Math.cos(a)*len/2,Math.sin(a)*len/2];return{a:W([u-k[0],v-k[1]]),b:W([u+k[0],v+k[1]]),width:w,ramp_len:3.2}}),
  roads:roads.map(r=>({...r,points:r.points.map(W)})),
  cliffs:o.cliffs.map(k=>({c:W([k.u,k.v]),rx:k.rx,rz:k.rz,angle_rad:wa(k.a),top_height:k.h,ramp_angle_rad:k.ramp===null?null:wa(k.ramp)})),
  squares:(o.squares||[]).map((p,i)=>[...W(p),...(o.squareAngles[i]==null?[]:[wa(o.squareAngles[i])])]),buildings:o.civ.map(b=>[KIND[b.k],...W(b.p)]),forest_runs:forest.o};
 if(l.id.startsWith('alpine'))d.village={square_radius:r3(o.square)};
 if(crops){d.crop_runs={grain:crops[0].o,corn:crops[1].o};d.fields=o.fields.map(f=>({c:W([f[0],f[1]]),half:[r3(f[2]*.8),r3(f[3]*.82)],row_angle_rad:wa(f[4]),kind:f[5]}))}
 const s=JSON.stringify(d,null,0).replace(/,"(rivers|bridges|roads|cliffs|squares|buildings|forest_runs|village|crop_runs|fields)":/g,',\n"$1":');fs.writeFileSync(`${out}/${d.name}.json`,s+'\n');
 // ---- validate what was written
 const j=JSON.parse(fs.readFileSync(`${out}/${d.name}.json`)),cell=new Uint8Array(N*N),bad=[];const sg=(p,a,b)=>seg(p,a,b);
 const sdf=p=>{let m=99;for(const r of j.rivers)for(let i=0;i<r.length-1;i++){const[q,t]=sg(p,r[i],r[i+1]);m=Math.min(m,q-(r[i][2]+(r[i+1][2]-r[i][2])*t))}return m};const rd=p=>{let m=99;for(const r of j.roads)for(let i=0;i<r.points.length-1;i++)m=Math.min(m,sg(p,r.points[i],r.points[i+1])[0]-r.width/2);return m};
 for(const[z,x,n]of j.forest_runs)for(let q=x;q<x+n;q++)cell[z*N+q]=2;if(j.crop_runs)for(const k of kinds)for(const[z,x,n]of j.crop_runs[k])for(let q=x;q<x+n;q++){if(cell[z*N+q])bad.push('crop on '+cell[z*N+q]);cell[z*N+q]=6}
 const S=new Float32Array(N*N);let wet=0,ovl=0;for(let z=0;z<N;z++)for(let x=0;x<N;x++){const i=z*N+x,p=[x+.5,z+.5];S[i]=sdf(p);if(S[i]<0)wet++;if(rd(p)<0){if(cell[i])ovl++;if(S[i]>=0)cell[i]=1}if(S[i]<0){if(cell[i]===2)ovl++;cell[i]=4}if(c[i]===3)cell[i]=3}
 const occ=new Uint8Array(N*N);const can=(f,X,Z,b2)=>{const h=[f[0]>>1,f[1]>>1],bx=Math.floor(X),bz=Math.floor(Z);for(let q=-h[1];q<=Math.max(f[0]-h[0]-1,h[1]);q++)for(let w=-h[0];w<=Math.max(f[0]-h[0]-1,h[0]);w++){const x=bx+w,z=bz+q;if(x<3||z<3||x>=N-3||z>=N-3)return'edge';const i=z*N+x;if(cell[i]&&!(b2&&cell[i]===6))return'cell'+cell[i];if(S[i]<.75)return'river';if(occ[i])return'occ'}return''};
 for(const[k,x,z]of j.buildings){const f=FPN[k],e=can(f,x,z,true);if(e)bad.push(k+[x,z]+e);for(let q=Math.floor(z-f[1]/2+.01);q<=Math.floor(z+f[1]/2-.01);q++)for(let w=Math.floor(x-f[0]/2+.01);w<=Math.floor(x+f[0]/2-.01);w++)occ[q*N+w]=1}
 // room to build: legal Factory centres (5x5, 4-tile forest clearance) within 40 tiles of base 0
 const[BX,BZ]=toW(o.bases[0]);let fac=0;for(let z=Math.floor(BZ-40);z<BZ+40;z++)for(let x=Math.floor(BX-40);x<BX+40;x++){if(H(x-BX,z-BZ)>40||can([5,5],x,z,true))continue;let ok=1;for(let q=z-7;q<=z+7&&ok;q++)for(let w=x-7;w<=x+7;w++)if(cell[q*N+w]===2){ok=0;break}fac+=ok}
 let as=0;for(let i=0;i<N*N;i++)if(cell[i]!==cell[N*N-1-i])as++;
 console.log(d.name,'KB',(s.length/1024).toFixed(0),'civ',j.buildings.length,'forest',forest.n,'crops',crops?crops.map(k=>k.n)+'':0,'water',wet,'overlap',ovl,'halfturn-asym',as,'factorySpots',fac,fac<100?'NO ROOM TO BUILD':bad.length?'BAD '+[...new Set(bad)].slice(0,12).join(' | '):'legal')}
