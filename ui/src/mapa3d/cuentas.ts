/** Cuentas del mapa en 3D: pasar de grados a metros, la cámara, y encuadrar un trozo de la ruta. Sin nada de la página: se
 *  prueban en `test/mapa3d.test.ts`. Los ejes son este, norte y arriba, en metros desde el centro de la ruta. */
export type P2 = [number, number];
export type P3 = [number, number, number];

/** Muestras de lado de un cuadro de alturas, con una de más por cada borde (`core/src/terrain.rs`). */
export const LADO = 131;
/** El nivel más fino con alturas. */
export const HONDO = 13;
const VUELTA = 40075016.686;

/** De grados (latitud, longitud) al mapa del mundo, de 0 a 1 desde arriba a la izquierda. */
export const aMundo = ([la, lo]: P2): P2 => [(lo + 180) / 360, (1 - Math.asinh(Math.tan((la * Math.PI) / 180)) / Math.PI) / 2];

/** El centro de la ruta en el mapa del mundo, y los metros que mide aquí ese mundo. */
export type Centro = { x: number; y: number; k: number };
export function centro(pts: P2[]): Centro {
  const l = pts.map(aMundo), xs = l.map((p) => p[0]), ys = l.map((p) => p[1]);
  const la = pts.map((p) => p[0]);
  return { x: (Math.min(...xs) + Math.max(...xs)) / 2, y: (Math.min(...ys) + Math.max(...ys)) / 2, k: VUELTA * Math.cos(((Math.min(...la) + Math.max(...la)) * Math.PI) / 360) };
}
export const aMetros = (c: Centro, p: P2): P2 => {
  const [x, y] = aMundo(p);
  return [(x - c.x) * c.k, (c.y - y) * c.k];
};

/** Deshace lo de `pack` en `core/src/terrain.rs`: alturas en cuartos de metro, por filas desde el norte. */
export function desempaqueta(b: Uint8Array): Int16Array {
  const n = LADO * LADO;
  if (b.length !== 2 * n) throw new Error("alturas que no se entienden");
  const v = new Int16Array(n);
  for (let i = 0; i < n; i++) {
    const z = b[i] | (b[n + i] << 8), d = (z >> 1) ^ -(z & 1);
    const x = i % LADO, arriba = i >= LADO;
    v[i] = d + (x ? v[i - 1] : 0) + (arriba ? v[i - LADO] : 0) - (x && arriba ? v[i - LADO - 1] : 0);
  }
  return v;
}

/** La altura en un punto de un cuadro (`x` e `y`, de 0 a 1 desde su esquina), en metros. */
export function entreMuestras(v: Int16Array, x: number, y: number) {
  const a = Math.max(0, Math.min(LADO - 1.001, x * (LADO - 3) + 1)), b = Math.max(0, Math.min(LADO - 1.001, y * (LADO - 3) + 1));
  const i = Math.floor(a), j = Math.floor(b), f = a - i, g = b - j, o = j * LADO + i;
  return ((v[o] * (1 - f) + v[o + 1] * f) * (1 - g) + (v[o + LADO] * (1 - f) + v[o + LADO + 1] * f) * g) / 4;
}

// ---- El camino ----

export type Camino = { k: number[]; x: number[]; y: number[] };
/** La ruta en metros, con un punto al menos cada `paso`, y el kilómetro de cada uno: el de sus paradas, repartido. */
export function camino(legs: P2[][], paradas: [string, number][], c: Centro, paso = 30): Camino {
  const out: Camino = { k: [], x: [], y: [] };
  legs.forEach((leg, i) => {
    const l = leg.map((p) => aMetros(c, p)), [de, a] = [paradas[i][1], paradas[i + 1][1]];
    const largos = l.slice(1).map((p, j) => Math.hypot(p[0] - l[j][0], p[1] - l[j][1]));
    const total = largos.reduce((t, x) => t + x, 0) || 1;
    let van = 0;
    if (!i) (out.k.push(de), out.x.push(l[0][0]), out.y.push(l[0][1]));
    largos.forEach((d, j) => {
      const trozos = Math.max(1, Math.ceil(d / paso));
      for (let t = 1; t <= trozos; t++) {
        const f = t / trozos;
        // Los que caen casi encima del anterior no dicen nada, salvo el último.
        if (d < 5 && j < largos.length - 1) continue;
        out.k.push(de + ((a - de) * (van + d * f)) / total);
        out.x.push(l[j][0] + (l[j + 1][0] - l[j][0]) * f);
        out.y.push(l[j][1] + (l[j + 1][1] - l[j][1]) * f);
      }
      van += d;
    });
  });
  return out;
}
/** El primer punto del camino que no se queda antes de un kilómetro. */
export function indice(c: Camino, km: number) {
  let [a, b] = [0, c.k.length - 1];
  while (a < b) {
    const m = (a + b) >> 1;
    if (c.k[m] < km) a = m + 1;
    else b = m;
  }
  return a;
}
export function enCamino(c: Camino, km: number): P2 {
  const i = Math.max(1, indice(c, km)), f = Math.max(0, Math.min(1, (km - c.k[i - 1]) / (c.k[i] - c.k[i - 1] || 1)));
  return [c.x[i - 1] + (c.x[i] - c.x[i - 1]) * f, c.y[i - 1] + (c.y[i] - c.y[i - 1]) * f];
}
/** Hacia dónde se anda en un kilómetro, mirando `detras` y `delante` (km): el ángulo desde el norte, como una brújula. */
export function rumbo(c: Camino, km: number, detras: number, delante: number) {
  const a = enCamino(c, Math.max(c.k[0], km - detras)), b = enCamino(c, Math.min(c.k.at(-1)!, km + delante));
  return Math.atan2(b[0] - a[0], b[1] - a[1]);
}

