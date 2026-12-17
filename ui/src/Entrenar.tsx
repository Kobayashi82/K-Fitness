import { type FormEvent, useRef, useState } from "react";
import { Accion } from "./platos";
import { type Agenda, type Ejercicio, frase, invoke, type Item, OTROS, type Plan, type SesionHecha, type User, usar } from "./api";
import { useAtras } from "./atras";
import Figura from "./Figura";
import Actividades from "./Actividades";
import { busca } from "./busca";
import { Hoy, Primero, Semana } from "./Plan";
import Sesion from "./Sesion";

type Historial = { last: { kind: string; ts: number; seconds: number; meters: number | null; sets: number[] }[]; achievements: { id: string; title: string; icon: string; date: string }[] };

export const cantidad = (e: Ejercicio, n: number) => (e.unit === "reps" ? `${n}` : `${n} s`);
const nuevo = (e: Ejercicio): Item => ({ exercise: e.id, sets: e.sets, amount: e.amount, rest: 60 });
/** Minutos aproximados, con unos 3 segundos por repetición. */
const minutos = (items: Item[], de: Map<string, Ejercicio>) =>
  Math.max(1, Math.round(items.reduce((t, i) => t + i.sets * (i.amount * (de.get(i.exercise)?.unit === "reps" ? 3.2 : 1) + i.rest), 0) / 60));

type Props = { user: User; primero?: Item[]; caminar: () => void; catalogo?: boolean; asistente: () => void; verEjercicios: () => void; verHistorial: () => void; verLogros: () => void };

