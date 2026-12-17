import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react";

/** Los desplegables del navegador no siguen el tema (en Windows salen grises, con su letra): estos sí. */

export type Opcion = { valor: string; texto: string; desactivada?: boolean };

/** Cierra la lista al pulsar fuera. */
function useFuera(abierto: boolean, cerrar: () => void) {
  const caja = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!abierto) return;
    const mira = (e: PointerEvent) => !caja.current?.contains(e.target as Node) && cerrar();
    document.addEventListener("pointerdown", mira);
    return () => document.removeEventListener("pointerdown", mira);
  }, [abierto]);
  return caja;
}

/** Mantiene a la vista la opción marcada al moverse con las flechas. */
function useVista(lista: React.RefObject<HTMLUListElement | null>, i: number) {
  useEffect(() => void lista.current?.querySelector(`[data-i="${i}"]`)?.scrollIntoView({ block: "nearest" }), [i]);
}

/** En lugar de `<select>`. */
export function Elegir({ valor, opciones, cambia, etiqueta, placeholder = "Elige", className = "" }: { valor: string; opciones: Opcion[]; cambia: (v: string) => void; etiqueta?: string; placeholder?: string; className?: string }) {
  const [abierto, setAbierto] = useState(false);
  const [i, setI] = useState(0);
  const id = useId();
  const lista = useRef<HTMLUListElement>(null);
  const boton = useRef<HTMLButtonElement>(null);
  const caja = useFuera(abierto, () => setAbierto(false));
  useVista(lista, i);
  const elegida = opciones.find((o) => o.valor === valor);
  const abrir = () => (setI(Math.max(0, opciones.findIndex((o) => o.valor === valor))), setAbierto(true));
  const pon = (k: number) => {
    const o = opciones[k];
    if (!o || o.desactivada) return;
    cambia(o.valor);
    setAbierto(false);
    boton.current?.focus();
  };
  const mueve = (d: number) => {
    let k = i;
    do k = Math.min(opciones.length - 1, Math.max(0, k + d)); while (opciones[k]?.desactivada && k > 0 && k < opciones.length - 1);
    setI(k);
  };
  const tecla = (e: KeyboardEvent) => {
    if (!abierto) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) (e.preventDefault(), abrir());
      return;
    }
    if (e.key === "ArrowDown") (e.preventDefault(), mueve(1));
    else if (e.key === "ArrowUp") (e.preventDefault(), mueve(-1));
    else if (e.key === "Home") (e.preventDefault(), setI(0));
    else if (e.key === "End") (e.preventDefault(), setI(opciones.length - 1));
    else if (e.key === "Enter" || e.key === " ") (e.preventDefault(), pon(i));
    else if (e.key === "Escape" || e.key === "Tab") setAbierto(false);
    else if (e.key.length === 1) {
      // La primera que empiece por esa letra.
      const k = opciones.findIndex((o, n) => n > i && o.texto.toLowerCase().startsWith(e.key.toLowerCase()));
      const j = k >= 0 ? k : opciones.findIndex((o) => o.texto.toLowerCase().startsWith(e.key.toLowerCase()));
      if (j >= 0) setI(j);
    }
  };
  return (
    <span className={`combo ${className}`} ref={caja}>
      <button type="button" ref={boton} className={`combo-boton ${elegida ? "" : "vacio"}`} role="combobox" aria-haspopup="listbox" aria-expanded={abierto} aria-controls={id} aria-label={etiqueta}
        aria-activedescendant={abierto ? `${id}-${i}` : undefined} onClick={() => (abierto ? setAbierto(false) : abrir())} onKeyDown={tecla}>
        <span>{elegida?.texto ?? placeholder}</span><Flecha />
      </button>
      {abierto && (
        <ul className="combo-lista" role="listbox" id={id} ref={lista} aria-label={etiqueta} onMouseDown={(e) => e.preventDefault()}>
          {opciones.map((o, n) => (
            <li key={o.valor} id={`${id}-${n}`} data-i={n} role="option" aria-selected={o.valor === valor} aria-disabled={o.desactivada || undefined}
              className={n === i ? "activa" : ""} onPointerEnter={() => setI(n)} onClick={() => pon(n)}>{o.texto}</li>
          ))}
        </ul>
      )}
    </span>
  );
}

const sinTildes = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

