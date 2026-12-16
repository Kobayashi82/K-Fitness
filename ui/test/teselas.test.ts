import assert from "node:assert/strict";
import { test } from "node:test";
import { acerca, cuadros, dentro, enPlano, nivel } from "../src/teselas.ts";

test("acercarse no mueve el punto señalado", () => {
  const v = { x: 100, y: 50, w: 400, h: 200 };
  const r = { left: 10, top: 20, width: 1200, height: 500 };
  const antes = enPlano(r, v, 300, 120);
  const despues = enPlano(r, acerca(v, 0.5, antes), 300, 120);
  assert.ok(Math.hypot(antes[0] - despues[0], antes[1] - despues[1]) < 1e-9);
});

test("no se sale del dibujo", () => assert.deepEqual(dentro({ x: -5, y: 90, w: 50, h: 20 }, 100, 100), { x: 0, y: 80, w: 50, h: 20 }));

test("los cuadros tapan lo que se ve, y cada lugar cae en el suyo", () => {
  // 1000 unidades, 100 km: 0,9 grados de alto y k = cos 37.
  const k = Math.cos((37 * Math.PI) / 180), s = 1112;
  const p = { a: ([la, lo]: [number, number]): [number, number] => [(lo * k + 3) * s, (37.4 - la) * s], vuelve: ([x, y]: [number, number]): [number, number] => [37.4 - y / s, (x / s - 3) / k] };
  const v = { x: 200, y: 100, w: 100, h: 50 };
  const z = nivel(v.w, [1000, 500], v.h, 100, 37);
  assert.equal(z, 14);
  const l = cuadros(v, [1000, 500], p, z).filter((c) => c.id.startsWith("14/"));
  assert.ok(Math.min(...l.map((c) => c.x)) <= 200 && Math.max(...l.map((c) => c.x + c.width)) >= 300);
  assert.ok(Math.min(...l.map((c) => c.y)) <= 100 && Math.max(...l.map((c) => c.y + c.height)) >= 150);
  assert.ok(l.length < 40);
});