/** «Entrenar» es lo que toca y lo mío; con `catalogo`, la página de todos los ejercicios. */
export default function Entrenar({ user, primero, caminar, catalogo, asistente, verEjercicios, verHistorial, verLogros }: Props) {
  const { data: ejercicios } = usar<Ejercicio[]>("get_exercises");
  const { data: sesiones, pedir } = usar<SesionHecha[]>("get_sessions", { userId: user.id });
  const { data: plan, pedir: pedirPlan } = usar<Plan | null>("get_plan", { userId: user.id });
  const { data: h, pedir: pedirH } = usar<Historial>("get_activities", { userId: user.id });
  const { data: agenda, pedir: pedirAg } = usar<Agenda | null>("get_agenda", { userId: user.id }, 30000);
  const [edita, setEdita] = useState<SesionHecha>();
  const [corre, setCorre] = useState(primero);
  // Atrás, en plena sesión, lleva al resumen: lo hecho no se pierde.
  const enSesion = useRef<() => boolean>(() => false);
  const f = useFiltros(ejercicios ?? []);
  const [abierto, abrir] = useState<string>();
  useAtras(!!(corre || edita || abierto), () => {
    if (corre) return enSesion.current();
    setEdita(undefined);
    abrir(undefined);
  });
  if (!ejercicios || !sesiones || !h || plan === undefined) return null;
  const de = new Map(ejercicios.map((e) => [e.id, e]));

  if (corre) return <Sesion user={user} items={corre} ejercicios={de} atras={enSesion} cerrar={() => (setCorre(undefined), pedirH(), pedirPlan(), pedirAg())} />;
  if (edita)
    return <Editor user={user} sesion={edita} ejercicios={ejercicios} de={de} cerrar={() => (setEdita(undefined), pedir())} empezar={(i) => (setEdita(undefined), pedir(), setCorre(i))} />;

  const e = abierto ? de.get(abierto) : undefined;
  const crear = <button className="go b" onClick={() => setEdita({ id: null, name: "", items: [] })}>Crear una sesión</button>;
  if (!catalogo) return (
    <>
      <h1>Mi plan</h1>

      {plan ? <Hoy user={user} plan={plan} agenda={agenda} empezar={setCorre} caminar={caminar} cambiado={pedirAg} /> : <Primero empezar={asistente} />}

      <Actividades user={user} ultimas={h.last} de={de} sesiones={sesiones} ruta={undefined} caminar={caminar} empezar={setCorre} editar={setEdita}
        crear={() => setEdita({ id: null, name: "", items: [] })} verEjercicios={verEjercicios} hecho={() => (pedirH(), pedirPlan(), pedirAg())} />

      {plan && <Semana plan={plan} asistente={asistente} />}

      <div className="listas">
        <div>
          <div className="cab"><h2>Lo último</h2>{h.last.length > 0 && <button className="enlace" onClick={verHistorial}>Ver todo</button>}</div>
          {h.last.length === 0 && <p className="soft">Aquí irá saliendo lo que hagas.</p>}
          {h.last.slice(0, 10).map((a, k) => (
            <p key={k} className="linea ancha"><span>{de.get(a.kind)?.name ?? OTROS[a.kind] ?? a.kind}</span>
              <span className="soft">{a.sets.length ? a.sets.join(", ") : `${a.meters ? `${(a.meters / 1000).toFixed(1).replace(".", ",")} km, ` : ""}${Math.round(a.seconds / 60)} min`}</span>
              <span className="soft">{new Date(a.ts * 1000).toLocaleDateString("es", { day: "numeric", month: "short" })}</span></p>
          ))}
        </div>
        <div>
          <div className="cab"><h2>Logros</h2><button className="enlace" onClick={verLogros}>Ver todos</button></div>
          {h.achievements.length === 0 && <p className="soft">El primero está a un kilómetro o a un ejercicio.</p>}
          {[...h.achievements].reverse().slice(0, 10).map((l) => <p key={l.id} className="linea ancha"><span>{l.icon} {l.title}</span><span className="soft">{new Date(l.date).toLocaleDateString("es", { day: "numeric", month: "short" })}</span></p>)}
        </div>
      </div>
    </>
  );
  return (
    <>
      <div className="cab"><h1>Ejercicios</h1>{crear}</div>
      <p className="soft baja">Pulsa uno para ver cómo se hace, hacerlo suelto o meterlo en una sesión.</p>
      <Filtros f={f} />
      <div className={e ? "catalogo con" : "catalogo"}>
        <Nada f={f} />
        <div className="fichas">
          {f.lista.map((x) => (
            <button key={x.id} aria-expanded={abierto === x.id} onClick={() => abrir(abierto === x.id ? undefined : x.id)}>
              <Figura id={x.id} /><b>{x.name}</b><span className="soft">{x.area}{x.cardio && ", cardio"}</span>
            </button>
          ))}
        </div>
        {e && <Ficha key={e.id} e={e} cerrar={() => abrir(undefined)} hacer={(i) => setCorre([i])} sesion={(i) => setEdita({ id: null, name: "", items: [i] })} />}
      </div>

    </>
  );
}

/** Qué ejercicios se ven: por zona del cuerpo, por tipo y por lo que se escriba. */
function useFiltros(todos: Ejercicio[]) {
  const [zona, setZona] = useState("");
  const [ver, setVer] = useState({ fuerza: true, cardio: true, dePie: false });
  const [que, setQue] = useState("");
  const encontrados = busca(todos, que);
  const lista = encontrados.filter((e) => (!zona || e.area === zona) && (e.cardio ? ver.cardio : ver.fuerza) && (!ver.dePie || !e.floor));
  return { todos, zona, setZona, ver, setVer, que, setQue, encontrados, lista };
}
type F = ReturnType<typeof useFiltros>;

function Filtros({ f: { todos, zona, setZona, ver, setVer, que, setQue, lista } }: { f: F }) {
  return (
    <>
      <Buscador que={que} cambia={setQue} />
      <div className="filtros">
        {["", ...new Set(todos.map((x) => x.area))].map((z) => <button type="button" key={z} aria-pressed={z === zona} onClick={() => setZona(z)}>{z || "Todos"}</button>)}
      </div>
      <div className="marcas">
        {([["fuerza", "Fuerza"], ["cardio", "Cardio"], ["dePie", "Sin tumbarse"]] as const).map(([k, t]) => (
          <label key={k} className="marca"><input type="checkbox" checked={ver[k]} onChange={() => setVer({ ...ver, [k]: !ver[k] })} />{t}</label>
        ))}
        <span className="soft" role="status">{lista.length} {lista.length === 1 ? "ejercicio" : "ejercicios"}</span>
      </div>
    </>
  );
}

