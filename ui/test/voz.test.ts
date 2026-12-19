// node --test ui/test/voz.test.ts
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { alSalir, AL_AZAR, archivo, claveLugar, frasesLugar, porRuta, elige, elogia, type Momento, type Nivel, opciones, pasea, recuerda, sinElogio, toca, vozDeSesion } from "../src/voz-logica.ts";

const guion: Record<string, string[]> = JSON.parse(readFileSync(new URL("../src/voz-guion.json", import.meta.url), "utf8"));
const ejercicios: { id: string }[] = JSON.parse(readFileSync(new URL("../../core/src/ejercicios.json", import.meta.url), "utf8"));

const base: Momento = { fase: "pronto", ejercicio: "sentadilla", serie: 0, series: 3, n: 0, total: 12, reps: true, queda: 0, descanso: 60, incorporarse: false };

/** Una serie entera: preparación, repeticiones (o cuenta atrás) y descanso. */
function serie(x: Partial<Momento>, nivel: Nivel, contar: boolean) {
  const b = { ...base, ...x };
  const ns = Array.from({ length: b.total + 1 }, (_, i) => (b.reps ? i : b.total - i));
  const pasos: Momento[] = [{ ...b }, ...ns.map((n) => ({ ...b, fase: "haz" as const, n })), ...[60, 40, 30, 10, 5].map((queda) => ({ ...b, fase: "descanso" as const, queda }))];
  let antes: Momento | null = null;
  const out: string[] = [];
  for (const p of pasos) {
    const d = toca(antes, p, nivel, contar);
    if (d) out.push(d.clave, ...(d.luego ? [d.luego] : []));
    antes = p;
  }
  return out;
}

test("una serie normal, sin contar", () => {
  assert.deepEqual(serie({}, 1, false), ["ejercicio:sentadilla", "ya", "consejo:sentadilla", "mitad", "quedan-3", "ultima", "serie-hecha", "descanso", "descanso-30", "descanso-acaba"]);
  assert.deepEqual(serie({ serie: 1 }, 1, false).slice(0, 1), ["serie:2"]);
  assert.deepEqual(serie({ serie: 2 }, 1, false).slice(0, 1), ["ultima-serie"]);
});

test("alternando ejercicios, se dice cuál toca y cuál viene", () => {
  assert.deepEqual(serie({ serie: 1, cambia: true, siguiente: "plancha" }, 1, false).filter((x) => /ejercicio|luego|serie:/.test(x)), ["ejercicio:sentadilla", "luego:plancha"]);
  assert.deepEqual(serie({ serie: 2, cambia: true }, 1, false).slice(0, 2), ["ejercicio:sentadilla", "ultima-serie"]);
  assert.deepEqual(serie({ ultimo: true }, 1, false).slice(0, 2), ["ultimo-ejercicio", "ejercicio:sentadilla"]);
});

test("lo que queda de sesión", () => {
  const fin = (hechas: number, todas: number) => serie({ hechas, todas, serie: 1 }, 1, false).filter((x) => x.startsWith("sesion"));
  assert.deepEqual([fin(1, 9), fin(5, 9), fin(6, 9), fin(8, 9), fin(1, 3)], [[], ["sesion-mitad"], ["sesion-quedan:3"], ["sesion-quedan:1"], []]);
});

test("sin ánimos, solo lo necesario", () => {
  assert.deepEqual(serie({}, 0, false), ["ejercicio:sentadilla", "ya", "quedan-3", "ultima", "descanso-acaba"]);
});

test("contando, cada número una vez y los avisos en su sitio", () => {
  const d = serie({}, 1, true).filter((x) => /numero|quedan|ultima|mitad|consejo/.test(x));
  assert.deepEqual(d, ["numero:1", "consejo:sentadilla", "numero:3", "numero:4", "numero:5", "mitad", "numero:7", "numero:8", "quedan-3", "numero:10", "ultima", "numero:12"]);
});

