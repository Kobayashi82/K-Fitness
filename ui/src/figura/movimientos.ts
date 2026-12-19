import { andar, correr, cos, enCinta, type Opciones, pasoAndar, pasoCorrer, sen, tob, tobillo, velAndar, velCorrer } from "./andares";
import { espejo, MEDIDAS as L, type Modo, type Postura } from "./esqueleto";
import { mezcla, RAD, suave, TAU, type V } from "./mates";
import type { Musculo } from "./musculos";
import { ALTO_CINTA, CAMA, inclinaPedal, MESA, PEDAL } from "./objetos";
import { pistas } from "./pistas";
import { APOYADA, BOCA_ARRIBA, CADERA, EN_CABEZA, EN_CADERA, EN_PARED, EN_SUELO, ESTERILLA, M, PIE, puente, RODILLA, tabla, tablaRodillas } from "./piezas";
import { ESTIRAR } from "./estirar";

export type { Opciones } from "./andares";
export type Movimiento = {
  n: string;
  /** Segundos que dura una vez. En los que van por repeticiones, la cuenta sube al 88 %: ahí tiene que estar ya de vuelta. */
  s: number | ((o: Opciones) => number);
  f: (t: number, o: Opciones) => Postura;
  modo?: Modo;
  /** Músculos que trabajan. Cuánto, en cada momento: `esf`, o `e_quad`, `e_glut`…, de 0 a 1. */
  on: Musculo[];
  /** Cardio: los músculos van en otro color. */
  cd?: 1;
  /** Cara de esfuerzo fija, de 0 a 1. Sin esto, la que pida el músculo que más trabaja. */
  gesto?: number;
  /** Una vez con cada lado. */
  cambia?: boolean;
  /** Cosas que salen: cuál, dónde y girada cuánto. */
  objetos?: [string, (V | ((t: number) => V))?, number?][];
  /** Giro (0, de perfil; hasta 90, de frente) y altura de la cámara, en grados. */
  camara?: [number, number];
  /** Alto al que cae la sombra del cuerpo. */
  suelo?: number;
  /** Largo de la manga, de 0 a 1. */
  manga?: number;
  nadie?: boolean;
  /** Solo un trozo de la escena: [izquierda, abajo, derecha, arriba]. */
  recorte?: [number, number, number, number];
  /** Puntos numerados de la guía: de un hueso, o del sitio. */
  marcas?: ([string, V] | V)[];
  /** Metros que corre la banda en cada ciclo. */
  zancada?: (o: Opciones) => number;
  /** Un estiramiento: entre qué momentos se aguanta la postura. Antes se entra en ella, y después se sale. */
  aguanta?: [number, number];
  /** No acaba como empieza: se desvanece al final y vuelve a salir desde el principio. */
  corte?: boolean;
  /** Cómo está si la cinta está parada. */
  parado?: Movimiento;
};

export const postura = (m: Movimiento, t: number, o: Opciones): Postura => {
  const k = Math.floor(t);
  const p = m.f(t - k, o);
  return m.cambia && k % 2 ? espejo(p) : p;
};

// ---------- Sentado ----------
const SILLA: Postura = { x: -0.14, y: 0.545, inc: -3, esp: 5, cab: 3, px: 0.27, py: 0, pz: 0.13, pg: 5, rod: 4, br: 18, ba: 6, bt: 10, co: 40, pr: 70, puno: 0.25, esf: 0 };
const EN_MUSLO: Postura = { mx: 0.09, my: 0.668, mz: 0.125, cod: 16 };
const manoMuslo = { dedos: [0.95, -0.22, -0.2], palma: [-0.2, -1, -0.12] };
const TECLADO = { dedos: [0.96, -0.16, -0.2], palma: [-0.15, -1, -0.12] };
const enTension: Movimiento = {
  n: "Tensión", s: 5, on: [], camara: [24, 12], manga: 0.16, objetos: [["silla"], ["mesa"], ["tensiometro"]],
  modo: { puesta: true, mano: (_, l) => (l === "D" ? { dedos: [1, 0.02, -0.06], palma: [0, 1, 0] } : manoMuslo) },
  f: pistas({ ...SILLA, ...EN_MUSLO, mxD: 0.275, myD: MESA + 0.033, mzD: 0.235, codD: 8, punoD: 0.3 }, [[0, { res: 0, inc: -3 }], [0.42, { res: 1, inc: -3.6 }], [0.55, { res: 0.95 }]]),
  marcas: [["pecho", [-0.09, 1.3, 0.1]], ["punteraD", [0.16, 0.06, 0.2]], ["manoD", [0.3, 1.06, 0.55]]],
};

