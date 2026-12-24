import { type FormEvent, useRef, useState } from "react";
import { Accion } from "./platos";
import { type Agenda, type AjustesEj, type Ejercicio, frase, invoke, type Item, num, OTROS, rato, type Plan, type SesionHecha, type User, usar } from "./api";
import { useAtras } from "./atras";
import Figura from "./Figura";
import Actividades from "./Actividades";
import { busca } from "./busca";
import { Hoy, Primero, Semana } from "./Plan";
import Sesion from "./Sesion";
import { CatalogoEstirar, irEstirar, ProponEstirar } from "./Estirar";
import { FilaHecho } from "./Historial";
import { useRecuerda } from "./recuerda";
import Borrar from "./Borrar";
import { ordenSesion } from "./orden";

type Historial = { last: { kind: string; ts: number; seconds: number; meters: number | null; sets: number[] }[] };

export const cantidad = (e: Ejercicio, n: number) => (e.unit === "reps" ? `${n}` : `${n} s`);
const nuevo = (e: Ejercicio): Item => ({ exercise: e.id, sets: e.sets, amount: e.amount, rest: 60 });
/** Minutos aproximados, con unos 3 segundos por repetición. */
const minutos = (items: Item[], de: Map<string, Ejercicio>) =>
  Math.max(1, Math.round(items.reduce((t, i) => t + i.sets * (i.amount * (de.get(i.exercise)?.unit === "reps" ? 3.2 : 1) + i.rest), 0) / 60));

/** «Grabar todos», para afinar lo que cuenta la cámara: escondido mientras no haga falta otra grabación. */
const GRABAR: boolean = false;

type Props = { user: User; primero?: Item[]; caminar: () => void; catalogo?: boolean; asistente: () => void; verEjercicios: () => void; verHistorial: () => void };

/** «Entrenar» es lo que toca y lo mío; con `catalogo`, la página de todos los ejercicios. */
export default function Entrenar({ user, primero, caminar, catalogo, asistente, verEjercicios, verHistorial }: Props) {
  const { data: ejercicios } = usar<Ejercicio[]>("get_exercises");
  const { data: sesiones, pedir } = usar<SesionHecha[]>("get_sessions", { userId: user.id });
  const { data: plan, pedir: pedirPlan } = usar<Plan | null>("get_plan", { userId: user.id });
  const { data: ajustes } = usar<AjustesEj>("get_exercise");
  const { data: h, pedir: pedirH } = usar<Historial>("get_activities", { userId: user.id });
  const { data: agenda, pedir: pedirAg } = usar<Agenda | null>("get_agenda", { userId: user.id }, 30000);
  const [edita, setEdita] = useState<SesionHecha>();
  const [corre, setCorre] = useState(primero);
  const [grabar, setGrabar] = useState(false);
  // Atrás, en plena sesión, lleva al resumen: lo hecho no se pierde.
  const enSesion = useRef<() => boolean>(() => false);
  const f = useFiltros(ejercicios ?? [], "ejercicios");
  const [abierto, abrir] = useState<string>();
  const [estira, setEstira] = useRecuerda("catalogo-estirar", false);
  useAtras(!!(corre || edita || abierto), () => {
    if (corre) return enSesion.current();
    setEdita(undefined);
    abrir(undefined);
  });
  if (!ejercicios || !sesiones || !h || plan === undefined) return null;
  const de = new Map(ejercicios.map((e) => [e.id, e]));

  if (corre) return <Sesion user={user} items={corre} ejercicios={de} atras={enSesion} grabar={grabar} cerrar={() => (setCorre(undefined), setGrabar(false), pedirH(), pedirPlan(), pedirAg())} estirar={irEstirar} />;
  if (edita)
    return <Editor user={user} sesion={edita} ejercicios={ejercicios} de={de} cerrar={() => (setEdita(undefined), pedir())} empezar={(i) => (setEdita(undefined), pedir(), setCorre(i))} />;

  const e = abierto ? de.get(abierto) : undefined;
  const crear = <button className="go b" onClick={() => setEdita({ id: null, name: "", items: [] })}>Crear una sesión</button>;
  if (!catalogo) return (
    <>
      <h1>Mi plan</h1>
      <ProponEstirar user={user} />

      {plan ? <Hoy user={user} plan={plan} agenda={agenda} bici={ajustes?.bike !== false} empezar={setCorre} caminar={caminar} cambiado={() => (pedirAg(), pedirPlan())} /> : <Primero empezar={asistente} />}

      <Actividades user={user} bici={ajustes?.bike !== false} ultimas={h.last} de={de} sesiones={sesiones} ruta={undefined} caminar={caminar} empezar={setCorre} editar={setEdita}
        crear={() => setEdita({ id: null, name: "", items: [] })} verEjercicios={verEjercicios} hecho={() => (pedirH(), pedirPlan(), pedirAg())} />

      {plan && <Semana plan={plan} agenda={agenda} asistente={asistente} />}

      <section className="bloque lo-ultimo">
        <div className="cab"><h2>Lo último</h2>{h.last.length > 0 && <button className="enlace" onClick={verHistorial}>Ver todo</button>}</div>
        {h.last.length === 0 && <p className="soft">Aquí irá saliendo lo que hagas.</p>}
        {h.last.slice(0, 5).map((a, k) => (
          <FilaHecho key={k} nombre={de.get(a.kind)?.name ?? OTROS[a.kind] ?? a.kind} cardio={a.kind in OTROS || !!de.get(a.kind)?.cardio}
            mas={new Date(a.ts * 1000).toLocaleDateString("es", { weekday: "long", day: "numeric", month: "short" })}>
            <b className="cuanto-hecho">{a.sets.length ? `${a.sets.reduce((x, y) => x + y, 0)} ${de.get(a.kind)?.unit === "seconds" ? "s" : "rep."}` : [a.meters && `${num(a.meters / 1000, 2)} km`, rato(a.seconds)].filter(Boolean).join(" · ")}</b>
          </FilaHecho>
        ))}
      </section>
    </>
  );
  return (
    <>
      <div className="cab"><h1>{estira ? "Estiramientos" : "Ejercicios"}</h1>{!estira && crear}</div>
      <div className="filtros que-catalogo"><button aria-pressed={!estira} onClick={() => setEstira(false)}>Ejercicios</button><button aria-pressed={estira} onClick={() => (abrir(undefined), setEstira(true))}>Estiramientos</button></div>
      {estira ? <CatalogoEstirar /> : <>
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
        {/* Una serie corta de cada uno, primero los de pie: los puntos sirven para que la cámara cuente mejor. */}
        {GRABAR && !e && <div><p className="soft">Para que la cámara cuente mejor, graba una serie corta de cada uno. Son unos 15 minutos: no se guarda la imagen ni cuenta en tu historial.</p>
          <div className="fila"><button className="go b" onClick={() => (setGrabar(true), setCorre(ejercicios.map((x) => ({ exercise: x.id, sets: 1, amount: x.unit === "reps" ? 5 : 12, rest: 15 }))))}>Grabar todos</button></div></div>}
        {e && <Ficha key={e.id} e={e} cerrar={() => abrir(undefined)} hacer={(i) => setCorre([i])} sesion={(i) => setEdita({ id: null, name: "", items: [i] })} />}
      </div>
      </>}
    </>
  );
}

