import assert from "node:assert/strict";
import { test } from "node:test";
import { aMundo, cambia, conKm, deGpx, deMundo, encuadra, type Parada, type Punto, quita } from "../src/trazado.ts";

const p = (id: number, km: number, gpx = false): Parada => ({ id, nombre: `P${id}`, en: [37 + id / 100, -3], linea: id ? [[37 + (id - 1) / 100, -3], [37 + id / 100, -3]] : null, km, gpx });

test("los kilómetros siempre van a más", () => {
  assert.deepEqual(conKm([p(0, 0), p(1, 0.01), p(2, 5.04), { ...p(3, 2), nombre: " " }]), [["P0", 0], ["P1", 0.1], ["P2", 5.1], ["Parada 4", 7.1]]);
});

test("al quitar una parada se busca el camino nuevo, salvo en un GPX", () => {
  const suelto = quita([p(0, 0), p(1, 1), p(2, 1)], 1);
  assert.ok(suelto.length === 2 && suelto[1].linea === null);
  const gpx = quita([p(0, 0, true), p(1, 1, true), p(2, 1, true)], 1);
  assert.ok(gpx[1].km === 2 && gpx[1].linea!.length === 3);
  assert.equal(quita([p(0, 0), p(1, 1)], 1)[0].linea, null);
});

test("mover una parada toca solo sus dos caminos", () => {
  const l = cambia([p(0, 0), p(1, 1), p(2, 1), p(3, 1)], [1, 2]);
  assert.deepEqual(l.map((x) => !!x.linea), [false, false, false, true]);
});

test("un GPX sin marcas, con paradas cada 5 km; con marcas, en ellas", () => {
  const linea = Array.from({ length: 201 }, (_, i): Punto => [37 + i / 1000, -3]); // 22 km
  const g = deGpx(linea, [], "Wikiloc - Vuelta larga - Wikiloc");
  assert.equal(g.nombre, "Vuelta larga");
  assert.equal(g.paradas.length, 5);
  assert.ok(Math.abs(g.paradas.reduce((t, x) => t + x.km, 0) - 22.24) < 0.01);
  const m = deGpx(linea, [{ en: [37.05, -3.0001], nombre: "Fuente" }, { en: [37, -3], nombre: "Casa" }, { en: [40, 0], nombre: "Lejos" }], "");
  assert.deepEqual(m.paradas.map((x) => x.nombre), ["Casa", "Fuente", null]);
  assert.throws(() => deGpx([[37, -3]], [], ""));
});

test("el mapa va y vuelve, y cabe todo", () => {
  const q: Punto = [36.9, -3.4], [a, b] = deMundo(aMundo(q, 12), 12);
  assert.ok(Math.abs(a - q[0]) < 1e-9 && Math.abs(b - q[1]) < 1e-9);
  const e = encuadra([[36.9, -3.5], [37, -3.3]], 800, 500);
  assert.ok(e.z > 10 && e.z <= 14);
});
