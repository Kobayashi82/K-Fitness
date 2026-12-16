import { type FormEvent, useState } from "react";
import { type Amigo, type Animado, diaCorto, frase, hace, invoke, num, type User, usar } from "./api";
import { Avatar, lugar } from "./Avatares";
import Grafica from "./Grafica";
import type { Vista } from "./Menu";

type Datos = { friends: Amigo[]; cheered: Animado[]; error: string; connected: boolean };
type Sem = { km: number; steps: number; minutes: number; sessions: number };
type DeLosDos = { title: string; icon: string; mine: string | null; theirs: string | null };
type Copia = { exercise: string; sets: number; amount: number; rest: number };
type Todo = {
  weeks: { from: string; mine: Sem | null; theirs: Sem | null }[]; stats: boolean;
  goals: { shared: boolean; both: DeLosDos[]; theirs: DeLosDos[]; mine: DeLosDos[] };
  weight: [string, number][]; pressure: [string, number, number][]; copies: Copia[][];
};
export const COLORES = ["var(--peso)", "var(--comida)", "var(--fuerza)", "#e6b8ff"];

/** Abre la pantalla de una persona, desde cualquier sitio. */
export const verGente = (id: string, ver: (v: Vista) => void) => (sessionStorage.setItem("gente", id), ver("gente"));

/** Con quién camino: lo que comparte cada uno, al lado de lo mío. */
export default function Gente({ user, ver, ajustes }: { user: User; ver: (v: Vista) => void; ajustes: () => void }) {
  const { data: d } = usar<Datos>("get_share", { userId: user.id }, 5000);
  const [quien, setQuien] = useState(sessionStorage.getItem("gente") ?? "");
  if (!d) return null;
  const i = Math.max(0, d.friends.findIndex((f) => f.id === quien));
  const a = d.friends[i];
  if (!a) return (
    <>
      <h1>Tu gente</h1>
      <p className="soft baja">{d.error ? frase(d.error) : d.connected ? "Estás conectado. Cuando entre alguien más con el mismo código, saldrá aquí." : "Camina con tu familia, cada uno con su programa."}</p>
      {!d.connected && <div className="fila"><button className="go" onClick={ajustes}>Configurarlo</button></div>}
    </>
  );
  const elige = (id: string) => (sessionStorage.setItem("gente", id), setQuien(id));
  return (
    <>
      {d.error && <p className="error">{frase(d.error)}</p>}
      {d.friends.length > 1 && <div className="filtros">{d.friends.map((f) => <button key={f.id} aria-pressed={f === a} onClick={() => elige(f.id)}>{f.icon} {f.name}</button>)}</div>}
      <Persona key={a.id} a={a} user={user} color={COLORES[i % COLORES.length]} animado={d.cheered.find((c) => c.id === a.id)} ver={ver} />
      <Detalle key={`d${a.id}`} a={a} user={user} color={COLORES[i % COLORES.length]} />
    </>
  );
}

function Persona({ a, color, animado, ver }: { a: Amigo; user: User; color: string; animado?: Animado; ver: (v: Vista) => void }) {
  const donde = a.stops.length > 1 ? lugar(a.stops, a.km) : "";
  return (
    <section className="bloque persona">
      <Avatar icono={a.icon} color={color} />
      <div>
        <h1>{a.name}</h1>
        <p>{a.routeName}, kilómetro {num(a.km)}{donde && <span className="soft">, {donde}</span>}</p>
        <p className="soft">{a.todaySteps > 0 && `${a.todaySteps.toLocaleString("es")} pasos hoy. `}{hace(a.updated) && `Visto: ${hace(a.updated).toLowerCase()}`}</p>
        {animado && <p className="soft">👏 Te ha animado {hace(animado.at).toLowerCase()}</p>}
      </div>
      <div className="fila"><Animo a={a} debe={!!animado?.show} /><button className="go b" onClick={() => ver("ruta")}>Ver en el mapa</button></div>
    </section>
  );
}

export function Animo({ a, debe }: { a: Amigo; debe: boolean }) {
  const [si, setSi] = useState(false);
  return <button className="go" disabled={si} onClick={() => invoke("cheer", { to: a.id }).then(() => (setSi(true), setTimeout(() => setSi(false), 60000)))}>{si ? "Enviado" : debe ? "Devolvérselo" : "Animar"}</button>;
}

