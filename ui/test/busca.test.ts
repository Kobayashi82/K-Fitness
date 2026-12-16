import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { registerHooks } from "node:module";
import { test } from "node:test";

registerHooks({ resolve: (e, c, s) => s(/^\.\.?\//.test(e) && !/\.\w+$/.test(e) ? `${e}.ts` : e, c) });
const { busca } = await import("../src/busca.ts");
const todos = JSON.parse(readFileSync(new URL("../../core/src/ejercicios.json", import.meta.url), "utf8")).map((e: object) => ({ cardio: false, gear: null, ...e }));
const ids = (q: string) => busca(todos, q).map((e: { id: string }) => e.id);

test("busca sin acentos ni mayúsculas, por nombre, músculo, material y otros nombres", () => {
  assert.equal(ids("").length, todos.length);
  assert.deepEqual(ids("  ESCALON "), ["escalon"]);
  assert.deepEqual(ids("escalón"), ["escalon"]);
  assert.ok(ids("glúteos").includes("puente") && ids("gluteos").includes("sentadilla"));
  assert.ok(ids("tripa").includes("plancha"));
  assert.ok(ids("banco").includes("fondos"));
  assert.deepEqual(ids("squat"), ["sentadilla"]);
  assert.deepEqual(ids("xyz"), []);
});

test("varias palabras: las dos, y primero las del nombre", () => {
  const r = ids("plancha rodillas");
  assert.equal(r[0], "plancha_rodillas");
  assert.ok(!r.includes("boxeo"));
  assert.ok(ids("flexiones").slice(0, 4).every((i: string) => i.startsWith("flexion")));
  assert.ok(ids("brazos de pie").includes("boxeo") && !ids("brazos de pie").includes("flexion"));
});
