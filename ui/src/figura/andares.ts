import { MEDIDAS as L, type Postura } from "./esqueleto";
import { gira, giro, mezcla, RAD, TAU, topa, type V, Z } from "./mates";
import { ALTO_CINTA } from "./objetos";
import { pistas } from "./pistas";

/** Lo que puede venir de fuera: la velocidad (km/h) y la inclinación (%) de la cinta. */
export type Opciones = { vel?: number; cuesta?: number };

export const PIERNA = L.muslo + L.pierna;
export const sen = (t: number, fase = 0) => Math.sin((t + fase) * TAU);
export const cos = (t: number, fase = 0) => Math.cos((t + fase) * TAU);

/** Dónde queda el tobillo, desde donde pisa, con el pie `pro` grados de puntillas (-) o de talón (+). */
export const tobillo = (pro: number): V => {
  const eje = pro < 0 ? [L.puntera, 0.046] : [-0.065, 0];
  const v = gira(giro(Z, pro), [-eje[0], L.tobillo - eje[1], 0]);
  return [v[0] + eje[0], v[1] + eje[1], 0];
};
/** El pie, dando el sitio del tobillo. */
export const tob = (x: number, y: number, pro: number): Postura => {
  const t = tobillo(pro);
  return { px: x - t[0], py: y - t[1], pro };
};

export const velAndar = (o: Opciones) => topa(o.vel ?? 4.6, 0.8, 7.5);
export const velCorrer = (o: Opciones) => topa(o.vel ?? 8.5, 6, 14);
/** Segundos que duran dos pasos. Más deprisa, pasos más largos y también más seguidos. */
export const pasoAndar = (v: number) => 1.36 - 0.066 * v;
export const pasoCorrer = (v: number) => 0.765 - 0.006 * v;

const guarda = <T>(f: (v: number) => T) => {
  const m = new Map<number, T>();
  return (v: number) => {
    const k = Math.round(v * 5);
    let r = m.get(k);
    if (!r) m.set(k, (r = f(k / 5)));
    return r;
  };
};

/** Andar: talón, planta, puntera y la pierna que pasa, con la cadera y los hombros girando al revés. */
export const andar = guarda((v: number) => {
  // El pie que pisa va hacia atrás justo a la velocidad de la banda.
  const D = (v / 3.6) * pasoAndar(v) * 0.62;
  const [a, b] = [D * 0.41, -D * 0.59];
  const en = (t: number) => mezcla(a, b, t / 0.62);
  const k = topa(v / 4.6, 0.35, 1.35);
  const talon = 17 * Math.min(1, k);
  const alto = 0.957;
  const bajo = Math.min(alto - 0.01, 0.1 + Math.sqrt((PIERNA * 0.992) ** 2 - (a - 0.03) ** 2));
  const p = pistas({ pz: 0.085, pg: 6, rod: 2 }, [
    [0, { px: a, py: 0, pro: talon, ded: 1, e_quad: 0.75, e_gem: 0.1, e_glut: 0.7 }],
    [0.07, { px: en(0.07), pro: 0, e_quad: 0.9, e_glut: 0.8 }],
    [0.2, { px: en(0.2), e_quad: 0.45, e_gem: 0.35, e_glut: 0.4 }],
    [0.34, { px: en(0.34), pro: 0, e_quad: 0.15, e_gem: 0.75, e_glut: 0.15 }],
    [0.46, { px: en(0.46), pro: -11 * k, e_gem: 1 }],
    [0.55, { px: en(0.55), pro: -30 * k, e_gem: 0.9 }],
    [0.62, { px: b, py: 0, pro: -50 * k, ded: 1, e_gem: 0.3 }],
    [0.665, { px: b - 0.02 * k, py: 0.018 * k, pro: -60 * k, ded: 0.8 }],
    [0.78, { px: mezcla(b, a, 0.42), py: 0.045 + 0.02 * k, pro: -32 * k, ded: 0.7, e_gem: 0.05, e_quad: 0.2, e_glut: 0.05 }],
    [0.88, { px: mezcla(b, a, 0.86), py: 0.035 * Math.max(0.6, k), pro: 6 * k, ded: 1, e_quad: 0.35 }],
    [0.955, { px: a + 0.03 * k, py: 0.008, pro: talon + 2, e_quad: 0.6, e_glut: 0.4 }],
  ], true);
  const bra = 7 + 13 * k;
  return (t: number): Postura => {
    const [c, s, c2] = [cos(t), sen(t), cos(2 * t, -0.1)];
    const lado = (l: "D" | "I", c1: number): Postura => ({ [`br${l}`]: 1 - bra * c1, [`co${l}`]: 20 + 5 * k - (6 + 6 * k) * c1 });
    return {
      ...p(t), x: 0.006 * c2, y: mezcla(alto, bajo, 0.5 + 0.5 * c2), z: 0.02 * s, inc: 2.5 + 0.35 * v + 0.8 * c2, gir: -5.5 * k * c, lad: -2.6 * k * s,
      esp: 3, espG: 10.5 * k * cos(t, -0.01), espL: 2.8 * k * s, cab: 3 + 0.8 * c2, ba: 8, bt: 16, pr: 26, mun: 3, puno: 0.34, ...lado("D", cos(t, -0.02)), ...lado("I", cos(t, 0.48)),
    };
  };
});