function Nada({ f: { setZona, setVer, que, setQue, encontrados, lista } }: { f: F }) {
  if (lista.length) return null;
  const escondidos = que.trim() && encontrados.length > 0;
  return (
    <p className="nada">No hay ninguno{que.trim() && <> con «{que.trim()}»</>}{escondidos ? " entre los que has marcado." : "."}{" "}
      <button type="button" className="enlace dentro" onClick={() => (setZona(""), setVer({ fuerza: true, cardio: true, dePie: false }), encontrados.length === 0 && setQue(""))}>{escondidos ? "Buscar en todos" : "Ver todos"}</button></p>
  );
}

/** Por nombre, músculo, material… Intro esconde el teclado del móvil, que tapa los resultados. */
function Buscador({ que, cambia }: { que: string; cambia: (q: string) => void }) {
  return <input type="search" className="buscador" placeholder="Busca: glúteos, silla, plancha…" aria-label="Buscar un ejercicio" enterKeyHint="search" value={que}
    onChange={(e) => cambia(e.target.value)} onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), e.currentTarget.blur())} />;
}

export function Paso({ nombre, v, cambia, min = 1, max, de = 1, texto }: { nombre: string; v: number; cambia: (n: number) => void; min?: number; max: number; de?: number; texto?: string }) {
  return (
    <span className="paso chico" role="group" aria-label={nombre}>
      <button type="button" aria-label={`Menos: ${nombre}`} disabled={v <= min} onClick={() => cambia(Math.max(min, v - de))}>−</button>
      <span><b className="num">{texto ?? v}</b><small>{nombre}</small></span>
      <button type="button" aria-label={`Más: ${nombre}`} disabled={v >= max} onClick={() => cambia(Math.min(max, v + de))}>+</button>
    </span>
  );
}

function Pasos({ e, i, cambia }: { e: Ejercicio; i: Item; cambia: (i: Item) => void }) {
  const reps = e.unit === "reps";
  return (
    <div className="pasos">
      <Paso nombre="series" v={i.sets} max={10} cambia={(sets) => cambia({ ...i, sets })} />
      <Paso nombre={reps ? "repeticiones" : "segundos"} v={i.amount} min={reps ? 1 : 5} max={reps ? 100 : 600} de={reps ? 1 : 5} cambia={(amount) => cambia({ ...i, amount })} />
      <Paso nombre="descanso" v={i.rest} min={0} max={300} de={15} texto={`${i.rest} s`} cambia={(rest) => cambia({ ...i, rest })} />
    </div>
  );
}

function Ficha({ e, cerrar, hacer, sesion }: { e: Ejercicio; cerrar: () => void; hacer: (i: Item) => void; sesion: (i: Item) => void }) {
  const [i, setI] = useState(nuevo(e));
  return (
    <aside className="receta ficha" ref={(x) => {
      x?.scrollIntoView({ block: innerWidth < 1100 ? "start" : "nearest", behavior: "smooth" });
    }}>
      <Figura id={e.id} />
      <h1>{e.name}</h1>
      <p className="soft">{e.area}, {e.cardio ? "cardio" : "fuerza"}. {["Fácil", "Intermedio", "Difícil"][e.level - 1]}.{e.gear ? ` Necesitas: ${e.gear.toLowerCase()}.` : ""}</p>
      <ol>{e.tips.map((t) => <li key={t}>{t}</li>)}</ol>
      {e.floor && <p className="soft nota">Es en el suelo: al terminar, siéntate un momento antes de ponerte de pie.</p>}
      <Pasos e={e} i={i} cambia={setI} />
      <div className="fila">
        <button className="go" onClick={() => hacer(i)}>Hacerlo ahora</button>
        <button className="go b" onClick={() => sesion(i)}>Crear sesión con él</button>
      </div>
      <Accion ico="cerrar" titulo="Cerrar" sinAyuda onClick={cerrar} />
    </aside>
  );
}