// La silla rueda: teclea, la echa atrás, se levanta, se estira, se sienta y vuelve.
const RUEDA = 0.36;
const T = MESA + 0.05;
const atrasSilla = pistas({}, [[0, { x: 0 }], [0.27, { x: 0 }], [0.36, { x: -RUEDA }], [0.838, { x: -RUEDA }], [0.93, { x: 0 }]]);
const levantarse = pistas({ ...SILLA, cod: 18 }, [
  [0, { x: -0.14, y: 0.545, inc: 1, esp: 7, cab: 6, px: 0.27, pro: 0, mx: 0.245, my: T, mz: 0.13, hom: 0, res: 0, puno: 0.3, cod: 18 }],
  [0.24, { x: -0.14, inc: 1, esp: 7, cab: 6, px: 0.27, mx: 0.245, my: T, mz: 0.13, res: 0.3 }],
  [0.3, { x: -0.24, mx: 0.15, my: T, mz: 0.2, cab: 4, px: 0.2, pro: -6 }],
  [0.36, { x: -0.5, y: 0.545, inc: 6, esp: 8, px: -0.1, pro: 0, mx: -0.24, my: 0.67, mz: 0.16 }],
  [0.4, { x: -0.49, y: 0.547, inc: 36, esp: 12, cab: 16, px: -0.1, mx: -0.16, my: 0.66, mz: 0.17, cod: 26 }],
  [0.46, { x: -0.36, y: 0.69, inc: 41, esp: 12, cab: 18, mx: -0.1, my: 0.68, mz: 0.2 }],
  [0.53, { x: -0.16, y: 0.895, inc: 12, esp: 8, cab: 6, mx: -0.04, my: 0.86, mz: 0.27, cod: 12 }],
  [0.565, { x: -0.115, y: 0.95, inc: 1, esp: 2, cab: 0, mx: 0.06, my: 1.06, mz: 0.44, hom: 1, res: 0.6, pro: 0, cod: 14 }],
  [0.598, { mx: 0.02, my: 1.5, mz: 0.66, hom: 5, cod: 30, pro: -4 }],
  [0.64, { x: -0.085, y: 0.972, inc: -3, esp: -9, cab: -16, mx: -0.07, my: 2, mz: 0.22, hom: 10, cod: 62, res: 1, puno: 0.05, pro: -13 }],
  [0.685, { x: -0.085, y: 0.974, inc: -3, esp: -11, cab: -18, mx: -0.09, my: 2.005, mz: 0.23, hom: 11, cod: 62, pro: -14 }],
  [0.72, { mx: 0.02, my: 1.5, mz: 0.66, hom: 5, cod: 30, pro: -4 }],
  [0.75, { x: -0.12, y: 0.94, inc: 3, esp: 3, cab: 4, mx: 0.06, my: 1.0, mz: 0.4, hom: 0, cod: 12, res: 0.1, puno: 0.3, pro: 0 }],
  [0.793, { x: -0.36, y: 0.69, inc: 38, esp: 10, cab: 16, mx: -0.1, my: 0.71, mz: 0.2, cod: 24 }],
  [0.835, { x: -0.5, y: 0.545, inc: 14, esp: 8, cab: 8, mx: -0.2, my: 0.67, mz: 0.16, px: -0.1 }],
  [0.88, { x: -0.3, inc: 4, px: 0.08, pro: -5, mx: 0.02, my: 0.79, mz: 0.17 }],
  [0.93, { x: -0.14, y: 0.545, inc: 1, esp: 7, cab: 6, px: 0.27, pro: 0, mx: 0.22, my: T + 0.02, mz: 0.14, cod: 18 }],
]);
// De la cama: dormido, se incorpora apartando la manta, saca las piernas, espera sentado en el borde, se levanta y se estira.
// Tumbado mira a -z y sale por su derecha, hacia +x. Mientras gira, cada pie y cada mano van por su lado.
const B = CAMA.alto;
const ambos = (p: Postura): Postura => Object.fromEntries(Object.entries(p).flatMap(([n, v]) => [[`${n}D`, v], [`${n}I`, v]]));
const DORMIDO: Postura = {
  x: -0.38, y: B + 0.095, z: 0, gir: -90, inc: -90, esp: 5, cab: -76, cabG: -90, ojos: 1, hom: 0,
  pxD: -0.25, pxI: -0.51, pyD: B, pyI: B, pzD: -0.895, pzI: 0.895, pro: 62, pgD: -78, pgI: 102,
  mxD: -0.31, myD: B + 0.312, mzD: 0.15, codD: 45, mxI: -0.71, myI: B + 0.045, mzI: -0.02, codI: 12, anD: -150, anI: 90, lib: 0,
};
const EN_BORDE = ambos({ mx: -0.06, my: B + 0.045, mz: 0.32, cod: 14, an: 30 });
const PISA = ambos({ px: 0.27, py: 0, pz: 0.13, pg: 6 });
const DE_PIE: Postura = { x: 0.245, y: 0.932, inc: 1, esp: 2, cab: 0, hom: 0, res: 0.2, pro: 0, gir: 0, cabG: 0, ojos: 0, pr: 40, lib: 1, ...PISA, ...ambos({ mx: 0.3, my: 0.875, mz: 0.275, cod: 14, an: 0 }) };
/** La mano plana, con los dedos hacia `an` grados (0, al frente; 90, hacia fuera). */
const enCama = (p: Postura, l: "D" | "I") => ({ dedos: [Math.cos(p[`an${l}`] * RAD), -0.05, Math.sin(p[`an${l}`] * RAD)], palma: [0, -1, 0] });
const despertar = pistas({ rod: 3, puno: 0.2 }, [
  [0, { ...DORMIDO, res: 0 }],
  [0.07, { res: 1 }],
  [0.14, { ...DORMIDO, res: 0 }],
  [0.155, { ojos: 0 }],
  [0.165, { mxD: -0.2, myD: B + 0.33, mzD: 0.24 }],
  [0.19, { inc: -80, esp: 16, cab: -44, anD: -70, mxD: -0.1, myD: B + 0.05, mzD: 0.3, mxI: -0.7, mzI: -0.25 }],
  [0.27, { ...DORMIDO, ojos: 0, inc: -25, esp: 20, cab: 4, mxD: -0.12, myD: B + 0.045, mzD: 0.23, codD: 10, anD: -60, mxI: -0.66, mzI: -0.2, codI: 10, anI: 108, lib: 0 }],
  [0.34, { x: -0.36, inc: -23, esp: 18, cab: 12, gir: -82, cabG: -76, pxD: -0.2, pzD: -0.56, pyD: B + 0.02, pxI: -0.44, pzI: 0.58, pyI: B + 0.01, pro: 20, pgD: -70, pgI: 96, mxD: -0.13, mzD: 0.25, mxI: -0.62, myI: B + 0.2, mzI: 0.12, lib: 0 }],
  [0.395, { x: -0.28, gir: -42, cabG: -30, inc: -19, pxD: 0.22, pzD: -0.34, pyD: B - 0.05, pxI: 0.04, pzI: 0.56, pyI: B + 0.05, pro: 10, pgD: -32, pgI: 52, mxD: -0.23, mzD: 0.3, mxI: -0.36, myI: B + 0.26, mzI: 0.26 }],
  [0.46, { x: -0.14, y: B + 0.09, gir: 0, cabG: 0, inc: 2, esp: 14, cab: 12, ...PISA, pro: 0, ...EN_BORDE, res: 0 }],
  [0.51, { res: 1, esp: 9, cab: 4 }],
  [0.56, { res: 0, esp: 14, cab: 9 }],
  [0.61, { res: 1, esp: 9, cab: 2 }],
  [0.65, { x: -0.14, y: B + 0.09, inc: 4, esp: 10, cab: 4, gir: 0, cabG: 0, ...PISA, ...EN_BORDE, res: 0.3, pro: 0, lib: 0, pr: 76 }],
  [0.672, ambos({ mx: 0.06, my: B + 0.25, mz: 0.25 })],
  [0.69, { x: -0.13, y: B + 0.095, inc: 36, esp: 12, cab: 16, ...ambos({ mx: 0.2, my: 0.665, mz: 0.17, cod: 26, an: 0 }), lib: 0.2 }],
  [0.725, { x: 0, y: 0.68, inc: 41, cab: 18, ...ambos({ mx: 0.26, my: 0.772, mz: 0.2 }) }],
  [0.748, ambos({ mx: 0.29, my: 0.825, mz: 0.29 })],
  [0.77, { x: 0.2, y: 0.88, inc: 12, esp: 8, cab: 6, ...ambos({ mx: 0.32, my: 0.84, mz: 0.27, cod: 12 }), lib: 1, pr: 60 }],
  [0.795, { x: 0.245, y: 0.932, inc: 1, esp: 2, cab: 0, ...ambos({ mx: 0.42, my: 1.04, mz: 0.44, cod: 14 }), hom: 1, res: 0.6, pro: 0, pr: 30 }],
  [0.82, { ...ambos({ mx: 0.38, my: 1.48, mz: 0.66, cod: 30 }), hom: 5, pro: -4 }],
  [0.85, { x: 0.275, y: 0.954, inc: -3, esp: -9, cab: -16, ...ambos({ mx: 0.29, my: 1.98, mz: 0.22, cod: 62 }), hom: 10, res: 1, pro: -13 }],
  [0.885, { x: 0.275, y: 0.956, esp: -11, cab: -18, ...ambos({ mx: 0.27, my: 1.985, mz: 0.23, cod: 62 }), hom: 11, pro: -14 }],
  [0.91, { ...ambos({ mx: 0.38, my: 1.48, mz: 0.66, cod: 30 }), hom: 5, pro: -4 }],
  [0.935, DE_PIE],
  [0.99, DE_PIE],
]);
/** Los dedos sobre las teclas, cada mano a lo suyo. */
const teclea = (p: Postura, t: number, cuanto = 1): Postura => {
  const g = (f: number, d: number) => Math.max(0, sen(t * f, d)) * cuanto;
  const r = { ...p };
  for (const [l, f, d] of [["D", 23, 0], ["I", 19, 0.4]] as const) {
    for (let i = 0; i < 4; i++) r[`te${i + 1}${l}`] = 13 * g(f * (0.5 + 0.13 * i), d + i * 0.27) - 5 * g(f * 0.31, d + i * 0.4);
    r[`my${l}`] = p.my + 0.007 * g(f * 0.5, d);
    r[`mz${l}`] = p.mz + 0.018 * sen(t * 3, d) * cuanto;
    r[`mx${l}`] = p.mx + 0.012 * sen(t * 4, d + 0.3) * cuanto;
  }
  return r;
};

