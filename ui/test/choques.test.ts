// Que en los estiramientos ninguna mano ni antebrazo se meta en el cuerpo (test/choques.ts). Las manos que se agarran entre sí, algo más.
import assert from "node:assert/strict";
import test from "node:test";
import { choques, malla } from "./choques.ts";
const { EX, postura } = await import("../src/figura/movimientos.ts");

test("en los estiramientos, las manos no se meten en el cuerpo", () => {
  for (const id of Object.keys(EX).filter((k) => k.startsWith("est_") && !k.endsWith("~"))) for (const t of [0, 0.15, 0.5]) {
    const { P } = malla(postura(EX[id], t), EX[id].modo);
    for (const [que, c] of Object.entries(choques(P, ["manoD", "manoI", "antebrazoD", "antebrazoI"]))) assert.ok(c.mm < 20, `${id}@${t}: ${que} entra ${c.mm.toFixed(0)} mm`);
  }
});
