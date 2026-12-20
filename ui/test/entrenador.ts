// El entrenador de verdad mirando a los muñecos: bien hecho, cuenta todas y no se queja; mal hecho, dice lo que pasa.
//   node ui/test/entrenador.ts        la tabla entera (compila el ejemplo `repeticiones` la primera vez)
//   node ui/test/entrenador.ts fondos solo ese
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { ANCHO, type Camara, type Cambio, filma, type Postura, type Solido, suelo } from "./filma.ts";

const raiz = fileURLToPath(new URL("../..", import.meta.url));
const ejercicios: { id: string; unit: string }[] = JSON.parse(readFileSync(`${raiz}/core/src/ejercicios.json`, "utf8"));

// La cámara del cuarto está alta y de lado. Se prueba también algo girada, hacia los dos lados, y más baja.
const LADO: Camara[] = [{ giro: 0, alto: 1.7, lejos: 3 }, { giro: 25, alto: 1.7, lejos: 3 }, { giro: -25, alto: 1.2, lejos: 3.2 }, { giro: 8, alto: 0.8, lejos: 2.6 }, { giro: 180, alto: 1.6, lejos: 3 }];
const FRENTE: Camara[] = [{ giro: 80, alto: 1.4, lejos: 3 }];
const DE_FRENTE_VALE = ["sentadilla", "sentarse", "zancada", "talones", "marcha", "boxeo", "pared"];

