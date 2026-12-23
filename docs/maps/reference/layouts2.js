(function(g){
let sd=1;const rnd=(a=1,b)=>{sd=(sd*16807)%2147483647;const r=sd/2147483647;return b===undefined?r*a:a+r*(b-a)};
const rot=(t)=>{const c=Math.cos(t),s=Math.sin(t);return([u,v])=>[u*c-v*s,u*s+v*c]},id=p=>p,H=Math.hypot,inMap=([u,v],m)=>Math.abs(u)+Math.abs(v)<181-m*1.414;
const road=(pts,w,kind,T=id)=>{const r=(pts.length>2?smooth(pts):pts).map(T);r.w=w;r.kind=kind;return r};
const fr=k=>H(FP[k][0]/2,FP[k][1]/2);
// keeps a candidate building only if it passes the engine's placement rules for the whole symmetry orbit
function placer(o,G){return(k,p,opt={})=>{const orb=G.map(T=>T(p));for(const q of orb){if(!inMap(q,6)||(o.keep&&o.keep(q))||baseD(o,q)<(opt.base||27)||(o.rivers.length&&riverSdf(o,q)<=fr(k)+2.6)||(k!=='D'||!opt.path)&&roadD(o,q)-3.4<=fr(k)+1.25)return false;for(const b of o.bridges){const[a,l]=brL(b,q);if(Math.max(Math.abs(a)-b[3]/2,l-b[4]/2)<fr(k)+1.6)return false}
 for(let x=-1;x<=1;x+=.5)for(let y=-1;y<=1;y+=.5){const W=toW(q),c=[W[0]+x*(FP[k][0]/2+1),W[1]+y*(FP[k][1]/2+1)];if(cliff(o,toUV(...c))[1])return false}
 for(const e of o.civ)if(H(e.p[0]-q[0],e.p[1]-q[1])<fr(k)+fr(e.k)+1.7)return false}
 for(let i=1;i<orb.length;i++)if(H(orb[0][0]-orb[i][0],orb[0][1]-orb[i][1])<2*fr(k)+1.7)return false;orb.forEach(q=>o.civ.push({k,p:q,c:opt.c}));return true}}
// ---------- Alpine Village, 2 / 3 / 4 teams
function alpine(n){sd=40+n;const G=[...Array(n)].map((_,i)=>rot(i*2*Math.PI/n)),two=n===2,A=two?36:n===3?41:42,B=two?60:A,br=two?117.7:n===3?92.2:115.9,b0=n===3?-Math.PI/2:Math.PI;
 const bases=G.map(T=>T([br*Math.cos(b0),br*Math.sin(b0)]).map(x=>+x.toFixed(4)));const o={bases,cliffs:[],forests:[],rivers:[],bridges:[],roads:[],civ:[],village:p=>H(p[0]/A,p[1]/B)<1};
 const el=t=>[A*Math.cos(t),B*Math.sin(t)];o.rivers.push([...Array(73)].map((_,i)=>[...el(i/72*2*Math.PI),4.6]));
 const am=b0+Math.PI/n,s0=two?B:A;const R=rot(am);G.forEach(T=>o.rivers.push(smooth([[s0,0,4.6],[s0+18,5,4.8],[s0+38,0,4.6],[s0+58,-5,5],[s0+90,2,5],[190,0,5]]).map(q=>[...T(R(q)),q[2]])));
 const ab=s0+38;G.forEach((T,i)=>{const p=T(R([ab,0]));o.bridges.push([...p,am+i*2*Math.PI/n+Math.PI/2,19,10])});
 const ents=two?[-.62,.62]:[0];const inn=[];ents.forEach(e=>{const t=b0+e,p=el(t),nx=Math.cos(t)/A,ny=Math.sin(t)/B,an=Math.atan2(ny,nx);G.forEach((T,i)=>o.bridges.push([...T(p),an+i*2*Math.PI/n,18,10]));const out=[p[0]+Math.cos(an)*15,p[1]+Math.sin(an)*15],ins=[p[0]-Math.cos(an)*13,p[1]-Math.sin(an)*13];inn.push(ins);
  G.forEach(T=>{o.roads.push(road([bases[0],[(bases[0][0]*.55+out[0]*.45)+(two?0:5),(bases[0][1]*.55+out[1]*.45)+(two?e*10:5)],out,p],3,'dirt',T));o.roads.push(road([p,ins],3.2,'brick',T))})});
 // ring road in the village and spokes to the square
 const k=two?.52:.5;const ring=[...Array(49)].map((_,i)=>el(i/48*2*Math.PI).map(x=>x*k));ring.w=2.6;ring.kind='brick';o.roads.push(ring);
 inn.forEach(p=>G.forEach(T=>o.roads.push(road([p,[p[0]*.2,p[1]*.2]],2.6,'brick',T))));
 // outer dirt roads over the river arms, base to base
 G.forEach(T=>{const bA=bases[0],bB=rot(2*Math.PI/n)(bA),m=R([ab,0]),d=am+Math.PI/2,e1=[m[0]-Math.cos(d)*15,m[1]-Math.sin(d)*15],e2=[m[0]+Math.cos(d)*15,m[1]+Math.sin(d)*15];o.roads.push(road([bA,[(bA[0]+e1[0])/2*1.04,(bA[1]+e1[1])/2*1.04],e1,m],3,'dirt',T),road([m,e2,[(bB[0]+e2[0])/2*1.04,(bB[1]+e2[1])/2*1.04],bB],3,'dirt',T))});
 o.square=two?9:8;
 // derricks: small forest clearings with a dirt path to the nearest road
 const L=(r,off)=>[r*Math.cos(b0+off),r*Math.sin(b0+off)];const dz=two?[L(104,.78),L(104,-.78),[-36,121]]:n===3?[L(99,.6)]:[L(100,.47),L(100,-.47)];o.clear=[];
 dz.forEach(p=>{let best=[1e9];for(const r of o.roads)if(r.kind==='dirt'&&!r.path)for(const q of r){const d=H(q[0]-p[0],q[1]-p[1]);if(d<best[0])best=[d,q]}G.forEach(T=>{const P=T(p);o.civ.push({k:'D',p:P});o.clear.push(P);const a=[p[0]+(best[1][0]-p[0])*.0,p[1]+(best[1][1]-p[1])*.0],mid=[(p[0]+best[1][0])/2+(best[1][1]-p[1])*.14,(p[1]+best[1][1])/2-(best[1][0]-p[0])*.14];const dd=H(mid[0]-p[0],mid[1]-p[1]),st=[p[0]+(mid[0]-p[0])/dd*7.4,p[1]+(mid[1]-p[1])/dd*7.4];const r=road([st,mid,best[1]],2.2,'dirt',T);r.path=1;o.roads.push(r)})});
 // houses
 const put=placer(o,G);const inV=(p,m)=>H(p[0]/(A-m),p[1]/(B-m))<1;let c=0;for(let i=0;i<1500&&c<(two?14:n===3?9:7);i++){const p=[rnd(-A,A),rnd(-B,B)];if(!inV(p,9)||H(...p)<o.square+3)continue;if(put(c<(two?4:2)?'L':'S',p))c++}
 // forest blobs: spaced clusters, always leaving a lane between neighbours
 const F=[];for(let i=0;i<9000;i++){const p=[rnd(-181,181),rnd(-181,181)];if(!inMap(p,2))continue;const r=rnd(10,17),orb=G.map(T=>T(p));if(orb.some((q,j)=>j&&H(q[0]-p[0],q[1]-p[1])<r*2+6)||F.some(f=>H(f[0]-p[0],f[1]-p[1])<(f[2]+r)*.93+2))continue;const ph=rnd(6.28);orb.forEach((q,j)=>F.push([...q,r,ph-j*2*Math.PI/n]))}
 o.forestFn=p=>{if(o.village(p)||baseD(o,p)<28||riverSdf(o,p)<2.8)return false;if(o.clear.some(q=>H(p[0]-q[0],p[1]-q[1])<8.5))return false;if(roadD(o,p)<5)return false;for(const b of o.bridges){const[a,l]=brL(b,p);if(Math.abs(a)<b[3]/2+6&&l<b[4]/2+3)return false}
  let d1=99,d2=99;for(const f of F){const x=p[0]-f[0],y=p[1]-f[1];if(Math.abs(x)>32||Math.abs(y)>32)continue;const a=Math.atan2(y,x)+f[3],d=H(x,y)-f[2]*(1.32+.13*Math.sin(3*a)+.08*Math.cos(5*a));if(d<d1){d2=d1;d1=d}else if(d<d2)d2=d}return d1<0&&d2-d1>4.4};
 return{id:'alpine'+n,name:'Alpine Village '+n,G,bases,o,biome:'alpine'}}
// ---------- Urban Desert
function city(){sd=77;const G=[id,rot(Math.PI)],bases=[[-117.7,0],[117.7,0]],o={bases,cliffs:[],forests:[],rivers:[],bridges:[],roads:[],civ:[]};const w=(x,z)=>toUV(128+x,128+z);
 for(const s of[1,-1])o.cliffs.push({T:id,...(([u,v])=>({u,v}))(w(32*s,32*s)),rx:19,rz:19,a:0,ramp:s>0?-Math.PI/2:Math.PI/2,h:3.8});
 const hill=(x,z)=>H(x-32,z-32)<27||H(x+32,z+32)<27,baseC=(x,z)=>H(x+83.2,z-83.2)<27||H(x-83.2,z+83.2)<27;
 const line=(f,maj)=>{let st=null;for(let t=-127;t<=127;t++){const[x,z]=f(t);const ok=maj||(!hill(x,z)&&!baseC(x,z));if(ok&&st===null)st=t;if((!ok||t===127)&&st!==null){if(t-st>8)o.roads.push(road([w(...f(st)),w(...f(ok?t:t-1))],maj?4.6:2.6,maj?'avenue':'street'));st=null}}};
 for(const c of[-64,0,64]){line(t=>[c,t],1);line(t=>[t,c],1)}for(const c of[-96,-32,32,96]){line(t=>[c,t]);line(t=>[t,c])}
 o.keep=q=>o.cliffs.some(k=>{const y=(q[1]-k.v)*Math.sin(k.ramp),x=Math.abs(q[0]-k.u);return y>0&&y<44&&x<6+y*.35});o.roads.push(...o.cliffs.map(k=>road([[0,k.v+Math.sin(k.ramp)*6],[0,k.v+Math.sin(k.ramp)*45]],2.6,'street')));const put=placer(o,G),squares=[];o.squares=squares;
 const blk=[];for(let i=-4;i<4;i++)for(let j=-4;j<4;j++)blk.push([i*32+16,j*32+16]);
 const isSq=(x,z)=>{const a=[[-48,16],[80,48],[16,-80],[48,112],[112,16]];return a.some(q=>(q[0]===x&&q[1]===z)||(q[0]===-x&&q[1]===-z))};
 const der=[[48,-16],[16,80],[-80,-48],[-112,-16]];
 der.forEach(([x,z])=>{const y=H(x,z)<60?[x-6.5,z+6.5]:[x,z];o._d=put('D',w(...y))});
 for(const[x,z]of blk){if(x+z*1000<0)continue;if(isSq(x,z)){squares.push(w(x,z),w(-x,-z));continue}
  if(der.some(q=>(q[0]===x&&q[1]===z)||(q[0]===-x&&q[1]===-z)&&H(x,z)>60)){for(const a of[-8.5,8.5])for(const b of[-8.5,8.5])put('S',w(x+a,z+b));continue}
  const d=H(x,z);if(d<72){const m=rnd()<.5?1:-1;const jx=((x%64)+64)%64===16?1:-1,jz=((z%64)+64)%64===16?1:-1;put('T',w(x+jx-4.75,z+jz-4.75*m));put('T',w(x+jx+4.75,z+jz+4.75*m));for(const q of[-1,1]){const P=w(x+6.4*q,z-6.4*q*m);put('M',P)||put('L',P)||put('S',w(x+7.4*q,z-7.4*q*m))}if(H(Math.abs(x)-32,Math.abs(z)-32)<24&&x*z>0)for(let i=0;i<30;i++)put(i<12?'L':'S',w(x+rnd(-9,9),z+rnd(-9,9)))}
  else if(d<104){for(const a of[-5.8,5.8])for(const b of[-5.8,5.8]){const M=rnd()<.6;put(M?'M':'L',w(x+a,z+b))||put('S',w(x+a*1.2,z+b*1.2))}}
  else for(const a of[-7.6,0,7.6])for(const b of[-7.6,0,7.6])if((a||b)&&rnd()<.96)put(rnd()<.3?'L':'S',w(x+a+rnd(-.5,.5),z+b+rnd(-.5,.5)))}
 for(const[x,z]of[[64,28],[28,64]])0;
 return{id:'city',name:'Urban Desert',G,bases,o,biome:'city'}}
// ---------- Farmland
function farm(){sd=19;const G=[id,rot(Math.PI)],bases=[[-117.7,0],[117.7,0]],o={bases,cliffs:[],forests:[],rivers:[],bridges:[],roads:[],civ:[],fields:[]};
 const lake=p=>G.forEach(T=>o.rivers.push(smooth(p).map(q=>[...T(q),q[2]])));
 lake([[-16,44,6],[-6,50,11],[8,52,12],[18,46,6]]);lake([[-84,-58,5],[-76,-64,9],[-66,-66,6]]);lake([[34,112,4],[28,120,8],[22,130,5]]);
 const rd=(p,w=2.8)=>G.forEach(T=>o.roads.push(road(p,w,'dirt',T)));
 rd([[-117.7,0],[-86,10],[-56,4],[-26,14],[0,0]],3.4);rd([[-86,10],[-74,38],[-44,72],[-20,84],[14,82],[34,75],[48,62]]);rd([[-20,84],[-16,110],[-4,140]],2.4);rd([[-56,4],[-52,-26],[-42,-46],[-48,-62]],2.4);
 const der=[[-52,42],[-62,-88],[4,102]];const put=placer(o,G);der.forEach(p=>put('D',p));
 // farmsteads, then lone houses
 [[-44,54],[-94,46],[-32,-28],[-28,96],[-62,-36],[-24,30]].forEach(([u,v],i)=>{put('L',[u,v],{c:'barn'});put('S',[u+8,v+4]);put('S',[u-4,v-9]);if(i%2)put('S',[u+4,v+10])});let c=0;for(let i=0;i<600&&c<9;i++)if(put('S',[rnd(-130,0),rnd(-120,120)]))c++;
 const F=[[-98,66,11],[-22,-62,12],[-48,104,12],[-84,-28,9],[-14,-108,11],[-138,26,9],[-62,72,8],[-4,24,7],[-108,-54,10],[-40,24,6]];const FF=[];F.forEach(f=>G.forEach((T,j)=>FF.push([...T([f[0],f[1]]),f[2],j*Math.PI])));
 o.forestFn=p=>{if(baseD(o,p)<27||roadD(o,p)<5||o.rivers.length&&riverSdf(o,p)<2.3)return false;if(o.civ.some(b=>Math.abs(p[0]-b.p[0])<6&&Math.abs(p[1]-b.p[1])<6))return false;return FF.some(f=>{const x=p[0]-f[0],y=p[1]-f[1];if(Math.abs(x)>17||Math.abs(y)>17)return false;const a=Math.atan2(y,x)+f[3];return H(x,y)<f[2]*(1+.16*Math.sin(3*a+f[2])+.1*Math.cos(5*a))})};
 const fl=[[-72,24,24,13,.1,'grain'],[-66,-14,24,17,-.15,'corn'],[-30,-8,26,15,.1,'grain'],[-78,56,20,14,.75,'corn'],[-28,66,16,11,.3,'grain'],[-40,128,18,11,-.5,'grain'],[-96,-76,17,13,-.8,'grain'],[-38,-84,22,15,.2,'corn'],[-10,-34,20,13,.2,'grain'],[-44,-114,16,12,.6,'grain'],[-128,50,14,10,.8,'grain'],[-126,-42,15,12,-.8,'corn'],[-4,76,17,8,0,'corn'],[-68,96,15,11,.8,'grain'],[12,128,13,10,.2,'corn'],[-8,-134,17,12,0,'grain']];
 fl.forEach(f=>G.forEach((T,j)=>o.fields.push([...T([f[0],f[1]]),f[2],f[3],f[4]+j*Math.PI,f[5]])));
 o.crop=p=>{for(const f of o.fields){const x=p[0]-f[0],y=p[1]-f[1],c=Math.cos(f[4]),s=Math.sin(f[4]),a=x*c+y*s,b=-x*s+y*c;if(Math.abs(a)<f[2]*.8&&Math.abs(b)<f[3]*.82){if(baseD(o,p)<27||roadD(o,p)<4.4||riverSdf(o,p)<4||o.forestFn(p)||o.civ.some(q=>Math.abs(p[0]-q.p[0])<5&&Math.abs(p[1]-q.p[1])<5))return null;return[f[5],b]}}return null};
 return{id:'farm',name:'Farmland',G,bases,o,biome:'temp'}}
g.LAYOUTS.push(alpine(2),alpine(3),alpine(4),city(),farm());
})(typeof window==='undefined'?globalThis:window);
