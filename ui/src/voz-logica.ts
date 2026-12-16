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
  /** El ejercicio no es el de la serie anterior. */
  cambia?: boolean;
  /** Ya no vienen otros detrás. */
  ultimo?: boolean;
  /** El que viene después del descanso, si es otro. */
  siguiente?: string;
  /** Series hechas, contando esta, y las que tiene la sesión entera. */
  hechas?: number;
  todas?: number;
};
export type Dicho = { clave: string; /** Las altas cortan a las bajas; una igual o menor espera o se calla. */ prioridad: 1 | 2 | 3; /** Lo que se dice justo detrás. */ luego?: string };

const di = (clave: string, prioridad: 1 | 2 | 3, luego?: string): Dicho => ({ clave, prioridad, ...(luego && { luego }) });

/** Al acabar una serie, lo que queda de sesión: las tres últimas y la mitad. */
function falta(m: Momento): string | undefined {
  const [hechas, todas] = [m.hechas ?? 0, m.todas ?? 0];
  const quedan = todas - hechas;
  if (todas >= 4 && quedan >= 1 && quedan <= 3) return `sesion-quedan:${quedan}`;
  return todas >= 6 && hechas === Math.ceil(todas / 2) ? "sesion-mitad" : undefined;
}

/** Qué decir al pasar de un instante al siguiente. Nada, casi siempre: hablar poco es parte de la gracia. */
export function toca(antes: Momento | null, m: Momento, nivel: Nivel, contar: boolean): Dicho | null {
  const cambia = !antes || antes.fase !== m.fase || antes.ejercicio !== m.ejercicio || antes.serie !== m.serie;
  if (m.fase === "fin") return cambia ? di("fin", 3) : null;
  if (m.fase === "pronto") {
    if (!cambia) return null;
    const ultima = m.serie > 0 && m.serie + 1 === m.series;
    if (m.serie === 0 && m.ultimo) return di("ultimo-ejercicio", 3, `ejercicio:${m.ejercicio}`);
    // Al alternar ejercicios hay que decir cuál toca: no se está mirando la pantalla.
    if (m.serie === 0 || m.cambia) return di(`ejercicio:${m.ejercicio}`, 3, ultima && nivel > 0 ? "ultima-serie" : undefined);
    return di(ultima ? "ultima-serie" : `serie:${m.serie + 1}`, 2);
  }
  if (m.fase === "descanso") {
    if (cambia) {
      if (m.incorporarse) return di("incorporarse", 3);
      return nivel === 0 ? null : di("serie-hecha", 2, falta(m) ?? (nivel === 2 || m.serie === 0 ? "descanso" : undefined));
    }
    const pasa = (s: number) => antes.queda > s && m.queda <= s;
    if (nivel > 0 && m.descanso >= 45 && pasa(30)) return m.siguiente ? di(`luego:${m.siguiente}`, 2) : nivel === 2 || m.descanso >= 60 ? di("descanso-30", 1) : null;
    return m.descanso >= 25 && pasa(10) ? di("descanso-acaba", 2) : null;
  }
  if (cambia) return di("ya", 3);
  if (antes.n === m.n) return null;
  const consejo = di(`consejo:${m.ejercicio}`, 1);
  if (m.reps) {
    const quedan = m.total - m.n;
    if (quedan === 0) return contar ? di(`numero:${m.n}`, 3) : null;
    if (quedan === 1 && m.total > 2) return di("ultima", 3);
    if (quedan === 3 && m.total >= 6) return di("quedan-3", 3);
    if (nivel > 0 && quedan === 5 && m.total >= 14) return di("quedan-5", 2);
    if (nivel > 0 && m.total >= 10 && m.n === Math.ceil(m.total / 2)) return di("mitad", 2);
    if (nivel > 0 && m.total >= 8 && m.n === 2) return consejo;
    if (nivel === 2 && m.total >= 12 && m.n === 4) return di("animo", 1);
    return contar ? di(`numero:${m.n}`, 2) : null;
  }
  // Segundos que quedan. Al bajar de golpe (la cámara paró el reloj, o el PC iba lento), solo lo que se cruza.
  const pasa = (s: number) => antes.n > s && m.n <= s;
  if (m.total >= 20 && pasa(10)) return di("quedan-10", 3);
  if (m.n <= 3 && m.n > 0) return contar ? di(`numero:${m.n}`, 3) : null;
  if (nivel > 0 && !contar && m.total >= 20 && pasa(5)) return di("quedan-5s", 2);
  if (nivel > 0 && m.total >= 30 && pasa(Math.floor(m.total / 2))) return di("mitad", 2);
  if (nivel > 0 && m.total >= 75 && pasa(30)) return di("quedan-30", 2);
  if (nivel > 0 && m.total >= 50 && pasa(20)) return di("quedan-20", 2);
  if (nivel > 0 && m.total >= 15 && pasa(Math.ceil(m.total * 0.8))) return consejo;
  if (nivel === 2 && m.total >= 25 && pasa(Math.ceil(m.total * 0.65))) return di("animo", 1);
  return null;
}

