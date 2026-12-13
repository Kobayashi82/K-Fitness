// Las medidas de la báscula, con sus rangos orientativos. Viene de K-Scale.
import type { Cuerpo, User } from "./api";

export type Nivel = "bajo" | "normal" | "alto" | "muyAlto";
export const NIVELES: Record<Nivel, string> = { bajo: "Bajo", normal: "Normal", alto: "Alto", muyAlto: "Muy alto" };
/** Por debajo de `de` es bajo; hasta `a`, normal; desde `mucho`, muy alto. */
export type Rango = { de: number; a: number; mucho?: number };
type Persona = { hombre: boolean; edad: number; altura: number };
export type Medida = {
  id: string;
  nombre: string;
  unidad: string;
  decimales: number;
  /** Sale de la impedancia: pesándose con calcetines no la hay. */
  cuerpo: boolean;
  valor: (c: Cuerpo) => number;
  rango?: (p: Persona) => Rango;
  /** ¿Que suba es bueno? Sin definir, ni bueno ni malo. */
  subirEsBueno?: boolean;
  que: string;
};

/** Grasa corporal saludable por sexo y edad (Gallagher y otros, 2000). */
function grasa({ hombre, edad }: Persona): Rango {
  const filas = hombre ? [[39, 8, 20, 25], [59, 11, 22, 28], [999, 13, 25, 30]] : [[39, 21, 33, 39], [59, 23, 34, 40], [999, 24, 36, 42]];
  const [, de, a, mucho] = filas.find((f) => edad <= f[0])!;
  return { de, a, mucho };
}

export const GRUPOS: { titulo: string; medidas: Medida[] }[] = [
  { titulo: "Peso", medidas: [
    { id: "peso", nombre: "Peso", unidad: "kg", decimales: 2, cuerpo: false, valor: (c) => c.weight, subirEsBueno: false, rango: ({ altura }) => ({ de: 18.5 * (altura / 100) ** 2, a: 25 * (altura / 100) ** 2, mucho: 30 * (altura / 100) ** 2 }), que: "Lo normal es el peso que corresponde a un IMC entre 18,5 y 25 para tu altura." },
    { id: "imc", nombre: "IMC", unidad: "", decimales: 1, cuerpo: false, valor: (c) => c.bmi, subirEsBueno: false, rango: () => ({ de: 18.5, a: 25, mucho: 30 }), que: "El peso dividido por la altura al cuadrado. No distingue grasa de músculo." },
  ] },
  { titulo: "Grasa", medidas: [
    { id: "grasa", nombre: "Grasa corporal", unidad: "%", decimales: 1, cuerpo: true, valor: (c) => c.fat, subirEsBueno: false, rango: grasa, que: "Parte del peso que es grasa. Lo normal cambia con el sexo y la edad." },
    { id: "subcutanea", nombre: "Grasa subcutánea", unidad: "%", decimales: 1, cuerpo: true, valor: (c) => c.subfat, subirEsBueno: false, rango: ({ hombre }) => (hombre ? { de: 8.6, a: 16.7 } : { de: 18.5, a: 26.7 }), que: "La que está justo debajo de la piel." },
    { id: "visceral", nombre: "Grasa visceral", unidad: "", decimales: 0, cuerpo: true, valor: (c) => Math.trunc(c.visfat), subirEsBueno: false, rango: () => ({ de: 1, a: 9, mucho: 15 }), que: "La que rodea los órganos del abdomen, y la que más afecta a la salud. Normal hasta 9, alta de 10 a 14 y muy alta desde 15." },
  ] },
  { titulo: "Músculo y agua", medidas: [
    { id: "masa", nombre: "Masa muscular", unidad: "kg", decimales: 1, cuerpo: true, valor: (c) => c.muscleMass, subirEsBueno: true, que: "Todo el músculo del cuerpo, con el agua que contiene." },
    { id: "musculo", nombre: "Músculo esquelético", unidad: "%", decimales: 1, cuerpo: true, valor: (c) => c.muscle, subirEsBueno: true, que: "El que mueve el cuerpo: brazos, piernas y tronco, en porcentaje del peso." },
    { id: "agua", nombre: "Agua corporal", unidad: "%", decimales: 1, cuerpo: true, valor: (c) => c.water, subirEsBueno: true, rango: ({ hombre }) => (hombre ? { de: 55, a: 65 } : { de: 45, a: 60 }), que: "Parte del peso que es agua. Sube cuando hay más músculo, que contiene mucha." },
    { id: "proteina", nombre: "Proteína", unidad: "%", decimales: 1, cuerpo: true, valor: (c) => c.protein, subirEsBueno: true, rango: () => ({ de: 16, a: 20 }), que: "Parte del peso que es proteína, sobre todo en músculos y órganos." },
    { id: "hueso", nombre: "Masa ósea", unidad: "kg", decimales: 2, cuerpo: true, valor: (c) => c.bone, que: "Peso estimado de los huesos. Cambia muy poco." },
    { id: "magra", nombre: "Masa libre de grasa", unidad: "kg", decimales: 1, cuerpo: true, valor: (c) => c.lbm, subirEsBueno: true, que: "Todo lo que no es grasa: músculo, huesos, órganos y agua." },
  ] },
  { titulo: "Otras", medidas: [
    { id: "basal", nombre: "Metabolismo basal", unidad: "kcal", decimales: 0, cuerpo: true, valor: (c) => c.bmr, que: "Lo que gasta tu cuerpo en reposo durante un día." },
    { id: "edad", nombre: "Edad corporal", unidad: "años", decimales: 0, cuerpo: true, valor: (c) => c.bodyAge, subirEsBueno: false, que: "La que corresponde a tu composición. Mejor si es menor que la real." },
    { id: "nota", nombre: "Puntuación", unidad: "", decimales: 0, cuerpo: true, valor: (c) => c.score, subirEsBueno: true, que: "Nota de 0 a 100 según peso, grasa e IMC." },
  ] },
];

export const nivelDe = (v: number, r: Rango): Nivel => (v < r.de ? "bajo" : r.mucho !== undefined && v >= r.mucho ? "muyAlto" : v > r.a ? "alto" : "normal");

export function persona(u: User, ts: number): Persona {
  const [a, m, d] = u.birthDate.split("-").map(Number);
  const x = new Date(ts * 1000);
  const edad = x.getFullYear() - a - (x.getMonth() + 1 < m || (x.getMonth() + 1 === m && x.getDate() < d) ? 1 : 0);
  return { hombre: u.sex === "male", edad, altura: u.heightCm };
}
