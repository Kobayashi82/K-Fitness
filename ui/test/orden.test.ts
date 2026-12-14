// node --test ui/test/orden.test.ts
import assert from "node:assert/strict";
import { test } from "node:test";
import { ordenar } from "../src/orden.ts";

const ver = (t: { i: number; serie: number }[]) => t.map((x) => `${x.i}${x.serie}`).join(" ");

test("de un ejercicio en otro, primero los de pie", () => {
  // 0 y 1 de pie, 2 y 3 en el suelo; el 1 con solo dos series.
  const items = [{ sets: 3 }, { sets: 2 }, { sets: 3 }, { sets: 2 }];
  const suelo = (i: number) => i >= 2;
  assert.equal(ver(ordenar(items, suelo, true)), "00 10 01 11 02 20 30 21 31 22");
  assert.equal(ver(ordenar(items, suelo, false)), "00 01 02 10 11 20 21 22 30 31");
  assert.equal(ordenar(items, suelo, true).length, 10, "ninguna serie de más ni de menos");
});

test("uno solo, igual de las dos maneras", () => {
  assert.equal(ver(ordenar([{ sets: 3 }], () => true, true)), "00 01 02");
  assert.equal(ordenar([], () => false, true).length, 0);
});
