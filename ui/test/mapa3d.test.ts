import assert from "node:assert/strict";
import { test } from "node:test";
import { aMetros, camino, centro, choca, desempaqueta, encuadra, enCamino, enHistoria, enPantalla, entreMuestras, historia, LADO, ojo, type P2, type P3, rayo, rumbo, vuelta } from "../src/mapa3d/cuentas.ts";

/** Lo mismo que hace `pack` en core/src/terrain.rs. */
function empaqueta(v: number[]) {
  const n = v.length, b = new Uint8Array(2 * n), q = Int16Array.from(v, (m) => Math.round(m * 4));
  for (let i = 0; i < n; i++) {
    const x = i % LADO, y = i >= LADO;
    const d = (q[i] - (x ? q[i - 1] : 0) - (y ? q[i - LADO] : 0) + (x && y ? q[i - LADO - 1] : 0)) << 16 >> 16, z = ((d << 1) ^ (d >> 15)) & 0xffff;
    b[i] = z & 255;
    b[n + i] = z >> 8;
  }
  return b;
}

test("las alturas se deshacen como se guardan", () => {
  const h = Array.from({ length: LADO * LADO }, (_, i) => Math.round((1500 + 900 * Math.sin(i / 700) + (i % LADO) * 3) * 4) / 4);
  const v = desempaqueta(empaqueta(h));
  assert.ok(h.every((m, i) => v[i] === m * 4));
  // La primera muestra está fuera del cuadro: la esquina es la segunda de la segunda fila.
  assert.equal(entreMuestras(v, 0, 0), h[LADO + 1]);
  assert.equal(entreMuestras(v, 1, 1), h[(LADO - 2) * LADO + LADO - 2]);
  assert.throws(() => desempaqueta(new Uint8Array(10)));
});

const LEGS: P2[][] = [[[36.9, -3.48], [36.92, -3.44]], [[36.92, -3.44], [36.95, -3.4], [36.97, -3.3]]];
const PARADAS: [string, number][] = [["A", 0], ["B", 5], ["C", 17]];

test("el camino guarda los kilómetros de las paradas", () => {
  const c = centro(LEGS.flat()), v = camino(LEGS, PARADAS, c);
  assert.ok(v.k.every((k, i) => !i || k >= v.k[i - 1]));
  for (const [km, p] of [[0, LEGS[0][0]], [5, LEGS[0][1]], [17, LEGS[1][2]]] as [number, P2][]) {
    const [a, b] = [enCamino(v, km), aMetros(c, p)];
    assert.ok(Math.hypot(a[0] - b[0], a[1] - b[1]) < 1, `km ${km}`);
  }
  // Un grado de latitud son unos 111 km.
  assert.ok(Math.abs(aMetros(c, [c0(c) + 0.1, 0])[1] - aMetros(c, [c0(c), 0])[1] - 11130) < 60);
  // Hacia el nordeste.
  const r = rumbo(v, 8, 0.5, 0.5);
  assert.ok(r > 0 && r < Math.PI / 2);
});
const c0 = (c: { y: number }) => (Math.atan(Math.sinh(Math.PI * (1 - 2 * c.y))) * 180) / Math.PI;

test("de la pantalla al suelo y vuelta", () => {
  const o = ojo({ x: 100, y: -200, z: 500, d: 4000, giro: 0.7, alza: 0.6 }, 1200, 560);
  const [x, y, z] = enPantalla(o, [100, -200, 500]);
  assert.ok(Math.abs(x - 600) < 1e-6 && Math.abs(y - 280) < 1e-6 && Math.abs(z - 4000) < 1e-6);
  const monte = (a: number, b: number) => 500 + 200 * Math.sin(a / 900) * Math.cos(b / 700);
  const p = choca(o.en, rayo(o, 300, 400), monte, 100000)!;
  const [a, b] = enPantalla(o, p);
  assert.ok(Math.abs(a - 300) < 0.5 && Math.abs(b - 400) < 0.5 && Math.abs(p[2] - monte(p[0], p[1])) < 2);
  // Al cielo no hay suelo.
  assert.equal(choca(o.en, rayo(ojo({ x: 0, y: 0, z: 0, d: 1000, giro: 0, alza: 0.1 }, 800, 600), 400, 0), () => 0, 100000), undefined);
});

