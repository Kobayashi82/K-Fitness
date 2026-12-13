"""Saca el muñeco de docs/maqueta.html y le añade las posturas de medirse: ui/src/figura-dibujo.ts.

Solo hace falta si se cambia el muñeco en la maqueta:  python scripts/figura.py
"""
from pathlib import Path

raiz = Path(__file__).resolve().parent.parent
s = (raiz / "docs/maqueta.html").read_text(encoding="utf8")
j = s[s.index("/* ---------- Muñeco"):s.index("/* ---------- Pantallas")]


def cambia(a, b):
    global j
    assert j.count(a) == 1, (j.count(a), a)
    j = j.replace(a, b)


cambia("const EX={", """// Pasa por varias posturas seguidas, sin parones (Catmull-Rom). `u`, de 0 a 1.
const pasa=K=>u=>{const x=Math.max(0,Math.min(1,u))*(K.length-1),i=Math.min(K.length-2,Math.floor(x)),f=x-i,at=n=>K[Math.max(0,Math.min(K.length-1,n))],o={};
 const c=(a,b,d,e)=>Array.isArray(b)?b.map((_,n)=>c(a[n],b[n],d[n],e[n])):b+.5*f*(d-a+f*(2*a-5*b+4*d-e+f*(3*(b-d)+e-a)));
 for(const q in K[0])o[q]=c(at(i-1)[q],at(i)[q],at(i+1)[q],at(i+2)[q]);return o};
// De sentado (0) a de pie (1): primero se echa el cuerpo hacia delante, luego se despega y al final se endereza.
const levanta=pasa([P([-66,114],92,90,[22,11],[10,11],0,0,[-6,152]),P([-64,114],70,82,[22,11],[10,11],0,0,[24,176]),P([-46,130],54,76,[22,11],[10,11],0,0,[52,186]),P([-16,172],64,82,[22,11],[10,11],0,0,[44,212]),P([8,208],88,90,[22,11],[10,11],0,0,[24,212])]);
export const EX={""")
cambia("function draw(cv,id,t,esq){", "export function draw(cv,id,t,esq=false,marcas=false){")
cambia("\n silla:{n:'Levántate'", """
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
 silla:{n:'Levántate'""")
