// Cuándo habla la voz y qué frase toca. Sin sonido ni pantalla, para poder probarlo (ui/test/voz.test.ts).

export type Nivel = 0 | 1 | 2;
/** Lo que se está haciendo en un instante. */
export type Momento = {
  fase: "pronto" | "haz" | "descanso" | "fin";
  ejercicio: string;
  serie: number;
  series: number;
  /** Repeticiones hechas, o segundos enteros que quedan. */
  n: number;
  total: number;
  reps: boolean;
  /** Descanso: segundos que quedan y cuánto dura. */
  queda: number;
  descanso: number;
  incorporarse: boolean;
};
export type Dicho = { clave: string; /** Las altas cortan a las bajas; una igual o menor espera o se calla. */ prioridad: 1 | 2 | 3 };

const di = (clave: string, prioridad: 1 | 2 | 3): Dicho => ({ clave, prioridad });

/** Qué decir al pasar de un instante al siguiente. Nada, casi siempre: hablar poco es parte de la gracia. */
export function toca(antes: Momento | null, m: Momento, nivel: Nivel, contar: boolean): Dicho | null {
  const cambia = !antes || antes.fase !== m.fase || antes.ejercicio !== m.ejercicio || antes.serie !== m.serie;
  if (m.fase === "fin") return cambia ? di("fin", 3) : null;
  if (m.fase === "pronto") {
    if (!cambia) return null;
    if (m.serie === 0) return di(`ejercicio:${m.ejercicio}`, 3);
    return di(m.serie + 1 === m.series ? "ultima-serie" : "otra-serie", 2);
  }
  if (m.fase === "descanso") {
    if (cambia) return m.incorporarse ? di("incorporarse", 3) : nivel === 0 ? null : di(nivel === 2 || m.serie === 0 ? "descanso" : "serie-hecha", 2);
    return m.descanso >= 25 && antes.queda > 10 && m.queda <= 10 ? di("descanso-acaba", 2) : null;
  }
  if (cambia) return di("ya", 3);
  if (antes.n === m.n) return null;
  if (m.reps) {
    const quedan = m.total - m.n;
    if (quedan === 0) return contar ? di(`numero:${m.n}`, 3) : null;
    if (quedan === 1 && m.total > 2) return di("ultima", 3);
    if (quedan === 3 && m.total >= 6) return di("quedan-3", 3);
    if (nivel > 0 && m.total >= 10 && m.n === Math.ceil(m.total / 2)) return di("mitad", 2);
    if (nivel === 2 && m.total >= 12 && m.n === Math.ceil(m.total / 4)) return di("animo", 1);
    return contar ? di(`numero:${m.n}`, 2) : null;
  }
  if (m.n === 10 && m.total >= 20) return di("quedan-10", 3);
  if (m.n <= 3 && m.n > 0) return contar ? di(`numero:${m.n}`, 3) : null;
  if (nivel > 0 && m.total >= 30 && m.n === Math.floor(m.total / 2)) return di("mitad", 2);
  if (nivel === 2 && m.total >= 20 && m.n === Math.ceil(m.total * 0.75)) return di("animo", 1);
  return null;
}

/** Una variante al azar que no sea de las últimas dichas. `recientes` se actualiza. */
export function variante(clave: string, cuantas: number, recientes: Record<string, number[]>, azar = Math.random): number {
  const ultimas = recientes[clave] ?? [];
  const libres = Array.from({ length: cuantas }, (_, i) => i).filter((i) => !ultimas.includes(i));
  const i = libres[Math.floor(azar() * libres.length)] ?? 0;
  // Se recuerda algo más de la mitad: variedad sin que se note un orden fijo.
  recientes[clave] = [...ultimas, i].slice(-Math.max(0, Math.min(cuantas - 1, Math.ceil(cuantas * 0.6))) || Infinity);
  if (cuantas === 1) recientes[clave] = [];
  return i;
}

/** En Ajustes, en vez de una voz: cada sesión, una de las grabadas. Igual que `RANDOM` en app/src/voice.rs. */
export const AL_AZAR = "*";

/** La voz que habla en una sesión. */
export const vozDeSesion = (voz: string, voces: string[], azar = Math.random): string => (voz === AL_AZAR ? (voces[Math.floor(azar() * voces.length)] ?? "") : voz);

/** Nombre del archivo de una frase, sin extensión. Lo comparte scripts/voz.py. */
export const archivo = (clave: string, i: number) => `${clave.replace(":", "_")}-${i + 1}`;