test("mirando al norte, el este queda a la derecha y el norte arriba", () => {
  const o = ojo({ x: 0, y: 0, z: 0, d: 1000, giro: 0, alza: 1 }, 800, 600);
  assert.ok(enPantalla(o, [100, 0, 0])[0] > 400 && enPantalla(o, [0, 100, 0])[1] < 300 && enPantalla(o, [0, 0, 100])[1] < 300);
  // Mirando al este, el norte queda a la izquierda.
  assert.ok(enPantalla(ojo({ x: 0, y: 0, z: 0, d: 1000, giro: Math.PI / 2, alza: 1 }, 800, 600), [0, 100, 0])[0] < 400);
});

test("el encuadre mete la ruta entera en su hueco", () => {
  const pts: P3[] = Array.from({ length: 60 }, (_, i) => [i * 700 - 20000, 9000 * Math.sin(i / 9), 800 + 600 * Math.cos(i / 5)]);
  const m = { arriba: 92, abajo: 62, izq: 64, der: 90 };
  for (const [w, h] of [[1176, 556], [356, 458]]) for (const giro of [0, 0.6, -1]) {
    const o = ojo(encuadra(pts, w, h, m, giro, 0.87, 500), w, h), l = pts.map((p) => enPantalla(o, p));
    assert.ok(l.every(([x, y, z]) => z > 0 && x > m.izq - 6 && x < w - m.der + 6 && y > m.arriba - 6 && y < h - m.abajo + 6), `${w} ${giro}`);
    // Y no se queda corto: toca por un lado o por el otro.
    const [an, al] = [0, 1].map((i) => Math.max(...l.map((p) => p[i])) - Math.min(...l.map((p) => p[i])));
    assert.ok(an > (w - m.izq - m.der) * 0.93 || al > (h - m.arriba - m.abajo) * 0.93);
  }
});

test("el giro más corto", () => {
  assert.ok(Math.abs(vuelta(1.9 * Math.PI) + 0.1 * Math.PI) < 1e-9);
  assert.ok(Math.abs(vuelta(-7) - (2 * Math.PI - 7)) < 1e-9);
});

test("volver a ver lo andado: cada uno avanza sus días y acaba donde va", () => {
  const p = { days: ["2026-12-21", "2026-12-22", "2026-12-23", "2026-12-24"], km: { yo: [6, 6, 6, 7], ana: [0, 3, 7, 7], otro: [9, 9, 20, 20] } };
  // Con lo que se lleve ahora mismo en la cinta: el último día acaba en lo de ahora.
  const h = historia(p, [{ id: "yo", km: 7.5 }, { id: "ana", km: 7 }], 40);
  assert.deepEqual(h, { dias: p.days, km: { yo: [0, 6, 6, 6, 7.5], ana: [0, 0, 3, 7, 7] }, pasos: [0, 6, 9, 13, 14.5] });
  assert.deepEqual(enHistoria(h, 0), { dia: "2026-12-21", km: { yo: 0, ana: 0 } });
  assert.deepEqual(enHistoria(h, 7.5), { dia: "2026-12-22", km: { yo: 6, ana: 1.5 } });
  // Al final, nadie va más allá de donde está: ni se llega al destino.
  assert.deepEqual(enHistoria(h, 14.5), { dia: "2026-12-24", km: { yo: 7.5, ana: 7 } });
  // Los días en que no se movió nadie de los que se ven no salen.
  assert.deepEqual(historia(p, [{ id: "yo", km: 7 }], 40).dias, ["2026-12-21", "2026-12-24"]);
  // De quien no se sabe por días, poco a poco.
  assert.deepEqual(historia(p, [{ id: "yo", km: 7 }, { id: "x", km: 2 }], 40).km.x, [0, 0.5, 1, 1.5, 2]);
  assert.deepEqual(historia(undefined, [{ id: "yo", km: 3 }], 40), { dias: [""], km: { yo: [0, 3] }, pasos: [0, 3] });
  // Sin nada andado, la ruta entera.
  assert.deepEqual(enHistoria(historia(undefined, [{ id: "yo", km: 0 }, { id: "ana", km: 0.1 }], 40), 40), { dia: "", km: { yo: 40, ana: 0.1 } });
});
