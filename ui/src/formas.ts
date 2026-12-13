import { useSyncExternalStore } from "react";

// Provisional: varias disposiciones para compararlas en la propia web. Al elegir una, se queda esa y esto se quita.
export const FORMAS = [["actual", "Actual"], ["escena", "Escena"], ["jornada", "Jornada"], ["marcador", "Marcador"]] as const;
const lee = () => {
  try {
    return localStorage.getItem("forma");
  } catch {
    return null;
  }
};
let n = Math.max(0, FORMAS.findIndex(([id]) => id === lee()));
const avisa = new Set<() => void>();
const pon = () => void (document.documentElement.dataset.forma = FORMAS[n][0]);
pon();

export function otraForma() {
  n = (n + 1) % FORMAS.length;
  pon();
  try {
    localStorage.setItem("forma", FORMAS[n][0]);
  } catch { /* vale para esta vez */ }
  avisa.forEach((f) => f());
}
export const useForma = () => useSyncExternalStore((f) => (avisa.add(f), () => void avisa.delete(f)), () => FORMAS[n]);