function Detalle({ a, user, color }: { a: Amigo; user: User; color: string }) {
  const { data: t, error } = usar<Todo>("get_friend", { userId: user.id, id: a.id }, 30000);
  if (error) return <p className="error">{frase(error)}</p>;
  if (!t) return null;
  const ts = (d: string) => new Date(`${d}T12:00`).getTime() / 1000;
  const nada = !a.exercise.length && !a.food.length && !a.routines.length && !t.stats && !t.goals.shared && !t.weight.length && !t.pressure.length;
  if (nada) return <p className="soft baja">{a.name} no comparte nada más por ahora.</p>;
  return (
    <>
      {(a.exercise.length > 0 || a.food.length > 0 || a.routines.length > 0 || a.activeDays.length > 0) && (
        <div className="listas su-dia">
          <section><h2>Hoy</h2>
            {a.exercise.length ? a.exercise.map((x, i) => <p key={i} className="linea dos-partes"><span>{x.name}</span><span className="soft">{x.detail}</span></p>) : <p className="soft">Aún no ha hecho ejercicio.</p>}
            {a.food.length > 0 && <><h2 className="sep">Come</h2>{a.food.map((x, i) => <p key={i} className="linea dos-partes"><span>{x.name}</span><span className="soft">{x.detail}</span></p>)}</>}
          </section>
          <SuSemana a={a} t={t} user={user} />
        </div>
      )}
      {t.stats && t.weeks.length > 0 && <Semanas t={t} a={a} color={color} />}
      {t.weight.length > 0 && <><h2 className="sep">Su peso</h2><Grafica titulo={`Peso de ${a.name}`} decimales={2} unidad="kg" series={[{ nombre: "Peso", color, puntos: t.weight.map(([d, v]) => ({ ts: ts(d), v })) }]} /></>}
      {t.pressure.length > 0 && <><h2 className="sep">Su tensión</h2><Grafica titulo={`Tensión de ${a.name}`} unidad="mmHg" limites={[{ v: 135, texto: "135", color: "var(--peso)", zona: true }, { v: 85, texto: "85", color: "var(--comida)" }]} series={[{ nombre: "Alta (SYS)", color: "var(--peso)", puntos: t.pressure.map(([d, v]) => ({ ts: ts(d), v })) }, { nombre: "Baja (DIA)", color: "var(--comida)", puntos: t.pressure.map(([d, , v]) => ({ ts: ts(d), v })) }]} /></>}
      {t.goals.shared && <Logros t={t} a={a} />}
    </>
  );
}

/** Su semana de lunes a domingo: un cuadrito por día, verde si se movió; lo que lleva y, debajo, sus rutinas para copiarlas. */
function SuSemana({ a, t, user }: { a: Amigo; t: Todo; user: User }) {
  const [rutinas, verRutinas] = useState(false);
  const hoy = new Date();
  hoy.setHours(12, 0, 0, 0);
  const lunes = new Date(hoy);
  lunes.setDate(hoy.getDate() - ((hoy.getDay() + 6) % 7));
  const dias = Array.from({ length: 7 }, (_, i) => { const d = new Date(lunes); d.setDate(lunes.getDate() + i); return d; });
  const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  const activo = new Set(a.activeDays);
  const llevan = dias.filter((d) => d <= hoy && activo.has(iso(d))).length;
  const esta = t.weeks.at(-1)?.theirs;
  return (
    <section className="su-semana"><h2>Su semana</h2>
      <div className="dias-semana">{dias.map((d) => {
        const clase = d > hoy ? "futuro" : activo.has(iso(d)) ? "si" : "no";
        return <span key={iso(d)} className={`${clase} ${iso(d) === iso(hoy) ? "hoy" : ""}`} title={`${d.toLocaleDateString("es", { weekday: "long", day: "numeric" })}: ${clase === "si" ? "se movió" : clase === "no" ? "sin ejercicio" : "aún no ha llegado"}`}><small>{d.toLocaleDateString("es", { weekday: "short" }).replace(".", "").slice(0, 2)}</small><b>{d.getDate()}</b></span>;
      })}</div>
      <p className="cifras-semana"><b className="num">{llevan}</b> {llevan === 1 ? "día activo" : "días activos"}{esta && <> · <b className="num">{num(esta.km)}</b> km · <b className="num">{esta.minutes}</b> min</>}</p>
      {a.routines.length > 0 && (rutinas
        ? a.routines.map((r, i) => <Rutina key={i} nombre={r.name} detalle={r.detail} items={t.copies[i] ?? []} de={a.name} user={user} />)
        : <button className="enlace ver-rutinas" onClick={() => verRutinas(true)}>{a.routines.length === 1 ? "Copiar su rutina" : `Copiar una de sus ${a.routines.length} rutinas`}</button>)}
    </section>
  );
}

/** Una rutina suya, que se puede copiar a mis sesiones. */
function Rutina({ nombre, detalle, items, de, user }: { nombre: string; detalle: string; items: Copia[]; de: string; user: User }) {
  const [como, setComo] = useState<string>();
  const [msg, setMsg] = useState("");
  const copia = (e: FormEvent) => {
    e.preventDefault();
    invoke("save_session", { userId: user.id, session: { id: null, name: como!.trim(), items } }).then(() => (setComo(undefined), setMsg("Copiada: la tienes en Ejercicio, con tus sesiones.")), (x) => setMsg(frase(String(x))));
  };
  return (
    <div className="rutina">
      <p><b>{nombre}</b></p>
      <p className="soft">{detalle}</p>
      {como !== undefined ? (
        <form className="fila" onSubmit={copia}>
          <label>Nombre<input required autoFocus maxLength={60} value={como} onChange={(e) => setComo(e.target.value)} /></label>
          <button className="go">Guardar</button><button type="button" className="enlace dentro" onClick={() => setComo(undefined)}>Cancelar</button>
        </form>
      ) : items.length > 0 && <button className="go b chico" onClick={() => (setMsg(""), setComo(`${nombre} de ${de}`.slice(0, 60)))}>Copiar</button>}
      {msg && <p className="soft" role="status">{msg}</p>}
    </div>
  );
}

