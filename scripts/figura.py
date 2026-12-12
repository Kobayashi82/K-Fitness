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


cambia("const EX={", "export const EX={")
cambia("function draw(cv,id,t,esq){", "export function draw(cv,id,t,esq=false,marcas=false){")
cambia("\n silla:{n:'Levántate'", """
 // Reposo, con el brazo en la mesa, de cerca, de pie y en la báscula. `o`: centro de la vista; `m`: puntos numerados.
 reposo:{n:'Reposo',v:[400,405],o:[25,0],s:5,on:[],prop:'mesa',m:[[-112,205],[34,-2],[-8,150]],f:lerp(P([-66,114],94,88,[30,11],[18,11],0,0,[-2,150]),P([-66,114],94,86,[30,11],[18,11],0,0,[-2,152]))},
 tension:{n:'Tensión',v:[400,405],o:[25,0],s:5,on:[],prop:'mesa',cuff:1,m:[[-112,205],[34,-2],[22,192]],f:lerp(P([-66,114],94,90,[30,11],[18,11],0,0,[34,182],[-2,150]),P([-66,114],94,88,[30,11],[18,11],0,0,[34,182],[-2,152]))},
 manguito:{n:'Manguito',v:[260,200],o:[15,118],s:5,on:[],prop:'mesa',cuff:1,m:[[-88,226],[-30,208],[20,192]],f:lerp(P([-66,114],94,90,[30,11],[18,11],0,0,[34,182],[-2,150]),P([-66,114],94,88,[30,11],[18,11],0,0,[34,182],[-2,152]))},
 depie:{n:'De pie',v:[400,405],o:[25,0],s:4.5,on:[],prop:'mesa',cuff:1,m:[],f:lerp(P([6,208],91,90,[14,11],[2,11],0,0,[60,262],[10,214]),P([6,208],90,88,[14,11],[2,11],0,0,[60,264],[10,214]))},
 peso:{n:'Peso',v:[330,425],s:5,on:[],prop:'bascula',pies:1,m:[[36,400],[32,226],[58,34]],f:lerp(P([0,222],91,90,[8,27],[-4,27],0,0,[12,228]),P([0,222],90,89,[8,27],[-4,27],0,0,[12,230]))},
 silla:{n:'Levántate'""")
cambia("g.setTransform(s,0,0,-s,W/2,H-pie);", "const o=E.o||[0,0];g.setTransform(s,0,0,-s,W/2-o[0]*s,H-pie+o[1]*s);")
cambia(" if(E.prop=='silla'){", " if(E.prop=='silla'||E.prop=='mesa'){")
cambia("bola([-24,-8],7,C.deep)}", "bola([-24,-8],7,C.deep)}\n if(E.prop=='bascula')ln(16,C.deep,[-42,6],[56,6]);")
cambia("const zap=(o,ang,c,sue)=>{", "const zap=(o,ang,c,sue)=>{if(E.pies){suave(local(o,ang,[[-13,-11],[-14,0],[-8,9],[4,10],[13,1],[28,-4],[34,-9],[32,-11]]),sue);return}")
cambia(" con(()=>brazo(A,C.paint,mus));\n}", """ if(E.prop=='mesa'){ln(11,C.deep,[18,160],[190,160]);ln(11,C.deep,[172,160],[172,0]);ln(34,C.deep,[112,187],[148,187]);ln(17,'#a6daf5',[113,190],[136,190])}
 const manga=[[.2,15,15],[.24,18,18],[.5,17.5,17],[.74,15,15],[.78,12,12]];
 if(E.cuff){const q=[(sh[0]+A.m[0])/2,(sh[1]+A.m[1])/2],alto=sh[1]>300;g.strokeStyle='#a6daf5';g.lineWidth=4;g.beginPath();g.moveTo(...q);g.bezierCurveTo(q[0]+20,q[1]+(alto?-70:45),60,alto?170:235,98,190);g.stroke()}
 con(()=>brazo(A,C.paint,mus));
 if(E.cuff)forma(sh,A.m,manga,'#a6daf5');
 if(marcas&&E.m){g.setTransform(1,0,0,1,0,0);g.font=`700 ${18*D}px Bahnschrift,system-ui,sans-serif`;g.textAlign='center';g.textBaseline='middle';
  E.m.forEach(([x,y],i)=>{const X=W/2+(x-o[0])*s,Y=H-pie-(y-o[1])*s;g.fillStyle=C.c;g.beginPath();g.arc(X,Y,15*D,0,7);g.fill();g.fillStyle=C.deep;g.fillText(i+1,X,Y+D)})}
}""")
cab = "// @ts-nocheck\n// Generado por scripts/figura.py a partir de docs/maqueta.html: no editar a mano.\n"
(raiz / "ui/src/figura-dibujo.ts").write_text(cab + j, encoding="utf8", newline="\n")
