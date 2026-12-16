import type { Postura } from "./esqueleto";

/**
 * Un movimiento se escribe como unas pocas posturas en momentos de 0 a 1. Cada número lleva su propia pista, así que una
 * postura solo dice lo que cambia, y cada parte del cuerpo puede ir a su tiempo. Entre claves, curvas que no se pasan de
 * largo (las manos y los pies apoyados no resbalan) y que enlazan el final con el principio.
 */
export type Claves = [number, Postura][];
type Pista = { t: number[]; v: number[]; m: number[] };

/** Lo que es de un lado, y en un movimiento alterno va medio ciclo después en el otro. */
const DE_LADO = new Set(["px", "py", "pz", "pro", "pg", "ded", "rod", "mu", "ab", "fl", "tob", "dob", "mx", "my", "mz", "cod", "br", "ba", "bt", "co", "pr", "mun", "puno", "abre", "lib", "hom", "ade", "te1", "te2", "te3", "te4", "esf", "e_quad", "e_fem", "e_gem", "e_glut", "e_tri", "e_del", "e_pec", "e_esp", "e_obl"]);

function pista(p: [number, number][]): Pista {
  const n = p.length;
  const t = p.map((x) => x[0]);
  const v = p.map((x) => x[1]);
  // Pendientes de Fritsch y Carlson, dando la vuelta.
  const h = t.map((x, i) => (i + 1 < n ? t[i + 1] - x : 1 + t[0] - x));
  const d = v.map((x, i) => (v[(i + 1) % n] - x) / h[i]);
  const m = v.map((_, i) => {
    const a = (i + n - 1) % n;
    if (d[a] * d[i] <= 0) return 0;
    const [w1, w2] = [2 * h[i] + h[a], h[i] + 2 * h[a]];
    return (w1 + w2) / (w1 / d[a] + w2 / d[i]);
  });
  return { t, v, m };
}

function en({ t, v, m }: Pista, x: number) {
  const n = t.length;
  let i = n - 1;
  while (i >= 0 && t[i] > x) i--;
  const a = i < 0 ? n - 1 : i;
  const b = (a + 1) % n;
  const t0 = i < 0 ? t[a] - 1 : t[a];
  const h = (b > a ? t[b] - t[a] : 1 + t[b] - t[a]) || 1;
  const u = (x - t0) / h;
  const q = u * u;
  const r = q * u;
  return (2 * r - 3 * q + 1) * v[a] + (r - 2 * q + u) * h * m[a] + (3 * q - 2 * r) * v[b] + (r - q) * h * m[b];
}

/** `alterna`: lo de los lados se escribe una vez, para el derecho, y el izquierdo lo hace medio ciclo después. */
export function pistas(base: Postura, claves: Claves, alterna = false): (t: number) => Postura {
  const lista: Record<string, [number, number][]> = {};
  for (const [t, p] of claves) for (const n in p) (lista[n] ??= []).push([t, p[n]]);
  const fijas: Postura = { ...base };
  const mueve: [string, Pista, number][] = [];
  for (const n in lista) {
    const l = lista[n].sort((a, b) => a[0] - b[0]).filter((x, i, a) => !i || x[0] > a[i - 1][0]);
    // El 1 es el 0 de la vuelta siguiente.
    if (l.length > 1 && l[l.length - 1][0] >= 1) l.pop();
    const p = pista(l);
    if (alterna && DE_LADO.has(n)) mueve.push([`${n}D`, p, 0], [`${n}I`, p, 0.5]);
    else if (l.length < 2) fijas[n] = l[0][1];
    else mueve.push([n, p, 0]);
  }
  return (t) => {
    const r: Postura = { ...fijas };
    for (const [n, p, d] of mueve) {
      const x = t + d;
      r[n] = en(p, x - Math.floor(x));
    }
    return r;
  };
}
