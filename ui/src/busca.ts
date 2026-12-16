import type { Ejercicio } from "./api";
import { EX } from "./figura/movimientos";
import type { Musculo } from "./figura/musculos";

/** Cómo se suele llamar a cada músculo: se encuentra por cualquiera de estos nombres. */
const MUSCULOS: Record<Musculo, string> = {
  quad: "cuadriceps muslo muslos", fem: "isquios isquiotibiales femoral", gem: "gemelos pantorrilla pantorrillas", glut: "gluteos gluteo culo",
  abd: "abdominales abdomen tripa barriga core", obl: "oblicuos cintura core", pec: "pecho pectoral pectorales", tri: "triceps brazos",
  del: "hombros hombro deltoides", esp: "espalda dorsales", lum: "lumbares lumbar espalda baja",
};
/** Otros nombres por los que se conocen. */
const OTROS: Record<string, string> = {
  sentadilla: "squat squats", sentarse: "silla levantadas", talones: "puntillas", escalon: "step cajon subir", marcha: "marcha en el sitio skipping", zancada: "lunge lunges estocada",
  pared: "wall sit aguantar", paso_atras: "lunge estocada zancada atras", flexion_mesa: "push up fondos mesa", flexion_pared: "push up", boxeo: "golpes punos jab", flexion_rodillas: "push up",
  flexion: "push up lagartijas", fondos: "dips", abdominal: "crunch encogimientos", plancha: "plank", plancha_rodillas: "plank", plancha_alta: "plank", bicho: "dead bug bicho muerto",
  bici_suelo: "pedalear crunch", piernas: "subir piernas", escalador: "mountain climber", puente: "hip thrust bridge cadera", puente_una: "hip thrust bridge cadera",
  patada: "donkey kick cuadrupedia cuatro patas", cuadrupedia: "bird dog cuatro patas", superman: "boca abajo", pierna_atras: "extension de cadera",
};

/** Sin acentos ni mayúsculas. */
const llano = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

const texto = (e: Ejercicio) => llano([
  e.name, e.area, e.cardio ? "cardio" : "fuerza", e.floor ? "suelo tumbado esterilla" : "de pie sin tumbarse", ["facil", "intermedio", "dificil"][e.level - 1],
  e.gear ?? "sin material", OTROS[e.id] ?? "", ...(EX[e.id]?.on ?? []).map((m) => MUSCULOS[m]), ...e.tips,
].join(" "));

/** Los que tienen todas las palabras; primero, los que las llevan en el nombre. */
export function busca(lista: Ejercicio[], que: string): Ejercicio[] {
  const palabras = llano(que).split(/\s+/).filter(Boolean);
  if (!palabras.length) return lista;
  // Al principio de una palabra: «pie» no encuentra «limpie».
  const tiene = (donde: string) => palabras.every((p) => ` ${donde.replace(/[^\p{L}\p{N}]+/gu, " ")}`.includes(` ${p}`));
  const si = lista.filter((e) => tiene(texto(e)));
  const nombre = new Set(si.filter((e) => tiene(llano(e.name))));
  return [...si.filter((e) => nombre.has(e)), ...si.filter((e) => !nombre.has(e))];
}
