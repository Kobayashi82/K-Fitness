import type { ReactNode } from "react";
import { enVentana, invoke } from "./api";

export type Vista = "hoy" | "dia" | "cinta" | "entrenar" | "ejercicios" | "ruta" | "gente" | "progreso" | "logros" | "historial" | "comer" | "manana" | "semana" | "compra" | "medirme" | "pesarme" | "tomarme" | "medircintura" | "peso" | "tension" | "cintura" | "informe" | "coach" | "ajustes";
type Seccion = { nombre: string; icono: ReactNode; /** La primera es la que se abre. */ vistas: [Vista, string][] };

const SECCIONES: Seccion[] = [
  { nombre: "Hoy", icono: <><rect x="3.5" y="5" width="17" height="15.5" rx="3" /><path d="M3.5 10h17M8 3v4M16 3v4" /><rect x="13" y="13.5" width="4" height="3.5" rx="0.8" fill="currentColor" stroke="none" /></>, vistas: [["hoy", "Hoy"]] },
  { nombre: "Ejercicio", icono: <path d="M7 12h10M6 6.5v11M3 9v6M18 6.5v11M21 9v6" />, vistas: [["entrenar", "Mi plan"], ["ejercicios", "Ejercicios"], ["progreso", "Progreso"], ["historial", "Historial"]] },
  { nombre: "Ruta", icono: <><path d="M12 21s-6.500-6-6.500-11a6.500 6.500 0 0 1 13 0c0 5-6.500 11-6.500 11z" /><circle cx="12" cy="10" r="2.300" /></>, vistas: [["ruta", "Mapa"], ["gente", "Tu gente"]] },
  { nombre: "Comida", icono: <path d="M3 11.5h18a9 9 0 0 1-5.5 8.300h-7A9 9 0 0 1 3 11.5zM8 8c0-1.5 1.200-1.5 1.200-3M12 8c0-1.5 1.200-1.5 1.200-3M16 8c0-1.5 1.200-1.5 1.200-3" />, vistas: [["comer", "Hoy"], ["manana", "Mañana"], ["semana", "Semana"], ["compra", "Cesta"]] },
  { nombre: "Salud", icono: <path d="M12 20S3.5 15 3.5 9.200A4.600 4.600 0 0 1 12 6.800a4.600 4.600 0 0 1 8.5 2.400C20.5 15 12 20 12 20zM6.5 12H10l1.5-2.5L13.5 14l1-2h3" />, vistas: [["medirme", "Resumen"], ["peso", "Peso"], ["tension", "Tensión"], ["cintura", "Cintura"], ["informe", "Informe"]] },
];
/** Páginas sin pestaña propia: el resumen de la mañana sale solo, y los logros son parte del progreso (y tienen su icono, junto al de los ajustes). Los ajustes van en su icono. */
const DENTRO: Partial<Record<Vista, Vista>> = { dia: "hoy", cinta: "entrenar", logros: "progreso", pesarme: "medirme", tomarme: "medirme", medircintura: "medirme" };
const pestana = (v: Vista) => DENTRO[v] ?? v;
const seccionDe = (v: Vista) => SECCIONES.find((s) => s.vistas.some(([x]) => x === pestana(v)));

export const esVista = (v: string): v is Vista => v in DENTRO || v === "ajustes" || v === "coach" || SECCIONES.some((s) => s.vistas.some(([x]) => x === v));

const TROFEO = <svg viewBox="0 0 24 24" aria-hidden><path d="M8 4h8v5.5a4 4 0 0 1-8 0V4zM8 6.5H5v.8a3.2 3.2 0 0 0 3.2 3.2M16 6.5h3v.8a3.2 3.2 0 0 1-3.2 3.2M12 13.5V17M8.5 20h7M10 17h4" /></svg>;

/** En el PC, solo iconos, con su nombre al pasar el ratón. En el móvil, las secciones van abajo con su nombre; los logros, en Ejercicio → Progreso. */
export function Cabecera({ vista, ver }: { vista: Vista; ver: (v: Vista) => void }) {
  // Los logros tienen su propio icono: no se marca además Ejercicio.
  const aqui = vista === "logros" ? undefined : seccionDe(vista);
  return (
    <header>
      <button className="logo" onClick={() => ver("hoy")} aria-label="K-Fitness, ir a Hoy"><strong>K-Fitness</strong></button>
      <nav aria-label="Secciones">
        {SECCIONES.map((s) => (
          <button key={s.nombre} title={s.nombre} className={s === aqui ? "on" : ""} aria-current={s === aqui ? "page" : undefined} onClick={() => ver(s.vistas[0][0])}>
            <svg viewBox="0 0 24 24" aria-hidden>{s.icono}</svg><span>{s.nombre}</span>
          </button>
        ))}
        <button className={`de-pc ${vista === "logros" ? "on" : ""}`} aria-label="Logros" title="Logros" aria-current={vista === "logros" ? "page" : undefined} onClick={() => ver("logros")}>{TROFEO}</button>
      </nav>
      <button className={`engrane coach ${vista === "coach" ? "on" : ""}`} aria-label="Coach" title="Coach: pregúntale" aria-current={vista === "coach" ? "page" : undefined} onClick={() => ver("coach")}>
        <svg viewBox="0 0 24 24" aria-hidden><path d="M4.5 5.5h15v10h-8l-4.5 4v-4h-2.5z" /><path d="M8.5 10.5h.01M12 10.5h.01M15.5 10.5h.01" strokeWidth="2.6" /></svg>
      </button>
      <button className={`engrane ${vista === "ajustes" ? "on" : ""}`} aria-label="Ajustes" title="Ajustes" onClick={() => ver("ajustes")}>
        <svg viewBox="0 0 24 24" aria-hidden><path d="M4 7h9M17 7h3M4 17h3M11 17h9" /><circle cx="15" cy="7" r="2.3" /><circle cx="9" cy="17" r="2.3" /></svg>
      </button>
      {enVentana && (
        <button className="engrane completa" aria-label="Pantalla completa" title="Pantalla completa (F11)" onClick={() => invoke("toggle_fullscreen")}>
          <svg viewBox="0 0 24 24" aria-hidden><path d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5" /></svg>
        </button>
      )}
    </header>
  );
}

/** Las partes de la sección en la que estoy, si tiene más de una. */
export function Pestanas({ vista, ver }: { vista: Vista; ver: (v: Vista) => void }) {
  const s = seccionDe(vista);
  if (!s || s.vistas.length < 2) return null;
  return (
    <div className="pestanas" role="tablist" aria-label={s.nombre}>
      {s.vistas.map(([v, t]) => <button key={v} role="tab" aria-selected={v === pestana(vista)} onClick={() => ver(v)}>{t}</button>)}
    </div>
  );
}
