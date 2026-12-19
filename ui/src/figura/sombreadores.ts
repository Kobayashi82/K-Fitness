/** Los programas de la gráfica. Las medidas de la ropa y el pelo son las mismas que en scripts/cuerpo.py. */

/** Cámara y salida, común a todo: gira alrededor de `mira`, con algo de perspectiva, y encaja en su hueco. */
const CAMARA = `
uniform vec4 uGiro;   // cos y sen del giro y de la altura de la cámara
uniform vec3 uMira;   // a qué mira
uniform vec4 uCaja;   // centro y escala en pantalla
uniform vec4 uSombra; // luz del sol (x, z por metro de alto) y alto del suelo; w: 1 si se pinta la sombra
out vec3 vVista;
vec3 gira(vec3 v){v=vec3(uGiro.x*v.x-uGiro.y*v.z,v.y,uGiro.y*v.x+uGiro.x*v.z);return vec3(v.x,uGiro.z*v.y-uGiro.w*v.z,uGiro.w*v.y+uGiro.z*v.z);}
void sale(vec3 p){
  if(uSombra.w>.5){float h=max(0.,p.y-uSombra.z);p=vec3(p.x+h*uSombra.x,uSombra.z+.001,p.z+h*uSombra.y);}
  vec3 v=gira(p-uMira);vVista=v;
  float k=LEJOS/(LEJOS-v.z);
  gl_Position=vec4((v.xy*k-uCaja.xy)*uCaja.zw,-v.z/LEJOS,1.);
}`;

/** Luz: una principal desde arriba, relleno del ambiente y un borde claro. El color se oscurece hacia el de la sombra. */
const LUZ = `
uniform vec3 uTinte;
vec3 luce(vec3 c,vec3 n,float ao,float brillo){
  vec3 v=normalize(vec3(0.,0.,LEJOS)-vVista);
  if(dot(n,v)<0.)n=normalize(n-1.02*dot(n,v)*v);
  vec3 sol=normalize(vec3(.40,.74,.54));
  float d=dot(n,sol);
  float cielo=n.y*.5+.5;
  // Tres tonos que se funden: luz, medio y sombra, con el hueco (ao) apagando sobre todo los dos últimos.
  float f=.36+.20*cielo+.44*smoothstep(-.35,.75,d)+.05*smoothstep(.55,1.,d);
  f*=mix(.62,1.,ao);
  vec3 r=mix(c*uTinte*.78,c,smoothstep(.45,.95,f))*f;
  float borde=pow(1.-max(0.,dot(n,v)),3.)*(.2+.8*cielo)*ao;
  float e=pow(max(0.,dot(n,normalize(sol+v))),42.)*brillo;
  r+=borde*.16*(c*.5+.5)+e;
  // Lo que queda más lejos, un poco más apagado.
  return mix(r,r*uTinte*.62,smoothstep(.05,-.75,vVista.z)*.55);
}`;

const cab = (lejos: number) => `#version 300 es
precision highp float;
precision highp int;
#define LEJOS ${lejos.toFixed(2)}
#define AXILA vec3(-.005,1.31,.175)
`;

export const LEJOS = 6.5;
const C = cab(LEJOS);
export const MAX_MUSCULOS = 18;

