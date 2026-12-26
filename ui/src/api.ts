import { invoke as tauri, isTauri } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";

export type Hoy = { seated: number; limit: number; total: number; longest: number; stands: number; paused: boolean; present: boolean; nextIn: number | null; /** La cámara no te ve en la silla: segundos que faltan para darte por levantado. */ out: number | null; /** Has dicho que te levantas y aún no se te ha visto; o lo dijiste y sigues ahí. */ promised: boolean; stayed: boolean };
export type User = { id: number; name: string; sex: string; birthDate: string; heightCm: number; color: string };
export type Cuerpo = { weight: number; bmi: number; fat: number; lbm: number; subfat: number; visfat: number; water: number; bmr: number; muscle: number; muscleMass: number; bone: number; protein: number; score: number; bodyAge: number };
export type Peso = { id: number; timestamp: number; weight: number; composition: Cuerpo | null };
export type Toma = { ts: number; systolic: number; diastolic: number; pulse: number | null };
type Par = [number, number];
/** Una vez que te tomas la tensión: la media de las tomas seguidas (la guía pide dos), y cuáles fueron. */
export type VezTension = { ts: number; systolic: number; diastolic: number; pulse: number | null; readings: Toma[] };
/** Cerrar el día (protein.rs). */
export type ProteinaDia = {
  target: number; eaten: number; unknown: number; pending: number; pendingMeals: string[]; left: number; ideas: { text: string; protein: number; kcal: number; home: boolean }[];
  fiber: number; fiberPending: number; fiberTarget: number;
};
/** Lo que lleva algo: kcal y gramos. Lo que no se sabe, `null`. */
export type Nutri = { kcal: number | null; protein: number | null; carbs: number | null; fat: number | null; fiber: number | null };
/** Otra cosa en lugar de la receta. */
export type Otro = Nutri & { name: string; detail?: string } & DeCasa;
/** Los alimentos que lleva (id y gramos), que se gastan de «En casa», o no si se come fuera (`away`), y los que no están en la tabla. */
export type DeCasa = { items?: [string, number][]; extra?: Extra[]; away?: boolean };
/** Un ingrediente que no está en la tabla, con lo que tiene por 100 g. */
export type Extra = { name: string; grams: number; kcal100: number; protein100: number; carbs100: number; fat100: number; fiber100: number };
/** Hacia dónde va el peso (forecast.rs). */
export type Tendencia = { goal: number | null; trend: { perWeek: number; inFour: number; now: number; stalled: boolean; fast: boolean; early: boolean; eta: string | null } | null };
/** Una medida de la cintura, en cm. */
export type Medida = { id: number; ts: number; cm: number };
export type Cintura = { list: Medida[]; due: boolean; height: number; ratio: number | null; level: "normal" | "borderline" | "high" | null; limits: [number, number] };
export type Tension = {
  due: number;
  /** El día de la próxima vez, «AAAA-MM-DD» (hoy, si toca esta mañana). */
  next: string;
  readings: Toma[];
  sessions: VezTension[];
  mean: Par | null;
  level: "normal" | "borderline" | "high" | null;
  current: Par | null;
  rest: boolean;
};
export type Comida = {
  day: string; id: string; name: string; meal: string; minutes: number; steps: string[];
  kcal: number; protein: number; carbs: number; fat: number; fiber: number; chosen: boolean; done: boolean; needs: string[];
  portions: number; leftover_of: string | null; skipped: boolean; items: [string, string][]; missing: string[] | null;
  /** Otra cosa en lugar de la receta: ni se compra ni se cocina. */
  custom: Otro | null;
  /** No se compra para ella aunque entre en los días de la lista. */
  nobuy: boolean;
  /** Raciones de sobra que no van a ninguna comida. */
  free: number;
  /** Los ingredientes de una ración: `grams`, los que lleva (0, quitado); `base`, los de la receta o, si son sobras, los del plato del que son (0, añadido). */
  parts: { id: string; name: string; grams: number; base: number }[];
  /** Lo que lleva que no está en la tabla, y lo mismo de la receta (o del plato del que son las sobras). */
  extra: Extra[];
  base_extra: Extra[];
  /** Si son sobras, lo que se les añade: «200 g de patatas». */
  adds: string[];
  /** De `needs`, los añadidos o con otra cantidad. */
  changed: number[];
  /** La receta se hace siempre con sus cambios. */
  always: boolean;
};
export type Semana = { today: string; monday: string; kcal: number; /** Lo que se han corregido por cómo va el peso. */ fix: number; protein: number; meals: Comida[] };
export type Linea = { id: string; name: string; aisle: string; amount: string; have: number; after: number; missing: boolean; uses?: [string, string, string][]; packs: number; unit: number; fixed: boolean; skip: boolean; grams: boolean; manual: boolean };
/** Un viaje: día de salida, el de vuelta previsto (si se sabe) y el de vuelta de verdad. */
export type Viaje = { from: string; until: string | null; ended: string | null };
export type Alarma = {
  enabled: boolean; minute: number; days: boolean[]; skip: string | null; volume: number;
  /** Carpetas y canciones sueltas. */
  music: string[];
  tomorrow: string;
  away: Viaje | null;
  /** Lo mismo, con sus canciones: 0 si ya no está. */
  sources: { path: string; folder: boolean; songs: number }[];
};
export type Ejercicio = { id: string; name: string; area: string; unit: "reps" | "seconds"; sets: number; amount: number; level: number; floor: boolean; cardio: boolean; gear: string | null; tips: string[] };
export type Item = { exercise: string; sets: number; amount: number; rest: number };
/** Un estiramiento. `area`: piernas, brazos, abdomen o espalda (con los glúteos). */
export type Estira = { id: string; name: string; area: string; muscle: string; floor: boolean; /** Una vez con cada lado. */ sides: boolean; gear: string | null; tips: string[] };
export type PasoEstira = { id: string; /** De cada lado. */ seconds: number; /** Hay agujetas en esa zona. */ soft: boolean };
export type Estirado = { id: number; ts: number; seconds: number; items: [string, number][] };
/** Lo que duele cada zona: 1, agujetas; 2, mucho. */
export type Sore = Record<string, number>;
export type SesionHecha = { id: number | null; name: string; items: Item[] };
export type Tarea = { kind: string; name: string; minutes: number; item: Item | null; reps: boolean; cardio: boolean; done: boolean; walked: number; km: number | null; kmDone: number };
/** El cardio de un día en su unidad: minutos o, los días que van por distancia, kilómetros. */
type Cardio = { minutes: number; walked: number; km: number | null; kmDone: number };
export const enKm = (r: Cardio) => r.km !== null && r.km > 0;
/** «2,5 km» o «45 min». */
export const cuanto = (r: Cardio, n = enKm(r) ? r.km! : r.minutes) => (enKm(r) ? `${num(n)} km` : `${Math.round(n)} min`);
export const llevado = (r: Cardio) => (enKm(r) ? r.kmDone : r.walked);
export const quedaCardio = (r: Cardio) => Math.max(0, enKm(r) ? r.km! - r.kmDone : r.minutes - r.walked);
/** «Llevas 1,2 de 2,5 km» o «Llevas 12 de 45 min». */
export const llevas = (r: Cardio) => (enKm(r) ? `Llevas ${num(r.kmDone)} de ${num(r.km!)} km` : `Llevas ${r.walked} de ${r.minutes} min`);
export const parteCardio = (r: Cardio) => Math.min(1, enKm(r) ? r.kmDone / r.km! : r.walked / Math.max(1, r.minutes));
export type EnForma = { date: string; gentle: boolean; walking: number; steps: Record<string, number> };
export type Plan = { number: number; easy: boolean; today: string; fitness: EnForma; retest: boolean; days: { date: string; title: string; tasks: Tarea[] }[] };
export type Ruta = { id: string; name: string; /** Hecha en el programa: sus lugares no están grabados. */ custom: boolean; stops: [string, number][]; legs: [number, number][][] };
/** Todos los puntos de una ruta, en orden: las paradas y los pueblos de en medio. */
export const puntosDe = (r: Ruta, places: [string, number][]) =>
  [...r.stops.map(([n, k]) => ({ n, k, parada: true })), ...places.map(([n, k]) => ({ n, k, parada: false }))].sort((a, b) => a.k - b.k);
