import { C } from "./figura/colores";

/** Los temas. Aquí, el color de la barra del móvil y los del muñeco; lo demás está en temas.css. El primero es el de por defecto. */
export const TEMAS = [
  {
    id: "piscina", nombre: "Piscina", fondo: "#0e1f3d",
    figura: { piel: "#efd3bf", pelo: "#1a2c52", camiseta: "#eaf4ff", pantalon: "#27468a", zapatilla: "#eaf4ff", suela: "#ff7d6b", f: "#ff4f3d", c: "#10c4b0", objeto: "#2a4273", oscuro: "#15264a", claro: "#8fabd4", tela: "#3b6cb8", acento: "#5fe0d0", p: "#9cc4ff", sombra: "#040b1c" },
  },
  {
    id: "claro", nombre: "Claro", fondo: "#edf3f1",
    figura: { piel: "#e9c6a8", pelo: "#33292a", camiseta: "#2b8a8f", pantalon: "#173f44", zapatilla: "#fdfdfb", suela: "#ff7a45", f: "#ff4a17", c: "#ff9500", objeto: "#4d6f73", oscuro: "#27444a", claro: "#c2d6d3", tela: "#86bdb9", acento: "#f2b81f", p: "#58aee0", sombra: "#173f44" },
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