cambia("g.setTransform(s,0,0,-s,W/2,H-pie);", "const o=E.o||[0,0];g.setTransform(s,0,0,-s,W/2-o[0]*s,H-pie+o[1]*s);")
cambia(" if(E.prop=='silla'){", " if(E.prop=='silla'||E.prop=='mesa'||E.prop=='escritorio'){")
cambia("bola([-24,-8],7,C.deep)}", "bola([-24,-8],7,C.deep)}\n if(E.prop=='bascula')ln(16,C.deep,[-42,6],[56,6]);")
cambia("if(E.prop=='bascula')", "const escritorio=()=>{ln(11,C.deep,[10,162],[236,162]);ln(11,C.deep,[218,162],[218,0]);ln(12,C.deep,[168,166],[192,166]);ln(9,C.deep,[180,166],[180,206]);ln(13,C.deep,[172,204],[188,300]);ln(5,'#a6daf5',[163,214],[177,296]);ln(7,C.deep,[34,169],[84,169])};\n if(E.prop=='pared')ln(16,C.deep,[-106,-4],[-106,380]);\n if(E.prop=='muro')ln(16,C.deep,[158,-4],[158,380]);\n if(E.prop=='cajon')ln(44,C.deep,[42,26],[116,26]);\n if(E.prop=='banco'){ln(17,C.deep,[-170,92],[-72,92]);ln(12,C.deep,[-158,88],[-158,0]);ln(12,C.deep,[-84,88],[-84,0])}\n if(E.prop=='encimera'){ln(15,C.deep,[96,160],[230,160]);ln(12,C.deep,[112,156],[112,0]);ln(12,C.deep,[216,156],[216,0])}\n if(E.prop=='bascula')")
cambia("const zap=", "if(E.nadie)return escritorio();\n const zap=")
# En pequeño no se nota la sombra, y en el móvil cuesta mucho; y más de 2 puntos por píxel, tampoco.
cambia("const con=f=>{g.save();", "const con=f=>{if(chico)return f();g.save();")
cambia("const r=cv.getBoundingClientRect();if(!r.width||!r.height)return;const D=devicePixelRatio||1,", "const r={width:cv.clientWidth,height:cv.clientHeight};if(!r.width||!r.height)return;const chico=r.height<200,D=Math.min(devicePixelRatio||1,chico?2:3),")
cambia("const zap=(o,ang,c,sue)=>{", "const zap=(o,ang,c,sue)=>{if(E.pies){suave(local(o,ang,[[-13,-11],[-14,0],[-8,9],[4,10],[13,1],[28,-4],[34,-9],[32,-11]]),sue);return}")
cambia(" con(()=>brazo(A,C.paint,mus));\n}", """ if(E.prop=='escritorio')escritorio();
 if(E.prop=='mesa'){ln(11,C.deep,[18,160],[190,160]);ln(11,C.deep,[172,160],[172,0]);ln(34,C.deep,[112,187],[148,187]);ln(17,'#a6daf5',[113,190],[136,190])}
 const manga=[[.2,15,15],[.24,18,18],[.5,17.5,17],[.74,15,15],[.78,12,12]];
 if(E.cuff){const q=[(sh[0]+A.m[0])/2,(sh[1]+A.m[1])/2],alto=sh[1]>300;g.strokeStyle='#a6daf5';g.lineWidth=4;g.beginPath();g.moveTo(...q);g.bezierCurveTo(q[0]+20,q[1]+(alto?-70:45),60,alto?170:235,98,190);g.stroke()}
 con(()=>brazo(A,C.paint,mus));
 if(E.cuff)forma(sh,A.m,manga,'#a6daf5');
 if(marcas&&E.m){g.setTransform(1,0,0,1,0,0);g.font=`700 ${18*D}px Bahnschrift,system-ui,sans-serif`;g.textAlign='center';g.textBaseline='middle';
  E.m.forEach(([x,y],i)=>{const X=W/2+(x-o[0])*s,Y=H-pie-(y-o[1])*s;g.fillStyle=C.c;g.beginPath();g.arc(X,Y,15*D,0,7);g.fill();g.fillStyle=C.deep;g.fillText(i+1,X,Y+D)})}
}""")
j += """// En el escritorio: escribiendo, levantándose y vacío.
const teclea=t=>{const p=levanta(0),k=x=>Math.max(0,Math.sin(x*2*Math.PI))*5;return{...p,t:93+Math.sin(t*2*Math.PI)*.7,c:84+Math.sin(t*4*Math.PI)*1.5,mn:[38,178+k(t*9)],mf:[46,178+k(t*9+.5)]}};
EX.sentado={n:'Sentado',v:[430,405],o:[40,0],s:6,on:[],prop:'escritorio',f:teclea};
EX.levanta={n:'Levantarse',v:[430,405],o:[40,0],s:1.9,on:[],prop:'escritorio',f:t=>levanta(ease(t))};
EX.vacio={...EX.sentado,nadie:1};
EX.silla={...EX.sentado,s:7,f:t=>{const p=teclea(t);if(t<.4)return p;const q=levanta(t<.75?ease((t-.4)/.3):1-ease((t-.8)/.2)),k=ease((t-.4)/.08)*(1-ease((t-.94)/.06)),o={};for(const a in p)o[a]=mix(p[a],q[a],k);return o}};
"""
j += "EX.andar={...EX.cinta,prop:undefined,v:[250,405]};\n"
cab = "// @ts-nocheck\n// Generado por scripts/figura.py a partir de docs/maqueta.html: no editar a mano.\n"
# Los colores que iban sueltos, al objeto C, para que cada estilo ponga los suyos (ui/src/estilo.ts).
j = j.replace("cFar:'#b3a052'}", "cFar:'#b3a052',p:'#a6daf5',sombra:'#103639aa',zap:'#3f9a96',zapFar:'#5f8784'}").replace("const C={", "export const C={", 1)
for color, nombre in (("'#a6daf5'", "C.p"), ("'#103639aa'", "C.sombra"), ("'#3f9a96'", "C.zap"), ("'#5f8784'", "C.zapFar")):
    antes, despues = j.split("\nconst mix=", 1)
    j = antes + "\nconst mix=" + despues.replace(color, nombre)
(raiz / "ui/src/figura-dibujo.ts").write_text(cab + j, encoding="utf8", newline="\n")
