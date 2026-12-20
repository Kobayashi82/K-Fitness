// Filma a los muñecos con una cámara imaginaria: los 33 puntos que daría MediaPipe, para probar el entrenador
// (core/src/coach.rs) con movimientos bien y mal hechos. Lo usa ui/test/entrenador.ts.
import { registerHooks } from "node:module";

registerHooks({ resolve: (e, c, s) => s(/^\.\.?\//.test(e) && !/\.\w+$/.test(e) ? `${e}.ts` : e, c) });
const { coloca, hueso, punto } = await import("../src/figura/esqueleto.ts");
const { EX, postura } = await import("../src/figura/movimientos.ts");
const { mezcla } = await import("../src/figura/mates.ts");
type V = number[];
export type Postura = Record<string, number>;
export type Toma = [number, boolean, number[][] | null][];
/** Lo mismo en 3D, con los ejes de la cámara (x a la derecha, y hacia abajo, z hacia el fondo), como lo dan los modelos de la gráfica. */
export type Solido = number[][][];

/** De dónde mira: giro (0, de perfil; 90, de frente), alto y distancia en metros. */
export type Camara = { giro: number; alto: number; lejos: number };
export const ANCHO = 4 / 3;

let semilla = 7;
const azar = () => ((semilla = (semilla * 16807) % 2147483647) / 2147483647) * 2 - 1;

/** Hacia dónde cae el suelo, visto desde la cámara. */
export const suelo = (c: Camara): V => {
  const a = Math.atan2(c.alto - 0.55, c.lejos);
  return [0, Math.cos(a), Math.sin(a)];
};

function ve(p: V, c: Camara): V {
  const g = (c.giro * Math.PI) / 180;
  const [x, y, z] = [Math.cos(g) * p[0] - Math.sin(g) * p[2], p[1], Math.sin(g) * p[0] + Math.cos(g) * p[2]];
  // Mira hacia medio metro de alto, en el centro.
  const a = Math.atan2(c.alto - 0.55, c.lejos);
  const [dy, dz] = [y - c.alto, c.lejos - z];
  const hondo = dz * Math.cos(a) - dy * Math.sin(a);
  const sube = dy * Math.cos(a) + dz * Math.sin(a);
  const foco = 0.5 / Math.tan((54 / 2) * (Math.PI / 180));
  return [0.5 + (foco * x) / hondo / ANCHO, 0.5 - (foco * sube) / hondo, hondo, x, -sube];
}

/** Los puntos de una postura. El lado que queda detrás se ve peor. */
function puntos(h: ReturnType<typeof coloca>, c: Camara, solido = false): number[][] {
  const b: number[][] = Array.from({ length: 33 }, () => (solido ? [0, 0, 0] : [0.5, 0.5, 0.1]));
  const pon = (i: number, p: V, lado = 0) => {
    const [x, y, hondo, mx, my] = ve(p, c);
    if (solido) return void (b[i] = [mx, my, hondo].map((v) => v + azar() * 0.015));
    const detras = lado && lado * Math.cos((c.giro * Math.PI) / 180) < -0.5;
    const ruido = detras ? 0.005 : 0.0028;
    b[i] = [x + azar() * ruido, y + azar() * ruido, detras ? 0.62 : 0.95];
  };
  const o = (n: string) => h.p[hueso(n)];
  pon(0, punto(h, "cabeza", [0.16, 1.625, 0]));
  for (const [k, l, s] of [[0, "I", -1], [1, "D", 1]] as const) {
    pon(7 + k, punto(h, "cabeza", [0.03, 1.645, 0.078 * s]), s);
    pon(11 + k, o(`brazo${l}`), s);
    pon(13 + k, o(`ante${l}`), s);
    pon(15 + k, o(`mano${l}`), s);
    pon(19 + k, o(`indice2${l}`), s);
    pon(23 + k, o(`muslo${l}`), s);
    pon(25 + k, o(`pierna${l}`), s);
    pon(27 + k, o(`pie${l}`), s);
    pon(29 + k, punto(h, `pie${l}`, [-0.04, 0.035, 0.196 * s]), s);
    pon(31 + k, punto(h, `puntera${l}`, [0.225, 0.025, 0.196 * s]), s);
  }
  return b;
}

/** Cómo se cambia el movimiento: `corto`, hasta dónde llega (1, del todo); `prisa`, veces más deprisa; `toca`, la postura. */
export type Cambio = { corto?: number; prisa?: number; toca?: (p: Postura, t: number, base: Postura) => Postura; modo?: object };

/** `veces` ciclos de un ejercicio a 15 imágenes por segundo, con segundo y medio quieto antes y uno después. */
export function filma(id: string, veces: number, c: Camara, x: Cambio = {}, solido?: Solido): Toma {
  const m = EX[id];
  const s = (m.s as number) / (x.prisa ?? 1);
  const base = postura(m, 0, {});
  const en = (t: number) => {
    let p: Postura = { ...postura(m, t, {}) };
    if (x.corto !== undefined) for (const k in p) p[k] = mezcla(base[k] ?? p[k], p[k], x.corto);
    if (x.toca) p = x.toca(p, t, base);
    const h = coloca(p, { ...m.modo, ...x.modo });
    solido?.push(puntos(h, c, true));
    return puntos(h, c);
  };
  const fuera: Toma = [];
  const [antes, despues] = [1.6, 1];
  for (let i = 0; i < (antes + veces * s + despues) * 15; i++) {
    const t = i / 15;
    const k = Math.min(Math.max(0, (t - antes) / s), veces - 1e-6);
    fuera.push([t, t >= antes, en(t < antes ? 0 : t > antes + veces * s ? 0 : k)]);
  }
  return fuera;
}