const suma = (d: Postura) => (p: Postura) => ({ ...p, ...Object.fromEntries(Object.entries(d).map(([k, v]) => [k, (p[k] ?? 0) + v])) });
/** Solo cuando el movimiento está en lo más hondo: la mitad de cada ciclo. */
const hondo = (t: number) => Math.max(0, Math.sin((t % 1) * Math.PI)) ** 1.5;
/** Lo que se hace mal: qué tiene que decir y cómo se consigue. */
type Mal = [string, Cambio, { frente?: boolean; n?: number; /** Parte de los sitios desde los que basta con que se vea. */ basta?: number }?];
const MAL: Record<string, Mal[]> = {
  sentadilla: [["baja", { corto: 0.55 }, { n: 0 }], ["rapido", { prisa: 3.2 }], ["tronco", { toca: (p, t) => suma({ inc: 26 * hondo(t), br: 26 * hondo(t) })(p) }],
    ["rodillas-dentro", { toca: (p, t) => suma({ rod: -52 * hondo(t) })(p) }, { frente: true }], ["talones-suelo", { toca: (p, t) => suma({ pro: -24 * hondo(t), x: 0.1 * hondo(t) })(p) }]],
  sentarse: [["baja", { corto: 0.5 }, { n: 0 }], ["rapido", { prisa: 3.8 }]],
  zancada: [["baja", { corto: 0.4 }, { n: 0 }], ["tronco", { toca: (p, t) => suma({ inc: 38 * hondo(t) })(p) }], ["rodilla-pasa", { toca: (p, t) => ({ ...p, pxD: 0.12, x: p.x + 0.16 * hondo(t) }) }]],
  paso_atras: [["baja", { corto: 0.4 }, { n: 0 }], ["tronco", { toca: (p, t) => suma({ inc: 38 * hondo(t) })(p) }]],
  talones: [["sube-talones", { corto: 0.4 }, { n: 0 }], ["rapido", { prisa: 4 }]],
  escalon: [["tronco", { toca: (p, t) => suma({ inc: 36 * hondo(t) })(p) }], ["rapido", { prisa: 3 }], ["sube-escalon", { toca: (p) => ({ ...p, y: Math.min(p.y, 1.05) }) }]],
  marcha: [["rodillas-altas", { toca: (p) => ({ ...p, pyD: p.pyD * 0.42, pyI: p.pyI * 0.42, pxD: p.pxD * 0.5, pxI: p.pxI * 0.5 }) }], ["tronco", { toca: suma({ inc: 40 }) }], ["mueve", { corto: 0 }]],
  pared: [["baja", { toca: suma({ y: 0.12, px: -0.03 }) }], ["tronco", { toca: suma({ inc: 38 }) }], ["demasiado-baja", { toca: suma({ y: -0.19, px: 0.02 }) }]],
  flexion_mesa: [["pecho", { corto: 0.22 }, { n: 0 }], ["cadera-baja", { toca: suma({ inc: -10, esp: -12, y: -0.1, x: 0.07 }) }], ["rapido", { prisa: 3.2 }]],
  flexion_pared: [["pecho", { corto: 0.22 }, { n: 0, basta: 0.5 }]],
  flexion_rodillas: [["pecho", { corto: 0.25 }, { n: 0, basta: 0.5 }], ["cadera-alta", { toca: (p) => ({ ...p, mu: p.mu + 42, y: p.y + 0.1, x: p.x + 0.1, inc: p.inc + 24 }) }]],
  flexion: [["pecho", { corto: 0.25 }, { n: 0, basta: 0.5 }], ["cadera-baja", { toca: suma({ y: -0.13, inc: -14, esp: -14 }) }], ["cadera-alta", { toca: suma({ y: 0.2, inc: 22, x: -0.04 }) }], ["cabeza", { toca: suma({ cab: 72 }) }], ["rapido", { prisa: 3.2 }]],
  fondos: [["baja", { corto: 0.28 }, { n: 0 }], ["banco", { toca: suma({ x: 0.2 }) }], ["no-tanto", { toca: (p, t) => suma({ y: -0.13 * hondo(t) })(p) }]],
  abdominal: [["sube-hombros", { corto: 0.4 }, { n: 0 }], ["solo-hombros", { toca: (p, t) => suma({ inc: 55 * hondo(t) })(p) }], ["rapido", { prisa: 3 }]],
  plancha_rodillas: [["cadera-alta", { toca: (p) => ({ ...p, mu: p.mu + 40, y: p.y + 0.1, x: p.x + 0.08, inc: p.inc + 24 }) }], ["cabeza", { toca: suma({ cab: 72 }) }]],
  plancha: [["cadera-baja", { toca: suma({ y: -0.13, inc: -13, esp: -13 }) }], ["cadera-alta", { toca: suma({ y: 0.2, inc: 24, x: -0.04 }) }], ["cabeza", { toca: suma({ cab: 72 }) }], ["codos", { toca: suma({ mx: 0.24, x: -0.06 }) }]],
  plancha_alta: [["cadera-baja", { toca: suma({ y: -0.15, inc: -16, esp: -16 }) }], ["cadera-alta", { toca: suma({ y: 0.2, inc: 22, x: -0.04 }) }], ["estira", { toca: (p) => ({ ...p, y: p.y - 0.06, inc: p.inc + 5 }) }]],
  bicho: [["estira-pierna", { corto: 0.5 }, { n: 0 }], ["sube-brazo", { toca: (p) => ({ ...p, brD: 90, brI: 90 }) }],
    ["contrario", { toca: (p) => ({ ...p, brD: p.brI, brI: p.brD, baD: p.baI, baI: p.baD }) }]],
  bici_suelo: [["estira-pierna", { toca: (p) => ({ ...p, flD: Math.max(58, p.flD), flI: Math.max(58, p.flI) }) }], ["sube-hombros", { toca: (p) => ({ ...p, esp: 2, inc: -90, cab: -88 }) }], ["rapido", { prisa: 2.8 }]],
  piernas: [["sube-piernas", { corto: 0.55 }, { n: 0 }], ["rodillas-rectas", { toca: (p) => ({ ...p, fl: 62, mu: p.mu + 10 }) }], ["rapido", { prisa: 3.6 }]],
  escalador: [["cadera-alta", { toca: suma({ y: 0.17, inc: 24, x: -0.05 }) }], ["rodilla-pecho", { corto: 0.5 }], ["mueve", { corto: 0 }]],
  puente: [["sube-cadera", { corto: 0.45 }, { n: 0 }], ["rapido", { prisa: 3.4 }]],
  puente_una: [["sube-cadera", { corto: 0.45 }, { n: 0 }], ["estira-pierna", { toca: (p) => ({ ...p, flI: 75 }) }]],
  pierna_atras: [["pierna-atras", { corto: 0.45 }, { n: 0 }], ["tronco", { toca: (p, t) => suma({ inc: 34 * hondo(t) })(p) }], ["rodillas-rectas", { toca: (p, t) => suma({ flD: 70 * hondo(t) })(p) }]],
  patada: [["sube-pierna", { corto: 0.5 }, { n: 0 }], ["rapido", { prisa: 3 }]],
  cuadrupedia: [["sube-pierna", { toca: (p) => ({ ...p, muD: Math.max(p.muD, -52), muI: Math.max(p.muI, -52) }) }], ["sube-brazo", { toca: (p) => ({ ...p, mxD: 0.225, mxI: 0.225, myD: 0.07, myI: 0.07 }) }],
    ["contrario", { toca: (p) => ({ ...p, mxD: p.mxI, mxI: p.mxD, myD: p.myI, myI: p.myD }) }], ["estira-pierna", { toca: (p) => ({ ...p, flD: Math.max(p.flD, 75), flI: Math.max(p.flI, 75) }) }, { n: 0 }]],
  superman: [["sube-mas", { corto: 0.45 }, { n: 0 }], ["a-la-vez", { toca: (p) => ({ ...p, mu: -87, esp: p.esp }) }]],
  boxeo: [["guardia", { toca: suma({ myD: -0.45, myI: -0.45 }) }], ["mueve", { corto: 0 }]],
};