// ---- La cámara ----

/** Mira a un punto desde `d` metros: `giro` es el rumbo al que mira (0, al norte) y `alza`, cuánto mira hacia abajo. */
export type Camara = { x: number; y: number; z: number; d: number; giro: number; alza: number };
/** Lo que hace falta para pasar un punto a la pantalla. `f`: píxeles de algo que mide lo mismo que lo lejos que está. */
export type Ojo = { en: P3; der: P3; arr: P3; fre: P3; f: number; w: number; h: number };

/** Lo que abarca: parecido en apaisado y en vertical. */
const foco = (w: number, h: number) => 1.25 * Math.max(h, w * 0.62);

export function ojo(c: Camara, w: number, h: number): Ojo {
  const [sg, cg, sa, ca] = [Math.sin(c.giro), Math.cos(c.giro), Math.sin(c.alza), Math.cos(c.alza)];
  const fre: P3 = [sg * ca, cg * ca, -sa];
  return { fre, der: [cg, -sg, 0], arr: [sg * sa, cg * sa, ca], en: [c.x - fre[0] * c.d, c.y - fre[1] * c.d, c.z - fre[2] * c.d], f: foco(w, h), w, h };
}
export const punto = (a: P3, b: P3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
/** Dónde cae en la pantalla, y lo lejos que queda (negativo: detrás). */
export function enPantalla(o: Ojo, p: P3): P3 {
  const v: P3 = [p[0] - o.en[0], p[1] - o.en[1], p[2] - o.en[2]];
  const z = punto(o.fre, v), s = o.f / Math.max(z, 1e-3);
  return [o.w / 2 + punto(o.der, v) * s, o.h / 2 - punto(o.arr, v) * s, z];
}
/** Hacia dónde sale la mirada por un punto de la pantalla. */
export function rayo(o: Ojo, x: number, y: number): P3 {
  const [a, b] = [(x - o.w / 2) / o.f, (o.h / 2 - y) / o.f];
  const v = [0, 1, 2].map((i) => o.fre[i] + o.der[i] * a + o.arr[i] * b), l = Math.hypot(...v);
  return [v[0] / l, v[1] / l, v[2] / l];
}
/** Dónde da en el suelo una mirada; nada si se va al cielo. */
export function choca(de: P3, r: P3, suelo: (x: number, y: number) => number, lejos: number): P3 | undefined {
  const en = (t: number): P3 => [de[0] + r[0] * t, de[1] + r[1] * t, de[2] + r[2] * t];
  let antes = 0;
  for (let t = 0, i = 0; t < lejos && i < 400; i++) {
    const p = en(t), libre = p[2] - suelo(p[0], p[1]);
    if (libre <= 0) {
      let [a, b] = [antes, t];
      for (let j = 0; j < 16; j++) {
        const m = (a + b) / 2, q = en(m);
        if (q[2] > suelo(q[0], q[1])) a = m;
        else b = m;
      }
      return en(b);
    }
    if (r[2] >= 0 && p[2] > 12000) return undefined;
    antes = t;
    t += Math.max(lejos / 4000, t * 0.006, libre * 0.5);
  }
  return undefined;
}

export type Margen = { arriba: number; abajo: number; izq: number; der: number };
/** La cámara que enseña unos puntos enteros, mirando hacia `giro` y con esa inclinación. `cerca`: lo menos que se acerca. */
export function encuadra(pts: P3[], w: number, h: number, m: Margen, giro: number, alza: number, cerca: number): Camara {
  const xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1]), zs = pts.map((p) => p[2]);
  const medio = (l: number[]) => (Math.min(...l) + Math.max(...l)) / 2;
  const mide = Math.hypot(Math.max(...xs) - Math.min(...xs), Math.max(...ys) - Math.min(...ys));
  const c: Camara = { x: medio(xs), y: medio(ys), z: medio(zs), d: Math.max(cerca, mide * 2.5), giro, alza };
  const [an, al] = [Math.max(40, w - m.izq - m.der), Math.max(40, h - m.arriba - m.abajo)];
  for (let i = 0; i < 14; i++) {
    const o = ojo(c, w, h), l = pts.map((p) => enPantalla(o, p));
    const [x0, x1, y0, y1] = [Math.min(...l.map((p) => p[0])), Math.max(...l.map((p) => p[0])), Math.min(...l.map((p) => p[1])), Math.max(...l.map((p) => p[1]))];
    // Centrado en el hueco, llevando el punto al que mira por el suelo.
    const [dx, dy] = [(((x0 + x1) / 2 - (m.izq + an / 2)) * c.d) / o.f, (((y0 + y1) / 2 - (m.arriba + al / 2)) * c.d) / o.f / Math.max(0.35, Math.sin(alza))];
    c.x += o.der[0] * dx - Math.sin(giro) * dy;
    c.y += o.der[1] * dx - Math.cos(giro) * dy;
    c.d = Math.max(cerca, c.d * Math.max(0.5, Math.min(2, Math.max((x1 - x0) / an, (y1 - y0) / al))));
  }
  return c;
}

