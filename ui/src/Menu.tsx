import type { ReactNode } from "react";

export type Vista = "hoy" | "dia" | "cinta" | "estirar" | "entrenar" | "hechohoy" | "ejercicios" | "ruta" | "gente" | "progreso" | "logros" | "tienda" | "historial" | "comer" | "manana" | "semana" | "recetas" | "compra" | "encasa" | "medirme" | "pesarme" | "tomarme" | "medirse" | "medircintura" | "peso" | "tension" | "cintura" | "informe" | "coach" | "ajustes";
type Seccion = { nombre: string; icono: ReactNode; /** La primera es la que se abre. */ vistas: [Vista, string][] };

/** Progreso: tres barras que crecen y una flecha que sube. */
const SUBE = <><path d="M5 20v-4.5M10 20v-7.5M15 20v-10.5M3.5 20.5h17" /><path d="M4.5 10.5l5-4.5 3 2.5 6.5-5.5M15.5 3h3.5v3.5" /></>;

const SECCIONES: Seccion[] = [
  { nombre: "Hoy", icono: <><rect x="3.5" y="5" width="17" height="15.5" rx="3" /><path d="M3.5 10h17M8 3v4M16 3v4" /><rect x="13" y="13.5" width="4" height="3.5" rx="0.8" fill="currentColor" stroke="none" /></>, vistas: [["hoy", "Hoy"]] },
  { nombre: "Ejercicio", icono: <path d="M7 12h10M6 6.5v11M3 9v6M18 6.5v11M21 9v6" />, vistas: [["entrenar", "Mi plan"], ["hechohoy", "Hoy"], ["ejercicios", "Ejercicios"], ["historial", "Historial"]] },
  { nombre: "Comida", icono: <path d="M3 11.5h18a9 9 0 0 1-5.5 8.300h-7A9 9 0 0 1 3 11.5zM8 8c0-1.5 1.200-1.5 1.200-3M12 8c0-1.5 1.200-1.5 1.200-3M16 8c0-1.5 1.200-1.5 1.200-3" />, vistas: [["comer", "Hoy"], ["manana", "Mañana"], ["semana", "Semana"], ["recetas", "Recetas"], ["compra", "Cesta"], ["encasa", "En casa"]] },
  { nombre: "Salud", icono: <path d="M12 20S3.5 15 3.5 9.200A4.600 4.600 0 0 1 12 6.800a4.600 4.600 0 0 1 8.5 2.400C20.5 15 12 20 12 20zM6.5 12H10l1.5-2.5L13.5 14l1-2h3" />, vistas: [["medirme", "Resumen"], ["peso", "Peso"], ["tension", "Tensión"], ["cintura", "Cintura"], ["informe", "Informe"]] },
  { nombre: "Ruta", icono: <><path d="M12 21s-6.500-6-6.500-11a6.500 6.500 0 0 1 13 0c0 5-6.500 11-6.500 11z" /><circle cx="12" cy="10" r="2.300" /></>, vistas: [["ruta", "Mapa"]] },
  { nombre: "Progreso", icono: SUBE, vistas: [["progreso", "Estadísticas"], ["logros", "Logros"], ["gente", "Juntos"], ["tienda", "Tienda"]] },
];
/** Páginas sin pestaña propia: el resumen de la mañana sale solo. Los ajustes van en su icono. */
const DENTRO: Partial<Record<Vista, Vista>> = { dia: "hoy", cinta: "entrenar", estirar: "entrenar", pesarme: "medirme", tomarme: "medirme", medircintura: "medirme", medirse: "medirme" };
const pestana = (v: Vista) => DENTRO[v] ?? v;
const seccionDe = (v: Vista) => SECCIONES.find((s) => s.vistas.some(([x]) => x === pestana(v)));

export const esVista = (v: string): v is Vista => v in DENTRO || v === "ajustes" || v === "coach" || SECCIONES.some((s) => s.vistas.some(([x]) => x === v));


/** En el PC, solo iconos, con su nombre al pasar el ratón. En el móvil, las secciones van abajo con su nombre. */
export function Cabecera({ vista, ver, monedas }: { vista: Vista; ver: (v: Vista) => void; monedas?: ReactNode }) {
  const aqui = seccionDe(vista);
  return (
    <header>
      <button className="logo" onClick={() => ver("hoy")} aria-label="K-Fitness, ir a Hoy"><strong aria-hidden="true"><LetraK /><span className="guion">-</span><LetraF />itness</strong></button>
      {monedas}
      <nav aria-label="Secciones">
        {SECCIONES.map((s) => (
          <button key={s.nombre} title={s.nombre} className={s === aqui ? "on" : ""} aria-current={s === aqui ? "page" : undefined} onClick={() => ver(s.vistas[0][0])}>
            <svg viewBox="0 0 24 24" aria-hidden>{s.icono}</svg><span>{s.nombre}</span>
          </button>
        ))}
      </nav>
      <button className={`engrane coach ${vista === "coach" ? "on" : ""}`} aria-label="Coach" title="Coach: pregúntale" aria-current={vista === "coach" ? "page" : undefined} onClick={() => ver("coach")}>
        <svg viewBox="0 0 24 24" aria-hidden><path d="M12 3.5v3.5" /><circle cx="12" cy="3" r=".6" strokeWidth="2.2" /><rect x="4.5" y="7" width="15" height="12.5" rx="4" /><path d="M2.5 11.5v4M21.5 11.5v4" /><path d="M9.2 12h.01M14.8 12h.01" strokeWidth="2.8" /><path d="M10 16h4" /></svg>
      </button>
      <button className={`engrane ${vista === "ajustes" ? "on" : ""}`} aria-label="Ajustes" title="Ajustes" onClick={() => ver("ajustes")}>
        <svg viewBox="0 0 24 24" aria-hidden><path d="M4 7h9M17 7h3M4 17h3M11 17h9" /><circle cx="15" cy="7" r="2.3" /><circle cx="9" cy="17" r="2.3" /></svg>
      </button>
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

/** La K y la F del icono (scripts/icono.py), con los mismos trazos, para escribir el nombre. */
const LetraK = () => (
  <svg className="letra-logo k" viewBox="143 238 349 548"><path d="M205 300v424M235 535l185-235M275 500l155 224" /></svg>
);
const LetraF = () => (
  <svg className="letra-logo f" viewBox="563 238 324 548"><path d="M625 724V300h200M625 515h160" /></svg>
);