export const cuerpo = (huesos: number) => [`${C}
layout(location=0)in vec3 aP;layout(location=1)in vec3 aN;layout(location=2)in float aA;layout(location=3)in uvec4 aI;layout(location=4)in vec4 aW;
uniform vec4 uQ[${huesos}];uniform vec4 uD[${huesos}];uniform float uAire;uniform vec2 uAxila;
${CAMARA}
out vec3 vReposo,vN;out float vA;
void main(){
  vec3 p=aP*1e-4;
  // Al coger aire, el pecho se llena hacia delante y un poco a los lados.
  vec3 c=(p-vec3(.03,1.27,0.))/vec3(.22,.17,.2);
  float g=exp(-dot(c,c)*1.4)*uAire;
  p+=vec3(max(0.,aN.x)*.017+.002,.004,aN.z*.006)*g;
  // Con el brazo arriba, la piel de la axila se recoge: sin esto, al doblar tanto sale un bulto en el costado.
  vec3 x=(vec3(p.xy,abs(p.z))-AXILA)/vec3(.15,.10,.075);
  p.z-=sign(p.z)*exp(-dot(x,x))*(p.z>0.?uAxila.x:uAxila.y);
  // Los signos de los giros ya vienen casados de hueso en hueso (pinta.ts).
  vec4 q=uQ[aI.x]*aW.x,d=uD[aI.x]*aW.x;
  for(int i=1;i<4;i++){q+=uQ[aI[i]]*aW[i];d+=uD[aI[i]]*aW[i];}
  float l=length(q);q/=l;d/=l;
  vec3 r=p+2.*cross(q.xyz,cross(q.xyz,p)+q.w*p)+2.*(q.w*d.xyz-d.w*q.xyz+cross(q.xyz,d.xyz));
  vec3 n=aN+2.*cross(q.xyz,cross(q.xyz,aN)+q.w*aN);
  vReposo=aP*1e-4;vN=gira(n);vA=aA;sale(r);
}`, `${C}
in vec3 vReposo,vN,vVista;in float vA;out vec4 o;
uniform vec4 uSombra;uniform vec4 uNegra;
uniform vec3 uPiel,uPelo,uCamiseta,uPantalon,uZapatilla,uSuela,uMusculo;
uniform vec2 uGesto; // párpados cerrados y cara de esfuerzo, de 0 a 1
uniform float uManga;uniform float uParte; // 0 cuerpo, 1 zapatillas, 2 pies, -1 cuerpo sin calcetines
uniform int uCuantos;uniform vec4 uMa[${MAX_MUSCULOS}],uMb[${MAX_MUSCULOS}];uniform vec4 uMf[${MAX_MUSCULOS}];
${LUZ}
float borde(float d){float w=fwidth(d)*.75+1e-5;return smoothstep(-w,w,d);}
float en(vec3 p,vec3 a,vec3 b){return dot(p-a,b-a)/dot(b-a,b-a);}
const vec3 HOM=vec3(.0214,1.4164,.1966),CODO=vec3(.0192,1.225,.3661),CAD=vec3(-.0038,.955,.1098),ROD=vec3(.0307,.5271,.1499),ESCOTE=vec3(.027,1.492,0.);
const float CINTURA=1.04,OJOS=1.6557,CENTRO=.047;
// La cara, dibujada: ojos, cejas y una sonrisa pequeña. Con el esfuerzo se juntan las cejas, se entornan los ojos y la boca
// se abre para soltar el aire.
vec3 rostro(vec3 c,vec3 p){
  float g=uGesto.y;
  vec3 tinta=mix(uPelo,vec3(.05),.45);
  vec2 e=p.zy-vec2(.0315,1.6545-.0012*g);
  float alto=.0102*(1.-.30*g)*(1.-uGesto.x),cerrado=smoothstep(.45,.85,uGesto.x);
  float ojo=(1.-length(e/vec2(.0072,max(alto,.0006))))*max(alto,.0006);
  // Cerrado, una raya curva.
  ojo=max(ojo,mix(-.003,.0010,cerrado)-length(vec2(max(abs(e.x)-.0072,0.),e.y+.001-16.*e.x*e.x)));
  c=mix(c,tinta,borde(ojo));
  c=mix(c,vec3(1.),borde(.0020-length(e-vec2(.0018,.0038*(1.-.30*g))))*step(uGesto.x,.35));
  float ceja=p.y-(1.6795-7.*pow(p.z-.036,2.)-.0036*g+(p.z-.034)*.15*g);
  c=mix(c,uPelo,borde(.0030*smoothstep(.054,.030,p.z)+.0008+.0006*g-abs(ceja))*step(.0135-.002*g,p.z)*step(p.z,.052));
  float ancho=mix(.0215,.0135,g),medio=mix(.0015,.0068,g);
  float b=p.y-(1.5785+mix(9.,0.,g)*p.z*p.z);
  float boca=(1.-length(vec2(p.z/ancho,b/medio)))*medio;
  c=mix(c,uPiel*mix(vec3(.62,.42,.40),vec3(.42,.17,.16),smoothstep(0.,.5,g)),borde(boca));
  // Los dientes de arriba, que asoman.
  c=mix(c,vec3(.95,.94,.90),borde(min(boca-.0011,b-.0016))*smoothstep(.45,.7,g));
  return c;
}
float nacimiento(float x){ // alto del pelo, de la nuca a la frente
  float a[11]=float[11](-.14,-.075,-.045,-.02,0.,.018,.034,.048,.062,.09,.14);
  float b[11]=float[11](-.052,-.052,-.036,.016,.022,.004,-.004,.028,.052,.060,.060);
  for(int i=0;i<10;i++)if(x<a[i+1])return mix(b[i],b[i+1],smoothstep(0.,1.,clamp((x-a[i])/(a[i+1]-a[i]),0.,1.)));
  return b[10];
}
void main(){
  if(uSombra.w>.5){o=uNegra;return;}
  vec3 p=vec3(vReposo.xy,abs(vReposo.z)),n=normalize(vN),c=uPiel;float brillo=.05,propia=0.;
  if(uParte>.5&&uParte<1.5){
    // Suela, cuerpo de la zapatilla, talonera y franja.
    float suela=borde(.0265+.3*.016*pow(smoothstep(.12,.215,p.x),1.5)-p.y);
    float x=p.x+p.y*.75;
    float franja=borde(.011-abs(x-.085))*borde(p.y-.034)*borde(.085-p.y);
    float talon=borde(-.028-p.x+p.y*.12);
    c=mix(uZapatilla,uSuela,max(franja,talon));
    c=mix(c,mix(uSuela,vec3(1.),.82),suela);
    c=mix(c,uSuela,borde(.007-p.y));
    c=mix(c,uPantalon,borde(p.y-.0865+.1*max(0.,p.x-.055)));
    brillo=.09;
  }else{
    float codo=en(p,HOM,CODO);
    float manga=max((uManga-codo)*length(CODO-HOM),.2-p.z);
    vec3 r=p-ESCOTE;r.y=min(r.y,0.)/.62;
    float cuello=length(r/vec3(1.08,1.,1.))-.092;
    float dc=min(min(manga,cuello),p.y-CINTURA);
    float dp=min(min((.56-en(p,CAD,ROD))*length(ROD-CAD),CINTURA-p.y),.29-p.z);
    float ang=p.x-CENTRO;
    float dh=(p.y-nacimiento(ang)-OJOS+.1*max(0.,.03-p.z)*step(.05,ang))*.8-.0015;
    float cabeza=step(1.5,p.y);
    vec3 e=(p-vec3(.030,OJOS-.012,.092))/vec3(.027,.036,.022);
    float oreja=smoothstep(1.25,.85,length(e));
    float pelo=borde(dh)*cabeza*(1.-oreja);
    float tela=borde(dc)*(1.-cabeza),corto=borde(dp);
    c=mix(c,uCamiseta,tela);
    c=mix(c,uPantalon,corto);
    // Ribetes: cuello, mangas y pernera.
    float rib=max(borde(.009-abs(min(manga,cuello)-.004))*tela,0.);
    c=mix(c,uPantalon,rib);
    c=mix(c,uCamiseta,borde(.005-abs(dp-.012))*corto*step(p.y,CINTURA-.05));
    if(abs(uParte)<.5)c=mix(c,uCamiseta,borde(.128-p.y));
    // Músculos que trabajan, cada uno con su forma; entre dos, una línea.
    float k1=-1.,k2=-1.,fu=0.,hebra=0.;
    float lado=step(0.,vReposo.z);
    for(int i=0;i<uCuantos;i++){
      vec3 a=uMa[i].xyz,b=uMb[i].xyz-a;float t=clamp(dot(p-a,b)/dot(b,b),0.,1.);
      // Más gordo en medio, y sin mirar lo hondo: cuenta el dibujo sobre la piel.
      float ra=mix(uMa[i].w,uMb[i].w,t)*mix(1.,.76+.30*sin(3.1416*t),smoothstep(.03,.1,length(b)));
      vec3 v=p-a-b*t,h=vec3(uMf[i].z,0.,uMf[i].w);
      float hondo=dot(v,h);v-=h*hondo*.62;
      float k=1.-length(v)/ra;
      if(k>k1){k2=k1;k1=k;fu=mix(uMf[i].y,uMf[i].x,lado);hebra=dot(v,normalize(cross(b,h)))/ra;}else if(k>k2)k2=k;
    }
    if(k1>-.5){
      float w=fwidth(k1)+1e-4;
      float m=smoothstep(-w,w+.10,k1);
      float linea=k2>0.?smoothstep(0.,w*1.5+.07,k1-k2):1.;
      float vivo=m*mix(.55,1.,linea)*(.30+.70*fu)*(1.-cabeza);
      vec3 mc=mix(uMusculo*.86,mix(uMusculo,vec3(1.),.16),smoothstep(0.,.75,k1)*fu);
      // Fibras, si se ve lo bastante grande.
      float fh=fwidth(hebra);
      mc*=1.-.13*fu*smoothstep(.10,.03,fh)*smoothstep(.2,1.,abs(sin(hebra*13.)))*smoothstep(0.,.25,k1);
      c=mix(c,mc,vivo);brillo=mix(brillo,.10,vivo);propia=vivo*(.22+.28*fu);
    }
    if(p.x>.07&&cabeza>.5)c=rostro(c,p);
    c=mix(c,uPelo,pelo);brillo=mix(brillo,.12,pelo);
  }
  // Los músculos dan algo de luz propia: se ven también en la sombra.
  o=vec4(clamp(mix(luce(c,n,vA,brillo),c,propia),0.,1.),1.);
}`];

