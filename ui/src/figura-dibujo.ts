// @ts-nocheck
// Generado por scripts/figura.py a partir de docs/maqueta.html: no editar a mano.
/* ---------- Muñeco: se dan cadera, tronco, pies y manos; rodillas y codos salen por cinemática inversa ---------- */
export const C={paint:'#f5f1e4',far:'#86aaa8',deep:'#103639',f:'#ff8350',fFar:'#b9694b',c:'#f8cc4a',cFar:'#b3a052',p:'#a6daf5',sombra:'#103639aa',zap:'#3f9a96',zapFar:'#5f8784'};
const mix=(a,b,k)=>Array.isArray(a)?a.map((v,i)=>mix(v,b[i],k)):a+(b-a)*k;
const ease=x=>x<0?0:x>1?1:x*x*(3-2*x);
const rep=t=>t<.42?ease(t/.42):t<.52?1:t<.88?1-ease((t-.52)/.36):0;
// pose: h cadera, t ángulo del tronco, c cabeza, fn/ff tobillos, an/af ángulo del pie, mn/mf manos
const P=(h,t,c,fn,ff,an,af,mn,mf=mn)=>({h,t,c,fn,ff,an,af,mn,mf});
const lerp=(a,b)=>t=>{const k=rep(t),o={};for(const q in a)o[q]=mix(a[q],b[q],k);return o};
// recorrido cerrado y suave que pasa por [momento, x, y, ángulo]
const ciclo=K=>t=>{t=(t%1+1)%1;const n=K.length,at=i=>{const v=K[(i%n+n)%n],w=Math.floor(i/n);return[v[0]+w,...v.slice(1)]};let i=0;while(i<n-1&&K[i+1][0]<=t)i++;if(t<K[0][0])i=-1;
 const a=at(i-1),b=at(i),c=at(i+1),d=at(i+2),H=c[0]-b[0],u=(t-b[0])/H,q=u*u,r=q*u;return[1,2,3].map(j=>{const m=(c[j]-a[j])/(c[0]-a[0])*H,w=(d[j]-b[j])/(d[0]-b[0])*H;return(2*r-3*q+1)*b[j]+(r-2*q+u)*m+(3*q-2*r)*c[j]+(r-q)*w})};
const ANDA=ciclo([[0,58,15,17],[.1,42,11,0],[.34,-10,11,0],[.52,-50,19,-24],[.64,-57,38,-46],[.79,-4,33,-18],[.92,48,23,13]]);
const CORRE=ciclo([[0,36,16,8],[.14,0,11,0],[.3,-50,17,-26],[.42,-78,50,-70],[.56,-60,88,-88],[.72,8,82,-42],[.88,54,42,2]]);
const CUESTA=.06;
const marcha=(F,hy,bob,lean,br)=>t=>{const a=F(t),b=F(t+.5),w=Math.cos(t*2*Math.PI),z=q=>[[q[0],q[1]+q[0]*CUESTA],q[2]+CUESTA*57],m=s=>br?[30-s*46,252-s*22]:[14-s*54,220+(s<0?20:6)*Math.abs(s)];
 return P([0,hy+Math.sin(t*4*Math.PI+(br?2.4:-.6))*bob],lean,lean+4,z(a)[0],z(b)[0],z(a)[1],z(b)[1],m(w),m(-w))};
// Pasa por varias posturas seguidas, sin parones (Catmull-Rom). `u`, de 0 a 1.
const pasa=K=>u=>{const x=Math.max(0,Math.min(1,u))*(K.length-1),i=Math.min(K.length-2,Math.floor(x)),f=x-i,at=n=>K[Math.max(0,Math.min(K.length-1,n))],o={};
 const c=(a,b,d,e)=>Array.isArray(b)?b.map((_,n)=>c(a[n],b[n],d[n],e[n])):b+.5*f*(d-a+f*(2*a-5*b+4*d-e+f*(3*(b-d)+e-a)));
 for(const q in K[0])o[q]=c(at(i-1)[q],at(i)[q],at(i+1)[q],at(i+2)[q]);return o};