function Editor({ user, sesion, ejercicios, de, cerrar, empezar }: { user: User; sesion: SesionHecha; ejercicios: Ejercicio[]; de: Map<string, Ejercicio>; cerrar: () => void; empezar: (i: Item[]) => void }) {
  const [s, setS] = useState(sesion);
  const [error, setError] = useState("");
  const [borra, setBorra] = useState(false);
  const f = useFiltros(ejercicios);
  const pon = (items: Item[]) => setS({ ...s, items });
  const mueve = (k: number, a: number) => {
    const l = [...s.items];
    [l[k], l[k + a]] = [l[k + a], l[k]];
    pon(l);
  };
  const guardar = (luego: () => void) => invoke("save_session", { userId: user.id, session: s }).then(luego, (x) => setError(frase(String(x))));
  // Cambiar muchas veces entre el suelo y de pie marea y cansa.
  const cambios = s.items.filter((i, k) => k > 0 && de.get(i.exercise)?.floor !== de.get(s.items[k - 1].exercise)?.floor).length;
  return (
    <form onSubmit={(e: FormEvent) => (e.preventDefault(), guardar(cerrar))}>
      <div className="cab">
        <label>Nombre de la sesión<input className="ancho" required maxLength={60} value={s.name} placeholder="Por ejemplo, Piernas cortita" onChange={(e) => setS({ ...s, name: e.target.value })} /></label>
        <p className="soft">{s.items.length ? `Unos ${minutos(s.items, de)} minutos` : "Añade ejercicios de la lista"}</p>
      </div>
      <div className="editor">
        <div>
          {s.items.map((i, k) => {
            const e = de.get(i.exercise)!;
            return (
              <div key={k} className="item">
                <Figura id={e.id} />
                <div>
                  <h2>{e.name}</h2>
                  <Pasos e={e} i={i} cambia={(n) => pon(s.items.map((x, j) => (j === k ? n : x)))} />
                  <div className="fila">
                    <button type="button" className="enlace" disabled={k === 0} onClick={() => mueve(k, -1)}>Subir</button>
                    <button type="button" className="enlace" disabled={k === s.items.length - 1} onClick={() => mueve(k, 1)}>Bajar</button>
                    <button type="button" className="enlace" onClick={() => pon(s.items.filter((_, j) => j !== k))}>Quitar</button>
                  </div>
                </div>
              </div>
            );
          })}
          {cambios > 1 && (
            <p className="ojo">Hay varios cambios entre el suelo y de pie. Mejor juntar los de suelo al final.{" "}
              <button type="button" className="enlace dentro" onClick={() => pon([...s.items].sort((a, b) => +de.get(a.exercise)!.floor - +de.get(b.exercise)!.floor))}>Juntarlos</button></p>
          )}
          {error && <p className="error" role="alert">{error}</p>}
          <div className="fila">
            <button className="go" disabled={!s.items.length}>Guardar</button>
            <button type="button" className="go b" disabled={!s.items.length} onClick={() => (s.name.trim() ? guardar(() => empezar(s.items)) : empezar(s.items))}>{s.name.trim() ? "Guardar y empezar" : "Empezar sin guardar"}</button>
            {s.id && <button type="button" className="go b" onClick={() => (borra ? invoke("delete_session", { userId: user.id, id: s.id }).then(cerrar) : setBorra(true))}>{borra ? "Sí, borrarla" : "Borrar"}</button>}
            <button type="button" className="enlace" onClick={cerrar}>Volver sin guardar</button>
          </div>
        </div>
        <div>
          <Filtros f={f} />
          <Nada f={f} />
          <div className="fichas">
            {f.lista.map((e) => <button type="button" key={e.id} onClick={() => pon([...s.items, nuevo(e)])}><Figura id={e.id} /><b>{e.name}</b><span className="soft">Añadir</span></button>)}
          </div>
        </div>
      </div>
    </form>
  );
}