/** Qué ejercicios se ven: por zona del cuerpo y por tipo (se recuerdan, en cada sitio los suyos) y por lo que se escriba. */
function useFiltros(todos: Ejercicio[], donde: string) {
  const [zona0, setZona] = useRecuerda(`${donde}-zona`, "");
  // Una zona que ya no está en la tabla no deja la lista vacía.
  const zona = todos.some((e) => e.area === zona0) ? zona0 : "";
  const [ver, setVer] = useRecuerda(`${donde}-tipo`, { fuerza: true, cardio: true, dePie: false });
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
      <Accion ico="cerrar" className="cerrar-receta" titulo="Cerrar" sinAyuda onClick={cerrar} />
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
    </aside>
  );
}

/** Una fila del editor, con su clave fija para que al moverla no se rehaga (ni se suelte al arrastrar). */
type Fila = { c: number; i: Item };
let claves = 0;

function Editor({ user, sesion, ejercicios, de, cerrar, empezar }: { user: User; sesion: SesionHecha; ejercicios: Ejercicio[]; de: Map<string, Ejercicio>; cerrar: () => void; empezar: (i: Item[]) => void }) {
  const [nombre, setNombre] = useState(sesion.name);
  const [filas, pon] = useState<Fila[]>(() => sesion.items.map((i) => ({ c: claves++, i })));
  const [error, setError] = useState("");
  const [arrastra, setArrastra] = useState<number>();
  const form = useRef<HTMLFormElement>(null);
  const f = useFiltros(ejercicios, "editor");
  const items = filas.map((x) => x.i);
  const mueve = (k: number, a: number) => {
    const l = [...filas];
    const [x] = l.splice(k, 1);
    l.splice(a, 0, x);
    pon(l);
  };
  const guardar = (luego: () => void) => invoke("save_session", { userId: user.id, session: { ...sesion, name: nombre, items } }).then(luego, (x) => setError(frase(String(x))));
  const ordenada = ordenSesion(filas, (x) => !!de.get(x.i.exercise)?.floor, (x) => de.get(x.i.exercise)?.area ?? "");
  const yaOrdenada = ordenada.every((x, k) => x === filas[k]);
  /** Arrastrar por el asa: la fila se va moviendo a donde esté el dedo o el ratón. */
  const arrastrando = (e: React.PointerEvent) => {
    if (arrastra === undefined) return;
    const a = Number((document.elementFromPoint(e.clientX, e.clientY)?.closest("[data-k]") as HTMLElement | null)?.dataset.k ?? arrastra);
    if (a !== arrastra) (mueve(arrastra, a), setArrastra(a));
  };
  return (
    <form ref={form} className="editor-sesion" onSubmit={(e: FormEvent) => (e.preventDefault(), guardar(cerrar))}>
      <div className="cab">
        <label>Nombre de la sesión<input className="ancho" required maxLength={60} value={nombre} placeholder="Por ejemplo, Piernas cortita" onChange={(e) => setNombre(e.target.value)} /></label>
        <Accion ico="cerrar" titulo="Volver sin guardar" sinAyuda onClick={cerrar} />
      </div>
      <div className="editor">
        <div>
          <div className="cab-sesion">
            <p className="soft">{filas.length ? `${filas.length} ${filas.length === 1 ? "ejercicio" : "ejercicios"}, unos ${minutos(items, de)} minutos` : "Añade ejercicios de la lista"}</p>
            {filas.length > 1 && <Accion ico="ordenar" className={yaOrdenada ? "ya-ordenada" : ""} titulo={yaOrdenada ? "Ya está bien ordenada" : "Ordenar"} texto="Primero los de pie, luego los de suelo, y sin dos seguidos de la misma zona: así descansa mientras haces otro" donde="arriba-dcha" onClick={() => yaOrdenada || pon(ordenada)} />}
          </div>
          {filas.map(({ c, i }, k) => {
            const e = de.get(i.exercise)!;
            return (
              <div key={c} data-k={k} className={`item fila-sesion ${arrastra === k ? "arrastrada" : ""}`}
                onPointerDown={(ev) => {
                  // Con el ratón, desde cualquier sitio de la tarjeta que no sea un botón; con el dedo, solo desde el asa, para poder desplazar la página.
                  const asa = (ev.target as HTMLElement).closest(".asa");
                  if (!asa && (ev.pointerType !== "mouse" || (ev.target as HTMLElement).closest("button,input"))) return;
                  ev.preventDefault();
                  ev.currentTarget.setPointerCapture(ev.pointerId);
                  setArrastra(k);
                }}
                onPointerMove={arrastrando} onPointerUp={() => setArrastra(undefined)} onPointerCancel={() => setArrastra(undefined)}>
                <button type="button" className="asa" aria-label={`Arrastrar ${e.name} para moverlo`} title="Arrastra para moverlo">
                  <svg viewBox="0 0 24 24" aria-hidden><path d="M9 5h.01M15 5h.01M9 12h.01M15 12h.01M9 19h.01M15 19h.01" /></svg>
                </button>
                <Figura id={e.id} />
                <div>
                  <h2>{e.name}</h2>
                  <Pasos e={e} i={i} cambia={(n) => pon(filas.map((x, j) => (j === k ? { ...x, i: n } : x)))} />
                </div>
                <span className="iconos-de-fila iconos-sesion">
                  <Accion ico="cerrar" className="de-fila" titulo="Quitar" sinAyuda onClick={() => pon(filas.filter((_, j) => j !== k))} />
                  <Accion ico="subir" className="de-fila" titulo="Subir" sinAyuda disabled={k === 0} onClick={() => mueve(k, k - 1)} />
                  <Accion ico="bajar" className="de-fila" titulo="Bajar" sinAyuda disabled={k === filas.length - 1} onClick={() => mueve(k, k + 1)} />
                </span>
              </div>
            );
          })}
          {error && <p className="error" role="alert">{error}</p>}
          {filas.length > 0 && (
            <div className="fila acciones-sesion">
              <Accion ico="listo" principal titulo="Guardar" texto={nombre.trim() ? undefined : "Ponle antes un nombre"} onClick={() => form.current?.requestSubmit()} />
              <Accion ico="empezar" titulo={nombre.trim() ? "Guardar y empezar" : "Empezar sin guardar"} onClick={() => (nombre.trim() ? guardar(() => empezar(items)) : empezar(items))} />
              {sesion.id && <Borrar icono que="la sesión" si={() => void invoke("delete_session", { userId: user.id, id: sesion.id }).then(cerrar)} />}
            </div>
          )}
        </div>
        <div>
          <Filtros f={f} />
          <Nada f={f} />
          <div className="fichas">
            {f.lista.map((e) => {
              // Cada ejercicio, una vez: para hacer más, más series. Tocar uno que ya está lo quita.
              const esta = filas.some((x) => x.i.exercise === e.id);
              return (
                <button type="button" key={e.id} aria-pressed={esta} className={esta ? "en-sesion" : ""} onClick={() => pon((l) => (l.some((x) => x.i.exercise === e.id) ? l.filter((x) => x.i.exercise !== e.id) : [...l, { c: claves++, i: nuevo(e) }]))}>
                  <Figura id={e.id} /><b>{e.name}</b><span className="soft">{esta ? "✓ En la sesión · tocar para quitar" : "Añadir"}</span>
                </button>
              );
            })}
          </div>
        </div>
      </div>
    </form>
  );
}
