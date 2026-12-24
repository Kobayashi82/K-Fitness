import { type FormEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { type Ejercicio, frase, invoke, type Item, num, OTROS, rato, type SesionHecha, type User, logica } from "./api";
import { Elegir } from "./Combo";
import { Paso } from "./Entrenar";
import Figura from "./Figura";
import { Accion } from "./platos";

/** Lo último hecho, como lo da `get_activities`. */
export type Hecha = { kind: string; ts: number; seconds: number; meters: number | null; sets: number[] };

type Clase = "caminar" | "correr" | "bici" | "tabla";
const CLASES: { id: Clase; nombre: string; figura: string; color: string; texto: string }[] = [
  { id: "caminar", nombre: "Caminar", figura: "cinta", color: "es-cinta", texto: "En la cinta, guiado, o fuera de casa" },
  { id: "correr", nombre: "Correr", figura: "correr", color: "es-correr", texto: "En la cinta a tu ritmo, o fuera" },
  { id: "bici", nombre: "Bici", figura: "bici", color: "es-bici", texto: "Resistencia, tiempo y distancia" },
  { id: "tabla", nombre: "Tabla", figura: "sentadilla", color: "es-fuerza", texto: "Tus sesiones o un ejercicio suelto" },
];
const esDe = (c: Clase, kind: string, de: Map<string, Ejercicio>) =>
  c === "caminar" ? kind === "walk" : c === "correr" ? kind === "run" : c === "bici" ? kind === "bike" : de.has(kind);

/** «hoy», «ayer», «el martes» o «el 3 dic». */
export const cuandoFue = (ts: number) => {
  const d = Math.round((logica().setHours(0, 0, 0, 0) - logica(ts * 1000).setHours(0, 0, 0, 0)) / 86400000);
  const f = logica(ts * 1000);
  return d === 0 ? "hoy" : d === 1 ? "ayer" : d < 7 ? `el ${f.toLocaleDateString("es", { weekday: "long" })}` : `el ${f.toLocaleDateString("es", { day: "numeric", month: "short" })}`;
};
const resumen = (a: Hecha) => (a.sets.length ? `${a.sets.length} ${a.sets.length === 1 ? "serie" : "series"}` : [a.meters && `${num(a.meters / 1000)} km`, rato(a.seconds)].filter(Boolean).join(", "));

type Props = {
  user: User; /** Se hace bici (Ajustes → Cinta y bici). */ bici: boolean; ultimas: Hecha[]; de: Map<string, Ejercicio>; sesiones: SesionHecha[]; ruta: string | undefined;
  caminar: () => void; empezar: (i: Item[]) => void; editar: (s: SesionHecha) => void; crear: () => void; verEjercicios: () => void; hecho: () => void;
};

/** Caminar, correr, la bici y la tabla, como iguales: cada una con lo último que se hizo y cómo hacerla o apuntarla. */
export default function Actividades(p: Props) {
  // Desde Hoy, «Apuntar» la bici llega con ella abierta.
  const [abierta, abrir] = useState<Clase | undefined>(() => {
    const a = sessionStorage.getItem("abrir-actividad") as Clase | null;
    sessionStorage.removeItem("abrir-actividad");
    return a ?? undefined;
  });
  const caja = useRef<HTMLElement>(null);
  useEffect(() => void (abierta && caja.current?.scrollIntoView({ block: "nearest", behavior: "smooth" })), [abierta]);
  const minutos = (items: Item[]) => Math.max(1, Math.round(items.reduce((t, i) => t + i.sets * (i.amount * (p.de.get(i.exercise)?.unit === "reps" ? 3.2 : 1) + i.rest), 0) / 60));
  const panel: Record<Clase, ReactNode> = {
    caminar: (
      <div className="dos-lados">
        <div><h3>En la cinta</h3><p className="soft">La app lleva la velocidad y la cuesta; tú la arrancas. Lo andado cuenta en la ruta{p.ruta ? ` ${p.ruta}` : ""}.</p><div className="fila"><button className="go" onClick={() => (sessionStorage.setItem("cinta-modo", "walk"), p.caminar())}>Empezar en la cinta</button></div></div>
        <div><h3>Fuera de casa</h3><Apuntar user={p.user} kind="walk" hecho={p.hecho} /></div>
      </div>
    ),
    correr: (
      <div className="dos-lados">
        <div><h3>En la cinta</h3><p className="soft">La app alterna ratos de trote con ratos andando y los alarga poco a poco. A partir de 7 km/h cuenta como correr, y también avanza en la ruta.</p><div className="fila"><button className="go" onClick={() => (sessionStorage.setItem("cinta-modo", "run"), p.caminar())}>Empezar en la cinta</button></div></div>
        <div><h3>Fuera de casa</h3><Apuntar user={p.user} kind="run" hecho={p.hecho} /></div>
      </div>
    ),
    bici: <Apuntar user={p.user} kind="bike" hecho={p.hecho} />,
    tabla: (
      <>
        {p.sesiones.length > 0 ? (
          <div className="sesiones">
            {p.sesiones.map((s) => (
              <div key={s.id}>
                <div className="munecos">{s.items.slice(0, 5).map((i, k) => <Figura key={k} id={i.exercise} />)}</div>
                <div><h3>{s.name}</h3><p className="soft">{s.items.length} {s.items.length === 1 ? "ejercicio" : "ejercicios"}, unos {minutos(s.items)} minutos</p></div>
                <button className="go b" onClick={() => p.editar(s)}>Cambiar</button>
                <button className="go" onClick={() => p.empezar(s.items)}>Empezar</button>
              </div>
            ))}
          </div>
        ) : <p className="soft">Junta los ejercicios que quieras en una sesión y repítela cuando te apetezca. O haz uno suelto desde la lista de ejercicios.</p>}
        <div className="fila"><button className="go" onClick={p.crear}>Crear una sesión</button><button className="go b" onClick={p.verEjercicios}>Ver los ejercicios</button></div>
      </>
    ),
  };
  return (
    <>
      <h2 className="sep">Hacer otra cosa</h2>
      <div className={`actividades ${abierta ? "con-abierta" : ""} ${p.bici ? "" : "son-tres"}`}>
        {CLASES.filter((c) => p.bici || c.id !== "bici").map((c) => {
          const u = p.ultimas.find((a) => esDe(c.id, a.kind, p.de));
          // De la tabla, los ejercicios de ese día: con el último solo, parecería que se hizo uno.
          const mismos = u && c.id === "tabla" ? p.ultimas.filter((a) => esDe(c.id, a.kind, p.de) && cuandoFue(a.ts) === cuandoFue(u.ts)).length : 0;
          const ultima = u ? `${cuandoFue(u.ts).replace(/^el /, "").replace(/^./, (x) => x.toUpperCase())}: ${mismos > 1 ? `${mismos} ejercicios` : resumen(u)}` : "Aún no la has hecho";
          // La abierta se queda en su sitio, más ancha, con lo suyo dentro.
          if (abierta === c.id)
            return (
              <section key={c.id} ref={caja} className={`actividad abierta ${c.color}`} aria-label={c.nombre}>
                <div className="cab"><b>{c.nombre}</b><Accion ico="cerrar" titulo="Cerrar" sinAyuda onClick={() => abrir(undefined)} /></div>
                <small className="ultima">{ultima}</small>
                {panel[c.id]}
                <Figura id={c.figura} />
              </section>
            );
          return (
            <button key={c.id} aria-expanded={false} className={`actividad ${c.color}`} onClick={() => abrir(c.id)}>
              <b>{c.nombre}</b><small>{c.texto}</small>
              <small className="ultima">{ultima}</small>
              <Figura id={c.figura} />
            </button>
          );
        })}
      </div>
    </>
  );
}

const CUANDO = [{ valor: "0", texto: "Hoy" }, { valor: "1", texto: "Ayer" }, { valor: "2", texto: "Anteayer" }];

/** Apuntar a mano un paseo, una carrera o un rato de bici. La resistencia de la bici va del 1 al 8. */
export function Apuntar({ user, kind, hecho }: { user: User; kind: "walk" | "run" | "bike"; hecho: () => void }) {
  const bici = kind === "bike";
  const vacio = { km: "", min: "", dias: "0" };
  const [v, set] = useState(vacio);
  const [res, setRes] = useState(() => +(localStorage.getItem("bici-resistencia") ?? 4) || 4);
  const [msg, setMsg] = useState("");
  const forma = useRef<HTMLFormElement>(null);
  const n = (s: string) => +s.replace(",", ".");
  const guardar = (e: FormEvent) => {
    e.preventDefault();
    const activity = { kind, seconds: Math.round(n(v.min) * 60), km: v.km ? n(v.km) : null, resistance: bici ? res : null, daysAgo: +v.dias };
    invoke("add_activity", { userId: user.id, activity }).then(() => {
      if (bici) localStorage.setItem("bici-resistencia", String(res));
      set(vacio);
      setMsg(`Apuntado: ${OTROS[kind].toLowerCase()}, ${v.min} min${v.km ? `, ${v.km} km` : ""}.`);
      dispatchEvent(new Event("apuntado"));
      hecho();
    }, (x) => setMsg(frase(String(x))));
  };
  return (
    <form ref={forma} className="apuntar" onSubmit={guardar}>
      <div className="campos estrechos">
        {bici && <label>Resistencia<Paso nombre="resistencia, de 1 a 8" v={res} min={1} max={8} cambia={setRes} /></label>}
        <label>Minutos<input inputMode="decimal" required value={v.min} onChange={(e) => set({ ...v, min: e.target.value })} /></label>
        <label>Kilómetros<input inputMode="decimal" required={!bici} placeholder={bici ? "Opcional" : undefined} value={v.km} onChange={(e) => set({ ...v, km: e.target.value })} /></label>
        <label>Cuándo<Elegir etiqueta="Cuándo" valor={v.dias} cambia={(d) => set({ ...v, dias: d })} opciones={CUANDO} /></label>
        <Accion ico="listo" principal className="enviar-apuntar" titulo="Apuntar" sinAyuda onClick={() => forma.current?.requestSubmit()} />
      </div>
      {msg && <p role="status" className="soft">{msg}</p>}
      {bici && <p className="soft nota">La bici no avanza en la ruta: va a tu historial y a tu progreso como cardio, con sus calorías.</p>}
    </form>
  );
}