export const EX: Record<string, Movimiento> = {
  // ================= Piernas =================
  sentadilla: {
    n: "Sentadillas", s: 3.4, on: ["quad", "glut"], camara: [35, 8],
    f: pistas({ ...PIE, pz: 0.165, pg: 16 }, [
      [0, { x: 0, y: 0.944, inc: 1, esp: 3, cab: 1, br: 5, co: 15, ba: 8, pr: 30, res: 0.2, esf: 0.15, rod: 8, puno: 0.3 }],
      [0.07, { x: -0.012, y: 0.936, inc: 4, res: 1, br: 14, pr: 45 }],
      [0.24, { x: -0.15, y: 0.72, inc: 25, esp: 0, cab: 4, br: 74, co: 16, pr: 72, esf: 0.65, rod: 16 }],
      [0.42, { x: -0.235, y: 0.515, inc: 38, esp: 2, cab: 6, br: 123, co: 10, ba: 6, pr: 78, esf: 1, rod: 20, res: 0.7, puno: 0.14 }],
      [0.5, { x: -0.237, y: 0.512, inc: 38.5, cab: 6, br: 125, esf: 1 }],
      [0.68, { x: -0.16, y: 0.71, inc: 28, esp: 1, br: 90, co: 14, esf: 0.95, res: 0.2 }],
      [0.86, { x: 0.004, y: 0.945, inc: 0, esp: 2, br: 14, esf: 0.35, res: 0 }],
      [0.92, { x: 0.004, y: 0.946, inc: 0, br: 6, esf: 0.2, pr: 32 }],
    ]),
  },
  sentarse: {
    n: "Levantarse de la silla", s: 4.4, on: ["quad", "glut"], camara: [32, 8], objetos: [["silla", [-0.2, 0, 0]]],
    f: pistas({ ...PIE, px: 0.045, pz: 0.13, rod: 7 }, [
      [0, { x: 0.05, y: 0.952, inc: 1, esp: 3, cab: 2, br: 4, co: 15, ba: 7, pr: 28, esf: 0.15 }],
      [0.08, { x: 0.02, y: 0.942, inc: 8, br: 16 }],
      [0.24, { x: -0.18, y: 0.755, inc: 36, esp: 5, cab: 14, br: 78, co: 30, pr: 70, esf: 0.7 }],
      [0.37, { x: -0.32, y: 0.575, inc: 33, esp: 6, cab: 14, br: 72, co: 36, esf: 0.85 }],
      [0.415, { x: -0.338, y: 0.545, inc: 20, esp: 6, cab: 8, br: 52, co: 50, esf: 0.3 }],
      [0.465, { x: -0.34, y: 0.543, inc: 0, esp: 4, cab: 3, br: 19, co: 53, esf: 0.1, res: 0.6 }],
      [0.515, { x: -0.34, y: 0.543, inc: 3, br: 21, co: 53, esf: 0.2, res: 0.9 }],
      [0.6, { x: -0.325, y: 0.552, inc: 36, esp: 6, cab: 15, br: 74, co: 36, esf: 0.9 }],
      [0.69, { x: -0.2, y: 0.71, inc: 38, esp: 5, cab: 15, br: 82, co: 30, esf: 1, res: 0.3 }],
      [0.8, { x: 0, y: 0.895, inc: 12, esp: 3, cab: 5, br: 34, co: 18, esf: 0.6 }],
      [0.88, { x: 0.052, y: 0.953, inc: 0, cab: 2, br: 5, co: 15, ba: 7, pr: 30, esf: 0.2, res: 0 }],
    ]),
  },
  talones: {
    n: "Talones", s: 2.6, on: ["gem"], camara: [-24, 8],
    f: (() => {
      const g = pistas({ ...PIE, pz: 0.09, pg: 5 }, [
        [0, { pro: 0, br: 3, ba: 7, esf: 0.12, res: 0.2, esp: 3, cab: 2 }], [0.06, { pro: 0, res: 0.6 }],
        [0.36, { pro: -41, esf: 1, br: 9, ba: 14, res: 1, esp: 1, cab: 0 }], [0.52, { pro: -41.5, esf: 1, br: 9, ba: 14 }],
        [0.86, { pro: 0, esf: 0.25, br: 3, ba: 7, res: 0 }],
      ]);
      return (t: number) => {
        const p = g(t);
        const a = tobillo(p.pro);
        return { ...p, x: a[0] * 0.92, y: 0.955 + a[1] - L.tobillo };
      };
    })(),
  },
  escalon: {
    n: "Escalón", s: 3.4, on: ["quad", "glut"], camara: [30, 9], cambia: true, objetos: [["cajon", [0.43, 0, 0]]],
    f: pistas({ ...PIE, pg: 4, ba: 13 }, [
      [0, { x: 0, y: 0.954, inc: 1, z: 0, cab: 4, pxD: -0.02, pyD: 0, proD: 0, pxI: -0.02, pyI: 0, proI: 0, brD: 3, brI: 3, coI: 15, esfD: 0.15, esfI: 0.15 }],
      [0.04, { pxD: -0.02, pyD: 0, proD: -8, z: -0.02 }],
      [0.12, { x: 0.02, y: 0.95, inc: 3, z: -0.03, cab: 12, pxD: 0.16, pyD: 0.25, proD: -16, brD: -10, brI: 20, coI: 35, esfD: 0.4 }],
      [0.2, { x: 0.1, y: 0.932, inc: 11, pxD: 0.36, pyD: 0.203, proD: 0, pxI: -0.02, pyI: 0, proI: -10, esfD: 0.7 }],
      [0.25, { x: 0.18, y: 0.965, inc: 15, z: 0.01, proI: -30, pyI: 0, pxI: -0.02, esfD: 1, brD: -16, brI: 28 }],
      [0.35, { x: 0.33, y: 1.085, inc: 11, z: 0.03, pxI: 0.17, pyI: 0.25, proI: -22, esfD: 1, cab: 5 }],
      [0.44, { x: 0.378, y: 1.157, inc: 1, z: 0, pxI: 0.36, pyI: 0.203, proI: 0, brD: 3, brI: 3, coI: 15, esfD: 0.35, esfI: 0.2 }],
      [0.5, { x: 0.38, y: 1.157, inc: 1, z: 0, cab: 5, pxI: 0.36, pyI: 0.203, proI: 0, esfD: 0.4 }],
      [0.6, { x: 0.29, y: 1.055, inc: 11, z: 0.03, cab: 14, pxI: 0.13, pyI: 0.235, proI: -14, brI: 20, brD: -8, esfD: 0.95 }],
      [0.69, { x: 0.125, y: 0.93, inc: 11, z: 0.012, pxI: -0.02, pyI: 0, proI: 0, esfD: 0.6, pxD: 0.36, pyD: 0.203, proD: 0 }],
      [0.79, { x: 0.03, y: 0.94, inc: 4, z: -0.03, pxD: 0.15, pyD: 0.25, proD: -14, cab: 8, esfD: 0.25 }],
      [0.89, { x: 0, y: 0.954, inc: 1, z: 0, pxD: -0.02, pyD: 0, proD: 0, cab: 4, brD: 3, brI: 3, coI: 15, esfD: 0.15 }],
    ]),
  },
  marcha: {
    n: "Rodillas arriba", s: 1.25, on: ["quad", "abd"], cd: 1, gesto: 0.35, camara: [34, 8],
    f: (() => {
      const g = pistas({ ...PIE, pz: 0.09, pg: 3, ba: 25, bt: 4, pr: 10, puno: 0.6 }, [
        [0, { px: -0.02, py: 0, pro: 0, rod: 2, ded: 1, br: 24, co: 88, e_quad: 0.2 }],
        [0.06, { px: -0.03, py: 0.03, pro: -18, ded: 0.7, br: 14, e_quad: 0.7 }],
        [0.15, { px: 0.12, py: 0.28, pro: -20, ded: 0.4, br: -16, co: 98, e_quad: 0.95 }],
        [0.25, { px: 0.3, py: 0.47, pro: -12, ded: 0.5, rod: 4, br: -28, co: 104, e_quad: 1 }],
        [0.35, { px: 0.14, py: 0.28, pro: -16, br: -12, co: 98, e_quad: 0.6 }],
        [0.45, { px: -0.01, py: 0.03, pro: -15, ded: 0.8, br: 16, e_quad: 0.25 }],
        [0.5, { px: -0.02, py: 0, pro: -6, ded: 1, br: 24, co: 88, e_quad: 0.35 }],
        [0.55, { px: -0.02, py: 0, pro: 0, e_quad: 0.4 }],
        [0.75, { px: -0.02, py: 0, pro: 0, br: 46, co: 100, e_quad: 0.35 }],
        [0.95, { px: -0.02, py: 0, pro: 0 }],
      ], true);
      return (t: number) => {
        const s = sen(t);
        return { ...g(t), y: 0.945 - 0.012 * cos(2 * t), z: -0.028 * s, gir: -5 * s, lad: 2 * s, espG: 9 * s, espL: -2 * s, esp: 3 + 2 * Math.abs(s), e_abd: 0.35 + 0.65 * Math.abs(s) };
      };
    })(),
  },
  zancada: {
    n: "Zancadas", s: 3.6, on: ["quad", "glut"], camara: [32, 8], modo: { ancla: "lumbar", mano: { dedos: [...CADERA.dedos], palma: [...CADERA.palma] } },
    f: pistas({ ...PIE, pxD: 0.36, pxI: -0.54, pg: 3, pgI: 0, ...EN_CADERA, my: 1.1, mz: 0.25, puno: 0.05, myD: 1.125 }, [
      [0, { x: -0.005, y: 0.805, inc: 2, cab: 3, proI: -48, esfD: 0.35, esfI: 0.25 }],
      [0.07, { y: 0.8, res: 1 }],
      [0.42, { x: -0.03, y: 0.525, inc: 4, cab: 5, proI: -62, esfD: 1, esfI: 0.7, res: 0.6 }],
      [0.5, { x: -0.03, y: 0.523, inc: 4, proI: -62, esfD: 1, esfI: 0.7 }],
      [0.86, { x: -0.005, y: 0.808, inc: 1.5, cab: 3, proI: -47.5, esfD: 0.45, esfI: 0.3, res: 0 }],
    ]),
  },
  pared: {
    n: "Pared", s: 4.5, on: ["quad", "glut"], camara: [34, 8], objetos: [["pared", [-0.135, 0, 0]]],
    f: (() => {
      const g = pistas({ ...PIE, x: 0, inc: 0, esp: 0, px: 0.41, pz: 0.14, pg: 6, br: -1, ba: 13, bt: 0, co: 8, pr: 62, puno: 0.16, e_glut: 0.5 }, [
        [0, { y: 0.522, res: 0, cab: 0, esf: 0.8 }], [0.4, { y: 0.525, res: 1, cab: -2, esf: 0.95 }], [0.5, { res: 1 }], [0.9, { res: 0.05, esf: 0.8 }],
      ]);
      // Con el esfuerzo, las piernas tiemblan un poco.
      return (t: number) => {
        const p = g(t);
        return { ...p, y: p.y + 0.0012 * sen(t * 27), rod: 5 + 0.5 * sen(t * 22) };
      };
    })(),
  },
  paso_atras: {
    n: "Paso atrás", s: 3.6, on: ["quad", "glut"], camara: [32, 8], cambia: true,
    f: pistas({ ...PIE, pg: 4, pxI: -0.02, pyI: 0, pr: 20, ba: 18 }, [
      [0, { x: 0, y: 0.954, inc: 1, cab: 2, z: 0, pxD: -0.02, pyD: 0, proD: 0, dedD: 1, brD: 3, brI: 3, coD: 15, coI: 15, esfI: 0.15, esfD: 0.1 }],
      [0.05, { z: -0.03, proD: -14, pyD: 0.004, pxD: -0.03, res: 1 }],
      [0.15, { x: -0.04, y: 0.915, inc: 4, pxD: -0.34, pyD: 0.06, proD: -42, dedD: 0.75, brD: 8, brI: -4, esfI: 0.5 }],
      [0.26, { x: -0.16, y: 0.78, inc: 7, pxD: -0.785, pyD: 0, proD: -44, dedD: 1, z: -0.012 }],
      [0.42, { x: -0.265, y: 0.527, inc: 6, cab: 5, pxD: -0.785, pyD: 0, proD: -62, brD: 34, brI: -22, coD: 74, coI: 62, esfI: 1, esfD: 0.6, res: 0.6 }],
      [0.5, { x: -0.265, y: 0.525, inc: 6, pxD: -0.785, pyD: 0, proD: -62, brD: 34, brI: -22, coD: 74, coI: 62, esfI: 1 }],
      [0.64, { x: -0.16, y: 0.78, inc: 9, pxD: -0.785, pyD: 0, proD: -46, z: -0.014, esfI: 0.95 }],
      [0.76, { x: -0.04, y: 0.92, inc: 4, pxD: -0.34, pyD: 0.07, proD: -38, dedD: 0.75, z: -0.03, brD: 10, brI: -2, esfI: 0.6, res: 0.1 }],
      [0.88, { x: 0, y: 0.955, inc: 0.5, cab: 2, pxD: -0.02, pyD: 0, proD: 0, dedD: 1, z: 0, brD: 3, brI: 3, coD: 15, coI: 15, esfI: 0.2, esfD: 0.1 }],
    ]),
  },

  // ================= Brazos y pecho =================
  flexion_mesa: {
    n: "Encimera", s: 3.2, on: ["tri", "pec"], camara: [14, 8], objetos: [["encimera", [0.42, 0, 0]]],
    modo: { puesta: true, mano: { dedos: [1, 0.05, -0.15], palma: [0.05, -1, 0] } },
    f: (() => {
      const g = pistas({ mx: 0.465, my: 0.952, mz: 0.235, pz: 0.08, puno: 0.05, esp: 2, ade: 4 }, [
        [0, { g: 54.5, cod: 24, esf: 0.3, res: 0.2 }], [0.06, { res: 1 }], [0.42, { g: 41, cod: 40, esf: 0.95, res: 0.7 }], [0.49, { g: 40.8, cod: 40, esf: 1 }], [0.7, { g: 48.5, esf: 1, res: 0.2 }], [0.86, { g: 54.7, cod: 24, esf: 0.4, res: 0 }],
      ]);
      return (t: number) => {
        const p = g(t);
        return { ...p, ...tabla(p.g, -0.87, 0), cab: 76 - p.g };
      };
    })(),
  },
  flexion_pared: {
    n: "En la pared", s: 3.2, on: ["tri", "pec"], camara: [12, 8], objetos: [["muro", [0.929, 0, 0], 180]], modo: { puesta: true, mano: EN_PARED },
    f: (() => {
      const g = pistas({ mx: 0.85, my: 1.31, mz: 0.235, pz: 0.09, pg: 2, puno: 0.05, esp: 2, cab: 5, ade: 4 }, [
        [0, { g: 78, cod: 22, esf: 0.25, res: 0.2 }], [0.06, { res: 1 }], [0.42, { g: 64, cod: 42, esf: 0.9, res: 0.7 }], [0.49, { g: 63.9, cod: 42, esf: 0.95 }], [0.7, { g: 72.5, esf: 0.95, res: 0.2 }], [0.86, { g: 78.1, cod: 22, esf: 0.35, res: 0 }],
      ]);
      return (t: number) => {
        const p = g(t);
        return { ...p, ...tabla(p.g, 0, 0) };
      };
    })(),
  },
  boxeo: {
    n: "Boxeo", s: 2.1, on: ["tri", "del", "abd"], cd: 1, gesto: 0.5, camara: [40, 8], modo: { puesta: true },
    f: (() => {
      const g = pistas({ esp: 7, cab: 5, pxI: 0.17, pzI: 0.1, pyI: 0, pxD: -0.25, pzD: 0.12, pyD: 0, pgI: 4, rod: 4, cod: 20, puno: 1, mun: -4 }, [
        [0, { x: -0.02, inc: 5, gir: 26, espG: 5, lad: 0, mxI: 0.33, myI: 1.42, mzI: 0.12, mxD: 0.24, myD: 1.38, mzD: 0.13, prI: 24, prD: 24, codI: 34, codD: 52, homI: 4, homD: 4, proD: -20, pgD: 34, esfI: 0.3, esfD: 0.3, e_abd: 0.4, e_delI: 0.45, e_delD: 0.45 }],
        // Directo con la de delante
        [0.04, { mxI: 0.31, gir: 25 }],
        [0.125, { x: 0.015, inc: 7, gir: 30, espG: 5, mxI: 0.715, myI: 1.43, mzI: 0.02, prI: 84, codI: 46, homI: 13, mxD: 0.28, myD: 1.365, mzD: 0.14, codD: 60, esfI: 1, e_delI: 1, e_abd: 0.7 }],
        [0.22, { x: 0.01, gir: 28, espG: 4, mxI: 0.36, myI: 1.42, mzI: 0.12, prI: 26, codI: 36, homI: 5, mxD: 0.275, myD: 1.37, mzD: 0.14, codD: 60, esfI: 0.4, esfD: 0.4 }],
        // Cruzado con la de atrás: gira la cadera y pivota el pie
        [0.315, { x: 0.045, inc: 9, gir: -4, espG: -13, proD: -40, pgD: 4, mxD: 0.735, myD: 1.425, mzD: -0.01, prD: 84, codD: 44, homD: 13, mxI: 0.3, myI: 1.385, mzI: 0.13, codI: 46, esfD: 1, e_delD: 1, e_abd: 1 }],
        [0.43, { x: 0, inc: 5, gir: 24, espG: 4, proD: -21, pgD: 32, mxD: 0.255, myD: 1.395, mzD: 0.125, prD: 24, codD: 55, homD: 4, mxI: 0.33, myI: 1.42, mzI: 0.12, codI: 34, esfD: 0.4, e_delD: 0.5, e_abd: 0.45 }],
        // Esquiva
        [0.54, { x: -0.03, lad: 7, inc: 10, gir: 29, espG: 5, mxI: 0.31, codI: 46, mxD: 0.275, myD: 1.405, mzD: 0.145, codD: 55, e_abd: 0.75 }],
        // Otro directo, y a la guardia
        [0.655, { x: 0.02, lad: 1, inc: 7, gir: 30, espG: 5, mxI: 0.715, myI: 1.43, mzI: 0.02, prI: 84, codI: 46, homI: 13, mxD: 0.28, myD: 1.365, mzD: 0.14, codD: 60, esfI: 1, e_delI: 1, e_abd: 0.7 }],
        [0.76, { x: 0, lad: 0, inc: 5, gir: 27, espG: 5, mxI: 0.33, myI: 1.42, mzI: 0.12, prI: 24, codI: 34, homI: 4, mxD: 0.25, myD: 1.38, mzD: 0.13, codD: 54, esfI: 0.3, e_delI: 0.45, e_abd: 0.4 }],
        [0.88, { x: -0.028, gir: 25 }],
      ]);
      return (t: number) => {
        const p = g(t);
        // Va botando, y las manos con el cuerpo.
        const bota = 0.011 * cos(t * 4, 0.1) - 0.0035 * p.lad;
        return { ...p, y: 0.9 + bota, myD: p.myD + bota * 0.8, myI: p.myI + bota * 0.8 };
      };
    })(),
  },
  flexion_rodillas: {
    n: "Con rodillas", s: 3.2, on: ["tri", "pec", "del"], camara: [22, 12], objetos: ESTERILLA, suelo: M, modo: { suelta: true, puesta: true, mano: EN_SUELO },
    f: (() => {
      const g = pistas({ mx: 0.32, ...APOYADA, hom: -10, mz: 0.25, esp: 0, ade: 5 }, [
        [0, { g: 35.6, cod: 24, esf: 0.35, res: 0.2 }], [0.06, { res: 1 }], [0.42, { g: 10.5, cod: 44, esf: 0.95, res: 0.7 }], [0.49, { g: 10.3, cod: 44, esf: 1 }], [0.7, { g: 25, esf: 1, res: 0.2 }], [0.86, { g: 35.8, cod: 24, esf: 0.45, res: 0 }],
      ]);
      return (t: number) => {
        const p = g(t);
        return { ...p, ...tablaRodillas(p.g, -0.45), cab: 72 - p.g * 0.6 };
      };
    })(),
  },
  flexion: {
    n: "Flexiones", s: 3.2, on: ["tri", "pec", "del"], camara: [22, 12], objetos: ESTERILLA, suelo: M, modo: { puesta: true, mano: EN_SUELO },
    f: (() => {
      const g = pistas({ mx: 0.55, ...APOYADA, mz: 0.25, pz: 0.07, ade: 5 }, [
        [0, { g: 18.2, cod: 24, esf: 0.4, res: 0.2, esp: 1 }], [0.06, { res: 1 }], [0.42, { g: 1.2, cod: 46, esf: 0.95, res: 0.7, esp: -1 }], [0.49, { g: 1, cod: 46, esf: 1 }], [0.68, { g: 10, esf: 1, res: 0.2 }], [0.86, { g: 18.4, cod: 24, esf: 0.5, res: 0, esp: 1.5 }],
      ]);
      return (t: number) => {
        const p = g(t);
        return { ...p, ...tabla(p.g, -0.87), cab: 80 - p.g };
      };
    })(),
  },
  fondos: {
    n: "Fondos", s: 3.2, on: ["tri", "pec"], camara: [26, 9], objetos: [["banco", [-0.2, 0, 0]]], modo: { puesta: true, mano: { dedos: [0.78, -0.62, 0.05], palma: [-0.6, -0.8, 0] } },
    f: pistas({ ...PIE, px: 0.6, pg: 4, mx: -0.06, my: 0.508, mz: 0.215, puno: 0.2 }, [
      [0, { x: 0.06, y: 0.538, inc: 3, esp: 3, cab: 3, cod: 4, hom: -6, esf: 0.4, res: 0.2 }],
      [0.06, { res: 1 }],
      [0.42, { x: 0.085, y: 0.31, inc: 0, esp: 7, cab: 4, cod: 8, hom: 5, esf: 0.95, res: 0.7 }],
      [0.49, { x: 0.085, y: 0.308, inc: 0, hom: 5, cod: 8, esf: 1 }],
      [0.7, { x: 0.07, y: 0.43, esf: 1, res: 0.2 }],
      [0.86, { x: 0.06, y: 0.54, inc: 3, esp: 3, cab: 3, cod: 4, hom: -7, esf: 0.5, res: 0 }],
    ]),
  },

  // ================= Abdomen =================
  abdominal: {
    n: "Abdominales", s: 3, on: ["abd"], camara: [24, 14], objetos: ESTERILLA, suelo: M, modo: { ancla: "cabeza", mano: EN_CABEZA },
    f: pistas({ ...BOCA_ARRIBA, x: 0.1, px: 0.52, pg: 3, mx: 0.03, my: 1.645, mz: 0.17, cod: 96, puno: 0.16 }, [
      [0, { esp: 5, inc: -90, cab: -84, esf: 0.25, res: 0.6 }],
      [0.07, { esp: 6, cab: -82, esf: 0.4, res: 1 }],
      [0.36, { esp: 43, inc: -87, cab: -46, esf: 1, res: 0.1 }],
      [0.52, { esp: 44, inc: -87, cab: -45, esf: 1, res: 0 }],
      [0.88, { esp: 5, inc: -90, cab: -84, esf: 0.3, res: 0.5 }],
    ]),
  },
  plancha_rodillas: {
    n: "Plancha con rodillas", s: 4, on: ["abd", "obl", "glut"], camara: [22, 12], objetos: ESTERILLA, suelo: M, modo: { suelta: true, puesta: true, mano: { dedos: [1, 0.02, -0.25], palma: [0, -1, 0] } },
    f: (() => {
      const g = pistas({ mx: 0.66, mz: 0.16, my: 0.064 + M, cod: 2, puno: 0.08, cab: 66, ade: 3 }, [[0, { g: 18.2, res: 0, esp: 2, esf: 0.8 }], [0.42, { g: 18.5, res: 1, esp: 3.5, esf: 1 }], [0.5, { res: 1 }], [0.9, { res: 0.05 }]]);
      return (t: number) => {
        const p = g(t);
        return { ...p, ...tablaRodillas(p.g + 0.06 * sen(t * 23), -0.5) };
      };
    })(),
  },
  plancha: {
    n: "Plancha", s: 4, on: ["abd", "obl", "glut"], camara: [22, 12], objetos: ESTERILLA, suelo: M, modo: { puesta: true, mano: { dedos: [1, 0.02, -0.25], palma: [0, -1, 0] } },
    f: (() => {
      const g = pistas({ mx: 0.865, mz: 0.16, my: 0.064 + M, cod: 2, pz: 0.07, puno: 0.08, cab: 78, ade: 3 }, [[0, { g: 6.3, res: 0, esp: 2, esf: 0.8 }], [0.42, { g: 6.6, res: 1, esp: 3, esf: 1 }], [0.5, { res: 1 }], [0.9, { res: 0.05 }]]);
      return (t: number) => {
        const p = g(t);
        return { ...p, ...tabla(p.g + 0.05 * sen(t * 25), -0.87) };
      };
    })(),
  },
  plancha_alta: {
    n: "Plancha alta", s: 4, on: ["abd", "obl", "tri"], camara: [22, 12], objetos: ESTERILLA, suelo: M, modo: { puesta: true, mano: EN_SUELO },
    f: (() => {
      const g = pistas({ mx: 0.56, ...APOYADA, mz: 0.22, pz: 0.07, cod: 20, cab: 66, ade: 7, e_tri: 0.55 }, [[0, { g: 18.6, res: 0, esp: 1, esf: 0.75 }], [0.42, { g: 18.8, res: 1, esp: 2, esf: 0.95 }], [0.5, { res: 1 }], [0.9, { res: 0.05 }]]);
      return (t: number) => {
        const p = g(t);
        return { ...p, ...tabla(p.g + 0.05 * sen(t * 24), -0.87) };
      };
    })(),
  },
  escalador: {
    n: "Escalador", s: 2.1, on: ["abd", "obl", "quad"], cd: 1, gesto: 0.7, camara: [24, 12], objetos: ESTERILLA, suelo: M, modo: { puesta: true, mano: EN_SUELO },
    f: (() => {
      const t0 = tabla(16.5, -0.87);
      const atras: Postura = { px: -0.87, py: M, pro: -70 };
      const g = pistas({ mx: 0.555, ...APOYADA, mz: 0.22, cod: 18, pz: 0.07, ade: 7, cab: 66 }, [
        [0, { ...atras, ded: 1, rod: 0, e_quad: 0.3 }],
        [0.07, { ...tob(-0.66, 0.27, -70), ded: 0.75, e_quad: 0.8 }],
        [0.17, { ...tob(-0.3, 0.3, -52), ded: 0.6, rod: 5 }],
        [0.25, { ...tob(0, 0.29, -38), ded: 0.6, rod: 8, e_quad: 1 }],
        [0.33, { ...tob(-0.28, 0.3, -50), ded: 0.6, rod: 5 }],
        [0.43, { ...tob(-0.64, 0.27, -70), ded: 0.75, e_quad: 0.6 }],
        [0.5, { ...atras, ded: 1, rod: 0, e_quad: 0.45 }],
        [0.75, { ...atras, ded: 1, rod: 0, e_quad: 0.35 }],
        [0.95, { ...atras, ded: 1, rod: 0 }],
      ], true);
      return (t: number) => {
        const s = sen(t);
        const c = cos(2 * t);
        return { ...g(t), x: t0.x - 0.03 + 0.006 * c, y: t0.y + 0.075 - 0.01 * c, inc: 80, esp: 1 + 4 * Math.abs(s), lad: 3 * s, espL: -2 * s, e_abd: 0.55 + 0.45 * Math.abs(s), e_obl: 0.5 + 0.4 * Math.abs(s) };
      };
    })(),
  },
  bicho: {
    n: "Boca arriba", s: 4, on: ["abd"], camara: [24, 14], objetos: [["esterilla", [-0.02, 0, 0]]], suelo: M, cambia: true, modo: { suelta: true },
    f: pistas({ ...BOCA_ARRIBA, x: 0.05, esp: 2, puno: 0.14, brI: 90, coI: 6, baI: 2, muD: 181, flD: 88, tobD: 4, prI: 20, ab: 3 }, [
      [0, { brD: 90, baD: 2, coD: 6, prD: 20, muI: 181, flI: 88, tobI: 4, esf: 0.5, res: 0.4 }],
      [0.06, { res: 1 }],
      [0.42, { brD: 171, baD: 8, coD: 5, prD: 0, muI: 99, flI: 6, tobI: 22, esf: 1, res: 0.1 }],
      [0.52, { brD: 171.5, muI: 98.5, flI: 6, tobI: 22, esf: 1, res: 0.1 }],
      [0.88, { brD: 90, baD: 2, coD: 6, prD: 20, muI: 181, flI: 88, tobI: 4, esf: 0.55, res: 0.5 }],
    ]),
  },
  bici_suelo: {
    n: "Bicicleta en el suelo", s: 2.4, on: ["abd", "obl", "quad"], camara: [26, 15], objetos: ESTERILLA, suelo: M, modo: { suelta: true, ancla: "cabeza", mano: EN_CABEZA },
    f: (() => {
      const g = pistas({ ...BOCA_ARRIBA, x: 0.05, inc: -87, cab: -50, mx: 0.03, my: 1.645, mz: 0.17, cod: 92, puno: 0.16, ab: 2, e_abd: 0.85 }, [
        [0, { mu: 206, fl: 116, tob: 4, e_quad: 0.8 }], [0.1, { mu: 203, fl: 112 }], [0.3, { mu: 158, fl: 60, tob: 12, e_quad: 0.5 }], [0.5, { mu: 109, fl: 8, tob: 24, e_quad: 0.45 }], [0.6, { mu: 109, fl: 9 }], [0.8, { mu: 158, fl: 84, tob: 12, e_quad: 0.9 }],
      ], true);
      return (t: number) => {
        const c = cos(t, -0.04);
        return { ...g(t), esp: 33 + 3 * Math.abs(c), espG: 27 * c, e_oblI: 0.35 + 0.65 * Math.max(0, c), e_oblD: 0.35 + 0.65 * Math.max(0, -c) };
      };
    })(),
  },
  piernas: {
    n: "Elevación de piernas", s: 4, on: ["abd", "quad"], camara: [22, 12], objetos: [["esterilla", [-0.02, 0, 0]]], suelo: M, modo: { suelta: true },
    f: pistas({ ...BOCA_ARRIBA, x: 0.02, br: -5, ba: 14, ab: 0 }, [
      [0, { mu: 97, fl: 5, tob: 26, inc: -90, esp: 3, esf: 0.7, res: 0.5 }],
      [0.06, { mu: 97.5, res: 0.9 }],
      [0.4, { mu: 174, fl: 9, tob: 14, inc: -92, esp: 6, esf: 0.6, res: 0 }],
      [0.5, { mu: 175, fl: 9, inc: -92, esf: 0.55, res: 0.1 }],
      [0.88, { mu: 97, fl: 5, tob: 26, inc: -90, esp: 3, esf: 1, res: 0.8 }],
    ]),
  },

  // ================= Glúteos y espalda =================
  puente: {
    n: "Puente de glúteos", s: 3.4, on: ["fem", "glut"], camara: [20, 10], objetos: ESTERILLA, suelo: M, modo: { puesta: true, mano: { dedos: [1, -0.05, 0.06], palma: [0, -1, 0] } },
    f: (() => {
      const g = pistas({ ...BOCA_ARRIBA, cab: -86, px: 0.4, pz: 0.125, mx: 0.02, ...APOYADA, mz: 0.315, cod: 25, rod: 3 }, [
        [0, { g: 0, esp: 4, esf: 0.2, res: 0.6 }], [0.05, { g: 0, res: 1, esf: 0.35 }], [0.36, { g: 29.5, esp: -2, esf: 1, res: 0.1 }], [0.52, { g: 30, esp: -3, esf: 1, res: 0 }], [0.88, { g: 0, esp: 4, esf: 0.25, res: 0.5 }],
      ]);
      return (t: number) => {
        const p = g(t);
        return { ...p, ...puente(p.g) };
      };
    })(),
  },
  puente_una: {
    n: "Puente a una pierna", s: 3.4, on: ["fem", "glut"], camara: [22, 10], objetos: ESTERILLA, suelo: M, modo: { suelta: { I: true }, puesta: true, mano: { dedos: [1, -0.05, 0.06], palma: [0, -1, 0] } },
    f: (() => {
      const g = pistas({ ...BOCA_ARRIBA, cab: -86, px: 0.4, pz: 0.1, mx: 0.02, ...APOYADA, mz: 0.315, cod: 25, abI: 2, flI: 5, tobI: 8, esfI: 0.15 }, [
        [0, { g: 0, esp: 4, muI: 143, esfD: 0.25, res: 0.6 }], [0.05, { g: 0, res: 1, esfD: 0.4 }], [0.36, { g: 28.5, esp: -2, muI: 125, esfD: 1, res: 0.1 }], [0.52, { g: 29, esp: -3, muI: 124, esfD: 1, res: 0 }], [0.88, { g: 0, esp: 4, muI: 143, esfD: 0.3, res: 0.5 }],
      ]);
      return (t: number) => {
        const p = g(t);
        return { ...p, ...puente(p.g) };
      };
    })(),
  },
  pierna_atras: {
    n: "Pierna atrás", s: 3, on: ["glut", "fem"], camara: [-20, 8], objetos: [["muro", [0.6, 0, 0], 180]], modo: { suelta: { D: true }, puesta: true, mano: EN_PARED },
    f: pistas({ ...PIE, pzI: 0.085, z: -0.03, mx: 0.52, my: 1.3, mz: 0.21, cod: 24, puno: 0.06, abD: 1, esfI: 0.15 }, [
      [0, { x: 0, y: 0.952, inc: 4, esp: 3, cab: 3, muD: 3, flD: 12, tobD: -6, esfD: 0.2 }],
      [0.06, { muD: 4, flD: 15, res: 1 }],
      [0.2, { muD: -11, flD: 24, tobD: -10, z: -0.036 }],
      [0.4, { x: 0.018, inc: 14, esp: -2, cab: 5, muD: -32, flD: 7, tobD: 12, esfD: 1, res: 0.1 }],
      [0.52, { x: 0.018, inc: 14.3, esp: -2, muD: -33, flD: 7, tobD: 12, esfD: 1, res: 0 }],
      [0.74, { muD: -10, flD: 24, tobD: -10, z: -0.036 }],
      [0.88, { x: 0, inc: 4, esp: 3, cab: 3, muD: 3, flD: 12, tobD: -6, esfD: 0.25, res: 0.4 }],
    ]),
  },
  patada: {
    n: "Patada atrás", s: 3, on: ["glut", "fem"], camara: [-14, 12], objetos: ESTERILLA, suelo: M, modo: { suelta: true, puesta: true, mano: EN_SUELO },
    f: pistas({ x: -0.25, y: RODILLA + M + L.muslo, inc: 78, esp: 1, cab: 71, mx: 0.225, ...APOYADA, mz: 0.2, cod: 20, muI: 0, flI: 86, tobI: 70, ab: 0, esfI: 0.12, ade: 3 }, [
      [0, { muD: 0, flD: 86, tobD: 70, lad: 0, z: 0, esfD: 0.2 }],
      [0.08, { muD: 1, flD: 98, tobD: 50, res: 1, z: -0.012 }],
      [0.4, { muD: -93, flD: 88, tobD: -8, lad: -3, z: -0.018, esfD: 1, res: 0.1 }],
      [0.52, { muD: -94, flD: 88, tobD: -8, lad: -3, z: -0.018, esfD: 1, res: 0 }],
      [0.8, { muD: -6, flD: 99, tobD: 46, z: -0.01, esfD: 0.4 }],
      [0.9, { muD: 0, flD: 86, tobD: 70, lad: 0, z: 0, esfD: 0.22, res: 0.5 }],
    ]),
  },
  cuadrupedia: {
    n: "Cuatro patas", s: 4, on: ["glut", "lum", "del"], camara: [20, 12], objetos: ESTERILLA, suelo: M, cambia: true, modo: { suelta: true, puesta: true, mano: EN_SUELO },
    f: pistas({ x: -0.25, y: RODILLA + M + L.muslo, inc: 78, esp: 0, mxI: 0.2, myI: 0.037 + M, mz: 0.2, cod: 20, pr: 48, mun: 2, puno: 0, pul: 22, muD: 0, flD: 86, tobD: 70, ab: 0, ade: 3 }, [
      [0, { mxD: 0.2, myD: 0.037 + M, muI: 0, flI: 86, tobI: 70, cab: 74, z: 0, lad: 0, homD: 0, libD: 0, esf: 0.2, e_delD: 0.15, e_glutI: 0.15 }],
      [0.07, { mxD: 0.225, myD: 0.056 + M, libD: 0.05, muI: -2, flI: 88, tobI: 67, res: 1, z: 0.008 }],
      [0.24, { mxD: 0.57, myD: 0.33, libD: 0.7, muI: -46, flI: 52, tobI: 34, e_delD: 0.7, e_glutI: 0.7 }],
      [0.42, { mxD: 0.79, myD: 0.67, libD: 1, muI: -93, flI: 4, tobI: 14, cab: 70, z: 0.016, lad: 1.5, homD: 4, esf: 1, e_delD: 1, e_glutI: 1, res: 0.2 }],
      [0.54, { mxD: 0.792, myD: 0.675, libD: 1, muI: -93.5, flI: 4, tobI: 14, cab: 70, z: 0.016, lad: 1.5, homD: 4, esf: 1, e_delD: 1, e_glutI: 1, res: 0.1 }],
      [0.72, { mxD: 0.57, myD: 0.33, libD: 0.7, muI: -46, flI: 52, tobI: 34, e_delD: 0.6, e_glutI: 0.6 }],
      [0.88, { mxD: 0.2, myD: 0.037 + M, muI: 0, flI: 86, tobI: 70, cab: 74, z: 0, lad: 0, homD: 0, libD: 0, esf: 0.25, e_delD: 0.15, e_glutI: 0.15, res: 0.4 }],
    ]),
  },
  superman: {
    n: "Superman", s: 3.4, on: ["glut", "lum", "esp"], camara: [-16, 14], objetos: [["esterilla", [0.02, 0, 0]]], suelo: M, modo: { suelta: true },
    f: pistas({ x: 0, y: 0.15 + M, inc: 90, ab: 5, ba: 12, co: 8, puno: 0.1, pr: 0 }, [
      [0, { esp: -5, cab: 82, br: 171, mu: -87, fl: 2, tob: 42, esf: 0.2, res: 0.5 }],
      [0.06, { esp: -5, br: 171, mu: -87, res: 1, esf: 0.35 }],
      [0.4, { esp: -22, cab: 74, br: 177, mu: -101, fl: 4, tob: 36, esf: 1, res: 0.5 }],
      [0.52, { esp: -22.5, cab: 74, br: 177, mu: -101.5, fl: 4, tob: 36, esf: 1, res: 0.5 }],
      [0.88, { esp: -5, cab: 82, br: 171, mu: -87, fl: 2, tob: 42, esf: 0.25, res: 0.3 }],
    ]),
  },

  // ================= Cardio =================
  cinta: {
    n: "Caminar", s: (o) => pasoAndar(velAndar(o)), on: ["quad", "gem", "glut"], cd: 1, gesto: 0, camara: [30, 9], objetos: [["cinta"]], suelo: ALTO_CINTA,
    zancada: (o) => (velAndar(o) / 3.6) * pasoAndar(velAndar(o)), f: enCinta((t, o) => andar(velAndar(o))(t)),
  },
  correr: {
    n: "Correr", s: (o) => pasoCorrer(velCorrer(o)), on: ["quad", "gem", "glut"], cd: 1, gesto: 0.45, camara: [30, 9], objetos: [["cinta"]], suelo: ALTO_CINTA,
    zancada: (o) => (velCorrer(o) / 3.6) * pasoCorrer(velCorrer(o)), f: enCinta((t, o) => correr(velCorrer(o))(t)),
  },
  andar: { n: "Andar", s: (o) => pasoAndar(velAndar(o)), on: ["quad", "gem", "glut"], cd: 1, gesto: 0, camara: [26, 8], f: (t, o) => andar(velAndar(o))(t) },
  bici: {
    n: "Bicicleta", s: 0.95, on: ["quad", "gem", "glut"], cd: 1, gesto: 0.25, camara: [28, 9], objetos: [["bici"]], modo: { puesta: true, mano: { dedos: [0.94, -0.3, -0.12], palma: [-0.3, -0.95, 0.02] } },
    f: (t) => {
      // Los pies, donde estén los pedales.
      const pie = (l: "D" | "I", fase: number): Postura => {
        const a = -(t + fase) * TAU;
        const b = cos(t + fase, 0.2);
        return {
          [`px${l}`]: PEDAL.c[0] + PEDAL.r * Math.cos(a) - L.puntera, [`py${l}`]: PEDAL.c[1] + PEDAL.r * Math.sin(a) + 0.012, [`pro${l}`]: -inclinaPedal(a),
          [`e_quad${l}`]: 0.2 + 0.8 * suave(-0.2, 0.9, b), [`e_gem${l}`]: 0.15 + 0.85 * suave(-0.1, 0.9, cos(t + fase, 0.07)), [`e_glut${l}`]: 0.1 + 0.8 * suave(0, 1, b),
        };
      };
      const s = sen(t, 0.06);
      return { x: -0.2, y: 1.1, z: 0.01 * s, inc: 13, gir: 1.5 * s, lad: 1.8 * s, esp: 13, espL: -1.6 * s, espG: -2 * s, cab: 7 + 0.8 * cos(2 * t), pz: PEDAL.z, rod: 1, mx: 0.268, my: 1.226, mz: 0.2, cod: 26, puno: 0.74, abre: 0, ...pie("D", 0), ...pie("I", 0.5) };
    },
  },

  // ================= Medirse =================
  reposo: {
    n: "Reposo", s: 5, on: [], camara: [30, 10], objetos: [["silla"], ["mesa", [0.34, 0, 0]]], modo: { puesta: true, mano: manoMuslo },
    f: pistas({ ...SILLA, ...EN_MUSLO }, [[0, { res: 0, inc: -3, cab: 4 }], [0.42, { res: 1, inc: -3.6, cab: 2.5 }], [0.55, { res: 0.95 }]]),
    marcas: [["pecho", [-0.09, 1.3, 0.1]], ["punteraD", [0.16, 0.06, 0.2]], ["manoD", [0.25, 1.13, 0.52]]],
  },
  tension: enTension,
  manguito: { ...enTension, n: "Manguito", camara: [34, 14], recorte: [-0.36, -0.27, 0.62, 0.45], marcas: [["brazoD", [0.02, 1.33, 0.33]], ["brazoD", [0.03, 1.225, 0.42]], ["manoD", [0.25, 1.12, 0.53]]] },
  peso: {
    n: "Peso", s: 5, on: [], camara: [38, 9], objetos: [["bascula"]], modo: { descalzo: true },
    f: pistas({ ...PIE, px: 0, py: 0.031, pz: 0.085, pg: 6, y: 0.967, x: 0.01, ba: 8 }, [[0, { res: 0, z: -0.003, cab: 0 }], [0.42, { res: 1, z: 0.003, cab: -1 }], [0.55, { res: 0.95 }]]),
    marcas: [["cabeza", [-0.17, 1.72, 0]], ["pecho", [0.14, 1.3, 0.06]], ["punteraD", [0.17, 0.05, 0.2]]],
  },

  // ================= La silla =================
  sentado: {
    n: "Sentado", s: 9, on: [], camara: [30, 11], objetos: [["silla"], ["escritorio"]], modo: { puesta: true, mano: TECLADO },
    f: (t) => {
      // Teclea, coge un rato el ratón y mira de cerca la pantalla.
      const raton = suave(0.4, 0.47, t) * (1 - suave(0.8, 0.87, t));
      const mira = suave(0.46, 0.52, t) * (1 - suave(0.62, 0.68, t));
      const p = levantarse(0);
      const q = teclea({ ...p, inc: p.inc + 1.2 * sen(t), esp: 7 + 1.5 * sen(t, 0.2), cab: 6 + 2 * sen(2 * t) - 3 * mira, cabG: 5 * sen(t, 0.1) + 5 * mira, res: 0.5 + 0.5 * sen(2 * t) }, t * 2);
      return { ...q, mxD: mezcla(q.mxD, 0.268 + 0.005 * sen(t * 5), raton), mzD: mezcla(q.mzD, 0.292 + 0.005 * sen(t * 4), raton), myD: mezcla(q.myD, MESA + 0.06, raton), punoD: mezcla(q.puno, 0.2, raton) + 0.1 * raton * (1 - raton), ...Object.fromEntries([1, 2, 3, 4].map((i) => [`te${i}D`, q[`te${i}D`] * (1 - raton)])) };
    },
  },
  silla: {
    n: "Levántate", s: 9, on: [], camara: [30, 10], objetos: [["silla", (t) => [atrasSilla(t).x, 0, 0]], ["escritorio"]], modo: { puesta: true },
    f: (t) => teclea({ ...levantarse(t), pr: mezcla(76, 30, suave(0.5, 0.57, t) * (1 - suave(0.74, 0.8, t))) }, t * 2, 1 - suave(0.2, 0.25, t) * (1 - suave(0.94, 0.99, t))),
  },
  despertar: {
    n: "Despertar", s: 14, on: [], camara: [62, 13], corte: true, objetos: [["cama"], ["manta"]], modo: { puesta: true, descalzo: true, mano: enCama }, f: despertar,
  },
  vacio: { n: "Vacío", s: 9, on: [], camara: [30, 11], objetos: [["silla", [-0.3, 0, 0.05], -34], ["escritorio"]], nadie: true, f: () => ({}) },
  quieto: { n: "De pie", s: 4, on: [], camara: [30, 8], f: pistas(PIE, [[0, { x: 0 }], [0.5, { x: 0.004 }]]) },
  /** Medirse la cintura: de pie, quieto y con los brazos abiertos en cruz para dejar paso a la cinta; las marcas, el ombligo, el costado y los pies. */
  cintura: {
    n: "Cintura", s: 5, on: [], camara: [65, 9],
    f: pistas({ ...PIE, ba: 80, br: 4, co: 6, bt: 0, pr: -50, puno: 0.12, abre: 0.25 }, [[0, { res: 0, x: 0 }], [0.42, { res: 1, x: 0.003 }], [0.55, { res: 0.95 }]]),
    marcas: [["lumbar", [0.125, 1.09, 0]], ["lumbar", [0, 1.09, 0.17]], ["punteraD", [0.17, 0.05, 0.12]]],
  },
};

/** Subido a la cinta y sin andar. */
EX.cinta.parado = EX.correr.parado = { ...EX.quieto, f: enCinta(EX.quieto.f) };

Object.assign(EX, ESTIRAR);
