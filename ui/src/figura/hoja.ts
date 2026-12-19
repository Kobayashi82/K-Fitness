// Todos los muñecos juntos, para retocarlos. Con `npm run dev`: /munecos.html. Opciones en la dirección:
//   id=sentadilla,flexion  solo esos        t=0,.25,.5  quietos en esos momentos, en vez de moviéndose
//   giros=90,0,-90  varias cámaras de cada uno   on=quad,glut  otros músculos
//   lupa=manoD,manoI  de cerca, cada hueso aparte   cerca=.17  a cuántos metros
//   recorte=-.3,-.1,.3,.5  solo ese trozo, en metros desde (0, 0,8)
//   mas=homD:-20;homD:-20,btD:40  el mismo con esas medidas cambiadas, uno por cada «;»
//   gesto=.5  cara de esfuerzo
//   tema=claro  col=4  alto=300  giro=-60,10 (otra cámara)  vel=5  cuesta=8
import { ponTema, TEMAS } from "../temas";
import { EX } from "./movimientos";
import { anima, Muneco, pintaYa } from "./pinta";

const q = new URLSearchParams(location.search);
const hoja = document.getElementById("hoja")!;
ponTema(q.get("tema") ?? "piscina");
document.body.style.setProperty("--f", q.get("fondo") ?? TEMAS.find((t) => t.id === (q.get("tema") ?? "piscina"))!.fondo);
const ids = q.get("id")?.split(",") ?? Object.keys(EX);
const ts = q.get("t")?.split(",").map(Number);
hoja.style.gridTemplateColumns = `repeat(${q.get("col") ?? (ts ? ts.length * (q.get("giros")?.split(",").length ?? 1) : Math.max(1, Math.round(innerWidth / 330)))},1fr)`;
const num = (n: string) => (q.has(n) ? +q.get(n)! : undefined);
// Para mirar las manos: puno=0,.3,1
for (const n of q.get("puno")?.split(",") ?? []) EX[`puno${n}`] = { ...EX.quieto, f: () => ({ ...EX.quieto.f(0, {}), puno: +n, abre: +(q.get("abre") ?? 0.3), br: 60, co: 60, ba: 20, pr: 0, mun: 0 }) };
const hechos: Promise<void>[] = [];
// Variantes para comparar: copias con alguna medida cambiada.
for (const v of q.get("mas")?.split(";") ?? []) {
  const c = Object.fromEntries(v.split(",").filter(Boolean).map((x) => [x.split(":")[0], +x.split(":")[1]]));
  const id = ids.find((x) => !x.includes(" "))!;
  EX[`${id} ${v}`] = { ...EX[id], f: (t, o) => ({ ...EX[id].f(t, o), ...c }) };
  ids.push(`${id} ${v}`);
}
for (const id of ids) {
  if (q.has("giro")) EX[id].camara = q.get("giro")!.split(",").map(Number) as [number, number];
  if (q.has("gesto")) EX[id].gesto = +q.get("gesto")!;
  if (q.has("on")) EX[id].on = q.get("on")!.split(",") as (typeof EX)[string]["on"];
  if (q.has("recorte")) EX[id].recorte = q.get("recorte")!.split(",").map(Number) as [number, number, number, number];
  // Varias cámaras: el mismo, repetido con otro nombre.
  const giros = q.get("giros")?.split(",").map(Number);
  const de = giros ? giros.map((g) => ((EX[`${id}@${g}`] = { ...EX[id], camara: [g, EX[id].camara?.[1] ?? 9] }), `${id}@${g}`)) : [id];
  for (const id of de) for (const lupa of q.get("lupa")?.split(",") ?? [undefined]) for (const t of ts ?? [undefined]) {
    const d = hoja.appendChild(document.createElement("div"));
    const c = d.appendChild(document.createElement("canvas"));
    c.style.height = `${q.get("alto") ?? 300}px`;
    d.appendChild(document.createElement("b")).textContent = t === undefined ? EX[id].n : `${id} ${t}`;
    const m = new Muneco(c, { id, marcas: q.has("marcas"), grande: q.has("grande"), vel: num("vel"), cuesta: num("cuesta"), lupa: lupa ? [lupa, num("cerca") ?? 0.17] : undefined, t: t === undefined ? undefined : () => t });
    ((globalThis as { munecos?: Muneco[] }).munecos ??= []).push(m);
    if (t === undefined) anima(m);
    else hechos.push(pintaYa(m, 1000));
  }
}
void Promise.all(hechos).then(() => (document.title = "listo"));