/** Lo que lleva de bueno una serie con cámara, para decir también lo que sale bien. */
export type Elogio = { n: number; fallos: number; limpias: number; corrige: boolean; dicho: number; desde: number };
export const sinElogio = (): Elogio => ({ n: 0, fallos: 0, limpias: 0, corrige: false, dicho: 0, desde: 0 });

/**
 * «Ahora sí», cuando tras un fallo salen dos bien (o, si se aguanta, unos segundos); y que van muy bien, cuando salen unas
 * cuantas seguidas. `t`, en segundos; `n`, repeticiones, o segundos aguantados.
 */
export function elogia(e: Elogio, t: number, n: number, fallos: number, reps: boolean, nivel: Nivel): string | null {
  if (fallos > e.fallos) Object.assign(e, { fallos, limpias: 0, corrige: true, desde: t });
  if (n <= e.n) return null;
  e.limpias += n - e.n;
  e.n = n;
  if (nivel === 0) return null;
  if (e.corrige && e.limpias >= (reps ? 2 : 4)) {
    Object.assign(e, { corrige: false, dicho: t });
    return "camara-bien";
  }
  const muchas = reps ? (nivel === 2 ? 4 : 5) : 15;
  if (!e.corrige && e.limpias >= muchas && t - e.dicho > 20) {
    Object.assign(e, { limpias: 0, dicho: t });
    return "camara-perfecta";
  }
  return null;
}

/** Un paseo en la cinta: por tiempo (minutos) o por distancia (kilómetros). */
export type Paseo = { seconds: number; meters: number; km: boolean; amount: number };

/** Lo que se cuenta andando: los kilómetros, la mitad, lo que queda y, de vez en cuando, un ánimo. `callada`, segundos sin hablar. */
export function pasea(a: Paseo | undefined, g: Paseo, nivel: Nivel, callada: number, azar = Math.random): string | null {
  if (!a) return null;
  const todo = g.km ? g.amount * 1000 : g.amount * 60;
  const [antes, ahora] = g.km ? [a.meters, g.meters] : [a.seconds, g.seconds];
  const cruza = (x: number) => antes < x && ahora >= x;
  if (!g.km) for (const [min, desde] of [[1, 5], [2, 10], [5, 14], [10, 24]]) if ((nivel > 0 || min === 1) && g.amount >= desde && cruza(todo - min * 60)) return `cinta-quedan:${min}`;
  if (nivel === 0) return null;
  if (todo >= (g.km ? 1000 : 600) && cruza(todo / 2)) return "cinta-mitad";
  const km = Math.floor(g.meters / 1000);
  if (km >= 1 && km <= 5 && Math.floor(a.meters / 1000) < km && !(g.km && todo - g.meters < 150)) return `cinta-km:${km}`;
  if (callada < (nivel === 2 ? 100 : 210) || todo - ahora < todo * 0.06) return null;
  return azar() < 0.5 ? "cinta-postura" : "cinta-animo";
}

/** Las frases que valen para una clave: las propias del ejercicio y las de todos. Cada una, con su clave y su número. */
export function opciones(guion: Record<string, string[]>, clave: string, ejercicio = ""): [string, number][] {
  const claves = [ejercicio && `${clave}:${ejercicio}`, clave, clave.startsWith("serie:") && "otra-serie"].filter((c): c is string => !!c);
  return claves.flatMap((c) => (guion[c] ?? []).map((_, i) => [c, i] as [string, number]));
}

/** Una variante al azar que no sea de las últimas dichas. */
export function elige(clave: string, cuantas: number, recientes: Record<string, number[]>, azar = Math.random): number {
  const ultimas = recientes[clave] ?? [];
  const libres = Array.from({ length: cuantas }, (_, i) => i).filter((i) => !ultimas.includes(i));
  return libres[Math.floor(azar() * libres.length)] ?? 0;
}

/** Apunta la que se ha dicho: se recuerda algo más de la mitad, y así hay variedad sin que se note un orden fijo. */
export function recuerda(clave: string, i: number, cuantas: number, recientes: Record<string, number[]>) {
  const caben = Math.min(cuantas - 1, Math.ceil(cuantas * 0.6));
  recientes[clave] = caben > 0 ? [...(recientes[clave] ?? []), i].slice(-caben) : [];
}

/** En Ajustes, en vez de una voz: cada sesión, una de las grabadas. Igual que `RANDOM` en app/src/voice.rs. */
export const AL_AZAR = "*";

/** La voz que habla en una sesión. */
export const vozDeSesion = (voz: string, voces: string[], azar = Math.random): string => (voz === AL_AZAR ? (voces[Math.floor(azar() * voces.length)] ?? "") : voz);

/** Nombre del archivo de una frase, sin extensión. Lo comparte scripts/voz.py. */
export const archivo = (clave: string, i: number) => `${clave.replace(":", "_")}-${i + 1}`;
