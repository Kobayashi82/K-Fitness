import { espejo, MEDIDAS as L, type Modo, type Postura } from "./esqueleto";
import { RAD } from "./mates";
import type { Movimiento } from "./movimientos";
import { BOCA_ARRIBA, EN_PARED, ESTERILLA, LOMO, M, PIE, RODILLA } from "./piezas";
import { type Claves, pistas } from "./pistas";

/**
 * Los estiramientos: se entra despacio en la postura, se aguanta respirando (cada vez que se suelta el aire, un poco más) y
 * se sale. Los de un lado se escriben con el derecho; el izquierdo es su espejo y se llama igual con «~» al final.
 */
const ENTRA = 0.3;
const SALE = 0.72;

/** De `a` a `b`, con la respiración. `medio`: por dónde se pasa al entrar y al salir (un paso, una mano que rodea). `mas`: lo que se gana al soltar el aire. */
const va = (base: Postura, a: Postura, b: Postura, mas: Postura = {}, medio?: Postura): ((t: number) => Postura) => {
  const claves: Claves = [
    [0, { ...a, res: 0.3, esf: 0.1 }],
    ...(medio ? [[0.15, medio] as [number, Postura]] : []),
    [ENTRA, { ...b, res: 0, esf: 0.8 }],
    [0.4, { ...b, res: 0.9, esf: 0.75 }],
    [0.51, { ...b, ...mas, res: 0, esf: 1 }],
    [0.61, { ...b, ...mas, res: 0.9, esf: 0.9 }],
    [SALE, { ...b, res: 0.1, esf: 0.8 }],
    ...(medio ? [[0.86, medio] as [number, Postura]] : []),
    [0.97, { ...a, res: 0.3, esf: 0.1 }],
  ];
  return pistas(base, claves);
};

const COMUN = { s: 9, gesto: 0, aguanta: [ENTRA, 0.51] as [number, number] };
const MURO: Movimiento["objetos"] = [["muro", [0.6, 0, 0], 180]];
const MANOS_MURO: Postura = { mx: 0.52, my: 1.3, mz: 0.2, cod: 24, puno: 0.06 };
/** La mano en la cadera: la muñeca por fuera, los dedos hacia delante. Ajustada a la malla con test/choques.ts. */
const CADERA = { dedos: [0.85, -0.02, -0.52], palma: [-0.29, -0.01, -0.96] } as const;
const EN_CADERA: Postura = { mx: -0.036, my: 1.077, mz: 0.243, cod: 78 };
/** La mano entera en el suelo, con el pulgar también: la muñeca baja. */
const EN_SUELO = { dedos: [1, -0.05, -0.12], palma: [0.03, -1, 0] };
const APOYADA: Postura = { my: 0.037 + M, puno: 0, pul: 22 };
/** De rodillas, la cadera según lo que se incline el muslo: la rodilla no se mueve. */
const sobreRodilla = (mu: number, rodilla: number): Postura => ({ x: rodilla - L.muslo * Math.sin(mu * RAD), y: RODILLA + M + L.muslo * Math.cos(mu * RAD), mu, fl: 90 + mu, tob: 62 });

