// Que en los estiramientos ninguna mano ni antebrazo se meta en el cuerpo (test/choques.ts). Las manos que se agarran entre sí, algo más.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { choques, malla, rapido } from "./choques.ts";
const { EX, postura } = await import("../src/figura/movimientos.ts");

test("en los estiramientos, las manos no se meten en el cuerpo", () => {
  for (const id of Object.keys(EX).filter((k) => k.startsWith("est_") && !k.endsWith("~"))) for (const t of [0, 0.15, 0.5]) {
    const { P } = malla(postura(EX[id], t), EX[id].modo);
    for (const [que, c] of Object.entries(choques(P, ["manoD", "manoI", "antebrazoD", "antebrazoI"]))) assert.ok(c.mm < 20, `${id}@${t}: ${que} entra ${c.mm.toFixed(0)} mm`);
  }
});

test("al despertarse, tampoco", () => {
  const m = EX.despertar;
  const B = ["manoD", "manoI", "antebrazoD", "antebrazoI"];
  for (let t = 0; t < 0.98; t += 0.02) {
    const { P } = malla(postura(m, t), m.modo);
    if (Object.values(rapido(P, B)).some((c) => c.mm >= 20)) for (const [que, c] of Object.entries(choques(P, B))) assert.ok(c.mm < 20, `${t.toFixed(2)}: ${que} entra ${c.mm.toFixed(0)} mm`);
  }
});

test("en los ejercicios, tampoco", () => {
  const ids: string[] = JSON.parse(readFileSync(new URL("../../core/src/ejercicios.json", import.meta.url), "utf8")).map((e: { id: string }) => e.id);
  for (const id of ids) for (let t = 0; t < 1; t += 0.1) {
    const { P } = malla(postura(EX[id], t), EX[id].modo);
    // El rápido a veces se equivoca de cara: lo que encuentre, se mide bien.
    const B = ["manoD", "manoI", "antebrazoD", "antebrazoI"];
    if (Object.values(rapido(P, B)).some((c) => c.mm >= 20)) for (const [que, c] of Object.entries(choques(P, B))) assert.ok(c.mm < 20, `${id}@${t.toFixed(1)}: ${que} entra ${c.mm.toFixed(0)} mm`);
  }
});