/** Una ruta que ofrece otro de la familia. */
export type Oferta = { by: string; icon: string; id: string; rev: number; name: string; len: number; stops: [string, number][]; update: boolean };
type Cosa = { name: string; detail: string };
export type Amigo = {
  id: string; name: string; icon: string; photo: string | null; updated: string; route: string; routeName: string; km: number; len: number; stops: [string, number][]; routes: Record<string, number>; todaySteps: number;
  weekSteps: number | null; lastWeekSteps: number | null; weekKm: number | null; lastWeekKm: number | null; famKm: number; fromLanjaron: boolean;
  /** Sus días con ejercicio de las dos últimas semanas (AAAA-MM-DD). */
  activeDays: string[];
  /** Los grupos míos en que está y lo veo (sus id). */
  groups: string[];
  exercise: Cosa[]; routines: Cosa[]; food: Cosa[]; week: string | null; achievements: Cosa[]; health: Cosa[];
};
/** El último ánimo de alguien. `owed`: sin devolver; `show`: además es de hoy y no lo he cerrado, así que se ofrece devolverlo. */
export type Animado = { id: string; name: string; icon: string; photo: string | null; at: string; owed: boolean; show: boolean };
/** Lo que se comparte con un grupo, aparte de la ruta, los km y el nombre. */
export type QueComparto = { exercise: boolean; routines: boolean; food: boolean; stats: boolean; achievements: boolean; weight: boolean; pressure: boolean; waist: boolean };
/** Un grupo: un código, con su nombre y lo que se le comparte. `hide`: las personas que no quiero ver (sus id). */
export type Grupo = QueComparto & { id: string; name: string; code: string; hidden: boolean; hide: string[] };
export type Compartido = QueComparto & { enabled: boolean; code: string; name: string; icon: string; photo: string; photoOn: boolean; groups: Grupo[]; home: Casa };
/** Dónde vive alguien: el pueblo o la ciudad. */
export type Casa = { name: string; lat: number; lon: number; detail?: string };
/** Mi camino con alguien: cómo va, o por qué aún no hay (`status`). */
export type Camino = {
  id: string; status: "ok" | "trazando" | "sinMiCasa" | "mismoSitio" | "sinCasa" | "buscando" | "noEncontrado" | "duda" | "malo"; said: string; options: Casa[]; fixed: boolean;
  road: null | {
    from: string; to: string; km: number; straight: boolean; line: [number, number][]; stops: [string, number][]; met: string | null; back: string | null; legs: [number, number]; assumed: boolean;
    progress: { phase: "ida" | "vuelta" | "hecho"; mine: number; theirs: number; mine_of: number; theirs_of: number; left: number };
  };
};
export type Caminos = { home: Casa; list: Camino[] };
/** Cómo va un grupo, con toda su gente (también la oculta). */
export type EstadoGrupo = { id: string; name: string; hidden: boolean; connected: boolean; error: string; people: { id: string; name: string; icon: string; photo: string | null; shown: boolean }[] };
export type Totales = { times: number; seconds: number; days: number; km: number; sets: number };
/** Un paseo en la cinta: en curso, o terminado y guardado. */
export type EnCinta = { start: number; seconds: number; meters: number; /** De esos, los andados jugando. */ played: number; speed: number; incline: number; pulse: number; kcal: number };
export type Paseo = { id: number; ts: number; seconds: number; meters: number; incline: number; kcal: number };
/** Ajustes de la cinta y de los ejercicios. */
export type AjustesEj = { fullscreen: boolean; /** Hace bici: si no, no sale en el plan ni entre las actividades. */ bike: boolean; route: boolean; ground: boolean; played: boolean; /** Lo de la cinta avanza la ruta elegida («Ninguna» al prepararla: no). */ onRoute: boolean; /** La cámara de la cinta decide qué cuenta (si no, lo que marca la cinta). */ camera: boolean; caps: { speed: number; incline: number; route: number; run: number } };
export type Tramo = { name: string; speed: number; incline: number; seconds: number };
export type Objetivo = { km: boolean; amount: number; run?: boolean };
/** Una sesión que lleva la app. `left`, segundos para el siguiente tramo; `more…`, lo cambiado con los botones. */
export type Guiada = {
  title: string; goal: Objetivo; /** Como son de verdad: con lo cambiado con los botones de la cinta. */ parts: Tramo[]; state: "waiting" | "taking" | "going" | "paused" | "parked" | /** Hecha: un rato suave antes de parar. */ "cooling" | "ending" | "done"; part: number; left: number; progress: number; /** Parte hecha del tramo, de 0 a 1. */ within: number;
  seconds: number; meters: number; kcal: number; ground: boolean; moreSpeed: number; moreIncline: number; /** El ajuste de la mayor parte del tiempo: el que se aprende. */ usualSpeed: number; usualIncline: number; /** Segundos que quedan del rato suave. */ cool: number; complete: boolean;
};
export type Cinta = { on: boolean; connected: boolean; walk: EnCinta | null; done: Paseo[]; guide: Guiada | null; /** Lo que ve la cámara de la cinta; `null` sin cámara o si aún no lo sabe. */ walking: boolean | null;
  /** La cortada hoy antes de acabar, para seguirla donde se dejó. */
  left?: { title: string; goal: Objetivo; parts: Tramo[]; part: number; within: number; seconds: number; meters: number } | null };
