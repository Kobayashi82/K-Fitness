import { C } from "./figura-dibujo";

/** Los temas. Aquí, el color de la barra del móvil y los del muñeco; lo demás está en temas.css. El primero es el de por defecto. */
export const TEMAS = [
  {
    id: "piscina", nombre: "Piscina", fondo: "#0e1f3d",
    figura: { paint: "#eaf4ff", far: "#7f9cc4", deep: "#2c4a7c", f: "#ff7d6b", fFar: "#b0626b", c: "#5fe0d0", cFar: "#4a9aa5", p: "#9cc4ff", sombra: "#0e1f3daa", zap: "#2f8fd6", zapFar: "#4f6f9f" },
  },
  {
    id: "claro", nombre: "Claro", fondo: "#edf3f1",
    figura: { paint: "#1f5a5e", far: "#8db3b0", deep: "#0f3134", f: "#ff7a45", fFar: "#d99a7c", c: "#f2b81f", cFar: "#cdb15f", p: "#58aee0", sombra: "#edf3f1aa", zap: "#f5f1e4", zapFar: "#c3d6d3" },
  },
  { id: "pabellon", nombre: "Pabellón", fondo: "#17494d", figura: { ...C } },
];

/** El elegido en este dispositivo. */
export const tema = () => document.documentElement.dataset.tema;

export function ponTema(id: string | null) {
  const t = TEMAS.find((x) => x.id === id) ?? TEMAS[0];
  document.documentElement.dataset.tema = t.id;
  document.querySelector("meta[name=theme-color]")?.setAttribute("content", t.fondo);
  Object.assign(C, t.figura);
}

export function eligeTema(id: string) {
  ponTema(id);
  try {
    localStorage.setItem("tema", id);
  } catch { /* vale para esta vez */ }
}

export function temaGuardado() {
  try {
    return localStorage.getItem("tema");
  } catch {
    return null;
  }
}
