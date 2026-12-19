// Mide qué partes del cuerpo se meten en otras, con la malla ligera: `node test/choques.ts est_triceps,est_nino [0,.15,.3]`.
// Dice, de cada pareja, cuánto entra como mucho (mm), en cuántos puntos y en qué momento. Y a qué alto quedan las manos.
import { readFileSync } from "node:fs";
import { registerHooks } from "node:module";
registerHooks({ resolve: (e, c, s) => s(/^\.\.?\//.test(e) && !/\.\w+$/.test(e) ? `${e}.ts` : e, c) });
const { coloca, hueso, REPOSO } = await import("../src/figura/esqueleto.ts");
const { EX, postura } = await import("../src/figura/movimientos.ts");
const { gira, res, sum } = await import("../src/figura/mates.ts");
const { HUESOS } = await import("../src/figura/huesos.ts");
type V = number[];
const b = readFileSync(new URL("../src/figura/cuerpo.bin", import.meta.url));
const d = new DataView(b.buffer, b.byteOffset, b.length);
const o = 32 + d.getUint32(0, true) * 20 + Math.ceil((d.getUint32(4, true) * 2) / 4) * 4;
const nv = d.getUint32(o, true);
const tramo = [2, 3, 4, 5, 6, 7].map((i) => d.getUint32(o + i * 4, true));
const base = o + 32;
const pts = Array.from({ length: nv }, (_, i) => {
  const p = base + i * 20;
  return { p: [0, 2, 4].map((k) => d.getInt16(p + k, true) / 1e4), i: [0, 1, 2, 3].map((k) => b[p + 12 + k]), w: [0, 1, 2, 3].map((k) => b[p + 16 + k] / 255) };
});
const tri: number[][] = [];
for (const parte of [0, 1]) for (let k = 0; k < tramo[parte * 2 + 1]; k += 3) tri.push([0, 1, 2].map((j) => d.getUint16(base + nv * 20 + (tramo[parte * 2] + k + j) * 2, true)));
/** A qué parte va cada hueso. */
const de = (n: string) => {
  const l = /[DI]$/.test(n) ? n.slice(-1) : "";
  if (/^(mano|indice|medio|anular|menique|pulgar)/.test(n)) return `mano${l}`;
  if (/^ante/.test(n)) return `antebrazo${l}`;
  if (/^brazo/.test(n)) return `brazo${l}`;
  if (/^muslo/.test(n)) return `muslo${l}`;
  if (/^pierna/.test(n)) return `pierna${l}`;
  if (/^(pie|puntera)/.test(n)) return `pie${l}`;
  return /^(cabeza|cuello)$/.test(n) ? "cabeza" : "tronco";
};
const parte = pts.map((q) => de(HUESOS[q.i[q.w.indexOf(Math.max(...q.w))]][0]));
const LIMBO: Record<string, string> = { mano: "brazo", antebrazo: "brazo", brazo: "brazo", muslo: "pierna", pierna: "pierna", pie: "pierna" };
/** El brazo o la pierna entera a la que pertenece una parte. */
const limbo = (n: string) => { const c = n.replace(/[DI]$/, ""); return LIMBO[c] ? LIMBO[c] + n.slice(-1) : n; };
const todos = [...new Set(tri.flat())];
const PARTES = [...new Set(parte)].filter((n) => limbo(n) !== n || LIMBO[n.slice(0, -1)]);
const suyos = Object.fromEntries([...new Set(parte)].map((n) => [n, todos.filter((i) => parte[i] === n)]));
/** Todo el cuerpo menos ese brazo o esa pierna: solo le queda un hueco, en el hombro o en la cadera. */
const resto = Object.fromEntries(PARTES.map((n) => [n, tri.filter((t) => t.filter((i) => limbo(parte[i]) === limbo(n)).length < 2)]));
/** Lo que no cuenta: pegado al propio hombro o a la propia ingle. */
const pegado = (x: string, y: string) => y === "tronco" && /^(brazo|muslo)/.test(x);
const aCara = (p: V, [a, b2, c]: V[]) => {
  const [ab, ac, ap] = [res(b2, a), res(c, a), res(p, a)];
  const D = (x: V, y: V) => x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
  let [u, v] = [0, 0];
  const [d1, d2] = [D(ab, ap), D(ac, ap)];
  const bp = res(p, b2), cp = res(p, c);
  const [d3, d4, d5, d6] = [D(ab, bp), D(ac, bp), D(ab, cp), D(ac, cp)];
  const [va, vb, vc] = [d3 * d6 - d5 * d4, d5 * d2 - d1 * d6, d1 * d4 - d3 * d2];
  if (d1 <= 0 && d2 <= 0) [u, v] = [0, 0];
  else if (d3 >= 0 && d4 <= d3) [u, v] = [1, 0];
  else if (vc <= 0 && d1 >= 0 && d3 <= 0) [u, v] = [d1 / (d1 - d3), 0];
  else if (d6 >= 0 && d5 <= d6) [u, v] = [0, 1];
  else if (vb <= 0 && d2 >= 0 && d6 <= 0) [u, v] = [0, d2 / (d2 - d6)];
  else if (va <= 0 && d4 - d3 >= 0 && d5 - d6 >= 0) { const w = (d4 - d3) / (d4 - d3 + d5 - d6); [u, v] = [1 - w, w]; }
  else { const k = 1 / (va + vb + vc); [u, v] = [vb * k, vc * k]; }
  // Un triángulo sin área no da nada: no cuenta.
  return Math.hypot(...[0, 1, 2].map((i) => a[i] + ab[i] * u + ac[i] * v - p[i])) || 9;
};
const dentro = (q: V, t: V[][]) => {
  let w = 0;
  for (const [a, c, e] of t) {
    const [ax, ay, az, bx, by, bz, cx, cy, cz] = [a[0] - q[0], a[1] - q[1], a[2] - q[2], c[0] - q[0], c[1] - q[1], c[2] - q[2], e[0] - q[0], e[1] - q[1], e[2] - q[2]];
    const [la, lb, lc] = [Math.hypot(ax, ay, az), Math.hypot(bx, by, bz), Math.hypot(cx, cy, cz)];
    const det = ax * (by * cz - bz * cy) - ay * (bx * cz - bz * cx) + az * (bx * cy - by * cx);
    w += 2 * Math.atan2(det, la * lb * lc + (ax * bx + ay * by + az * bz) * lc + (bx * cx + by * cy + bz * cz) * la + (cx * ax + cy * ay + cz * az) * lb);
  }
  return Math.abs(w) / (4 * Math.PI);
};
/** La malla puesta en una postura. */
export const malla = (p: Parameters<typeof coloca>[0], modo: Parameters<typeof coloca>[1]) => {
  const h = coloca(p, modo);
  const P = pts.map((q) => { const r = [0, 0, 0]; for (let j = 0; j < 4; j++) if (q.w[j]) { const x = sum(h.p[q.i[j]], gira(h.q[q.i[j]], res(q.p, REPOSO[q.i[j]]))); for (let k = 0; k < 3; k++) r[k] += x[k] * q.w[j]; } return r; });
  return { h, P };
};
export type Choque = { mm: number; n: number; t: number };
/** Lo que se mete en lo demás, por parejas. Lo de una parte consigo misma (un codo muy doblado) es de la piel, no de la postura. */
export const choques = (P: V[], partes = PARTES, t = 0, peor: Record<string, Choque> = {}) => {
  for (const x of partes) {
    const T = resto[x].map((f) => ({ f, v: f.map((i) => P[i]) }));
    for (const i of suyos[x]) {
      // Primero lo barato: si lo más cercano queda lejos, está fuera.
      let cerca = 9, y = "";
      for (const { f, v } of T) if (Math.abs(v[0][0] - P[i][0]) + Math.abs(v[0][1] - P[i][1]) + Math.abs(v[0][2] - P[i][2]) < 0.25) { const m = aCara(P[i], v); if (m < cerca) { cerca = m; y = parte[f[0]]; } }
      if (cerca > 0.12 || cerca < 0.002 || pegado(x, y) || x === y || dentro(P[i], T.map((q) => q.v)) < 0.5) continue;
      const q = (peor[`${x}→${y}`] ??= { mm: 0, n: 0, t });
      q.n++;
      if (cerca * 1000 > q.mm) Object.assign(q, { mm: cerca * 1000, t });
    }
  }
  return peor;
};
/** Lo mismo, deprisa y aproximado (dentro o fuera, por la cara más cercana): para buscar posturas. */
export const rapido = (P: V[], partes: string[]) => {
  const r: Record<string, Choque> = {};
  const N = P.length;
  const X = new Float64Array(N * 3);
  for (let i = 0; i < N; i++) for (let k = 0; k < 3; k++) X[i * 3 + k] = P[i][k];
  for (const x of partes) {
    const M = 0.045;
    const c = [9, 9, 9, -9, -9, -9];
    for (const i of suyos[x]) for (let k = 0; k < 3; k++) { c[k] = Math.min(c[k], X[i * 3 + k] - M); c[k + 3] = Math.max(c[k + 3], X[i * 3 + k] + M); }
    const T: [V[], V, V, string][] = [];
    for (const f of resto[x]) {
      const v = f.map((i) => P[i]);
      const m = [0, 1, 2].map((k) => (v[0][k] + v[1][k] + v[2][k]) / 3);
      if (m.some((z, k) => z < c[k] || z > c[k + 3])) continue;
      const [a, b2] = [res(v[1], v[0]), res(v[2], v[0])];
      T.push([v, m, [a[1] * b2[2] - a[2] * b2[1], a[2] * b2[0] - a[0] * b2[2], a[0] * b2[1] - a[1] * b2[0]], parte[f[0]]]);
    }
    for (const i of suyos[x]) {
      let d2 = 0.0049, j = -1;
      for (let t = 0; t < T.length; t++) { const m = T[t][1]; const q = (m[0] - X[i * 3]) ** 2 + (m[1] - X[i * 3 + 1]) ** 2 + (m[2] - X[i * 3 + 2]) ** 2; if (q < d2) { d2 = q; j = t; } }
      if (j < 0) continue;
      const [v, , n, y] = T[j];
      const l = Math.hypot(...n);
      const h = l ? -((P[i][0] - v[0][0]) * n[0] + (P[i][1] - v[0][1]) * n[1] + (P[i][2] - v[0][2]) * n[2]) / l : 0;
      if (h < 0.002 || y === x || pegado(x, y)) continue;
      const q = (r[`${x}→${y}`] ??= { mm: 0, n: 0, t: 0 });
      q.n++;
      q.mm = Math.max(q.mm, h * 1000);
    }
  }
  return r;
};
/** A cuántos mm queda una mano de lo que toca (0, pegada). */
export const hueco = (P: V[], mano: string) => {
  const T = resto[mano].map((f) => f.map((i) => P[i]));
  return Math.min(...suyos[mano].map((i) => Math.min(...T.filter((v) => Math.abs(v[0][0] - P[i][0]) + Math.abs(v[0][1] - P[i][1]) + Math.abs(v[0][2] - P[i][2]) < 0.3).map((v) => aCara(P[i], v)), 0.3))) * 1000;
};
/** A cuántos mm de la piel de los demás queda un punto. */
export const aPiel = (P: V[], mano: string, x: V) => Math.min(...resto[mano].map((f) => aCara(x, f.map((i) => P[i])))) * 1000;
/** Lo más bajo de cada parte, en cm. */
export const bajo = (P: V[], n: string) => Math.min(...suyos[n].map((i) => P[i][1])) * 100;
export const deHueso = (P: V[], re: RegExp) => Math.min(...pts.flatMap((q, i) => (re.test(HUESOS[q.i[q.w.indexOf(Math.max(...q.w))]][0]) ? [P[i][1]] : []))) * 100;

if (process.argv[1]?.endsWith("choques.ts")) {
  const [ids = "est_", ts = "0,.08,.15,.22,.3,.5,.85,.93"] = process.argv.slice(2);
  for (const id of Object.keys(EX).filter((k) => !k.endsWith("~") && ids.split(",").some((x) => k === x || (x.endsWith("_") && k.startsWith(x))))) {
    const peor: Record<string, Choque> = {};
    const alto: string[] = [];
    for (const t of ts.split(",").map(Number)) {
      const { P } = malla(postura(EX[id], t), EX[id].modo);
      choques(P, PARTES, t, peor);
      const s = (EX[id].suelo ?? 0) * 100;
      if (s) alto.push(`mano ${(bajo(P, "manoD") - s).toFixed(1)} dedos ${(deHueso(P, /^(indice|medio|anular|menique).D$/) - s).toFixed(1)} pies ${(bajo(P, "pieD") - s).toFixed(1)} ${(bajo(P, "pieI") - s).toFixed(1)}`);
    }
    console.log(`\n${id}`);
    for (const [k, v] of Object.entries(peor).filter(([, v]) => v.mm >= 4).sort((x, y) => y[1].mm - x[1].mm)) console.log(`  ${k.padEnd(24)} ${v.mm.toFixed(0).padStart(3)} mm  ${v.n} puntos  t=${v.t}`);
    if (alto.length) console.log(`  sobre el suelo, cm: al empezar ${alto[0]} · aguantando ${alto[Math.min(4, alto.length - 1)]}`);
  }
}
