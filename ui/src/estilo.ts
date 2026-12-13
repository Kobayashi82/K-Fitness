import { C } from "./figura-dibujo";

// Provisional: varios estilos para compararlos en la propia web. Al elegir uno, se queda ese y esto se quita.
const PABELLON = { ...C };
const ESTILOS = [
  { id: "pabellon", nombre: "Pabellón", fondo: "#17494d", figura: PABELLON },
  { id: "fino", nombre: "Pabellón fino", fondo: "#17494d", figura: PABELLON },
  {
    id: "claro", nombre: "Claro", fondo: "#edf3f1",
    figura: { paint: "#1f5a5e", far: "#8db3b0", deep: "#0f3134", f: "#ff7a45", fFar: "#d99a7c", c: "#f2b81f", cFar: "#cdb15f", p: "#58aee0", sombra: "#edf3f1aa", zap: "#f5f1e4", zapFar: "#c3d6d3" },
  },
  {
    id: "piscina", nombre: "Piscina", fondo: "#0e1f3d",
    figura: { paint: "#eaf4ff", far: "#7f9cc4", deep: "#2c4a7c", f: "#ff7d6b", fFar: "#b0626b", c: "#5fe0d0", cFar: "#4a9aa5", p: "#9cc4ff", sombra: "#0e1f3daa", zap: "#2f8fd6", zapFar: "#4f6f9f" },
  },
];

const guardado = () => {
  try {
    return localStorage.getItem("estilo");
  } catch {
    return null;
  }
};
let n = Math.max(0, ESTILOS.findIndex((e) => e.id === guardado()));

export const estilo = () => ESTILOS[n].nombre;

export function ponEstilo(sigue = false) {
  if (sigue) n = (n + 1) % ESTILOS.length;
  const e = ESTILOS[n];
  document.documentElement.dataset.estilo = e.id;
  document.querySelector("meta[name=theme-color]")?.setAttribute("content", e.fondo);
  Object.assign(C, e.figura);
  try {
    localStorage.setItem("estilo", e.id);
  } catch { /* sin guardar también vale */ }
}