test("por tiempo", () => {
  const tiempo = (total: number, nivel: Nivel, contar: boolean) => serie({ ejercicio: "plancha", reps: false, total }, nivel, contar).slice(1).filter((x) => !/descanso|hecha/.test(x));
  assert.deepEqual(tiempo(30, 1, true), ["ya", "consejo:plancha", "mitad", "quedan-10", "numero:3", "numero:2", "numero:1"]);
  assert.deepEqual(tiempo(60, 1, false), ["ya", "consejo:plancha", "mitad", "quedan-20", "quedan-10", "quedan-5s"]);
  assert.deepEqual(tiempo(90, 2, false), ["ya", "consejo:plancha", "animo", "mitad", "quedan-30", "quedan-20", "quedan-10", "quedan-5s"]);
  assert.deepEqual(serie({ ejercicio: "plancha", reps: false, total: 10 }, 0, false), ["ejercicio:plancha", "ya", "descanso-acaba"]);
});

test("lo que sale bien también se dice", () => {
  const e = sinElogio();
  const van = (pasos: [number, number][], reps = true, nivel: Nivel = 1) => pasos.map(([n, f], i) => elogia(e, i * 3, n, f, reps, nivel));
  assert.deepEqual(van([[1, 0], [1, 1], [2, 1], [3, 1], [4, 1]]), [null, null, null, "camara-bien", null], "tras un fallo, a la segunda buena");
  const f = sinElogio();
  const d = Array.from({ length: 20 }, (_, i) => elogia(f, 30 + i * 3, i + 1, 0, true, 1));
  assert.equal(d.indexOf("camara-perfecta"), 4);
  assert.ok(d.filter(Boolean).length <= 3, "sin pasarse");
  assert.equal(elogia(sinElogio(), 99, 30, 0, true, 0), null, "en «lo justo», nada");
});

test("en la cinta: kilómetros, mitad, lo que queda y algún ánimo", () => {
  const anda = (km: boolean, amount: number, nivel: Nivel) => {
    const l: string[] = [];
    let callada = 0;
    const en = (s: number) => ({ seconds: s, meters: s * 1.25, km, amount });
    for (let s = 1; s <= (km ? amount * 800 : amount * 60); s++) {
      const c = pasea(en(s - 1), en(s), nivel, ++callada, () => 0);
      if (c) [callada] = [0, l.push(c)];
    }
    return l;
  };
  const media = anda(false, 30, 1);
  assert.deepEqual(media.filter((x) => x !== "cinta-postura"), ["cinta-km:1", "cinta-mitad", "cinta-quedan:10", "cinta-quedan:5", "cinta-km:2", "cinta-quedan:2", "cinta-quedan:1"]);
  assert.ok(media.length <= 14 && media.includes("cinta-postura"));
  assert.deepEqual(anda(false, 30, 0), ["cinta-quedan:1"]);
  assert.deepEqual(anda(true, 2, 1).filter((x) => x !== "cinta-postura"), ["cinta-mitad", "cinta-faltan:medio"]);
});

test("levantarse despacio se dice siempre", () => {
  assert.ok(serie({ incorporarse: true }, 0, false).includes("incorporarse"));
});

test("todo lo que se puede decir está en el guion, y con variedad", () => {
  const dichas = new Set<string>(["fin", "camara-bien", "camara-perfecta", "cinta-mitad", "cinta-animo", "cinta-postura", "cinta-te-animan", ...[1, 2, 5, 10].map((n) => `cinta-quedan:${n}`), ...[1, 2, 3, 4, 5].map((n) => `cinta-km:${n}`)]);
  for (const nivel of [0, 1, 2] as const) for (const s of [0, 1, 2, 5]) for (const reps of [true, false]) for (const total of [2, 8, 12, 20, 45, 90]) for (const i of [true, false]) for (const hechas of [1, 4, 6, 7, 8])
    serie({ serie: s, series: Math.max(3, s + 2), reps, total, incorporarse: i, cambia: i, ultimo: i, siguiente: i ? "plancha" : undefined, hechas, todas: 9 }, nivel, false).forEach((x) => dichas.add(x));
  for (const c of dichas) assert.ok(opciones(guion, c).length >= (c.startsWith("luego:") ? 1 : 2), c);
  for (const { id } of ejercicios) {
    assert.ok(guion[`ejercicio:${id}`]?.length >= 3, id);
    assert.ok(guion[`consejo:${id}`]?.length >= 4, id);
    assert.ok(guion[`luego:${id}`]?.length, id);
  }
  // Las claves con ejercicio, de uno que existe, y sin frases repetidas.
  for (const [k, l] of Object.entries(guion)) {
    if (/^(ejercicio|consejo|luego|camara-[^:]+):/.test(k)) assert.ok(ejercicios.some((e) => e.id === k.split(":")[1]), k);
    assert.equal(new Set(l).size, l.length, k);
  }
});

