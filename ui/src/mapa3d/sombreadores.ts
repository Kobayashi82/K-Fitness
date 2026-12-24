/** Los programas de la gráfica del mapa en 3D: el terreno, el camino y el cielo. Todo llega ya restado del ojo, que si no a
 *  decenas de kilómetros los números no dan para tanto y tiembla. */
const CAB = `#version 300 es
precision highp float;precision highp int;precision highp isampler2D;
`;
/** El aire: lo lejano se va al color del horizonte. */
const AIRE = `
uniform vec3 uAire;uniform float uLejos;
vec3 aire(vec3 c,float d){float t=d/uLejos;return mix(c,uAire,1.-exp(-t*t));}`;

export const terreno = [`${CAB}
layout(location=0)in vec3 aP; // de 0 a 1 en el cuadro, y si es de la falda que tapa las juntas
uniform mat4 uVista;uniform vec3 uEsquina;uniform float uLado,uRealce,uFalda;
uniform vec3 uTrozoA,uTrozoF; // qué trozo del cuadro de alturas y del de la foto: esquina y tamaño
uniform isampler2D uAlturas;
out vec2 vF,vA;out vec3 vP;out float vZ;
float en(ivec2 i){return float(texelFetch(uAlturas,i,0).r)*.25;}
void main(){
  vA=uTrozoA.xy+aP.xy*uTrozoA.z;vF=uTrozoF.xy+aP.xy*uTrozoF.z;
  vec2 q=vA*128.+1.;ivec2 i=min(ivec2(floor(q)),ivec2(129));vec2 f=q-vec2(i);
  vZ=mix(mix(en(i),en(i+ivec2(1,0)),f.x),mix(en(i+ivec2(0,1)),en(i+ivec2(1,1)),f.x),f.y);
  vP=vec3(uEsquina.x+aP.x*uLado,uEsquina.y-aP.y*uLado,uEsquina.z+vZ*uRealce-aP.z*uFalda);
  gl_Position=uVista*vec4(vP,1.);
}`, `${CAB}
in vec2 vF,vA;in vec3 vP;in float vZ;out vec4 o;
uniform sampler2D uFoto,uCuestas;uniform float uRealce,uLuz,uCada,uTope;uniform int uModo; // 0 satélite, 1 mapa, 2 relieve, 3 aún sin foto
uniform vec3 uBajo,uMedio,uAlto,uLinea,uMar;
${AIRE}
void main(){
  vec2 s=texture(uCuestas,(vA*128.+1.5)/131.).rg*uRealce;
  const vec3 SOL=vec3(-.52,.46,.72);
  float luz=max(0.,dot(normalize(vec3(-s,1.)),normalize(SOL)))/normalize(SOL).z;
  float mar=1.-smoothstep(.05,.8,vZ);
  vec3 c;
  if(uModo==2){
    float a=clamp(vZ/uTope,0.,1.);
    c=a<.45?mix(uBajo,uMedio,a/.45):mix(uMedio,uAlto,(a-.45)/.55);
    c=mix(c,uMar,mar);
    // Curvas de nivel, con una de cada cinco más marcada.
    for(int i=0;i<2;i++){
      float q=vZ/(i==0?uCada:uCada*5.),g=fwidth(q)+1e-6;
      c=mix(c,uLinea,(1.-smoothstep(.5,1.4,abs(fract(q-.5)-.5)/g))*(1.-smoothstep(.12,.4,g))*(i==0?.22:.3)*(1.-mar));
    }
  }else if(uModo==3)c=mix(uBajo,uMar,mar);
  else{
    c=texture(uFoto,vF).rgb;
    // El mar de las fotos del satélite es casi negro, y distinto en cada nivel.
    if(uModo==0)c=mix(c,uMar,mar);
  }
  // Los mapas son casi blancos: ahí la luz solo puede quitar.
  c*=mix(1.,.32+.68*min(luz,uModo==1?1.05:1.35),uLuz*(1.-mar));
  o=vec4(aire(c,length(vP)),1.);
}`];

/** El camino: cada trozo, una raya del mismo grosor esté donde esté, con las puntas redondas. */
export const linea = (cuantos: number) => [`${CAB}
layout(location=0)in vec2 aQ;layout(location=1)in vec4 aDe;layout(location=2)in vec4 aA; // este, norte, altura y kilómetro
uniform mat4 uVista;uniform vec3 uOjo;uniform vec2 uPantalla,uFondo;uniform float uRealce,uGrosor,uPuntas,uCerca;
out float vK;out vec3 vL;out float vD;
vec4 pon(vec4 a){return uVista*vec4(a.xy-uOjo.xy,a.z*uRealce-uOjo.z,1.);}
void main(){
  vec4 a=pon(aDe),b=pon(aA);
  if(a.w<uCerca&&b.w<uCerca){gl_Position=vec4(2.,2.,2.,1.);return;}
  if(a.w<uCerca)a=mix(a,b,(uCerca-a.w)/(b.w-a.w));else if(b.w<uCerca)b=mix(b,a,(uCerca-b.w)/(a.w-b.w));
  vec2 d=(b.xy/b.w-a.xy/a.w)*uPantalla*.5;float l=length(d);d=l>1e-3?d/l:vec2(1.,0.);
  vec4 p=mix(a,b,aQ.y);float punta=uPuntas*uGrosor;
  vec2 q=vec2(-d.y,d.x)*aQ.x*uGrosor+d*(aQ.y*2.-1.)*punta;
  // Un poco hacia el ojo, para que el terreno, que de lejos es más basto, no se coma el camino.
  p.z=uFondo.x*p.w-uFondo.y/.985;
  p.xy+=q/uPantalla*2.*p.w;
  vL=vec3(aQ.x*uGrosor,aQ.y>.5?l+punta:-punta,l);vK=mix(aDe.w,aA.w,aQ.y);vD=p.w;
  gl_Position=p;
}`, `${CAB}
in float vK;in vec3 vL;in float vD;out vec4 o;
uniform float uGrosor,uAndado[${cuantos}],uTrazo,uFuerza;uniform vec4 uColor[${cuantos}];uniform vec4 uResto;uniform int uCuantos;uniform vec4 uUno;
${AIRE}
void main(){
  float fuera=max(max(-vL.y,vL.y-vL.z),0.),r=length(vec2(vL.x,fuera));
  float a=1.-smoothstep(uGrosor-1.2,uGrosor,r);
  if(a<=0.)discard;
  if(uTrazo>0.&&fract(vK/uTrazo)>.5)discard;
  vec4 c=uResto;
  // De quien menos lleva a quien más: el primero que no se ha quedado atrás.
  for(int i=0;i<uCuantos;i++)if(vK<=uAndado[i]){c=uColor[i];break;}
  if(uUno.a>0.)c=uUno;
  o=vec4(mix(c.rgb,aire(c.rgb,vD),.5),1.)*(c.a*a*uFuerza);
}`];

export const cielo = [`${CAB}
uniform vec3 uDer,uArr,uFre;out vec3 vR;
void main(){vec2 p=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);vR=uFre+uDer*p.x+uArr*p.y;gl_Position=vec4(p,1.,1.);}`, `${CAB}
in vec3 vR;out vec4 o;uniform vec3 uAire,uCielo;
void main(){float e=normalize(vR).z;o=vec4(mix(uAire,uCielo,smoothstep(.0,.42,e)),1.);}`];