const UNO: Record<string, Movimiento> = {
  est_gemelo: {
    n: "Gemelo", on: ["gem"], camara: [20, 8], objetos: MURO, modo: { puesta: true, mano: EN_PARED }, ...COMUN,
    f: va({ ...PIE, ...MANOS_MURO, pg: 2, pxI: 0.1, rod: 2, esfI: 0 },
      { x: 0.03, y: 0.94, inc: 5, esp: 3, cab: 2, pxD: -0.02, pyD: 0, proD: 0 },
      { x: -0.14, y: 0.868, inc: 13, esp: 2, cab: 3, pxD: -0.5, pyD: 0, proD: 0 }, { x: -0.12, inc: 15 },
      { x: -0.03, y: 0.915, inc: 8, pxD: -0.24, pyD: 0.05, proD: -18 }),
  },
  est_soleo: {
    n: "Sóleo", on: ["gem"], camara: [20, 8], objetos: MURO, modo: { puesta: true, mano: EN_PARED }, ...COMUN,
    f: va({ ...PIE, ...MANOS_MURO, pg: 2, pxI: 0.1, rod: 3, esfI: 0 },
      { x: 0.03, y: 0.94, inc: 5, esp: 3, cab: 2, pxD: -0.02, pyD: 0, proD: 0 },
      { x: -0.03, y: 0.82, inc: 8, esp: 3, cab: 2, pxD: -0.3, pyD: 0, proD: 0 }, { y: 0.8, x: -0.015 },
      { x: 0, y: 0.9, inc: 6, pxD: -0.15, pyD: 0.04, proD: -14 }),
  },
  est_cuadriceps: {
    n: "Cuádriceps", on: ["quad"], camara: [28, 8], objetos: MURO, ...COMUN,
    modo: { suelta: { D: true }, puesta: { I: true }, ancla: { D: "punteraD" }, mano: (_, l) => (l === "I" ? EN_PARED : { dedos: [0.5, -0.29, -0.81], palma: [-0.57, -0.78, 0.25] }) },
    f: va({ ...PIE, mxI: 0.52, myI: 1.3, mzI: 0.2, codI: 24, punoI: 0.06, codD: 13, punoD: 0.15, homD: -4, z: -0.03, pzI: 0.085, abD: 1, esfI: 0 },
      { x: 0, y: 0.95, inc: 3, esp: 3, cab: 2, muD: -15, flD: 156, tobD: 44, mxD: 0.109, myD: 0.124, mzD: 0.277 },
      { x: 0.01, y: 0.952, inc: 1, esp: 0, cab: 2, muD: -14, flD: 156, tobD: 46, mxD: 0.109, myD: 0.124, mzD: 0.277 }, { muD: -17, flD: 155, esp: -2 }),
  },
  est_isquios: {
    n: "Parte de atrás del muslo", on: ["fem"], camara: [24, 8], ...COMUN,
    modo: { ancla: { D: "musloD", I: "musloI" }, mano: { dedos: [-0.2, -0.97, 0], palma: [-0.99, -0.05, 0.08] } },
    f: va({ ...PIE, pg: 4, pxI: -0.02, pz: 0.1, puno: 0.07, esfI: 0 },
      { x: 0, y: 0.95, inc: 2, esp: 3, cab: 2, pxD: -0.02, pyD: 0, proD: 0, mx: 0.197, my: 0.925, mz: 0.175, cod: 16 },
      { x: -0.2, y: 0.855, inc: 42, esp: 5, cab: 30, pxD: 0.285, pyD: 0, proD: 22, mx: 0.157, my: 0.715, mz: 0.133, cod: 22 }, { inc: 47, x: -0.21, my: 0.69 },
      { x: -0.08, y: 0.91, inc: 18, cab: 12, pxD: 0.16, pyD: 0.05, proD: 10, mx: 0.192, my: 0.83, mz: 0.155, cod: 18 }),
  },
  est_pecho: {
    n: "Pecho", on: ["pec", "del"], camara: [42, 8], ...COMUN,
    modo: { puesta: true, mano: (_, l) => (l === "D" ? { dedos: [-0.22, -0.77, -0.59], palma: [0.13, 0.49, -0.86] } : { dedos: [-0.57, -0.76, -0.31], palma: [0.12, 0.21, -0.97] }) },
    f: va({ ...PIE, pz: 0.13, puno: 0.3, mzD: 0.086, mzI: 0.076 },
      { inc: 1, esp: 3, cab: 2, mxD: -0.2, mxI: -0.15, my: 0.98, cod: -18, ade: 0, hom: 0 },
      { inc: -1, esp: -7, cab: -3, mxD: -0.33, mxI: -0.28, my: 1.02, cod: -8, ade: -9, hom: -2 }, { my: 1.06, mxD: -0.35, mxI: -0.3, esp: -9 }),
  },
  est_hombro: {
    n: "Hombro", on: ["del"], camara: [58, 8], ...COMUN,
    // La izquierda sube por fuera, coge el brazo junto al codo y lo acerca.
    modo: { puesta: true, mano: (_, l) => (l === "D" ? { dedos: [0, 0.25, -0.97], palma: [-1, 0.02, 0.03] } : { dedos: [-0.33, 0.54, -0.77], palma: [-1, 0, 0.02] }) },
    f: va({ ...PIE, pz: 0.12, esfI: 0, puno: 0.2, punoI: 0.3, codD: 68, codI: 28, adeI: 9, homD: 1 },
      { cab: 2, esp: 3, mxD: 0.335, myD: 1.446, mzD: -0.165, adeD: 14, mxI: 0.395, myI: 1.3, mzI: 0 },
      { cab: 0, esp: 2, mxD: 0.313, myD: 1.448, mzD: -0.19, adeD: 19, mxI: 0.366, myI: 1.306, mzI: -0.015 }, { mxD: 0.301, myD: 1.451, mzD: -0.2, adeD: 22, mxI: 0.35, myI: 1.311, mzI: -0.022 }),
  },
  est_triceps: {
    n: "Tríceps", on: ["tri"], camara: [150, 10], ...COMUN,
    // La izquierda pasa por encima de la cabeza, que se agacha un poco, y tira del codo.
    modo: { ancla: { I: "anteD" }, mano: (_, l) => (l === "I" ? { dedos: [0.09, 0.99, -0.07], palma: [0.98, 0.02, 0.17] } : undefined) },
    f: va({ ...PIE, pz: 0.12, esfI: 0, puno: 0.15, punoI: 0.38, prD: 10, mxI: -0.058, myI: 1.117, mzI: -0.356, codI: 90, homI: 32, adeI: -3, cab: 34, cabL: -3, homD: 4 },
      { esp: 3, brD: 177, baD: 8, btD: 24, coD: 129 }, { esp: 1, brD: 180, baD: 6, btD: 28, coD: 134 }, { brD: 184, coD: 138 }),
  },
  est_costado: {
    n: "Costado", on: ["obl", "esp"], camara: [72, 8], ...COMUN,
    modo: { ancla: { I: "lumbar" }, mano: (_, l) => (l === "I" ? { dedos: [...CADERA.dedos], palma: [...CADERA.palma] } : undefined) },
    f: va({ ...PIE, pz: 0.2, pg: 10, mxI: EN_CADERA.mx, myI: EN_CADERA.my, mzI: EN_CADERA.mz, codI: EN_CADERA.cod, punoI: 0.05, coD: 12, esfI: 0, y: 0.94, inc: 0, esp: 1 },
      { lad: 0, espL: 0, cabL: 0, z: 0, brD: 8, baD: 12, btD: 0, prD: 20 },
      { lad: -6, espL: -26, cabL: -22, z: 0.05, brD: 8, baD: 158, btD: 0, prD: 20, coD: 22 }, { espL: -31, cabL: -25 },
      { lad: -1, espL: -4, cabL: -4, brD: 10, baD: 95 }),
  },

  // ================= En el suelo =================
  est_cadera: {
    n: "Cadera", on: ["quad"], camara: [26, 10], objetos: ESTERILLA, suelo: M, ...COMUN,
    modo: { suelta: { D: true }, ancla: "lumbar", mano: { dedos: [...CADERA.dedos], palma: [...CADERA.palma] } },
    f: (() => {
      const g = va({ ...EN_CADERA, pxI: 0.36, pyI: M, proI: 0, pz: 0.11, pgI: 3, rodI: 3, puno: 0.05, esfI: 0, abD: 0 }, { m: 2, inc: 2, esp: 2, cab: 2 }, { m: -22, inc: -1, esp: -2, cab: 0 }, { m: -27, esp: -4 });
      return (t: number) => {
        const p = g(t);
        const r = sobreRodilla(p.m, -0.12);
        return { ...p, x: r.x, y: r.y + 0.045, muD: r.mu, flD: r.fl - 7, tobD: r.tob, myI: EN_CADERA.my + 0.02, mzI: EN_CADERA.mz + 0.012 };
      };
    })(),
  },
  est_rodilla_pecho: {
    n: "Rodilla al pecho", on: ["glut", "lum"], camara: [24, 14], objetos: ESTERILLA, suelo: M, ...COMUN,
    // Una mano junto a la rodilla y la otra más abajo: sin pisarse.
    modo: { suelta: true, ancla: "piernaD", mano: (_, l) => (l === "D" ? { dedos: [0.28, -0.39, -0.88], palma: [-0.93, -0.21, -0.29] } : { dedos: [0.34, -0.02, -0.94], palma: [-0.97, 0.1, -0.21] }) },
    f: va({ ...BOCA_ARRIBA, x: 0.05, esp: 4, cab: -84, muI: 91, flI: 3, tobI: 22, ab: 2, mxD: 0.09, myD: 0.458, mzD: 0.234, codD: 54, mxI: 0.078, myI: 0.362, mzI: 0.02, codI: 55, puno: 0.42, esfI: 0 },
      { muD: 225, flD: 119, tobD: 10, inc: -90, esp: 8 }, { muD: 231, flD: 123, tobD: 10, inc: -91, esp: 8 }, { muD: 235, flD: 125, inc: -92 }),
  },
  est_gato: {
    n: "Gato y vaca", on: ["lum", "esp"], camara: [14, 10], objetos: ESTERILLA, suelo: M, ...COMUN, s: 7, aguanta: [0, 1],
    modo: { suelta: true, puesta: true, mano: EN_SUELO },
    f: pistas({ x: -0.25, y: RODILLA + M + L.muslo, mx: 0.19, ...APOYADA, mz: 0.2, cod: 14, mu: 0, fl: 86, tob: 70, ab: 0, ade: 3 }, [
      [0, { inc: 76, esp: 2, cab: 72, res: 0.5, esf: 0.3, hom: -12 }],
      [0.25, { inc: 94, esp: -28, cab: 22, res: 1, esf: 0.35, hom: -20 }],
      [0.5, { inc: 76, esp: 2, cab: 78, res: 0.5, esf: 0.4, hom: -12 }],
      [0.75, { inc: 60, esp: 46, cab: 128, res: 0, esf: 1, hom: 4 }],
    ]),
  },
  est_nino: {
    n: "Postura del niño", on: ["lum", "esp"], camara: [18, 12], objetos: ESTERILLA, suelo: M, ...COMUN,
    modo: { suelta: true, puesta: true, mano: EN_SUELO },
    f: (() => {
      const g = va({ ...APOYADA, mz: 0.2, cod: 20, ade: 4, ab: 13 }, { m: 0, inc: 78, esp: 2, cab: 72, mx: 0.22 }, { m: 60, inc: 81, esp: 16, cab: 96, mx: 0.36 }, { m: 63, esp: 18, mx: 0.37 });
      return (t: number) => {
        const p = g(t);
        return { ...p, ...sobreRodilla(p.m, -0.25) };
      };
    })(),
  },
  est_cobra: {
    n: "Cobra", on: ["abd"], camara: [20, 10], objetos: ESTERILLA, suelo: M, ...COMUN,
    modo: { suelta: true, puesta: true, mano: EN_SUELO },
    f: va({ x: -0.15, ...APOYADA, mz: 0.23, mx: 0.28, ab: 5, fl: 2, tob: 42, mu: -88, cod: 10 },
      { y: 0.14 + M, inc: 88, esp: -12, cab: 74 }, { y: 0.13 + M, inc: 80, esp: -42, cab: 22 }, { esp: -46, cab: 18 }),
  },
  est_sentado: {
    n: "Sentado, hacia los pies", on: ["fem", "lum"], camara: [20, 12], objetos: ESTERILLA, suelo: M, ...COMUN,
    // Las manos resbalan por las espinillas.
    modo: { suelta: true, ancla: { D: "piernaD", I: "piernaI" }, mano: { dedos: [0, -1, 0.08], palma: [-0.98, -0.1, -0.17] } },
    f: va({ x: -0.3, y: LOMO + 0.02 + M, ab: 5, fl: 4, mu: 89.5, tob: 4, puno: 0.1 },
      { inc: 2, esp: 6, cab: 6, mx: 0.096, my: 0.55, mz: 0.165, cod: 59, ade: 0 }, { inc: 34, esp: 26, cab: 52, mx: 0.084, my: 0.35, mz: 0.2, cod: 96, ade: 8 }, { inc: 37, esp: 28, my: 0.335, cab: 56 }),
  },
};

