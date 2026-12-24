// Lo que toca medirse, igual en el aviso, en los buenos días y en la guía.
import { type Cintura, diaDe, horaLogica, hoyIso, logica, type Peso, type Tension } from "./api";

export type Medicion = "peso" | "cintura" | "tension";
export const NOMBRE: Record<Medicion, string> = { peso: "el peso", cintura: "la cintura", tension: "la tensión" };

/** Ya se ha pesado hoy. */
export const pesadoHoy = (pesos: Peso[]) => pesos.some((p) => logica(p.timestamp * 1000).toDateString() === logica().toDateString());

/** Lo que toca ahora, en orden: de pie, el peso (cada mañana) y la cintura (una a la semana); después, sentado, la tensión.
 * El peso y la cintura solo valen por la mañana, en ayunas. */
export function queToca(t: Tension, pesos: Peso[], c: Cintura): Medicion[] {
  const manana = horaLogica() < 14;
  const l: Medicion[] = [];
  if (manana && !pesadoHoy(pesos)) l.push("peso");
  if (manana && c.due) l.push("cintura");
  if (t.due > 0) l.push("tension");
  return l;
}

/** «el peso, la cintura y la tensión». */
export const enFrase = (l: Medicion[]) => {
  const n = l.map((x) => NOMBRE[x]);
  return n.length < 2 ? (n[0] ?? "") : `${n.slice(0, -1).join(", ")} y ${n.at(-1)}`;
};

/** «hoy», «mañana» o «el lunes». `d`, AAAA-MM-DD de los próximos días. */
export const queDia = (d: string) => (d <= hoyIso() ? "hoy" : d === hoyIso(1) ? "mañana" : d >= hoyIso(7) ? "en una semana" : `el ${diaDe(d).toLowerCase()}`);
