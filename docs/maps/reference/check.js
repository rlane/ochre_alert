require('./layouts.js');require('./layouts2.js');require('./layouts3.js');const fs=require('fs');const only=process.argv[2];const O8=[[1,0],[-1,0],[0,1],[0,-1],[.707,.707],[.707,-.707],[-.707,.707],[-.707,-.707]];
const res={};
for(const l of LAYOUTS){if(only&&only!==l.id)continue;const o=expand(l),{c,occ,N}=raster(o);const err=[];
 let as=0;for(let z=0;z<N;z++)for(let x=0;x<N;x++){const i=z*N+x,j=(N-1-z)*N+N-1-x;if(c[i]!==c[j]||(l.G.length===4&&!l.o&&c[i]!==c[z*N+N-1-x]))as++}
 const pass=(k,x,z,oc)=>{if(x<1.5||z<1.5||x>N-1.5||z>N-1.5)return false;const i=(z|0)*N+(x|0),t=c[i];return!(t===3||t===4||(t===2&&k==='T')||(oc&&occ[i]))};
 const grid=(k,oc=true,blk)=>{const r=k==='T'?1.25:.55,g=new Uint8Array(N*N);for(let z=0;z<N;z++)for(let x=0;x<N;x++){const X=x+.5,Z=z+.5;if(blk&&Math.hypot(X-blk[0],Z-blk[1])<blk[2])continue;g[z*N+x]=pass(k,X,Z,oc)&&O8.every(d=>pass(k,X+d[0]*r,Z+d[1]*r,oc))?1:0}return g};
 const V={T:t=>5.4*(t===1||t===5?1.28:1),I:t=>4*(t===1||t===5?1.2:t===2?.85:1),E:t=>3.6*(t===1||t===5?1.2:t===2?.85:1)};
 const dij=(g,k,s)=>{const d=new Float64Array(N*N).fill(1e9),pr=new Int32Array(N*N).fill(-1),h=[];const push=(a,i)=>{h.push([a,i]);let q=h.length-1;while(q){const p=q-1>>1;if(h[p][0]<=h[q][0])break;[h[p],h[q]]=[h[q],h[p]];q=p}};const pop=()=>{const t=h[0],e=h.pop();if(h.length){h[0]=e;let q=0;for(;;){let m=q;for(const n of[2*q+1,2*q+2])if(n<h.length&&h[n][0]<h[m][0])m=n;if(m===q)break;[h[m],h[q]]=[h[q],h[m]];q=m}}return t};
  const[X,Z]=toW(s),i0=(Z|0)*N+(X|0);d[i0]=0;push(0,i0);while(h.length){const[a,i]=pop();if(a>d[i])continue;const x=i%N,z=i/N|0;for(let q=-1;q<2;q++)for(let r=-1;r<2;r++){if(!q&&!r)continue;const a2=x+q,b2=z+r;if(a2<0||b2<0||a2>=N||b2>=N)continue;const j=b2*N+a2;if(!g[j])continue;if(q&&r&&(!g[z*N+a2]||!g[b2*N+x]))continue;const w=a+Math.hypot(q,r)/V[k](c[j]);if(w<d[j]-1e-9){d[j]=w;pr[j]=i;push(w,j)}}}return{d,pr}};
 const at=(r,p)=>{const[X,Z]=toW(p);let m=1e9;for(let q=-4;q<5;q++)for(let w=-4;w<5;w++){const i=((Z|0)+q)*N+(X|0)+w;if(r.d[i]<m)m=r.d[i]}return m};
 const path=(r,p)=>{const[X,Z]=toW(p);let i=(Z|0)*N+(X|0);const o=[];while(i>=0){o.push([i%N+.5,(i/N|0)+.5]);i=r.pr[i]}return o.reverse()};
 const A=o.bases[0],gT=grid('T'),gI=grid('I'),rT=dij(gT,'T',A),rI=dij(gI,'I',A);const m={targets:[]};
 for(const b of o.bases.slice(1)){const t=at(rT,b),p=path(rT,b),q=path(rI,b);const free=c.map((t,i)=>gT[i]);
  let nar=99,np;for(const s of p.slice(20,-20)){let r=0;out:for(r=1;r<30;r+=.5)for(let a=0;a<32;a++){const x=s[0]+Math.cos(a/32*6.283)*r,z=s[1]+Math.sin(a/32*6.283)*r;if(!pass('T',x,z,true))break out}if(r<nar){nar=r;np=s}}
  const mid=p[p.length>>1],alt=at(dij(grid('T',true,[np[0],np[1],nar+4]),'T',A),b);const len=a=>a.slice(1).reduce((s,x,i)=>s+Math.hypot(x[0]-a[i][0],x[1]-a[i][1]),0);
  const smp=a=>a.filter((_,i)=>i%6===0||i===a.length-1).map(s=>toUV(...s).map(n=>+n.toFixed(1)));
  m.targets.push({to:b,tank:+t.toFixed(1),tankLen:Math.round(len(p)),inf:+at(rI,b).toFixed(1),infLen:Math.round(len(q)),heli:+(Math.hypot(A[0]-b[0],A[1]-b[1])/10.5).toFixed(1),choke:Math.round(nar*2),chokeAt:toUV(...np).map(Math.round),alt:alt>1e8?null:+alt.toFixed(1),tp:smp(p),ip:smp(q)})}
 if(l.id==='break'){const r=dij(grid('T',false),'T',A);m.openTank=+at(r,o.bases[1]).toFixed(1);const p=path(r,o.bases[1]);m.openPath=p.filter((_,i)=>i%6===0).map(s=>toUV(...s).map(Math.round));m.vaultSealedToTanks=at(rT,[0,6])>1e8;m.vaultInf=+at(rI,[0,6]).toFixed(1)}
 const X={sally:[[20.6,103],[-20.6,-103]],narrows:[[0,104],[0,-104]],strip:[[-44,60],[-44,-34],[44,-60],[44,34]],break:[[0,75],[0,-75]]}[l.id];
 const reach=(k,bl)=>{const g=grid(k);for(let z=0;z<N;z++)for(let x=0;x<N;x++){const p=toUV(x+.5,z+.5);if(bl.some(b=>Math.hypot(p[0]-b[0],p[1]-b[1])<b[2]))g[z*N+x]=0}const t=at(dij(g,k,A),o.bases[1]);return t>1e8?null:+t.toFixed(1)};
 if(X&&l.id!=='break'){const w=X.map(p=>[...p,l.id==='sally'?22:14]);m.cross={all:reach('T',w),each:w.map((_,i)=>reach('T',[w[i]]))}}
 if(l.id==='sally')m.doorsShut=reach('I',[[6.6,33,18],[-6.6,-33,18]]);
 if(l.id==='break'){const g=occ.slice();for(const q of[[-40,4.24],[40,-4.24]]){const[U,W]=toW(q);for(let z=0;z<N;z++)for(let x=0;x<N;x++)if(Math.abs(x+.5-U)<2.5&&Math.abs(z+.5-W)<2)occ[z*N+x]=0}m.oneBlockEach=reach('T',[]);occ.set(g)}
 const rE=o.bases.map(b=>dij(gI,'E',b));m.derricks=o.civ.filter(b=>b.k==='D').map(b=>({p:b.p.map(Math.round),t:rE.map(r=>{let m=1e9;const[X,Z]=toW(b.p);for(let q=-5;q<6;q++)for(let w=-5;w<6;w++)m=Math.min(m,r.d[((Z|0)+q)*N+(X|0)+w]??1e9);return m>1e8?null:Math.round(m)})}));
 // placement legality, as in find_clear_civilian_site
 o.civ.forEach((b,i)=>{const[X,Z]=toW(b.p),[w,d]=FP[b.k],fr=Math.hypot(w/2,d/2),bad=[];if(baseD(o,b.p)<24)bad.push('spawn');if(riverSdf(o,b.p)<=fr+2.5)bad.push('river');if(roadD(o,b.p)-3.4<=fr+1.2)bad.push('road');for(const q of o.bridges){const[a,L]=brL(q,b.p);if(Math.max(Math.abs(a)-q[3]/2,L-q[4]/2)<fr+1.5)bad.push('bridge')}
  for(let z=Math.floor(Z-d/2-.5);z<=Math.floor(Z+d/2+.5);z++)for(let x=Math.floor(X-w/2-.5);x<=Math.floor(X+w/2+.5);x++)if(c[z*N+x]!==0)bad.push('cell'+c[z*N+x]);o.civ.forEach((e,j)=>{if(j<=i)return;const f=Math.hypot(FP[e.k][0]/2,FP[e.k][1]/2);if(Math.hypot(b.p[0]-e.p[0],b.p[1]-e.p[1])<fr+f+1.6)bad.push('near '+e.k)});if(bad.length)err.push(b.k+b.p.map(Math.round)+':'+[...new Set(bad)])});
 let op=0,al=0,fr=0,n=0;for(let z=0;z<N;z++)for(let x=0;x<N;x++){const i=z*N+x,p=toUV(x+.5,z+.5);n++;if(c[i]===2)fr++;if(Math.hypot(p[0]-A[0],p[1]-A[1])<45){al++;if(c[i]===0&&!occ[i])op++}}
 {let a=0,b=0;for(let i=0;i<N*N;i++)if(gT[i]){a++;if(rT.d[i]<1e8)b++}m.reach=Math.round(b/a*1000)/10}if(l.id==='farm'&&as){const k={};for(let i=0;i<N*N;i++){const j=N*N-1-i;if(c[i]!==c[j]){const q=c[i]+'/'+c[j];k[q]=(k[q]||0)+1}}console.log(k)}
 if(o.village){let a=0,b=0;for(let z=0;z<N;z++)for(let x=0;x<N;x++){const p=toUV(x+.5,z+.5),t=c[z*N+x];if(o.village(p)||baseD(o,p)<28||t===4)continue;a++;if(t===2)b++}console.log('country forest %',Math.round(b/a*100))}
 if(l.id==='city')console.log('hilltops by tank',o.cliffs.map(k=>at(rT,[k.u,k.v]).toFixed(0)));
 m.buildable=Math.round(op/al*100);m.forest=Math.round(fr/n*100);m.asym=as;res[l.id]=m;
 m.civ=o.civ.reduce((a,b)=>(a[b.k]=(a[b.k]||0)+1,a),{});if(o.crop){let q=0;for(let z=0;z<N;z++)for(let x=0;x<N;x++)if(c[z*N+x]===0&&o.crop(toUV(x+.5,z+.5)))q++;m.crop=Math.round(q/n*100)}
 console.log('\n'+l.name,JSON.stringify(m.civ),'crop',m.crop,'asym',as,'build%',m.buildable,'forest%',m.forest,'reach%',m.reach,err.length?'ILLEGAL '+err.join(' | '):'legal');m.targets.forEach(t=>console.log(' ',t.to.map(Math.round)+'',`tank ${t.tank}s/${t.tankLen} inf ${t.inf}s/${t.infLen} heli ${t.heli}s choke ${t.choke}@${t.chokeAt} blocked→${t.alt}`));console.log('  der',m.derricks.map(d=>d.p+':'+d.t.join('/')).join('  '));if(m.openTank)console.log('  open',m.openTank,'sealed',m.vaultSealedToTanks,'infvault',m.vaultInf)}
if(1)console.log(JSON.stringify(Object.values(res).slice(-1).map(m=>({cross:m.cross,doors:m.doorsShut,one:m.oneBlockEach}))));