// Con «muchas» al final, desde más sitios: más girada y más alta, por los dos lados.
if (process.argv.includes("muchas")) LADO.push({ giro: 35, alto: 2, lejos: 3 }, { giro: -35, alto: 2, lejos: 3 }, { giro: 155, alto: 1.7, lejos: 3 }, { giro: -155, alto: 1.7, lejos: 3 }, { giro: -15, alto: 1.5, lejos: 2.5 });
// Con «3d», como lo ven los modelos de la gráfica.
const TRES_D = process.argv.includes("3d");
const solo = process.argv.slice(2).find((a) => !["muchas", "3d", "corto"].includes(a));
type Caso = { id: string; que: string; cam: Camara; veces: number; n?: number; ciclos: number };
const casos: Caso[] = [];
const lineas: string[] = [];
const mete = (id: string, que: string, cam: Camara, x: Cambio, n?: number) => {
  // Los que se aguantan o van a ritmo, unos 12 segundos; los demás, cinco veces.
  const reps = ejercicios.find((e) => e.id === id)!.unit === "reps";
  const ciclos = reps ? 5 : { pared: 3, boxeo: 6, marcha: 10, escalador: 10 }[id] ?? 3;
  casos.push({ id, que, cam, veces: ciclos, n, ciclos });
  const solido: Solido = [];
  const toma = filma(id, ciclos, cam, x, TRES_D ? solido : undefined);
  // En 3D no hacen falta los puntos de la imagen, y con milímetros sobra.
  lineas.push(JSON.stringify(TRES_D ? { id, ancho: ANCHO, toma: toma.map(([t, on]) => [t, on, null]), solido: solido.map((b) => b.map((p) => p.map((v) => Math.round(v * 1e3) / 1e3))), suelo: suelo(cam) } : { id, ancho: ANCHO, toma }));
};
// En 3D, solo los que se miran así; y dos avisos que ahí no se dan: los talones salen despegados sin saber si es verdad, y los pies
// de quien está boca abajo apenas se notan.
const FUERA_3D = /!matches!\(exercise, ([^)]+)\)/.exec(readFileSync(`${raiz}/core/src/coach.rs`, "utf8"))![1];
const CALLA_3D = ["sentadilla talones-suelo", "superman a-la-vez"];
for (const { id } of ejercicios) {
  if ((solo && id !== solo) || (TRES_D && FUERA_3D.includes(`"${id}"`))) continue;
  for (const cam of [...LADO, ...(DE_FRENTE_VALE.includes(id) ? FRENTE : [])]) mete(id, "bien", cam, {});
  for (const [que, x, o] of MAL[id] ?? []) if (!TRES_D || !CALLA_3D.includes(`${id} ${que}`)) for (const cam of o?.frente ? FRENTE : LADO.filter((_, i) => i !== 4)) mete(id, que, cam, x, o?.n);
}
const r = spawnSync("cargo", ["run", "-q", "-p", "kfitness-core", "--example", "repeticiones", "--", "-"], { input: lineas.join("\n"), cwd: raiz, encoding: "utf8", maxBuffer: 1 << 28, stdio: ["pipe", "pipe", "inherit"] });
if (r.status) process.exit(r.status);
const salen = r.stdout.trim().split("\n").map((l) => JSON.parse(l) as { n: number; fallos: string[]; aguanta: number } | null);
let mal = 0;
const filas = new Map<string, string[]>();
const bien: Record<string, boolean[]> = {};
casos.forEach((c, i) => {
  const s = salen[i];
  const reps = ejercicios.find((e) => e.id === c.id)!.unit === "reps";
  const ok = !s ? false : c.que === "bien" ? !s.fallos.length && (reps ? s.n === c.veces : s.aguanta > 0.75) : s.fallos.includes(c.que) && s.fallos.filter((f) => f !== c.que).length <= s.fallos.filter((f) => f === c.que).length && (c.n === undefined || s.n <= c.n);
  const k = `${c.id} ${c.que}`;
  (bien[k] ??= []).push(ok);
  const t = s ? `${ok ? "ok" : "MAL"}${reps ? ` ${s.n}/${c.veces}` : ` ${(s.aguanta * 100).toFixed(0)}%`}${s.fallos.length ? ` [${[...new Set(s.fallos)].map((f) => `${f}×${s.fallos.filter((x) => x === f).length}`).join(" ")}]` : ""}` : "no lo mira";
  filas.set(k, [...(filas.get(k) ?? []), ok && process.argv.includes("corto") ? "ok" : t]);
});
// Bien hecho, tiene que salir bien desde cualquier sitio. Un fallo, basta con verlo desde tres de los cuatro: hay ángulos que
// engañan, y es mejor callar que corregir a quien lo hace bien.
for (const [k, v] of filas) {
  const ok = k.endsWith(" bien") ? bien[k].every(Boolean) : bien[k].filter(Boolean).length >= bien[k].length * (MAL[k.split(" ")[0]]?.find((m) => k.endsWith(` ${m[0]}`))?.[2]?.basta ?? 0.75);
  if (!ok) mal++;
  console.log((ok ? "  " : "✖ ") + k.padEnd(34), v.join("  |  "));
}
console.log(`\n${casos.length} tomas, ${filas.size} casos, ${mal} mal`);
process.exitCode = mal ? 1 : 0;
