// Comprueba los muñecos con números: nada atraviesa el suelo, lo apoyado no resbala, los brazos y piernas llegan a su
// sitio y no hay tirones. `node test/figura.test.ts ver` saca la tabla entera.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { registerHooks } from "node:module";
import test from "node:test";

// Los módulos de la web no llevan extensión.
registerHooks({ resolve: (e, c, s) => s(/^\.\.?\//.test(e) && !/\.\w+$/.test(e) ? `${e}.ts` : e, c) });
const { coloca, hueso, REPOSO } = await import("../src/figura/esqueleto.ts");
const { EX, postura } = await import("../src/figura/movimientos.ts");
const { gira, res, sum, largo } = await import("../src/figura/mates.ts");
const { HUESOS } = await import("../src/figura/huesos.ts");
type V = number[];

// La malla ligera basta para saber qué toca el suelo.
const b = readFileSync(new URL("../src/figura/cuerpo.bin", import.meta.url));
const d = new DataView(b.buffer, b.byteOffset, b.length);
let o = 0;
const salta = () => ((v, i) => 32 + v * 20 + Math.ceil((i * 2) / 4) * 4)(d.getUint32(o, true), d.getUint32(o + 4, true));
o = salta();
const nv = d.getUint32(o, true);
const tramo = [2, 3, 4, 5, 6, 7].map((i) => d.getUint32(o + i * 4, true));
const base = o + 32;
const puntos = Array.from({ length: nv }, (_, i) => {
  const p = base + i * 20;
  return { p: [0, 2, 4].map((k) => d.getInt16(p + k, true) / 1e4), i: [0, 1, 2, 3].map((k) => b[p + 12 + k]), w: [0, 1, 2, 3].map((k) => b[p + 16 + k] / 255) };
});
const usa = (parte: number) => new Set(Array.from({ length: tramo[parte * 2 + 1] }, (_, k) => d.getUint16(base + nv * 20 + (tramo[parte * 2] + k) * 2, true)));
const partes = [usa(0), usa(1), usa(2)];

export function mide(id: string, op = {}) {
  const m = EX[id];
  const N = 120;
  const r = { suelo: 9, donde: "", cuando: 0, alcance: 0, cual: "", tiron: 0, hueso: "", hueco: 0, brazo: 0, dentro: 9, que: "", cabeza: 9, quien: "" };
  let antes: V[] = [];
  let vel: V[] = [];
  const seg = typeof m.s === "function" ? m.s(op) : m.s;
  for (let k = 0; k < N * 2; k++) {
    const t = k / N;
    // Los que no acaban como empiezan saltan al volver, cuando no se ven.
    if (m.corte && t % 1 > 0.985) { antes = vel = []; continue; }
    const p = postura(m, t, op);
    const h = coloca(p, m.modo, (q, c) => { if (q.startsWith("brazo")) r.brazo = Math.max(r.brazo, c); if (c > r.alcance) Object.assign(r, { alcance: c, cual: `${q}@${t.toFixed(2)}` }); });
    if (k % 4 === 0) {
      let bajo = 9;
      for (const s of [partes[0], partes[m.modo?.descalzo ? 2 : 1]]) for (const i of s) {
        const q = puntos[i];
        let y = 0;
        for (let j = 0; j < 4; j++) if (q.w[j]) y += q.w[j] * (h.p[q.i[j]][1] + gira(h.q[q.i[j]], res(q.p, REPOSO[q.i[j]]))[1]);
        if (y < bajo) bajo = y;
        if (y < r.suelo) { const mayor = q.w.indexOf(Math.max(...q.w)); Object.assign(r, { suelo: y, donde: HUESOS[q.i[mayor]][0], cuando: t }); }
      }
      r.hueco = Math.max(r.hueco, bajo);
    }
    // Brazos que se meten en el tronco: el tronco, como un óvalo (1 es la piel) entre la cadera y los hombros.
    for (const l of ["D", "I"]) {
      const [co, ma] = [h.p[hueso("ante" + l)], h.p[hueso("mano" + l)]];
      const pu = sum(ma, gira(h.q[hueso("mano" + l)], res(REPOSO[hueso("medio3" + l)], REPOSO[hueso("mano" + l)])));
      const c = hueso("cabeza");
      for (const n of ["mano", "medio1", "medio2", "medio3", "indice2", "menique2"]) {
        const y = sum(gira(h.q[c].map((w, j) => (j < 3 ? -w : w)), res(h.p[hueso(n + l)], h.p[c])), REPOSO[c]);
        const e = Math.hypot((y[0] - 0.05) / 0.115, (y[1] - 1.635) / 0.155, y[2] / 0.085);
        if (e < r.cabeza) Object.assign(r, { cabeza: e, quien: `${n}${l}@${t.toFixed(2)}` });
      }
      for (const [q, x] of [["codo", co], ["antebrazo", sum(co, res(ma, co).map((c) => c / 2))], ["muñeca", ma], ["dedos", pu]] as [string, V][]) {
        for (const b of ["lumbar", "dorsal", "pecho"]) {
          const i = hueso(b);
          const y = sum(gira(h.q[i].map((c, j) => (j < 3 ? -c : c)), res(x, h.p[i])), REPOSO[i]);
          const [lo, hi] = { lumbar: [0.98, 1.16], dorsal: [1.12, 1.3], pecho: [1.26, 1.44] }[b]!;
          if (y[1] < lo || y[1] > hi) continue;
          const ancho = b === "pecho" ? 0.175 : 0.15;
          const e = Math.hypot((y[0] - 0.03) / 0.112, y[2] / ancho);
          if (e < r.dentro) Object.assign(r, { dentro: e, que: `${q}${l}@${t.toFixed(2)}` });
        }
      }
    }
    // Aceleración de manos, pies, cabeza y cadera, en metros por segundo al cuadrado.
    const ahora = ["manoD", "manoI", "pieD", "pieI", "cabeza", "cadera", "anteD", "piernaD"].map((n) => h.p[hueso(n)]);
    const dt = seg / N;
    const v = antes.length ? ahora.map((x, i) => res(x, antes[i]).map((c) => c / dt)) : [];
    if (vel.length) v.forEach((x, i) => { const a = largo(res(x, vel[i])) / dt; if (a > r.tiron) Object.assign(r, { tiron: a, hueso: `${["manoD", "manoI", "pieD", "pieI", "cabeza", "cadera", "codoD", "rodillaD"][i]}@${t.toFixed(2)}` }); });
    vel = v;
    antes = ahora;
  }
  return r;
}
/** Cuánto se mueve un hueso entre dos momentos, en metros. */
const viaja = (id: string, n: string, a: number, b: number, op = {}) => {
  const h = [a, b].map((t) => coloca(postura(EX[id], t, op), EX[id].modo));
  return largo(res(h[1].p[hueso(n)], h[0].p[hueso(n)]));
};

if (process.argv.includes("ver")) {
  for (const id in EX) if (!EX[id].nadie) {
    const r = mide(id);
    const s = EX[id].suelo ?? 0;
    console.log(
      id.padEnd(17), `suelo ${((r.suelo - s) * 100).toFixed(1).padStart(5)} cm (${r.donde} ${r.cuando.toFixed(2)})`.padEnd(38), `aire ${((r.hueco - s) * 100).toFixed(1)}`.padEnd(11),
      `alcance ${r.alcance.toFixed(3)} ${r.cual}`.padEnd(32), `brazo ${r.brazo.toFixed(2)}`, `cuerpo ${r.dentro > 8 ? "-" : `${r.dentro.toFixed(2)} ${r.que}`}`.padEnd(30), `cabeza ${r.cabeza > 2 ? "-" : `${r.cabeza.toFixed(2)} ${r.quien}`}`.padEnd(26), `tirón ${r.tiron.toFixed(0)} ${r.hueso}`,
    );
  }
} else {
  const ejercicios: { id: string; unit: string }[] = JSON.parse(readFileSync(new URL("../../core/src/ejercicios.json", import.meta.url), "utf8"));
  const todos = Object.keys(EX).filter((id) => !EX[id].nadie);

  test("cada ejercicio tiene su muñeco", () => {
    for (const { id } of ejercicios) assert.ok(EX[id], id);
  });

  test("ni se hunden en el suelo, ni los brazos en el cuerpo, ni dan tirones", () => {
    for (const id of todos) {
      const r = mide(id);
      assert.ok(r.suelo - (EX[id].suelo ?? 0) > -0.022, `${id}: ${r.donde} baja ${(r.suelo * 100).toFixed(1)} cm en ${r.cuando}`);
      assert.ok(r.alcance < 1.012, `${id}: ${r.cual} no llega (${r.alcance.toFixed(3)})`);
      assert.ok(r.dentro > 1, `${id}: ${r.que} dentro del tronco (${r.dentro.toFixed(2)})`);
      assert.ok(r.cabeza > 1, `${id}: ${r.quien} dentro de la cabeza (${r.cabeza.toFixed(2)})`);
      assert.ok(r.tiron < 260, `${id}: tirón de ${r.tiron.toFixed(0)} m/s² en ${r.hueso}`);
    }
  });

  test("en los de repeticiones, al 88 % ya ha vuelto: es cuando sube la cuenta", () => {
    for (const { id, unit } of ejercicios) if (unit === "reps" && id !== "bici_suelo") for (const n of ["cadera", "pieD", "pieI", "cabeza"]) {
      const v = viaja(id, n, 0.9, 1);
      assert.ok(v < 0.05, `${id}: ${n} aún se mueve ${(v * 100).toFixed(1)} cm`);
    }
  });

  test("el pie que pisa va a la velocidad de la cinta", () => {
    for (const [id, vel, a, b] of [["cinta", 2, 0.12, 0.3], ["cinta", 4.6, 0.12, 0.3], ["cinta", 6.5, 0.12, 0.3], ["correr", 8.5, 0.08, 0.16], ["correr", 12, 0.08, 0.14]] as [string, number, number, number][]) for (const cuesta of [0, 10]) {
      const op = { vel, cuesta };
      const va = viaja(id, "pieD", a, b, op) / ((b - a) * (EX[id].s as (o: object) => number)(op));
      assert.ok(Math.abs(va - vel / 3.6) < 0.06 * (vel / 3.6), `${id} a ${vel} km/h y ${cuesta} %: el pie va a ${(va * 3.6).toFixed(2)}`);
      assert.ok(mide(id, op).alcance < 1.03, `${id} a ${vel}: no llega`);
    }
  });

  test("al cambiar de lado no salta", () => {
    for (const id of todos) if (EX[id].cambia) for (const n of ["cadera", "manoD", "manoI", "pieD", "pieI"]) assert.ok(viaja(id, n, 0.9999, 1) < 0.01, `${id}: ${n}`);
  });
}