/** Un rato del día: la fuerza (o su primera y segunda parte) o la cinta, con su hora en minutos. */
/** Cómo se hace el cardio del día. */
export type Como = "walk" | "run" | "bike";
export const COMO: Record<Como, { figura: string; haciendo: string }> = { walk: { figura: "cinta", haciendo: "andando" }, run: { figura: "correr", haciendo: "trotando y andando" }, bike: { figura: "bici", haciendo: "de bici" } };
export type Rato = { id: "fuerza" | "fuerza2" | "cinta"; name: string; how: Como | ""; at: number; minutes: number; walked: number; km: number | null; kmDone: number; /** Las formas de hacer el cardio que hoy le van. */ ways: Como[]; items: Item[]; names: string[]; left: Item[]; done: boolean; skip: boolean };
/** Se ha andado mucho más de lo que tocaba en dos días seguidos, que acaban hoy (`today`) o ayer. En minutos. */
export type Carga = { minutes: number; planned: number; today: boolean };
export type EstadoDia = "done" | "missed" | "ill" | "rest" | "open" | "joker" | "away";
export type Ayer = { day: string; what: ("fuerza" | "cinta")[]; effect: "joker" | "reserve" | "broken" | "none"; streak: number };
export type Agenda = { today: string; ill: boolean; /** De viaje: lo de hoy es opcional. */ away: boolean; slots: Rato[]; week: [string, EstadoDia][]; streak: number; best: number; joker: boolean; /** Comodines comprados sin gastar. */ reserve: number; ill_left: number; load: Carga | null; yesterday: Ayer | null };
export type Comido = { id: number; ts: number; meal: string; name: string; kcal: number | null; planned: boolean; protein: number | null; carbs: number | null; fat: number | null; fiber: number | null; detail?: string | null } & DeCasa;
/** El día empieza a las 5:00, como en el PC (walk.rs): la madrugada es todavía el día anterior. */
const INICIO_DIA = 5 * 3600000;
/** La fecha del día al que pertenece un momento (en ms): sus horas no valen, solo el día. */
export const logica = (ms = Date.now()) => new Date(ms - INICIO_DIA);
/** Hoy, «AAAA-MM-DD». `mas`: días después. */
export const hoyIso = (mas = 0) => isoDia(logica(Date.now() + mas * 86400000));
/** La hora del día: de madrugada, 24 en adelante. */
export const horaLogica = () => { const h = new Date().getHours(); return h < 5 ? h + 24 : h; };
/** Minutos del día: de madrugada, 1440 en adelante. */
export const ahoraMin = () => horaLogica() * 60 + new Date().getMinutes();
export type Silla = { seconds: number; longest: number; stands: number };
export type Progreso = {
  /** Los estiramientos, aparte; `null` si nunca se ha estirado. `before` y lo demás: veces, días y segundos. */
  stretch: { times: number; days: number; seconds: number; before: [number, number, number] | null; areas: [string, number][]; top: [string, number] | null } | null;
  totals: Totales; before: Totales | null; /** El primer día con algo apuntado. */ since: string | null; cardio: number; streak: number; best_streak: number;
  kinds: { kind: string; times: number; sets: number; amount: number; seconds: number; km: number }[];
  zones: { name: string; sets: number; ago: number | null }[];
  /** De los ejercicios: la mejor serie del primer día (`first`, el `since`) y la de cada uno de los últimos días. */
  records: { kind: string; value: number; date: string; first: number; since: string; steps: number[] }[];
  /** Minutos del periodo, por días, semanas o meses. */
  bars: { from: string; cardio: number; strength: number }[]; by: "day" | "week" | "month";
  calendar: [string, number][]; weekdays: number[]; moments: number[]; chair: Silla | null; chair_before: Silla | null;
};
export type Logro = { id: string; title: string; icon: string; date: string };
export type Meta = { id: string; group: string; title: string; icon: string; now: number; target: number; unit: string; date: string | null; /** Qué hay que hacer. */ desc: string; /** La hora en que se consiguió, si se sabe (segundos). */ at: number | null };
/** Si todas las palabras de `q` salen en alguno de los textos. */
export const coincide = (q: string, ...textos: string[]) => {
  const en = llano(textos.join(" "));
  return llano(q).split(/\s+/).filter(Boolean).every((p) => en.includes(p));
};
/** Lo que no está en el catálogo de ejercicios. */
export const OTROS: Record<string, string> = { walk: "Caminar", run: "Correr", bike: "Bicicleta" };
export type Camara = { id: string; name: string; place: string; view: string; addr: string; stage: "off" | "opening" | "on" | "lost"; battery: number | null; heat: number | null; /** `hand`: es tan vieja que hay que instalarla a mano. */ update: "no" | "yes" | "hand"; /** En el escritorio: si hay alguien en la silla. */ chair?: boolean | null };
export type Camaras = { cameras: Camara[]; found: { id: string; model: string; addr: string; battery: number }[]; searching: boolean };
export type Bascula =
  | { type: "searching" | "disconnected" | "connected" }
  | { type: "live" | "measured" | "stored"; weight: number }
  | { type: "error"; message: string };