const MEDIDAS = [["km", "Kilómetros"], ["steps", "Pasos"], ["minutes", "Minutos"]] as const;

/** Las últimas semanas, los dos lado a lado. Al pasar el ratón o tocar una semana, su burbuja. */
function Semanas({ t, a, color }: { t: Todo; a: Amigo; color: string }) {
  const [que, setQue] = useState<(typeof MEDIDAS)[number][0]>("km");
  const [sobre, setSobre] = useState<number>();
  const max = Math.max(1, ...t.weeks.flatMap((w) => [w.mine?.[que] ?? 0, w.theirs?.[que] ?? 0]));
  const texto = (v: number) => (que === "km" ? `${num(v)} km` : que === "steps" ? `${v.toLocaleString("es")} pasos` : `${v} min`);
  const ultima = t.weeks.at(-1)!;
  const n = t.weeks.length;
  return (
    <section className="bloque semanas">
      <div className="cab"><h2>Semana a semana</h2><div className="filtros">{MEDIDAS.map(([k, nombre]) => <button key={k} aria-pressed={que === k} onClick={() => setQue(k)}>{nombre}</button>)}</div></div>
      <div className="pares" role="img" aria-label={`Esta semana, tú ${texto(ultima.mine?.[que] ?? 0)} y ${a.name} ${texto(ultima.theirs?.[que] ?? 0)}`} onPointerLeave={(e) => e.pointerType === "mouse" && setSobre(undefined)}>
        {t.weeks.map((w, i) => (
          <div key={w.from} className={sobre === i ? "sobre" : ""} onPointerEnter={() => setSobre(i)} onPointerDown={() => setSobre(i)}>
            <span><i style={{ height: `${((w.mine?.[que] ?? 0) / max) * 100}%`, background: "var(--cardio)" }} /><i style={{ height: `${((w.theirs?.[que] ?? 0) / max) * 100}%`, background: color }} /></span>
            <small>{diaCorto(w.from)}</small>
            {sobre === i && (
              <span className={`burbuja ${i > n * 0.7 ? "a-la-izq" : i < n * 0.3 ? "a-la-dcha" : ""}`}>
                <b>{i === n - 1 ? "Esta semana" : `Semana del ${diaCorto(w.from)}`}</b>
                <span><i style={{ background: "var(--cardio)" }} />Tú: {texto(w.mine?.[que] ?? 0)}</span>
                <span><i style={{ background: color }} />{a.name}: {texto(w.theirs?.[que] ?? 0)}</span>
              </span>
            )}
          </div>
        ))}
      </div>
      <p className="leyenda"><span><i style={{ background: "var(--cardio)" }} />Tú: {texto(ultima.mine?.[que] ?? 0)} esta semana</span><span><i style={{ background: color }} />{a.name}: {texto(ultima.theirs?.[que] ?? 0)}</span></p>
    </section>
  );
}

function Logros({ t, a }: { t: Todo; a: Amigo }) {
  const grupos: ["both" | "theirs" | "mine", string][] = [["both", "Los tenéis los dos"], ["theirs", `Solo ${a.name}`], ["mine", "Solo tú"]];
  const [cual, setCual] = useState<"both" | "theirs" | "mine">("theirs");
  const [todos, setTodos] = useState(false);
  const l = t.goals[cual];
  return (
    <>
      <h2 className="sep">Logros</h2>
      <div className="filtros">{grupos.map(([k, n]) => <button key={k} aria-pressed={cual === k} onClick={() => (setCual(k), setTodos(false))}>{n} ({t.goals[k].length})</button>)}</div>
      {l.length === 0 && <p className="soft baja">Ninguno por ahora.</p>}
      <div className="logros">
        {l.slice(0, todos ? undefined : 9).map((g, i) => (
          <div key={i} className="si"><span className="icono" aria-hidden>{g.icon}</span>
            <div><b>{g.title}</b><span className="soft">{[g.theirs && (cual === "both" ? `${a.name}, ${diaCorto(g.theirs)}` : diaCorto(g.theirs)), g.mine && (cual === "both" ? `tú, ${diaCorto(g.mine)}` : diaCorto(g.mine))].filter(Boolean).join(" · ")}</span></div></div>
        ))}
      </div>
      {!todos && l.length > 9 && <button className="enlace" onClick={() => setTodos(true)}>Ver los {l.length - 9} que faltan</button>}
    </>
  );
}