// De sentado (0) a de pie (1): primero se echa el cuerpo hacia delante, luego se despega y al final se endereza.
const levanta=pasa([P([-66,114],92,90,[22,11],[10,11],0,0,[-6,152]),P([-64,114],70,82,[22,11],[10,11],0,0,[24,176]),P([-46,130],54,76,[22,11],[10,11],0,0,[52,186]),P([-16,172],64,82,[22,11],[10,11],0,0,[44,212]),P([8,208],88,90,[22,11],[10,11],0,0,[24,212])]);
export const EX={
 sentadilla:{n:'Sentadillas',v:[330,405],s:3.4,on:['quad','glut'],ba:'Baja',su:'Sube',f:lerp(P([0,208],90,90,[6,11],[-8,11],0,0,[34,212]),P([-76,96],56,74,[6,11],[-8,11],0,0,[126,206]))},
 flexion:{n:'Flexiones',v:[480,235],s:3.2,on:['tri','pec'],ba:'Baja',su:'Empuja',f:lerp(P([-2,95],20,34,[-193,37],[-194,37],-48,-48,[117,9]),P([9,39],4,24,[-193,37],[-194,37],-48,-48,[117,9]))},
 plancha:{n:'Plancha',v:[490,190],s:4,on:['abd','glut'],ba:'Aguanta',su:'Aguanta',f:lerp(P([-9,57],9,20,[-207,37],[-209,37],-48,-48,[180,10]),P([-9,61],7,20,[-207,37],[-209,37],-48,-48,[180,10]))},
 zancada:{n:'Zancadas',v:[370,400],s:3.6,on:['quad','glut'],ba:'Baja',su:'Sube',f:lerp(P([-6,188],90,90,[76,11],[-95,37],0,-52,[14,200]),P([-16,108],87,88,[76,11],[-95,37],0,-52,[4,120]))},
 puente:{n:'Puente de glúteos',v:[420,205],s:3.4,on:['fem','glut'],ba:'Sube',su:'Baja',f:lerp(P([15,27],180,174,[98,11],[92,11],0,0,[21,13]),P([0,84],208,174,[98,11],[92,11],0,0,[21,13]))},
 cinta:{n:'Caminar',v:[430,420],s:1.1,on:['quad','gem'],cd:1,vel:230,ba:'Camina',su:'Camina',prop:'cinta',f:marcha(ANDA,202,3,86,0)},
 correr:{n:'Correr',v:[430,420],s:.7,on:['quad','gem'],cd:1,vel:270,ba:'Corre',su:'Corre',prop:'cinta',f:marcha(CORRE,196,8,79,1)},
 bici:{n:'Bicicleta',v:[440,405],s:.95,on:['quad','gem'],cd:1,ba:'Pedalea',su:'Pedalea',prop:'bici',f:t=>{const a=-t*2*Math.PI,p=q=>[48+32*Math.cos(q),84+32*Math.sin(q)],g=q=>-12+Math.sin(q+.6)*13;return P([-36,206],60,78,p(a),p(a+Math.PI),g(a),g(a+Math.PI),[128,258],[134,258])}},
 // Reposo, con el brazo en la mesa, de cerca, de pie y en la báscula. `o`: centro de la vista; `m`: puntos numerados.
 reposo:{n:'Reposo',v:[400,405],o:[25,0],s:5,on:[],prop:'mesa',m:[[-112,205],[34,-2],[-8,150]],f:lerp(P([-66,114],94,88,[30,11],[18,11],0,0,[-2,150]),P([-66,114],94,86,[30,11],[18,11],0,0,[-2,152]))},
 tension:{n:'Tensión',v:[400,405],o:[25,0],s:5,on:[],prop:'mesa',cuff:1,m:[[-112,205],[34,-2],[22,192]],f:lerp(P([-66,114],94,90,[30,11],[18,11],0,0,[34,182],[-2,150]),P([-66,114],94,88,[30,11],[18,11],0,0,[34,182],[-2,152]))},
 manguito:{n:'Manguito',v:[260,200],o:[15,118],s:5,on:[],prop:'mesa',cuff:1,m:[[-88,226],[-30,208],[20,192]],f:lerp(P([-66,114],94,90,[30,11],[18,11],0,0,[34,182],[-2,150]),P([-66,114],94,88,[30,11],[18,11],0,0,[34,182],[-2,152]))},
 peso:{n:'Peso',v:[330,425],s:5,on:[],prop:'bascula',pies:1,m:[[36,400],[32,226],[58,34]],f:lerp(P([0,222],91,90,[8,27],[-4,27],0,0,[12,228]),P([0,222],90,89,[8,27],[-4,27],0,0,[12,230]))},
 // Ejercicios que no están en la maqueta.
 sentarse:{n:'Levantarse de la silla',v:[330,405],s:4.4,on:['quad','glut'],prop:'silla',f:t=>levanta(1-rep(t))},
 pared:{n:'Pared',v:[330,405],s:5,on:['quad'],prop:'pared',f:lerp(P([-66,112],90,88,[34,11],[24,11],0,0,[-30,128]),P([-66,112],90,86,[34,11],[24,11],0,0,[-30,130]))},
 talones:{n:'Talones',v:[330,430],s:2.6,on:['gem'],f:lerp(P([0,208],90,90,[6,11],[-6,11],0,0,[46,226]),P([0,229],90,90,[2,32],[-10,32],-40,-40,[46,247]))},
 marcha:{n:'Rodillas arriba',v:[330,410],s:1.3,on:['quad','abd'],cd:1,f:t=>{const k=x=>Math.max(0,Math.sin(x*2*Math.PI)),a=k(t),b=k(t+.5);return P([0,208],90,90,[6+a*40,11+a*112],[-4+b*46,11+b*112],-a*25,-b*25,[40+b*34,226+b*60],[40+a*34,226+a*60])}},
 flexion_mesa:{n:'Encimera',v:[430,385],o:[-15,0],s:3.2,on:['tri','pec'],prop:'encimera',f:lerp(P([0,197],53,62,[-120,37],[-124,37],-48,-48,[100,178]),P([29,171],42,54,[-120,37],[-124,37],-48,-48,[100,178]))},
 flexion_rodillas:{n:'Con rodillas',v:[430,240],o:[-25,0],s:3.2,on:['tri','pec'],f:lerp(P([-11,69],33,42,[-185,58],[-189,56],165,165,[98,9]),P([4,30],9,26,[-185,58],[-189,56],165,165,[98,9]))},
 escalador:{n:'Escalador',v:[480,235],s:1.2,on:['abd','quad'],cd:1,f:t=>{const a=Math.max(0,Math.sin(t*2*Math.PI)),b=Math.max(0,-Math.sin(t*2*Math.PI)),p=k=>[-193+k*150,37+Math.sin(k*Math.PI)*16+k*8];return P([-2,95],20,32,p(a),p(b),-48,-48,[117,9])}},
 abdominal:{n:'Abdominales',v:[400,215],o:[5,0],s:3,on:['abd'],f:lerp(P([30,25],180,176,[118,11],[112,11],0,0,[24,44]),P([30,25],155,138,[118,11],[112,11],0,0,[52,96]))},
 piernas:{n:'Elevación de piernas',v:[480,260],o:[20,0],s:4,on:['abd','quad'],f:t=>{const a=(5+rep(t)*62)*Math.PI/180,q=d=>[199*Math.cos(a-d),25+199*Math.sin(a-d)],g=a*180/Math.PI+80;return P([0,25],180,176,q(0),q(.02),g,g,[-4,12])}},
 cuadrupedia:{n:'Cuatro patas',v:[480,235],o:[5,0],s:4,on:['glut','abd'],f:lerp(P([-20,114],7,14,[-118,15],[-118,15],188,188,[104,9],[108,9]),P([-20,114],7,14,[-118,15],[-214,128],188,200,[226,160],[108,9]))},
 superman:{n:'Superman',v:[500,170],o:[20,0],s:3.4,on:['glut','fem'],f:lerp(P([0,26],2,2,[-198,20],[-198,16],184,184,[252,20],[254,16]),P([0,26],15,16,[-190,62],[-192,54],172,172,[240,96],[244,88]))},
 escalon:{n:'Escalón',v:[330,460],o:[20,0],s:3.4,on:['quad','glut'],prop:'cajon',f:lerp(P([-8,204],82,88,[62,63],[-14,11],0,0,[40,236]),P([54,259],90,90,[62,63],[46,63],0,0,[66,262]))},
 paso_atras:{n:'Paso atrás',v:[370,405],o:[-30,0],s:3.6,on:['quad','glut'],f:lerp(P([12,208],90,90,[18,11],[6,11],0,0,[34,212]),P([-30,112],87,88,[18,11],[-134,37],0,-52,[-8,124]))},
 pierna_atras:{n:'Pierna atrás',v:[370,405],o:[20,0],s:3,on:['glut','fem'],prop:'muro',f:lerp(P([14,208],88,90,[16,11],[10,11],0,0,[140,296]),P([14,208],82,88,[-86,66],[10,11],-30,0,[140,290]))},
 boxeo:{n:'Boxeo',v:[370,405],o:[20,0],s:.9,on:['tri','abd'],cd:1,f:t=>{const k=x=>Math.pow(Math.max(0,Math.sin(x*2*Math.PI)),.7),a=k(t),b=k(t+.5);return P([0,203+Math.abs(Math.sin(t*2*Math.PI))*3],88,86,[42,11],[-34,14],0,-10,[50+a*76,296+a*24],[56+b*76,300+b*22])}},
 flexion_pared:{n:'En la pared',v:[380,405],o:[35,0],s:3.2,on:['tri','pec'],prop:'muro',f:lerp(P([2,201],72,80,[-60,11],[-66,11],0,0,[140,300]),P([34,188],62,74,[-60,14],[-66,14],-6,-6,[140,300]))},
 fondos:{n:'Fondos',v:[400,290],o:[0,0],s:3.2,on:['tri'],prop:'banco',f:lerp(P([-38,102],95,92,[112,11],[106,11],0,0,[-74,106]),P([-30,62],97,92,[112,11],[106,11],0,0,[-74,106]))},
 plancha_rodillas:{n:'Plancha con rodillas',v:[430,190],o:[0,0],s:4,on:['abd','glut'],f:lerp(P([1,42],16,22,[-185,58],[-189,56],165,165,[186,10]),P([1,45],15,22,[-185,58],[-189,56],165,165,[186,10]))},
 plancha_alta:{n:'Plancha alta',v:[480,235],s:4,on:['abd','tri'],f:lerp(P([-2,95],20,30,[-193,37],[-194,37],-48,-48,[117,9]),P([-2,98],19,30,[-193,37],[-194,37],-48,-48,[117,9]))},
 bicho:{n:'Boca arriba',v:[490,225],o:[-25,0],s:4,on:['abd'],f:lerp(P([0,25],180,176,[100,125],[94,125],0,0,[-122,154],[-118,154]),P([0,25],180,176,[196,42],[94,125],70,0,[-122,154],[-250,50]))},
 bici_suelo:{n:'Bicicleta en el suelo',v:[420,225],o:[45,0],s:2.2,on:['abd','quad'],f:t=>{const a=(1+Math.sin(t*2*Math.PI))/2,q=k=>[108+k*106,116-k*56];return P([30,25],153,136,q(a),q(1-a),20+a*40,60-a*40,[-62,128],[-66,124])}},
 patada:{n:'Patada atrás',v:[480,260],o:[-10,0],s:3,on:['glut','fem'],f:lerp(P([-20,114],7,14,[-118,15],[-118,15],188,188,[104,9],[108,9]),P([-20,114],5,14,[-176,196],[-118,15],110,188,[104,9],[108,9]))},
 puente_una:{n:'Puente a una pierna',v:[440,240],o:[20,0],s:3.4,on:['fem','glut'],f:lerp(P([15,27],180,174,[98,11],[210,66],0,80,[21,13]),P([0,84],208,174,[98,11],[178,168],0,110,[21,13]))},
 silla:{n:'Levántate',v:[330,405],s:4.5,on:[],ba:'',su:'',prop:'silla',f:lerp(P([-66,114],94,90,[26,11],[16,11],0,0,[22,132]),P([12,208],90,90,[26,11],[16,11],0,0,[36,212]))}
};
// contornos: [posición a lo largo, hacia delante, hacia atrás]
const F={muslo:[[-.2,4,-4],[-.13,15,17],[.08,21,24],[.38,21,20],[.72,16,14],[.98,14,12],[1.1,5,5]],pierna:[[-.12,5,5],[0,13.5,12.5],[.24,11,19],[.46,10,17],[.76,7.5,9.5],[1,7.5,8],[1.1,3,3]],
 tronco:[[-.2,4,6],[-.12,18,21],[.06,21,26],[.32,20,16],[.6,25,19],[.84,26,24],[1,17,21],[1.12,5,9]],brazo:[[-.22,4,4],[-.12,13,13],[.15,15,15],[.5,12.5,12],[.95,9,9],[1.1,4,4]],ante:[[-.14,4,4],[0,9.5,9],[.25,10.5,9.5],[.7,7,7],[1,6,6],[1.08,2,2]]};
