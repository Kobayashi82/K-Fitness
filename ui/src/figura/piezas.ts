import { PIERNA, tobillo } from "./andares";
import { MEDIDAS as L, type Postura } from "./esqueleto";
import { RAD } from "./mates";

// ---------- Piezas con las que se montan ----------
/** La esterilla levanta un poco todo lo que va en el suelo. */
export const M = 0.012;
export const ESTERILLA: [string][] = [["esterilla"]];
/** De la cadera a lo alto de la espalda, que es lo que no se despega del suelo. */
export const TRONCO = 0.54;
export const LOMO = 0.092;

/** De pie, relajado. */
export const PIE: Postura = { x: 0, y: 0.954, z: 0, inc: 1, esp: 3, cab: 2, px: -0.02, py: 0, pz: 0.1, pg: 8, rod: 3, br: 3, ba: 7, bt: 14, co: 15, pr: 24, mun: 2, puno: 0.3, esf: 0.15 };
/** Tumbado boca arriba, con la cabeza hacia la izquierda. */
export const BOCA_ARRIBA: Postura = { x: 0, y: LOMO + M, inc: -90, esp: 4, cab: -88, py: M, pz: 0.12, pg: 4, rod: 2, br: -6, ba: 16, co: 8, pr: 80, puno: 0.12, esf: 0.2 };
/** La mano en la cadera: la muñeca por fuera, los dedos hacia delante. Ajustada a la malla con test/choques.ts. */
export const CADERA = { dedos: [0.85, -0.02, -0.52], palma: [-0.29, -0.01, -0.96] } as const;
export const EN_CADERA: Postura = { mx: -0.036, my: 1.077, mz: 0.243, cod: 78 };
/** La mano entera en el suelo, con el pulgar también: la muñeca baja. */
export const EN_SUELO = { dedos: [1, -0.05, -0.12], palma: [0.03, -1, 0] };
export const APOYADA: Postura = { my: 0.037 + M, puno: 0, pul: 22 };
export const EN_PARED = { dedos: [0.04, 1, -0.12], palma: [1, 0, 0] };
export const EN_CABEZA = { dedos: [-0.72, 0.1, -0.68], palma: [0.62, -0.1, -0.78] };

/** El cuerpo recto y apoyado en las puntas de los pies, a `g` grados del suelo. */
export const tabla = (g: number, pie: number, alto = M): Postura => {
  const pro = Math.max(-72, g - 90);
  const t = tobillo(pro);
  const [c, s] = [Math.cos(g * RAD), Math.sin(g * RAD)];
  return { px: pie, py: alto, pro, x: pie + t[0] + PIERNA * 0.993 * c, y: alto + t[1] + PIERNA * 0.993 * s, inc: 90 - g };
};
/** Lo mismo, apoyado en las rodillas. */
export const RODILLA = 0.08;
export const tablaRodillas = (g: number, rodilla: number): Postura => ({
  x: rodilla + L.muslo * Math.cos(g * RAD), y: RODILLA + M + L.muslo * Math.sin(g * RAD), inc: 90 - g, mu: g - 90, fl: 22 + g, tob: 34, dob: 0, ab: 0,
});
/** Boca arriba con la cadera a `g` grados, sin mover los hombros del suelo. */
export const puente = (g: number): Postura => ({ x: -TRONCO + TRONCO * Math.cos(g * RAD), y: LOMO + M + TRONCO * Math.sin(g * RAD), inc: -90 - g });