/** En la ventana hay avisos y arranque con Windows; en la web, no. */
export const enVentana = isTauri();

const SOLO_VENTANA = ["open_measure", "fit_alert", "duck", "report_pdf", "report_ready", "pick_backup_dir", "export_data", "pick_backup", "import_data", "toggle_fullscreen", "exercise_fullscreen", "get_autostart", "set_autostart", "set_ai", "ai_models", "ai_test", "report_print"];

export async function invoke<T = unknown>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const r = await pide<T>(cmd, args);
  // Algo nuevo en el historial: puede haber un logro.
  if (["add_activity", "add_weight", "add_pressure", "add_waist", "answer_walk", "cheer"].includes(cmd)) dispatchEvent(new Event("apuntado"));
  return r;
}

async function pide<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  if (enVentana) return SOLO_VENTANA.includes(cmd) ? tauri<T>(cmd, args) : tauri<T>("api", { cmd, args });
  const r = await fetch(`/api/${cmd}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(args) }).catch(() => {
    throw "No hay conexión con el PC.";
  });
  // Authelia ha caducado: al recargar, pide entrar otra vez.
  if (r.status === 401 || r.redirected) location.reload();
  if (!r.ok) throw (await r.text()) || `Error ${r.status}`;
  return r.json();
}

/** Llama a un comando al abrir, cada `ms` y cuando se pida. */
export function usar<T>(cmd: string, args?: Record<string, unknown>, ms?: number) {
  const [data, set] = useState<T>();
  const [error, setError] = useState("");
  const key = JSON.stringify(args);
  const pedir = useCallback(
    () => invoke<T>(cmd, key ? JSON.parse(key) : undefined).then((d) => (set(d), setError("")), (e) => setError(String(e))),
    [cmd, key],
  );
  useEffect(() => {
    pedir();
    if (!ms) return;
    const t = setInterval(pedir, ms);
    return () => clearInterval(t);
  }, [pedir, ms]);
  return { data, error, pedir };
}

/** Primera letra en mayúscula y punto final. */
export const frase = (s: string) => `${s[0]?.toUpperCase() ?? ""}${s.slice(1)}${/[.!?]$/.test(s) ? "" : "."}`;
export const hace = (iso: string) => {
  const m = Math.floor((Date.now() - Date.parse(iso)) / 60000);
  return Number.isNaN(m) ? "" : m < 2 ? "Ahora mismo." : m < 60 ? `Hace ${m} minutos.` : m < 1440 ? `Hace ${Math.floor(m / 60)} h.` : `Hace ${Math.floor(m / 1440)} días.`;
};
/** Un punto por día con todo lo de ese día: sumado (10 km y luego 3 son 13) o su media. A mediodía, o ahora si aún no ha llegado. */
export function porDia<T extends { ts: number }>(l: T[], v: (deEseDia: T[]) => number) {
  const dias = new Map<string, T[]>();
  for (const x of l) {
    const d = isoDia(logica(x.ts * 1000));
    dias.set(d, [...(dias.get(d) ?? []), x]);
  }
  return [...dias].sort(([a], [b]) => a.localeCompare(b)).map(([d, xs]) => ({ ts: Math.min(new Date(`${d}T12:00`).getTime(), Date.now()) / 1000, v: v(xs) }));
}
/** Media en la que cada día cuenta igual, aunque tenga varios datos. */
export function mediaPorDias(p: { ts: number; v: number }[]) {
  const dias = new Map<string, number[]>();
  for (const x of p) {
    const d = new Date(x.ts * 1000).toDateString();
    dias.set(d, [...(dias.get(d) ?? []), x.v]);
  }
  const media = (v: number[]) => v.reduce((a, b) => a + b, 0) / v.length;
  return dias.size ? media([...dias.values()].map(media)) : null;
}
export const num = (n: number, d = 1) => n.toFixed(d).replace(".", ",");
export const rato = (s: number) => {
  const m = Math.round(s / 60);
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`;
};
/** «42:10», y con las horas solo cuando hay alguna: «1:02:10». */
export const hms = (s: number) => {
  const t = Math.floor(Math.max(0, s)), dos = (n: number) => String(n).padStart(2, "0");
  const h = Math.floor(t / 3600);
  return `${h ? `${h}:` : ""}${dos(Math.floor(t / 60) % 60)}:${dos(t % 60)}`;
};
/** «1 min 56 s» o «1 h 2 min 10 s»: lo que dura algo, donde «01:56» parecería una hora. Sin cortar entre el número y su unidad. */
export const enTiempo = (s: number) => {
  const t = Math.round(Math.max(0, s)), h = Math.floor(t / 3600), m = Math.floor(t / 60) % 60;
  return [[h, "h"], [m, "min"], [t % 60, "s"]].filter(([n]) => n).map(([n, u]) => `${n}\u00a0${u}`).join(" ") || "0\u00a0s";
};
/** «13:56», de un momento en segundos. */
export const horaDe = (ts: number) => new Date(ts * 1000).toLocaleTimeString("es", { hour: "2-digit", minute: "2-digit" });
export const reloj = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
export const hora = (m: number) => `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
/** «Lunes», de «2027-03-01». */
export const diaDe = (d: string) => {
  const n = new Date(`${d}T12:00`).toLocaleDateString("es", { weekday: "long" });
  return n[0].toUpperCase() + n.slice(1);
};
/** «3 mar», o «3 mar 2026» si no es de este año. `d`, como AAAA-MM-DD. */
export const diaCorto = (d: string) => {
  const x = new Date(`${d}T12:00`);
  return x.toLocaleDateString("es", { day: "numeric", month: "short", year: x.getFullYear() === new Date().getFullYear() ? undefined : "numeric" });
};
export const fechaCorta = (ts: number) => new Date(ts * 1000).toLocaleDateString("es", { day: "numeric", month: "long" });
export const fechaHora = (ts: number) =>
  new Date(ts * 1000).toLocaleString("es", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

/** Hora a la que se da por pasada cada comida. */
const PASA: Record<string, number> = { desayuno: 12, comida: 17, merienda: 20, cena: 24 };
/** La hora a la que se suele hacer cada comida, para apuntarla más tarde. */
const SUELE: Record<string, number> = { desayuno: 9, comida: 14, merienda: 18, cena: 21 };
/** Cuántos minutos hace de la hora de esa comida, hoy; 0 si aún no ha llegado. */
export const haceDe = (meal: string) => Math.max(0, ahoraMin() - (SUELE[meal] ?? 24) * 60);
/** Si una comida del menú ya ha pasado: un día anterior, o hoy pasada su hora. */
export const comidaPasada = (day: string, meal: string, today: string) => day < today || (day === today && horaLogica() >= (PASA[meal] ?? 24));
export type EnCesta = { day: string; meal: string; name: string };
export type Envase = [number, string, string];
export type EnCasa = { key: string; name: string; amount: string; grams: number | null; pack: Envase | null; bought: string | null; expires: string | null; left: number | null; in_grams: boolean };
/** Algo que caduca pronto; `by`: la comida puesta que ya lo gasta. */
export type Pronto = { item: string; name: string; left: number; by: [string, string] | null };
/** Un plato del recetario que se puede poner; `uses`, lo que gasta de lo que caduca (ids). */
export type Lesiones = {
  now: { part: string; name: string; /** 1, molesta; 2, duele mucho. */ pain: number; since: string; /** Toca preguntar cómo va. */ ask: boolean; /** Conviene consultarlo. */ doctor: boolean }[];
  /** Curadas hace poco. */ back: string[]; /** Cómo lleva la app la cinta: como siempre, con cuestas suaves o en llano. */ belt: "none" | "mild" | "flat"; /** Las formas de hacer el cardio que le van. */ ways: Como[]; parts: [string, string][];
};
export type Opcion = { id: string; name: string; meal: string; minutes: number; kcal: number; protein: number; fiber: number; missing: string[]; uses: string[] };
/** Una receta de Comida → Recetas: del recetario o suya (`mine`), con lo que lleva, cómo se hace y dónde está puesta (`next`: día y comida). */
export type Receta = Opcion & { carbs: number; fat: number; mine: boolean; disliked: boolean; tags: string[]; foods: string[]; needs: string[]; steps: string[]; next: [string, string] | null };
/** Una receta suya, para una ración, tal como se guarda: gramos de lo de la tabla (`con`) y lo que no está en ella (`extra`). */
export type MiReceta = { name: string; meal: string; minutes: number; con: Record<string, number>; extra: Extra[]; steps: string[] };
/** Lo que escribe la IA a partir de lo que se cuenta de un plato. */
export type Borrador = { state: "working"; step: string } | { state: "done"; recipe: { name: string; meal: string; minutes: number; items: Bocado[]; steps: string[] } } | { state: "error"; error: string };
/** Raciones que sobraron de una comida (`key`: «día|comida») y no tienen sitio. */
/** Raciones que han sobrado de una comida (`key`, «día|comida»), con lo que lleva una. */
export type Sobra = Nutri & { key: string; name: string; items: [string, number][]; extra: Extra[]; portions: number; left: number };
export type Aprovecha = { leftovers: Sobra[]; soon: Pronto[]; ideas: Opcion[] };
export type Alimento = { id: string; name: string; aisle: string; kcal: number; protein: number; carbs: number; fat: number; fiber: number; pack: Envase | null };
/** Una pieza de algo que se come por piezas: «huevo», «huevos» y lo que pesa una. */
export type Pieza = { one: string; many: string; grams: number };
/** `cuantas`: si se cuenta por piezas, lo escrito («2», «1,5»); sin esto, va en gramos. */
export type Bocado = { name: string; food: string | null; grams: number; kcal100: number; protein100: number; carbs100: number; fat100: number; fiber100: number; unit?: Pieza | null; cuantas?: string; reward?: string | null };
export type Calculo = { state: "working"; step: string } | { state: "done"; items: Bocado[]; title?: string } | { state: "error"; error: string };
export type NoGusta = { recipes: [string, string][]; ingredients: [string, string][] };
/** AAAA-MM-DD de una fecha local. */
export const isoDia = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
/** «la cena de hoy», «la comida de mañana», «la comida del jueves». */
export function cualComida(day: string, meal: string, today: string) {
  const dia = (n: number) => isoDia(new Date(new Date(`${today}T12:00`).getTime() + n * 86400000));
  const cuando = day === today ? "de hoy" : day === dia(1) ? "de mañana" : day === dia(-1) ? "de ayer" : `del ${diaDe(day).toLowerCase()}`;
  return `${meal === "desayuno" ? "el" : "la"} ${meal} ${cuando}`;
}
/** «caduca hoy», «caduca mañana», «caducó hace 2 días»… */
export const caduca = (left: number) => left < -1 ? `caducó hace ${-left} días` : left === -1 ? "caducó ayer" : left === 0 ? "caduca hoy" : left === 1 ? "caduca mañana" : `caduca en ${left} días`;
/** «Lo tienes todo en casa» o «Falta: huevos y espinacas». */
export const falta = (m: string[]) => {
  const l = m.map((x) => x.toLowerCase());
  return l.length === 0 ? "Lo tienes todo en casa" : `Falta: ${l.length > 1 ? `${l.slice(0, -1).join(", ")} y ${l.at(-1)}` : l[0]}`;
};

/** Un premio de la tienda (core/src/premios.json). Su dibujo, en /premios/<id>.svg. */
export type Premio = { id: string; name: string; portion: string; kcal: number; protein: number; carbs: number; fat: number; fiber: number; group: string; words: string[]; rare: boolean; season: string | null; boost: string[] };
export type OfertaPremio = { item: Premio; price: number; was: number | null; stock: number; left: number };
export type Tienda = { week: string; next: string; always: OfertaPremio[]; window: OfertaPremio[]; seasons: string[]; hidden: Premio[]; jokers: { held: number; max: number; price: number } };
export type Vale = { id: number; item: Premio; price: number; day: string; reserved: string | null };
export type Monedero = { points: number; moves: { day: string; what: string; points: number }[]; held: Vale[]; max_held: number };

const llano = (t: string) => t.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "");
/** El premio de algo escrito («pizza 4 quesos» → la pizza), igual que `rewards::find`: la palabra más larga que encaje entera. */
export function premioDe(texto: string, catalogo: { item: Premio }[]): Premio | undefined {
  const t = ` ${llano(texto).replace(/[^a-z0-9ñ]+/g, " ")} `;
  let mejor: [number, Premio] | undefined;
  for (const { item } of catalogo)
    for (const w of [...item.words, item.name].map(llano))
      if (t.includes(` ${w} `) && (!mejor || w.length > mejor[0])) mejor = [w.length, item];
  return mejor?.[1];
}