/** Correr: con un momento en el aire entre paso y paso. */
export const correr = guarda((v: number) => {
  const apoyo = 0.4 - 0.011 * (v - 8);
  const D = (v / 3.6) * pasoCorrer(v) * apoyo;
  // Más deprisa, la zancada se abre también por delante y la cadera va más baja.
  const [a, b] = [D * (0.34 + 0.02 * (v / 8.5)), -D * (0.66 - 0.02 * (v / 8.5))];
  const baja = 0.05 * Math.max(0, v / 8.5 - 1);
  const en = (t: number) => mezcla(a, b, t / apoyo);
  const k = topa(v / 8.5, 0.75, 1.5);
  const p = pistas({ pz: 0.06, pg: 4, rod: 2 }, [
    [0, { px: a, py: 0, pro: 7, ded: 1, e_quad: 1, e_gem: 0.5, e_glut: 0.9 }],
    [0.045, { px: en(0.045), pro: 0, e_quad: 1 }],
    [apoyo * 0.5, { px: en(apoyo * 0.5), py: 0, pro: 0, e_quad: 0.8, e_gem: 0.9, e_glut: 0.5 }],
    [apoyo * 0.78, { px: en(apoyo * 0.78), py: 0, pro: -20, e_gem: 1, e_quad: 0.3 }],
    [apoyo, { px: b, py: 0, pro: -50, ded: 1, e_gem: 0.6, e_glut: 0.15 }],
    [apoyo + 0.07, { ...tob(b - 0.03, 0.31, -82), ded: 0.45 }],
    [apoyo + 0.19, { ...tob(-0.27 - 0.02 * k, 0.47 + 0.05 * (k - 1), -98), ded: 0.3, e_gem: 0.05, e_quad: 0.1 }],
    [apoyo + 0.3, { ...tob(0.06, 0.4 + 0.06 * (k - 1), -62), ded: 0.4, e_quad: 0.5 }],
    [apoyo + 0.42, { ...tob(0.33, 0.3, -18), ded: 0.8, e_quad: 0.7 }],
    [0.925, { ...tob(a + 0.085 * k, 0.185, 3), ded: 1, e_quad: 0.8, e_glut: 0.5 }],
  ], true);
  const vuelo = (apoyo + 0.5) / 2 + 0.005;
  const tronco = pistas({}, [0, 0.5].flatMap((d): [number, Postura][] => [[d, { y: 0.914 - baja }], [d + apoyo * 0.48, { y: 0.874 - baja }], [d + apoyo, { y: 0.926 - baja * 1.6 }], [d + vuelo, { y: 0.94 - baja }]]));
  return (t: number): Postura => {
    const [c, s] = [cos(t), sen(t)];
    const lado = (l: "D" | "I", c1: number): Postura => ({ [`br${l}`]: -4 - 36 * k * c1, [`co${l}`]: 92 - 12 * c1 });
    return {
      ...p(t), ...tronco(t), x: 0, z: 0.012 * s, inc: 7 + 0.35 * v + 1.2 * cos(2 * t, -0.2), gir: -8 * c, lad: -3 * s, esp: 4, espG: 17 * cos(t, -0.01), espL: 3 * s,
      cab: 4, ba: 19, bt: 15, pr: 14, mun: 2, puno: 0.72, hom: 2, ...lado("D", cos(t, -0.02)), ...lado("I", cos(t, 0.48)),
    };
  };
});

/** Encima de la cinta: más alto y, con cuesta, girado alrededor de su pie trasero. */
export const enCinta = (f: (t: number, o: Opciones) => Postura) => (t: number, o: Opciones): Postura => {
  const p = f(t, o);
  const g = Math.atan((o.cuesta ?? 0) / 100) / RAD;
  const eje = [-0.74, 0.06];
  const sube = (x: number, y: number) => {
    const v = gira(giro(Z, g), [x - eje[0], y + ALTO_CINTA - eje[1], 0]);
    return [v[0] + eje[0], v[1] + eje[1]];
  };
  const r: Postura = { ...p, cuesta: g, inc: p.inc + g * 0.35, y: p.y - 0.005 * g + sube(0, 0)[1] };
  for (const l of ["D", "I"]) [r[`px${l}`], r[`py${l}`]] = sube(p[`px${l}`] ?? p.px, p[`py${l}`] ?? p.py);
  return r;
};
