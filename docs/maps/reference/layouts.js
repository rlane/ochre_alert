// Layouts in engine (u,v) space at 256x256: u = screen right, v = screen up, origin = map centre.
(function(g){
// map side length: half of it, plus the two base keep-outs that sculpt_ground() scales with it
let C=128,CLIFFR=34,DRY=28;g.setSize=N=>{C=N/2;CLIFFR=34*Math.min(1,N/256);DRY=N<=208?21:28};
const R2=[p=>p,([u,v])=>[-u,-v]], R4=[p=>p,([u,v])=>[-u,-v],([u,v])=>[-v,-u],([u,v])=>[v,u]];
const cl=(u,v,rx,rz,a=0,ramp=null,h=3.8)=>({u,v,rx,rz,a,ramp,h}), fo=(u,v,r)=>({u,v,r}), L=[];
const B2=[[-117.7,0],[117.7,0]],B4=[[-115.9,0],[115.9,0],[0,115.9],[0,-115.9]];
{const k=.2,a=Math.atan2(1,k),w=(t,rx,rz=8)=>cl(t*k,t,rx,rz,a);
L.push({id:'sally',name:'Sally Port',G:R2,bases:B2,cliffs:[w(65,27.5),w(133,18,10)],self:{cliffs:[w(0,28)]},forests:[fo(6.6,33,10.5),fo(-20,42,9),fo(-46,-14,12),fo(-70,84,13),fo(-40,-128,10),fo(-88,-52,9)],
 rivers:[],bridges:[],roads:[[[-117.7,0],[-74,-56],[-20.6,-103],[40,-96],[92,-44],[117.7,0]],[[-117.7,0],[-82,14],[-50,26],[-18,29]]],large:[[-36,52]],small:[[-24,12],[-46,40],[-46,-104],[-22,64],[-44,62],[-28,0]],derricks:[[-70,46],[28,-118]]})}
L.push({id:'narrows',name:'The Narrows',G:R2,bases:B2,cliffs:[cl(-44,-62,17,10,.5)],forests:[fo(-54,34,12),fo(-50,-16,10),fo(-78,-84,13),fo(-34,132,10)],
 self:{rivers:[[[-10,190,6],[-6,142,6],[0,104,5],[9,66,7],[6,32,7.5],[0,0,7.5],[-6,-32,7.5],[-9,-66,7],[0,-104,5],[6,-142,6],[10,-190,6]]]},
 bridges:[[0,104,0,20,12]],roads:[[[-117.7,0],[-78,58],[-40,100],[-10,104],[10,104],[44,98],[84,52],[117.7,0]]],large:[[-25,88]],small:[[-22,118],[-27,-20],[-30,40],[-34,80],[-34,-30]],derricks:[[-24,8],[-78,-46]]});
L.push({id:'strip',name:'No Man’s Strip',G:R2,bases:B2,cliffs:[cl(4,74,13,9,.4)],forests:[fo(-20,36,9),fo(22,30,8),fo(-66,-72,13),fo(-66,16,9),fo(-18,120,10)],
 rivers:[[[-34,190,5],[-38,120,5],[-44,60,5],[-40,14,6],[-44,-34,5],[-50,-84,5],[-46,-140,5],[-44,-190,5]]],bridges:[[-44,60,0,20,12],[-44,-34,0,20,12]],
 roads:[[[-117.7,0],[-84,44],[-60,60],[-28,60],[-2,44],[28,34],[62,34],[96,20],[117.7,0]]],self:{roads:[[[-2,44],[0,20],[0,0],[0,-20],[2,-44]]]},large:[[-13,12]],small:[[14,14],[-14,-4],[-22,20],[22,6]],derricks:[[24,62],[10,112]]});
L.push({id:'overlook',name:'Overlook',G:R2,bases:B2,cliffs:[cl(-82,42,18,14,0,.35,3.6),cl(4,104,17,13,0,-1.6,3.6)],forests:[fo(-50,84,12),fo(-44,-44,12),fo(-94,-58,11),fo(26,52,9)],
 self:{cliffs:[cl(0,0,20,13,.9)]},rivers:[],bridges:[],roads:[[[-117.7,0],[-76,-4],[-44,16],[-12,40],[20,30],[58,-4],[92,-10],[117.7,0]]],large:[[-22,60]],small:[[-34,48],[-60,-22],[6,66],[-30,70],[-12,66]],derricks:[[-84,44],[4,106]]});
L.push({id:'break',name:'Breakthrough',G:R2,bases:B2,cliffs:[cl(-38,25,28,8),cl(0,25,28,8),cl(38,25,28,8),cl(0,62,34,9,Math.PI/2)],forests:[fo(-30,64,11),fo(-72,-86,12),fo(20,128,11),fo(-88,40,8),fo(34,56,9)],rivers:[],bridges:[],
 roads:[[[-117.7,0],[-90,0],[-66,0],[-52,0]]],self:{},large:[[-40,4.24],[-40,-4.24],[-40,12.73],[-40,-12.73],[-26,100]],small:[[24,92],[-52,72],[-36,92],[-18,92]],derricks:[[-14,0],[-10,124]]});
L.push({id:'odd',name:'Odd Neighbours',G:R4,bases:B4,cliffs:[],self:{cliffs:[]},ax:{cliffs:[cl(-90,90,13,9,Math.PI/4)]},forests:[fo(-34,58,10),fo(74,22,9)],rivers:[],
 axr:[[[24,24,5],[42,42,6],[60,60,5],[78,78,6],[105,105,6]]],axb:[[60,60,-Math.PI/4,20,12]],bridges:[],
 roads:[[[-115.9,0],[-70,-8],[-30,0],[0,0]],[[-115.9,0],[-88,44],[-60,60]],[[115.9,0],[92,36],[67,53],[60,60]]],large:[[13,31]],small:[[15,-32],[88,58],[23,38]],derricks:[[66,36]],axd:[[-76,76]]});
// expand by symmetry group; every element of these groups is its own inverse
g.expand=l=>{if(l.o)return l.o;const o={id:l.id,name:l.name,bases:l.bases,cliffs:[],forests:[],rivers:[],bridges:[],roads:[],civ:[]};const s=l.self||{},ax=l.ax||{};
 const ea=(arr,G,f)=>(arr||[]).forEach(x=>G.forEach(T=>f(x,T)));const H=[l.G[0],l.G[1]];
 ea(l.cliffs,l.G,(c,T)=>o.cliffs.push({...c,T}));ea(s.cliffs,[l.G[0]],(c,T)=>o.cliffs.push({...c,T}));ea(ax.cliffs,H,(c,T)=>o.cliffs.push({...c,T}));
 ea(l.forests,l.G,(c,T)=>o.forests.push({...c,T}));
 const riv=(r,T)=>o.rivers.push(r.map(p=>[...T(p),p[2]]));ea(l.rivers,l.G,riv);ea(s.rivers,[l.G[0]],riv);ea(l.axr,H,riv);
 const br=(b,T)=>o.bridges.push([...T(b),b[2],b[3],b[4]]);ea(l.bridges,l.G,br);ea(l.axb,H,br);
 const rd=(r,T)=>o.roads.push(smooth(r).map(T));ea(l.roads,l.G,rd);ea(s.roads,[l.G[0]],rd);
 ea(l.large,l.G,(p,T)=>o.civ.push({k:'L',p:T(p)}));ea(l.small,l.G,(p,T)=>o.civ.push({k:'S',p:T(p)}));ea(l.derricks,l.G,(p,T)=>o.civ.push({k:'D',p:T(p)}));ea(l.axd,H,(p,T)=>o.civ.push({k:'D',p:T(p)}));
 o.rivers=o.rivers.map(smooth);return o};
function smooth(P){const o=[],n=6;for(let i=0;i<P.length-1;i++){const a=P[Math.max(0,i-1)],b=P[i],c=P[i+1],d=P[Math.min(P.length-1,i+2)];for(let j=0;j<n;j++){const t=j/n;o.push(b.map((_,k)=>.5*(2*b[k]+(c[k]-a[k])*t+(2*a[k]-5*b[k]+4*c[k]-d[k])*t*t+(3*b[k]-a[k]-3*c[k]+d[k])*t*t*t)))}}o.push(P[P.length-1]);return o}
const seg=(p,a,b)=>{const x=b[0]-a[0],y=b[1]-a[1],t=Math.max(0,Math.min(1,((p[0]-a[0])*x+(p[1]-a[1])*y)/(x*x+y*y||1)));return[Math.hypot(p[0]-a[0]-x*t,p[1]-a[1]-y*t),t]};
const S=t=>t*t*(3-2*t),clamp=(x,a=0,b=1)=>Math.max(a,Math.min(b,x));
g.riverSdf=(o,p)=>{let m=99;for(const r of o.rivers)for(let i=0;i<r.length-1;i++){const[d,t]=seg(p,r[i],r[i+1]);m=Math.min(m,d-(r[i][2]+(r[i+1][2]-r[i][2])*t))}return m};
g.roadD=(o,p)=>roadK(o,p)[0];g.roadK=(o,p)=>{let m=99,k=null;for(const r of o.roads){const w=r.w||3.4,q=r.bb||(r.bb=[Math.min(...r.map(a=>a[0])),Math.max(...r.map(a=>a[0])),Math.min(...r.map(a=>a[1])),Math.max(...r.map(a=>a[1]))]),e=m+w;if(p[0]<q[0]-e||p[0]>q[1]+e||p[1]<q[2]-e||p[1]>q[3]+e)continue;for(let i=0;i<r.length-1;i++){const d=seg(p,r[i],r[i+1])[0]-(w-3.4);if(d<m){m=d;k=r}}}return[m,k]};g.seg=seg;g.smooth=smooth;
g.brL=(b,p)=>{const c=Math.cos(b[2]),s=Math.sin(b[2]),x=p[0]-b[0],y=p[1]-b[1];return[x*c+y*s,Math.abs(-x*s+y*c)]};
g.baseD=(o,p)=>Math.min(...o.bases.map(b=>Math.hypot(p[0]-b[0],p[1]-b[1])));
// port of CliffRidge::evaluate
g.cliff=(o,p)=>{let h=0,c=false;if(baseD(o,p)<=CLIFFR)return[0,false];for(const k of o.cliffs){const q=k.T(p),x=q[0]-k.u,y=q[1]-k.v,a=Math.cos(k.a),b=Math.sin(k.a),r=Math.hypot((x*a+y*b)/k.rx,(-x*b+y*a)/k.rz);if(r>=1.25)continue;
 let on=false;if(k.ramp!==null){let d=Math.atan2(y,x)-k.ramp;d=Math.atan2(Math.sin(d),Math.cos(d));on=Math.abs(d)<.52}
 if(on)h=Math.max(h,S(clamp(1-clamp((r-.52)/.73)))*k.h);else{h=Math.max(h,S(clamp(1-clamp((r-.68)/.4)))*k.h);if(k.ramp!==null?(r>=.68&&r<1.05):r<.96)c=true}}return[h,c]};
g.forest=(o,p)=>o.forestFn?o.forestFn(p):o.forests.some(f=>{const q=f.T(p),x=q[0]-f.u,y=q[1]-f.v,a=Math.atan2(y,x);return Math.hypot(x,y)<=f.r*(1+.14*Math.sin(a*3)+.08*Math.cos(a*5))});
const FP={L:[5,4],S:[3,3],D:[4,4],M:[6,6],T:[8,8]};g.FP=FP;
g.toW=([u,v])=>[C+.70710678*(u-v),C-.70710678*(u+v)];g.toUV=(x,z)=>[.70710678*((x-C)-(z-C)),-.70710678*((x-C)+(z-C))];
// cells: 0 open 1 road 2 forest 3 cliff 4 water 5 bridge ; occ = building footprints
g.raster=(o,N=C*2)=>{const c=new Uint8Array(N*N),occ=new Uint8Array(N*N),D=o.civ.filter(b=>b.k==='D');for(let z=0;z<N;z++)for(let x=0;x<N;x++){const p=toUV(x+.5,z+.5),i=z*N+x,bd=baseD(o,p);let k=cliff(o,p)[1]?3:0;const s=bd<=DRY?6:riverSdf(o,p);if(s<.35)k=4;
 if(k===0&&s>2.2&&bd>=26&&!D.some(b=>Math.hypot(p[0]-b.p[0],p[1]-b.p[1])<6.5)&&forest(o,p))k=2;if(k!==4&&roadD(o,p)<3.4)k=1;for(const b of o.bridges){const[a,l]=brL(b,p);if(Math.abs(a)<=b[3]/2&&l<=b[4]/2)k=5}c[i]=k}
 for(const b of o.civ){const[X,Z]=toW(b.p),[w,d]=FP[b.k];for(let z=0;z<N;z++)for(let x=0;x<N;x++)if(Math.abs(x+.5-X)<w/2&&Math.abs(z+.5-Z)<d/2)occ[z*N+x]=1}return{c,occ,N}};
g.LAYOUTS=L})(typeof window==='undefined'?globalThis:window);
