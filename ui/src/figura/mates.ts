/** Vectores [x, y, z] y giros [x, y, z, w]. x: hacia delante; y: hacia arriba; z: hacia su derecha. */
export type V = number[];
export type Q = number[];

export const RAD = Math.PI / 180;
export const TAU = Math.PI * 2;
export const sum = (a: V, b: V): V => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const res = (a: V, b: V): V => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const por = (a: V, k: number): V => [a[0] * k, a[1] * k, a[2] * k];
export const dot = (a: V, b: V) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cruz = (a: V, b: V): V => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const largo = (a: V) => Math.hypot(a[0], a[1], a[2]);
export const uni = (a: V): V => por(a, 1 / (largo(a) || 1));
/** Lo que queda de `a` al quitarle lo que va en la dirección `n`, de largo 1. */
export const recto = (a: V, n: V): V => uni(res(a, por(n, dot(a, n))));
export const mezcla = (a: number, b: number, k: number) => a + (b - a) * k;
export const topa = (x: number, a = 0, b = 1) => (x < a ? a : x > b ? b : x);
/** De 0 a 1 entre `a` y `b`, sin esquinas. */
export const suave = (a: number, b: number, x: number) => {
  const k = topa((x - a) / (b - a));
  return k * k * (3 - 2 * k);
};

export const NADA: Q = [0, 0, 0, 1];
export const giro = (eje: V, grados: number): Q => {
  const s = Math.sin((grados * RAD) / 2);
  return [eje[0] * s, eje[1] * s, eje[2] * s, Math.cos((grados * RAD) / 2)];
};
export const X: V = [1, 0, 0];
export const Y: V = [0, 1, 0];
export const Z: V = [0, 0, 1];
/** `a` después de `b`. */
export const qq = (a: Q, b: Q): Q => [
  a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
  a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
  a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
  a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
];
export const inv = (a: Q): Q => [-a[0], -a[1], -a[2], a[3]];
export const gira = (q: Q, v: V): V => {
  const tx = 2 * (q[1] * v[2] - q[2] * v[1]);
  const ty = 2 * (q[2] * v[0] - q[0] * v[2]);
  const tz = 2 * (q[0] * v[1] - q[1] * v[0]);
  return [v[0] + q[3] * tx + q[1] * tz - q[2] * ty, v[1] + q[3] * ty + q[2] * tx - q[0] * tz, v[2] + q[3] * tz + q[0] * ty - q[1] * tx];
};
/** De `a` a `b` por el camino corto. */
export const qmez = (a: Q, b: Q, k: number): Q => {
  const s = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3] < 0 ? -k : k;
  const r = [a[0] * (1 - k) + b[0] * s, a[1] * (1 - k) + b[1] * s, a[2] * (1 - k) + b[2] * s, a[3] * (1 - k) + b[3] * s];
  const n = Math.hypot(r[0], r[1], r[2], r[3]) || 1;
  return [r[0] / n, r[1] / n, r[2] / n, r[3] / n];
};
/** El giro que lleva los ejes a x, b x, a×b x a otros tres (todos de largo 1 y en ángulo recto). */
const deEjes = (a: V, b: V): Q => {
  const c = cruz(a, b);
  const t = a[0] + b[1] + c[2];
  let q: Q;
  if (t > 0) q = [b[2] - c[1], c[0] - a[2], a[1] - b[0], 1 + t];
  else if (a[0] > b[1] && a[0] > c[2]) q = [1 + a[0] - b[1] - c[2], b[0] + a[1], c[0] + a[2], b[2] - c[1]];
  else if (b[1] > c[2]) q = [b[0] + a[1], 1 + b[1] - a[0] - c[2], c[1] + b[2], c[0] - a[2]];
  else q = [c[0] + a[2], c[1] + b[2], 1 + c[2] - a[0] - b[1], a[1] - b[0]];
  const n = Math.hypot(q[0], q[1], q[2], q[3]) || 1;
  return [q[0] / n, q[1] / n, q[2] / n, q[3] / n];
};
/** El giro que lleva la pareja (a0, b0) a (a, b): `a` exacta y `b` lo más cerca posible. */
export const lleva = (a0: V, b0: V, a: V, b: V): Q => qq(deEjes(a, recto(b, a)), inv(deEjes(a0, recto(b0, a0))));
/** El giro más corto de una dirección a otra. */
export const arco = (a: V, b: V): Q => {
  const c = cruz(a, b);
  const w = 1 + dot(a, b);
  const n = Math.hypot(c[0], c[1], c[2], w) || 1;
  return [c[0] / n, c[1] / n, c[2] / n, w / n];
};
/** Cuánto de un giro es alrededor de `eje`, en grados. */
export const torsion = (q: Q, eje: V) => {
  const s = q[0] * eje[0] + q[1] * eje[1] + q[2] * eje[2];
  let a = (2 * Math.atan2(s, q[3])) / RAD;
  if (a > 180) a -= 360;
  else if (a < -180) a += 360;
  return a;
};