const M={quad:[[.06,12,-4],[.2,19,-5],[.5,18.5,-4],[.8,13,-5],[.93,9,-7]],fem:[[.06,-4,15],[.25,-5,19],[.6,-3,14],[.88,-4,9]],gem:[[.06,-4,9],[.22,-2,17],[.42,-3,15.5],[.62,-3,9]],
 glut:[[-.14,0,15],[-.04,4,23],[.1,2,24],[.22,-6,19]],abd:[[.06,18,-3],[.25,18,-5],[.5,20,-6],[.6,21,-9]],pec:[[.6,23,-8],[.72,24,-2],[.86,23,-1],[.96,16,-5]],tri:[[.1,-2,12],[.3,-1,12.5],[.6,-2,10.5],[.85,-3,7.5]]};
function ik(a,b,l1,l2,s){let dx=b[0]-a[0],dy=b[1]-a[1],d=Math.hypot(dx,dy)||1;const m=Math.min(d,l1+l2-.5);dx/=d;dy/=d;const x=(m*m+l1*l1-l2*l2)/(2*m),h=Math.sqrt(Math.max(0,l1*l1-x*x));return{m:[a[0]+dx*x-dy*h*s,a[1]+dy*x+dx*h*s],e:[a[0]+dx*m,a[1]+dy*m]}}
const pol=(o,g,l)=>[o[0]+Math.cos(g*Math.PI/180)*l,o[1]+Math.sin(g*Math.PI/180)*l];
export function draw(cv,id,t,esq=false,marcas=false){
 const r={width:cv.clientWidth,height:cv.clientHeight};if(!r.width||!r.height)return;const chico=r.height<200,D=Math.min(devicePixelRatio||1,chico?2:3),W=Math.round(r.width*D),H=Math.round(r.height*D);
 if(cv.width!=W||cv.height!=H){cv.width=W;cv.height=H}
 const g=cv.getContext('2d'),E=EX[id],p=E.f(t),big=cv.id=='big',pie=big?90*D:H*.05,s=Math.min(W*.94/E.v[0],(H-pie-H*.04)/E.v[1]);
 g.setTransform(1,0,0,1,0,0);g.clearRect(0,0,W,H);const o=E.o||[0,0];g.setTransform(s,0,0,-s,W/2-o[0]*s,H-pie+o[1]*s);
 const on=q=>E.on.includes(q),mus=E.cd?C.c:C.f,musF=E.cd?C.cFar:C.fFar;
 const ln=(w,c,...q)=>{g.strokeStyle=c;g.lineWidth=w;g.lineCap=g.lineJoin='round';g.beginPath();q.forEach((v,i)=>i?g.lineTo(...v):g.moveTo(...v));g.stroke()};
 const aro=(o,q,w,c)=>{g.strokeStyle=c;g.lineWidth=w;g.beginPath();g.arc(...o,q,0,7);g.stroke()},bola=(o,q,c)=>{g.fillStyle=c;g.beginPath();g.arc(...o,q,0,7);g.fill()};
 const suave=(q,c)=>{g.fillStyle=c;g.beginPath();q.forEach((v,i)=>{const w=q[(i+1)%q.length],m=[(v[0]+w[0])/2,(v[1]+w[1])/2];if(!i){const u=q[q.length-1];g.moveTo((u[0]+v[0])/2,(u[1]+v[1])/2)}g.quadraticCurveTo(...v,...m)});g.closePath();g.fill()};
 // lado=1: delante queda a la izquierda del eje a→b (piernas y brazos); -1: a la derecha (tronco)
 const forma=(a,b,f,c,lado=1)=>{const dx=b[0]-a[0],dy=b[1]-a[1],l=Math.hypot(dx,dy)||1,nx=-dy/l*lado,ny=dx/l*lado,q=(k,o)=>[a[0]+dx*k+nx*o,a[1]+dy*k+ny*o];suave([...f.map(v=>q(v[0],v[1])),...[...f].reverse().map(v=>q(v[0],-v[2]))],c)};
 const local=(o,ang,q)=>{const k=ang*Math.PI/180,c=Math.cos(k),z=Math.sin(k);return q.map(([x,y])=>[o[0]+x*c-y*z,o[1]+x*z+y*c])};
 const sh=pol(p.h,p.t,125),hd=pol(pol(sh,p.t,16),p.c,36);
 const N=ik(p.h,p.fn,100,100,1),R=ik(p.h,p.ff,100,100,1),A=ik(sh,p.mn,68,64,-1),B=ik(sh,p.mf,68,64,-1);
 if(esq){const c='#f8cc4a';ln(7,c,hd,sh,p.h,N.m,N.e);ln(7,c,p.h,R.m,R.e);ln(7,c,sh,A.m,A.e);ln(7,c,sh,B.m,B.e);[hd,sh,p.h,N.m,N.e,R.m,R.e,A.m,A.e,B.m,B.e].forEach(q=>bola(q,9,C.paint));return}
 const suelo=E.prop?-16:-5,an=big?2000:E.v[0]*.4;ln(5,C.paint,[-an,suelo],[an,suelo]);
 if(E.prop=='cinta'){const y=x=>x*CUESTA-7;ln(17,C.deep,[-158,y(-158)],[150,y(150)]);const v=E.vel;for(let i=0;i<7;i++){const x=150-(((t*v+i*v/5)%(v*1.4))+v*1.4)%(v*1.4);if(x>-150)ln(3.5,C.far,[x,y(x)+5],[Math.max(-155,x-16),y(x-16)+5])}
  bola([-158,y(-158)],9,C.far);suave([[138,-12],[134,18],[150,30],[190,24],[204,-10]],C.deep);ln(11,C.deep,[168,10],[186,232]);ln(9,C.deep,[184,205],[118,200]);ln(15,C.deep,[172,256],[196,226]);ln(4,C.c,[170,253],[190,229])}
 const eje=[48,84],a0=-t*2*Math.PI;
 if(E.prop=='bici'){ln(15,C.deep,[-112,-8],[-36,-8]);ln(15,C.deep,[104,-8],[184,-8]);ln(10,C.deep,[-74,-2],[144,-2]);suave([[-88,4],[-92,64],[-70,108],[-10,116],[60,122],[112,126],[132,96],[134,30],[126,4]],C.deep);ln(14,C.deep,[-20,110],[-34,174]);ln(18,C.deep,[-22,112],[-26,132]);suave([[-74,186],[-76,172],[-40,168],[0,176],[2,184],[-34,184]],C.deep);ln(14,C.deep,[106,120],[122,168],[124,226]);suave([[110,244],[120,272],[160,262],[150,236]],C.deep);ln(3,C.c,[124,258],[150,251]);ln(10,C.deep,[124,224],[112,246],[146,262]);bola(eje,24,C.far);aro(eje,24,5,C.deep);ln(8,C.far,eje,[p.ff[0],p.ff[1]-4]);ln(7,C.far,[p.ff[0]-3,p.ff[1]-13],[p.ff[0]+25,p.ff[1]-16])}
 if(E.prop=='silla'||E.prop=='mesa'||E.prop=='escritorio'){ln(13,C.deep,[-122,238],[-112,92],[-18,88]);ln(10,C.deep,[-66,86],[-66,10]);ln(9,C.deep,[-108,-4],[-66,10],[-24,-4]);bola([-108,-8],7,C.deep);bola([-24,-8],7,C.deep)}
 const escritorio=()=>{ln(11,C.deep,[10,162],[236,162]);ln(11,C.deep,[218,162],[218,0]);ln(12,C.deep,[168,166],[192,166]);ln(9,C.deep,[180,166],[180,206]);ln(13,C.deep,[172,204],[188,300]);ln(5,C.p,[163,214],[177,296]);ln(7,C.deep,[34,169],[84,169])};
 if(E.prop=='pared')ln(16,C.deep,[-106,-4],[-106,380]);
 if(E.prop=='muro')ln(16,C.deep,[158,-4],[158,380]);
 if(E.prop=='cajon')ln(44,C.deep,[42,26],[116,26]);
 if(E.prop=='banco'){ln(17,C.deep,[-170,92],[-72,92]);ln(12,C.deep,[-158,88],[-158,0]);ln(12,C.deep,[-84,88],[-84,0])}
 if(E.prop=='encimera'){ln(15,C.deep,[96,160],[230,160]);ln(12,C.deep,[112,156],[112,0]);ln(12,C.deep,[216,156],[216,0])}
 if(E.prop=='bascula')ln(16,C.deep,[-42,6],[56,6]);
 if(E.nadie)return escritorio();
 const zap=(o,ang,c,sue)=>{if(E.pies){suave(local(o,ang,[[-13,-11],[-14,0],[-8,9],[4,10],[13,1],[28,-4],[34,-9],[32,-11]]),sue);return}suave(local(o,ang,[[-15,-11],[-17,0],[-9,11],[4,11],[14,3],[30,-2],[38,-8],[35,-12]]),c);const q=local(o,ang,[[-13,-10],[34,-10]]);ln(4,sue,...q)};
 const pierna=(J,ang,c,mc,z,sue)=>{zap(J.e,ang,z,sue);forma(J.m,J.e,F.pierna,c);forma(p.h,J.m,F.muslo,c);bola(J.m,13,c);if(g.shadowBlur)return;for(const q of['quad','fem'])if(on(q))forma(p.h,J.m,M[q],mc);if(on('gem'))forma(J.m,J.e,M.gem,mc)};
 const brazo=(J,c,mc)=>{const plano=J.e[1]<16,q=plano?0:Math.atan2(J.e[1]-J.m[1],J.e[0]-J.m[0])*180/Math.PI;suave(local(J.e,q,[[-6,-6],[-6,6],[6,8],[17,6],[20,0],[16,-6],[6,-7]]),c);forma(sh,J.m,F.brazo,c);forma(J.m,J.e,F.ante,c);bola(J.m,9,c);if(g.shadowBlur)return;if(on('tri'))forma(sh,J.m,M.tri,mc)};
 const con=f=>{if(chico)return f();g.save();g.shadowColor=C.sombra;g.shadowBlur=6*s;f();g.restore();f()};
 brazo(B,C.far,musF);pierna(R,p.af,C.far,musF,C.zapFar,C.far);
 if(E.prop=='bici'){ln(8,C.paint,eje,[p.fn[0],p.fn[1]-4])}
 ln(19,C.paint,sh,pol(hd,p.c,-8));forma(p.h,sh,F.tronco,C.paint,-1);for(const q of['abd','pec'])if(on(q))forma(p.h,sh,M[q],mus,-1);
 const cab=q=>local(hd,p.c-90,q);
 suave(cab([[0,30],[14,27],[22,15],[22,5],[29,-4],[22,-8],[22,-15],[16,-26],[3,-23],[-10,-17],[-21,-4],[-23,12],[-15,26]]),C.paint);
 suave(cab([[0,33],[16,30],[25,18],[17,14],[4,16],[-2,6],[-8,-2],[-12,-15],[-22,-10],[-27,6],[-25,20],[-14,31]]),C.deep);ln(4,C.far,...cab([[-3,1],[-4,-6]]));
 con(()=>pierna(N,p.an,C.paint,mus,C.zap,C.paint));
 if(on('glut'))forma(p.h,sh,M.glut,mus,-1);
 if(E.prop=='bici')ln(7,C.paint,[p.fn[0]-3,p.fn[1]-13],[p.fn[0]+25,p.fn[1]-16]);
 if(E.prop=='escritorio')escritorio();
 if(E.prop=='mesa'){ln(11,C.deep,[18,160],[190,160]);ln(11,C.deep,[172,160],[172,0]);ln(34,C.deep,[112,187],[148,187]);ln(17,C.p,[113,190],[136,190])}
 const manga=[[.2,15,15],[.24,18,18],[.5,17.5,17],[.74,15,15],[.78,12,12]];
 if(E.cuff){const q=[(sh[0]+A.m[0])/2,(sh[1]+A.m[1])/2],alto=sh[1]>300;g.strokeStyle=C.p;g.lineWidth=4;g.beginPath();g.moveTo(...q);g.bezierCurveTo(q[0]+20,q[1]+(alto?-70:45),60,alto?170:235,98,190);g.stroke()}
 con(()=>brazo(A,C.paint,mus));
 if(E.cuff)forma(sh,A.m,manga,C.p);
 if(marcas&&E.m){g.setTransform(1,0,0,1,0,0);g.font=`700 ${18*D}px Bahnschrift,system-ui,sans-serif`;g.textAlign='center';g.textBaseline='middle';
  E.m.forEach(([x,y],i)=>{const X=W/2+(x-o[0])*s,Y=H-pie-(y-o[1])*s;g.fillStyle=C.c;g.beginPath();g.arc(X,Y,15*D,0,7);g.fill();g.fillStyle=C.deep;g.fillText(i+1,X,Y+D)})}
}
// En el escritorio: escribiendo, levantándose y vacío.
const teclea=t=>{const p=levanta(0),k=x=>Math.max(0,Math.sin(x*2*Math.PI))*5;return{...p,t:93+Math.sin(t*2*Math.PI)*.7,c:84+Math.sin(t*4*Math.PI)*1.5,mn:[38,178+k(t*9)],mf:[46,178+k(t*9+.5)]}};
EX.sentado={n:'Sentado',v:[430,405],o:[40,0],s:6,on:[],prop:'escritorio',f:teclea};
EX.levanta={n:'Levantarse',v:[430,405],o:[40,0],s:1.9,on:[],prop:'escritorio',f:t=>levanta(ease(t))};
EX.vacio={...EX.sentado,nadie:1};
EX.silla={...EX.sentado,s:7,f:t=>{const p=teclea(t);if(t<.4)return p;const q=levanta(t<.75?ease((t-.4)/.3):1-ease((t-.8)/.2)),k=ease((t-.4)/.08)*(1-ease((t-.94)/.06)),o={};for(const a in p)o[a]=mix(p[a],q[a],k);return o}};
EX.andar={...EX.cinta,prop:undefined,v:[250,405]};
