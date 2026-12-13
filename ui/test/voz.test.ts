// node --test ui/test/voz.test.ts
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { AL_AZAR, archivo, type Momento, type Nivel, toca, variante, vozDeSesion } from "../src/voz-logica.ts";

const guion: Record<string, string[]> = JSON.parse(readFileSync(new URL("../src/voz-guion.json", import.meta.url), "utf8"));
const ejercicios: { id: string }[] = JSON.parse(readFileSync(new URL("../../core/src/ejercicios.json", import.meta.url), "utf8"));

const base: Momento = { fase: "pronto", ejercicio: "sentadilla", serie: 0, series: 3, n: 0, total: 12, reps: true, queda: 0, descanso: 60, incorporarse: false };

/** Una serie entera: preparación, repeticiones (o cuenta atrás) y descanso. */
function serie(x: Partial<Momento>, nivel: Nivel, contar: boolean) {
  const b = { ...base, ...x };
  const ns = Array.from({ length: b.total + 1 }, (_, i) => (b.reps ? i : b.total - i));
  const pasos: Momento[] = [{ ...b }, ...ns.map((n) => ({ ...b, fase: "haz" as const, n })), ...[60, 30, 10, 5].map((queda) => ({ ...b, fase: "descanso" as const, queda }))];
  let antes: Momento | null = null;
  const out: string[] = [];
  for (const p of pasos) {
    const d = toca(antes, p, nivel, contar);
    if (d) out.push(d.clave);
    antes = p;
  }
  return out;
}

test("una serie normal, sin contar", () => {
  assert.deepEqual(serie({}, 1, false), ["ejercicio:sentadilla", "ya", "mitad", "quedan-3", "ultima", "descanso", "descanso-acaba"]);
  assert.deepEqual(serie({ serie: 2 }, 1, false).slice(0, 1), ["ultima-serie"]);
});

test("sin ánimos, solo lo necesario", () => {
  assert.deepEqual(serie({}, 0, false), ["ejercicio:sentadilla", "ya", "quedan-3", "ultima", "descanso-acaba"]);
});

test("contando, cada número una vez y los avisos en su sitio", () => {
  const d = serie({}, 1, true).filter((x) => /numero|quedan|ultima|mitad/.test(x));
  assert.deepEqual(d, ["numero:1", "numero:2", "numero:3", "numero:4", "numero:5", "mitad", "numero:7", "numero:8", "quedan-3", "numero:10", "ultima", "numero:12"]);
});

test("por tiempo", () => {
  assert.deepEqual(serie({ ejercicio: "plancha", reps: false, total: 30 }, 1, true).slice(1, -2), ["ya", "mitad", "quedan-10", "numero:3", "numero:2", "numero:1"]);
  assert.deepEqual(serie({ ejercicio: "plancha", reps: false, total: 10 }, 0, false), ["ejercicio:plancha", "ya", "descanso-acaba"]);
});

test("levantarse despacio se dice siempre", () => {
  assert.ok(serie({ incorporarse: true }, 0, false).includes("incorporarse"));
});

test("todo lo que se puede decir está en el guion", () => {
  const dichas = new Set<string>();
  for (const nivel of [0, 1, 2] as const) for (const s of [0, 1, 2]) for (const reps of [true, false]) for (const total of [2, 8, 12, 20, 45]) for (const i of [true, false]) serie({ serie: s, reps, total, incorporarse: i }, nivel, false).forEach((x) => dichas.add(x));
  dichas.add("fin");
  for (const c of dichas) assert.ok(guion[c]?.length, c);
  for (const e of ejercicios) assert.ok(guion[`ejercicio:${e.id}`]?.length, e.id);
});

test("las variantes no se repiten enseguida", () => {
  const r: Record<string, number[]> = {};
  const v = Array.from({ length: 200 }, () => variante("serie-hecha", 6, r));
  assert.ok(v.every((x, i) => x !== v[i - 1] && x !== v[i - 2] && x !== v[i - 3]));
  assert.equal(new Set(v).size, 6);
  const dos = Array.from({ length: 10 }, () => variante("incorporarse", 2, r));
  assert.ok(dos.every((x, i) => x !== dos[i - 1]));
  assert.deepEqual([variante("x", 1, r), variante("x", 1, r)], [0, 0]);
  assert.equal(archivo("ejercicio:plancha", 0), "ejercicio_plancha-1");
});

test("la voz de la sesión: la elegida, o una al azar", () => {
  const voces = ["Aliya", "Sam"];
  assert.equal(vozDeSesion("Sam", voces), "Sam");
  assert.equal(vozDeSesion("", voces), "");
  assert.deepEqual([0, 0.49, 0.5, 0.99].map((x) => vozDeSesion(AL_AZAR, voces, () => x)), ["Aliya", "Aliya", "Sam", "Sam"]);
  assert.equal(vozDeSesion(AL_AZAR, []), "");
});