/** El giro más corto de uno a otro. */
export const vuelta = (a: number) => a - 2 * Math.PI * Math.round(a / (2 * Math.PI));
export const suave = (a: number, b: number, x: number) => {
  const t = Math.max(0, Math.min(1, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
/** Cuánto se agranda lo alto: de lejos, más, que si no las montañas parecen llanas. */
export const realce = (d: number) => 1.3 + 1.1 * suave(Math.log(3000), Math.log(120000), Math.log(d));

// ---- Lo andado, día a día ----

/** Los días en que alguien avanzó y, de cada uno, los km que llevaba al acabarlos (`share::past`). */
export type Pasado = { days: string[]; km: Record<string, number[]> };
/** Para volver a verlo: de cada uno, los km al empezar y al acabar cada jornada. `pasos`, cuánto se ha visto al acabar cada una:
 *  una jornada dura lo que anduvo el que más. */
export type Historia = { dias: string[]; km: Record<string, number[]>; pasos: number[] };
/** `gente`: cada uno con los km de ahora, que es donde acaba. Si nadie ha andado aún, la ruta entera (y sin días). */
export function historia(p: Pasado | undefined, gente: { id: string; km: number }[], len: number): Historia {
  const h: Historia = { dias: [], km: Object.fromEntries(gente.map((g) => [g.id, [0]])), pasos: [0] };
  if (Math.max(...gente.map((g) => g.km)) < 0.3) return { dias: [], km: Object.fromEntries(gente.map((g, i) => [g.id, i ? [g.km, g.km] : [0, len]])), pasos: [0, len] };
  const dias = p?.days.length ? p.days : [""];
  dias.forEach((d, i) => {
    const van = gente.map((g) => (i === dias.length - 1 ? g.km : Math.min(g.km, p?.km[g.id]?.[i] ?? (g.km * (i + 1)) / dias.length)));
    const mas = Math.max(...van.map((k, j) => k - h.km[gente[j].id].at(-1)!));
    // Un día en que no se movió nadie de los que se ven: se salta.
    if (mas < 0.01 && i < dias.length - 1) return;
    gente.forEach((g, j) => h.km[g.id].push(Math.max(van[j], h.km[g.id].at(-1)!)));
    h.dias.push(d);
    h.pasos.push(h.pasos.at(-1)! + Math.max(0, mas));
  });
  return h;
}
/** Por dónde iba cada uno, y qué día, cuando se lleva visto `s`. */
export function enHistoria(h: Historia, s: number): { dia: string; km: Record<string, number> } {
  let i = h.pasos.findIndex((p, i) => i && s < p);
  if (i < 0) i = h.pasos.length - 1;
  const t = Math.max(0, Math.min(1, (s - h.pasos[i - 1]) / (h.pasos[i] - h.pasos[i - 1] || 1)));
  return { dia: h.dias[i - 1] ?? "", km: Object.fromEntries(Object.entries(h.km).map(([id, l]) => [id, l[i - 1] + (l[i] - l[i - 1]) * t])) };
}