/** Los que se hacen una vez con cada lado. */
const POR_LADOS = ["est_gemelo", "est_soleo", "est_cuadriceps", "est_isquios", "est_hombro", "est_triceps", "est_costado", "est_cadera", "est_rodilla_pecho"];

/** Lo de un lado, en el otro. */
const alReves = (m: Modo = {}): Modo => {
  const gira = <T,>(x: T): T => (x && typeof x === "object" && !Array.isArray(x) ? ({ D: (x as Record<string, unknown>).I, I: (x as Record<string, unknown>).D } as T) : x);
  const otro = (n?: string) => n?.replace(/[DI]$/, (l) => (l === "D" ? "I" : "D"));
  const a = typeof m.ancla === "string" ? otro(m.ancla) : m.ancla && { D: otro(m.ancla.I), I: otro(m.ancla.D) };
  const mano = m.mano;
  return { ...m, suelta: gira(m.suelta), puesta: gira(m.puesta), ancla: a as Modo["ancla"], mano: typeof mano === "function" ? (p, l) => mano(p, l === "D" ? "I" : "D") : mano };
};

export const ESTIRAR: Record<string, Movimiento> = {
  ...UNO,
  ...Object.fromEntries(POR_LADOS.map((id) => [`${id}~`, { ...UNO[id], modo: alReves(UNO[id].modo), f: (t, o) => espejo(UNO[id].f(t, o)) } as Movimiento])),
};