/** En lugar de `<input list>` con `<datalist>`: se escribe y salen las que coinciden, primero las que empiezan así. */
export function Buscar({ valor, cambia, opciones, placeholder, etiqueta, required, autoFocus, maxLength, alElegir, className = "" }: {
  valor: string; cambia: (v: string) => void; opciones: string[]; placeholder?: string; etiqueta?: string; required?: boolean; autoFocus?: boolean; maxLength?: number;
  /** Al elegir una de la lista, o al pulsar Intro con lo escrito. */
  alElegir?: (v: string) => void; className?: string;
}) {
  const [abierto, setAbierto] = useState(false);
  const [i, setI] = useState(-1);
  const id = useId();
  const lista = useRef<HTMLUListElement>(null);
  const caja = useFuera(abierto, () => setAbierto(false));
  useVista(lista, i);
  const q = sinTildes(valor.trim());
  const salen = (q ? [...opciones.filter((o) => sinTildes(o).startsWith(q)), ...opciones.filter((o) => !sinTildes(o).startsWith(q) && sinTildes(o).includes(q))] : opciones).slice(0, 60);
  const pon = (v: string) => (cambia(v), setAbierto(false), setI(-1), alElegir?.(v));
  const tecla = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown") (e.preventDefault(), setAbierto(true), setI(Math.min(salen.length - 1, i + 1)));
    else if (e.key === "ArrowUp") (e.preventDefault(), setI(Math.max(-1, i - 1)));
    else if (e.key === "Escape") setAbierto(false);
    else if (e.key === "Enter" && alElegir) (e.preventDefault(), pon(abierto && salen[i] ? salen[i] : valor));
    else if (e.key === "Enter" && abierto && salen[i]) (e.preventDefault(), pon(salen[i]));
  };
  return (
    <span className={`combo buscar ${className}`} ref={caja}>
      <input value={valor} placeholder={placeholder} aria-label={etiqueta} required={required} autoFocus={autoFocus} maxLength={maxLength} autoComplete="off"
        role="combobox" aria-expanded={abierto && salen.length > 0} aria-controls={id} aria-autocomplete="list" aria-activedescendant={abierto && i >= 0 ? `${id}-${i}` : undefined}
        onChange={(e) => (cambia(e.target.value), setAbierto(true), setI(-1))} onFocus={() => setAbierto(true)} onClick={() => setAbierto(true)} onKeyDown={tecla} />
      <button type="button" tabIndex={-1} className="combo-abre" aria-label="Ver la lista" onClick={() => setAbierto(!abierto)}><Flecha /></button>
      {abierto && salen.length > 0 && (
        <ul className="combo-lista" role="listbox" id={id} ref={lista} aria-label={etiqueta}>
          {salen.map((o, n) => <li key={o} id={`${id}-${n}`} data-i={n} role="option" aria-selected={n === i} className={n === i ? "activa" : ""} onPointerEnter={() => setI(n)} onPointerDown={(e) => e.preventDefault()} onClick={() => pon(o)}>{o}</li>)}
        </ul>
      )}
    </span>
  );
}

const Flecha = () => <svg className="combo-flecha" viewBox="0 0 24 24" aria-hidden><path d="M6 9.5l6 6 6-6" /></svg>;

const dos = (n: number) => String(n).padStart(2, "0");

/** En lugar de `<input type="time">` (su reloj no sigue el tema): la hora y los minutos, de `paso` en `paso`, en dos desplegables. `valor`: «HH:MM». */
export function Hora({ valor, cambia, etiqueta, paso = 5, className = "" }: { valor: string; cambia: (v: string) => void; etiqueta: string; paso?: number; className?: string }) {
  const [h, m] = (valor || "00:00").split(":").map(Number);
  const minutos = Array.from({ length: 60 / paso }, (_, k) => k * paso);
  if (!minutos.includes(m)) minutos.push(m), minutos.sort((a, b) => a - b);
  return (
    <span className={`hora-combo ${className}`} role="group" aria-label={etiqueta}>
      <Elegir etiqueta={`${etiqueta}: hora`} valor={dos(h)} cambia={(x) => cambia(`${x}:${dos(m)}`)} opciones={Array.from({ length: 24 }, (_, k) => ({ valor: dos(k), texto: dos(k) }))} />
      <b aria-hidden>:</b>
      <Elegir etiqueta={`${etiqueta}: minutos`} valor={dos(m)} cambia={(x) => cambia(`${dos(h)}:${x}`)} opciones={minutos.map((k) => ({ valor: dos(k), texto: dos(k) }))} />
    </span>
  );
}

const MESES = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
const iso = (d: Date) => `${d.getFullYear()}-${dos(d.getMonth() + 1)}-${dos(d.getDate())}`;

/**
 * En lugar de `<input type="date">` (su calendario no sigue el tema): un calendario propio, con el mes y el año en
 * desplegables para ir lejos deprisa (un nacimiento). `valor`: «AAAA-MM-DD» o "" si `vacia` lo permite.
 */
