(function(g){
let sd=1,W2=181;/* centre to corner of the map */const sized=N=>{setSize(N);W2=181*N/256;return N/256};const rnd=(a=1,b)=>{sd=(sd*16807)%2147483647;const r=sd/2147483647;return b===undefined?r*a:a+r*(b-a)};
const rot=(t)=>{const c=Math.cos(t),s=Math.sin(t);return([u,v])=>[u*c-v*s,u*s+v*c]},id=p=>p,H=Math.hypot,inMap=([u,v],m)=>Math.abs(u)+Math.abs(v)<W2-m*1.414;
const road=(pts,w,kind,T=id)=>{const r=(pts.length>2?smooth(pts):pts).map(T);r.w=w;r.kind=kind;return r};
// derricks per team by map size and team count
const DERRICKS={192:{2:2,3:1,4:1},256:{2:3,3:2,4:2},320:{2:4,3:2,4:3},384:{2:5,3:3,4:3}};
const polar=(r,a)=>[r*Math.cos(a),r*Math.sin(a)];
const fr=k=>H(FP[k][0]/2,FP[k][1]/2);
// keeps a candidate building only if it passes the engine's placement rules for the whole symmetry orbit
function placer(o,G){// opt.loose: three-way symmetry does not fit a square, so leave out copies that fall off the map
 return(k,p,opt={})=>{const orb=G.map(T=>T(p)).filter(q=>!opt.loose||inMap(q,6));if(!orb.length)return false;for(const q of orb){if(!inMap(q,6)||(o.keep&&o.keep(q))||baseD(o,q)<(opt.base||27)||(o.rivers.length&&riverSdf(o,q)<=fr(k)+2.6)||(k!=='D'||!opt.path)&&roadD(o,q)-3.4<=fr(k)+1.25)return false;for(const b of o.bridges){const[a,l]=brL(b,q);if(Math.max(Math.abs(a)-b[3]/2,l-b[4]/2)<fr(k)+1.6)return false}
 for(let x=-1;x<=1;x+=.5)for(let y=-1;y<=1;y+=.5){const W=toW(q),c=[W[0]+x*(FP[k][0]/2+1),W[1]+y*(FP[k][1]/2+1)];if(cliff(o,toUV(...c))[1])return false}
 for(const e of o.civ)if(H(e.p[0]-q[0],e.p[1]-q[1])<fr(k)+fr(e.k)+(opt.gap||1.7))return false}
 for(let i=1;i<orb.length;i++)if(H(orb[0][0]-orb[i][0],orb[0][1]-orb[i][1])<2*fr(k)+1.7)return false;orb.forEach(q=>o.civ.push({k,p:q,c:opt.c}));return true}}
// random places for things every team gets, kept apart from each other
function spots(o,G,count,ok,gap=34){const F=[];for(let i=0;i<40000&&F.length<count*G.length;i++){const p=[rnd(-W2,W2),rnd(-W2,W2)],orb=G.map(T=>T(p));if(!inMap(p,14)||!ok(p)||orb.some((q,j)=>j&&H(q[0]-p[0],q[1]-p[1])<gap)||F.some(f=>H(f[0]-p[0],f[1]-p[1])<gap))continue;F.push(...orb)}
 if(F.length<count*G.length)throw Error('no room for '+count+' spots');return F.filter((_,i)=>i%G.length===0)}
// ---------- Alpine Village, 2 / 3 / 4 teams
function alpine(n,N=256){const s=sized(N),med=N===256,sv=s<1?s**.45:s**.85;sd=med?40+n:40+n+N*7;const G=[...Array(n)].map((_,i)=>rot(i*2*Math.PI/n)),two=n===2,A=(two?36:n===3?41:42)*sv,B=two?60*sv:A,br=(two?117.7:n===3?92.2:115.9)*s,b0=n===3?-Math.PI/2:Math.PI;
 const bases=G.map(T=>T([br*Math.cos(b0),br*Math.sin(b0)]).map(x=>+x.toFixed(4)));const o={bases,cliffs:[],forests:[],rivers:[],bridges:[],roads:[],civ:[],village:p=>H(p[0]/A,p[1]/B)<1};
 const el=t=>[A*Math.cos(t),B*Math.sin(t)];o.rivers.push([...Array(73)].map((_,i)=>[...el(i/72*2*Math.PI),4.6]));
 const am=b0+Math.PI/n,s0=two?B:A;const R=rot(am);
 // bridge over each river arm; large maps get a second one further out
 const ab=s0+38*s,edge=W2/(Math.abs(Math.cos(am))+Math.abs(Math.sin(am))),ab2=s>1?ab+(edge-ab)*.55:0;G.forEach(T=>o.rivers.push(smooth(ab2?[[s0,0,4.6],[s0+18*s,5,4.8],[ab,0,4.6],[(ab+ab2)/2,-5,5],[ab2,0,4.6],[ab2+(edge-ab2)*.6,4,5],[190*s,0,5]]:[[s0,0,4.6],[s0+18*s,5,4.8],[ab,0,4.6],[s0+58*s,-5,5],[s0+90*s,2,5],[190*s,0,5]]).map(q=>[...T(R(q)),q[2]])));
 for(const c of ab2?[ab,ab2]:[ab])G.forEach((T,i)=>{const p=T(R([c,0]));o.bridges.push([...p,am+i*2*Math.PI/n+Math.PI/2,19,10])});
 const ents=two?[-.62,.62]:[0];const inn=[];ents.forEach(e=>{const t=b0+e,p=el(t),nx=Math.cos(t)/A,ny=Math.sin(t)/B,an=Math.atan2(ny,nx);G.forEach((T,i)=>o.bridges.push([...T(p),an+i*2*Math.PI/n,18,10]));const out=[p[0]+Math.cos(an)*15,p[1]+Math.sin(an)*15],ins=[p[0]-Math.cos(an)*13,p[1]-Math.sin(an)*13];inn.push(ins);
  G.forEach(T=>{o.roads.push(road([bases[0],[(bases[0][0]*.55+out[0]*.45)+(two?0:5),(bases[0][1]*.55+out[1]*.45)+(two?e*10:5)],out,p],3,'dirt',T));o.roads.push(road([p,ins],3.2,'brick',T))})});
 // ring road in the village and spokes to the square
 const k=two?.52:.5;const ring=[...Array(49)].map((_,i)=>el(i/48*2*Math.PI).map(x=>x*k));ring.w=2.6;ring.kind='brick';o.roads.push(ring);
 inn.forEach(p=>G.forEach(T=>o.roads.push(road([p,[p[0]*.2,p[1]*.2]],2.6,'brick',T))));
 // outer dirt roads over the river arms, base to base
 for(const c of ab2?[ab,ab2]:[ab])G.forEach(T=>{const bA=bases[0],bB=rot(2*Math.PI/n)(bA),m=R([c,0]),d=am+Math.PI/2,e1=[m[0]-Math.cos(d)*15,m[1]-Math.sin(d)*15],e2=[m[0]+Math.cos(d)*15,m[1]+Math.sin(d)*15];o.roads.push(road([bA,[(bA[0]+e1[0])/2*1.04,(bA[1]+e1[1])/2*1.04],e1,m],3,'dirt',T),road([m,e2,[(bB[0]+e2[0])/2*1.04,(bB[1]+e2[1])/2*1.04],bB],3,'dirt',T))});
 o.square=(two?9:8)*(s<1?.8:s**.5);
 // derricks: small forest clearings with a dirt path to the nearest road
 const L=(r,off)=>[r*Math.cos(b0+off),r*Math.sin(b0+off)];const dz=!med?spots(o,G,DERRICKS[N][n],p=>!o.village(p)&&riverSdf(o,p)>9&&baseD(o,p)>44&&baseD(o,p)<100&&(d=>d>12&&d<26)(roadD(o,p))):two?[L(104,.78),L(104,-.78),[-36,121]]:n===3?[L(99,.6)]:[L(100,.47),L(100,-.47)];o.clear=[];
 dz.forEach(p=>{let best=[1e9];for(const r of o.roads)if(r.kind==='dirt'&&!r.path)for(const q of r){const d=H(q[0]-p[0],q[1]-p[1]);if(d<best[0])best=[d,q]}G.forEach(T=>{const P=T(p);o.civ.push({k:'D',p:P});o.clear.push(P);const a=[p[0]+(best[1][0]-p[0])*.0,p[1]+(best[1][1]-p[1])*.0],mid=[(p[0]+best[1][0])/2+(best[1][1]-p[1])*.14,(p[1]+best[1][1])/2-(best[1][0]-p[0])*.14];const dd=H(mid[0]-p[0],mid[1]-p[1]),st=[p[0]+(mid[0]-p[0])/dd*7.4,p[1]+(mid[1]-p[1])/dd*7.4];const r=road([st,mid,best[1]],2.2,'dirt',T);r.path=1;o.roads.push(r)})});
 // houses
 const put=placer(o,G);const inV=(p,m)=>H(p[0]/(A-m),p[1]/(B-m))<1;let c=0;for(let i=0;i<(med?1500:9000*s)&&c<Math.round((two?14:n===3?9:7)*s*s);i++){const p=[rnd(-A,A),rnd(-B,B)];if(!inV(p,9)||H(...p)<o.square+3)continue;if(put(c<Math.round((two?4:2)*s)?'L':'S',p))c++}
 // forest blobs: spaced clusters, always leaving a lane between neighbours
 const F=[];for(let i=0;i<9000*s*s;i++){const p=[rnd(-W2,W2),rnd(-W2,W2)];if(!inMap(p,2))continue;const r=rnd(10,17),orb=G.map(T=>T(p));if(orb.some((q,j)=>j&&H(q[0]-p[0],q[1]-p[1])<r*2+6)||F.some(f=>H(f[0]-p[0],f[1]-p[1])<(f[2]+r)*.93+2))continue;const ph=rnd(6.28);orb.forEach((q,j)=>F.push([...q,r,ph-j*2*Math.PI/n]))}
 o.forestFn=p=>{if(o.village(p)||baseD(o,p)<28||riverSdf(o,p)<2.8)return false;if(o.clear.some(q=>H(p[0]-q[0],p[1]-q[1])<8.5))return false;if(roadD(o,p)<5)return false;for(const b of o.bridges){const[a,l]=brL(b,p);if(Math.abs(a)<b[3]/2+6&&l<b[4]/2+3)return false}
  let d1=99,d2=99;for(const f of F){const x=p[0]-f[0],y=p[1]-f[1];if(Math.abs(x)>32||Math.abs(y)>32)continue;const a=Math.atan2(y,x)+f[3],d=H(x,y)-f[2]*(1.32+.13*Math.sin(3*a)+.08*Math.cos(5*a));if(d<d1){d2=d1;d1=d}else if(d<d2)d2=d}return d1<0&&d2-d1>4.4};
 return{id:'alpine'+n,size:N,name:'Alpine Village '+n,G,bases,o,biome:'alpine'}}
// ---------- Farmland
function farm(){sized(256);sd=19;const G=[id,rot(Math.PI)],bases=[[-117.7,0],[117.7,0]],o={bases,cliffs:[],forests:[],rivers:[],bridges:[],roads:[],civ:[],fields:[]};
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
g.kit={seed:v=>{sd=v},rnd,rot,road,placer,spots,polar,DERRICKS,fr,sized,inMap:(p,m)=>inMap(p,m)};g.alpine=alpine;g.farm=farm;
g.LAYOUTS.push(alpine(2),alpine(3),alpine(4),farm());
})(typeof window==='undefined'?globalThis:window);