test("las del ejercicio y las de todos, juntas", () => {
  const o = opciones(guion, "camara-baja", "sentadilla");
  assert.equal(o.length, guion["camara-baja"].length + guion["camara-baja:sentadilla"].length);
  assert.deepEqual(opciones(guion, "camara-baja", "plancha"), opciones(guion, "camara-baja"));
  assert.ok(opciones(guion, "serie:7").length, "a partir de la sexta, como otra cualquiera");
  assert.equal(archivo(...o[0]), "camara-baja_sentadilla-1");
});

test("las variantes no se repiten enseguida", () => {
  const r: Record<string, number[]> = {};
  const dice = (c: string, n: number) => ((i) => (recuerda(c, i, n, r), i))(elige(c, n, r));
  const v = Array.from({ length: 200 }, () => dice("serie-hecha", 6));
  assert.ok(v.every((x, i) => x !== v[i - 1] && x !== v[i - 2] && x !== v[i - 3]));
  assert.equal(new Set(v).size, 6);
  const dos = Array.from({ length: 10 }, () => dice("incorporarse", 2));
  assert.ok(dos.every((x, i) => x !== dos[i - 1]));
  assert.deepEqual([dice("x", 1), dice("x", 1)], [0, 0]);
  assert.equal(archivo("ejercicio:plancha", 0), "ejercicio_plancha-1");
});

test("la voz de la sesión: la elegida, o una al azar", () => {
  const voces = ["Aliya", "Sam"];
  assert.equal(vozDeSesion("Sam", voces), "Sam");
  assert.equal(vozDeSesion("", voces), "");
  assert.deepEqual([0, 0.49, 0.5, 0.99].map((x) => vozDeSesion(AL_AZAR, voces, () => x)), ["Aliya", "Aliya", "Sam", "Sam"]);
  assert.equal(vozDeSesion(AL_AZAR, []), "");
});

const lugares = JSON.parse(readFileSync(new URL("../src/voz-lugares.json", import.meta.url), "utf8"));

test("por la ruta: lo que falta para cada sitio y la llegada", () => {
  const puntos = [{ n: "Lanjarón", k: 0 }, { n: "Cáñar", k: 7.5 }, { n: "Soportújar", k: 8.2 }, { n: "Mulhacén, 3.479 m", k: 12 }];
  const dichos = (nivel: Nivel) => {
    const out: string[] = [];
    for (let m = 5; m <= 12000; m += 5) {
      const d = porRuta((m - 5) / 1000, m / 1000, puntos, nivel);
      if (d) out.push([d.clave, d.luego].filter(Boolean).join("+").replaceAll("ruta-", ""));
    }
    return out;
  };
  assert.deepEqual(dichos(1), ["hacia:canar+falta:5", "hacia:canar+falta:3", "hacia:canar+falta:2", "mitad", "hacia:canar+falta:1", "hacia:canar+falta:medio", "hacia:canar+falta:200", "llega:canar+hacia:soportujar",
    "hacia:soportujar+falta:200", "llega:soportujar+hacia:mulhacen-3-479-m", "hacia:mulhacen-3-479-m+falta:3", "hacia:mulhacen-3-479-m+falta:2", "hacia:mulhacen-3-479-m+falta:1", "hacia:mulhacen-3-479-m+falta:medio", "hacia:mulhacen-3-479-m+falta:200", "llega:mulhacen-3-479-m+fin"]);
  assert.deepEqual(dichos(0), ["llega:canar", "llega:soportujar", "llega:mulhacen-3-479-m+fin"]);
  assert.deepEqual([5.4, 5.1, 0.6].map((x) => alSalir(7.5 - x, puntos)?.luego), ["ruta-mas:5", "ruta-unos:5", undefined]);
  assert.equal(claveLugar("Mulhacén, 3.479 m"), "mulhacen-3-479-m");
  assert.deepEqual(frasesLugar("Mulhacén, 3.479 m", lugares)["ruta-hacia:mulhacen-3-479-m"], ["Siguiente parada, el Mulhacén.", "Camino del Mulhacén.", "Vamos hacia el Mulhacén.", "Rumbo al Mulhacén."]);
  for (let n = 1; n <= 12; n++) for (const c of ["falta", "unos", "mas"]) assert.ok(guion[`ruta-${c}:${n}`]?.length);
});