export function Fecha({ valor, cambia, etiqueta, desde = 1920, hasta = new Date().getFullYear() + 5, vacia, className = "" }: {
  valor: string; cambia: (v: string) => void; etiqueta: string; desde?: number; hasta?: number; vacia?: boolean; className?: string;
}) {
  const [abierto, setAbierto] = useState(false);
  const hoy = new Date();
  const elegida = valor ? new Date(`${valor}T12:00`) : undefined;
  const [mes, setMes] = useState(() => new Date((elegida ?? hoy).getFullYear(), (elegida ?? hoy).getMonth(), 1));
  const caja = useFuera(abierto, () => setAbierto(false));
  const abrir = () => (setMes(new Date((elegida ?? hoy).getFullYear(), (elegida ?? hoy).getMonth(), 1)), setAbierto(true));
  const pon = (v: string) => (cambia(v), setAbierto(false));
  const otro = (d: number) => setMes(new Date(mes.getFullYear(), mes.getMonth() + d, 1));
  // Las casillas del mes, empezando en lunes.
  const hueco = (mes.getDay() + 6) % 7;
  const dias = new Date(mes.getFullYear(), mes.getMonth() + 1, 0).getDate();
  const casillas = [...Array.from({ length: hueco }, () => 0), ...Array.from({ length: dias }, (_, k) => k + 1)];
  return (
    <span className={`combo fecha-combo ${className}`} ref={caja}>
      <button type="button" className={`combo-boton ${elegida ? "" : "vacio"}`} aria-haspopup="dialog" aria-expanded={abierto} aria-label={`${etiqueta}${elegida ? `: ${elegida.toLocaleDateString("es")}` : ""}`}
        onClick={() => (abierto ? setAbierto(false) : abrir())} onKeyDown={(e) => e.key === "Escape" && setAbierto(false)}>
        <span>{elegida ? elegida.toLocaleDateString("es", { day: "numeric", month: "short", ...(elegida.getFullYear() === hoy.getFullYear() ? {} : { year: "numeric" }) }) : "Sin fecha"}</span>
        <svg className="combo-flecha" viewBox="0 0 24 24" aria-hidden><path d="M4.5 7a2 2 0 0 1 2-2h11a2 2 0 0 1 2 2v11.5a2 2 0 0 1-2 2h-11a2 2 0 0 1-2-2zM4.5 10h15M8.5 3v4M15.5 3v4" /></svg>
      </button>
      {abierto && (
        <div className="combo-lista calendario-combo" role="dialog" aria-label={etiqueta} onKeyDown={(e) => e.key === "Escape" && setAbierto(false)}
          // Tocar dentro no quita el foco: las filas que se guardan al perderlo (En casa) no se cierran a medias.
          onMouseDown={(e) => e.preventDefault()}>
          <div className="cab-calendario">
            <button type="button" aria-label="Mes anterior" onClick={() => otro(-1)}><svg viewBox="0 0 24 24" aria-hidden><path d="M14.5 6l-6 6 6 6" /></svg></button>
            <Elegir etiqueta="Mes" valor={String(mes.getMonth())} cambia={(x) => setMes(new Date(mes.getFullYear(), +x, 1))} opciones={MESES.map((n, k) => ({ valor: String(k), texto: n }))} />
            <Elegir etiqueta="Año" valor={String(mes.getFullYear())} cambia={(x) => setMes(new Date(+x, mes.getMonth(), 1))}
              opciones={Array.from({ length: hasta - desde + 1 }, (_, k) => String(hasta - k)).map((a) => ({ valor: a, texto: a }))} />
            <button type="button" aria-label="Mes siguiente" onClick={() => otro(1)}><svg viewBox="0 0 24 24" aria-hidden><path d="M9.5 6l6 6-6 6" /></svg></button>
          </div>
          <div className="dias-calendario">
            {["L", "M", "X", "J", "V", "S", "D"].map((l) => <small key={l} aria-hidden>{l}</small>)}
            {casillas.map((d, k) => {
              if (!d) return <span key={`h${k}`} />;
              const v = iso(new Date(mes.getFullYear(), mes.getMonth(), d));
              return <button type="button" key={v} aria-pressed={v === valor} className={v === iso(hoy) ? "es-hoy" : ""} onClick={() => pon(v)}>{d}</button>;
            })}
          </div>
          <div className="pie-calendario">
            <button type="button" onClick={() => pon(iso(hoy))}>Hoy</button>
            {vacia && valor && <button type="button" onClick={() => pon("")}>Sin fecha</button>}
          </div>
        </div>
      )}
    </span>
  );
}