export const objeto = () => [`${C}
layout(location=0)in vec3 aP;layout(location=1)in vec3 aN;layout(location=2)in float aM;
uniform vec4 uQ;uniform vec3 uT;
${CAMARA}
vec3 rota(vec4 q,vec3 v){return v+2.*cross(q.xyz,cross(q.xyz,v)+q.w*v);}
out vec3 vN,vP;flat out int vM;
void main(){vP=aP;vM=int(aM+.5);vN=gira(rota(uQ,aN));sale(rota(uQ,aP)+uT);}`, `${C}
in vec3 vN,vP,vVista;flat in int vM;out vec4 o;
uniform vec4 uSombra;uniform vec4 uNegra;uniform vec3 uMat[7];uniform float uBanda;uniform float uFundido;
${LUZ}
void main(){
  if(uSombra.w>.5){o=uNegra*uFundido;return;}
  vec3 c=uMat[vM];
  if(vM==3){o=vec4(c*(.92+.16*smoothstep(-.3,.3,vP.y-vP.x)),1.)*uFundido;return;}
  if(vM==5&&vN.y>.0){ // la banda que corre
    float x=mod(vP.x+uBanda,.27)/.27;float w=fwidth((vP.x+uBanda)/.27)+1e-4;
    float r=smoothstep(.0,w,x)*smoothstep(.16+w,.16,x)*step(abs(vP.z),.205);
    c=mix(uMat[6],uMat[1],.12+.55*r*(1.-smoothstep(.25,.6,w)));
  }
  o=vec4(clamp(luce(c,normalize(vN),1.,vM==0?.10:.05),0.,1.),1.)*uFundido;
}`];
