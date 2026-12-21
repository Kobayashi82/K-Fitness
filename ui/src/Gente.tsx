import { useState } from "react";
import { type Amigo, type Animado, type Caminos, type EstadoGrupo, coincide, diaCorto, frase, hace, invoke, num, type User, usar } from "./api";
import { useRecuerda } from "./recuerda";
import { Avatar, lugar, Cara, cara } from "./Avatares";
import { useAtras } from "./atras";
import { NuestroCamino } from "./Caminos";
import { Accion, Ayuda } from "./platos";
import { BuscaLogros } from "./Progreso";
import { Elegir } from "./Combo";
import Grafica from "./Grafica";
import type { Vista } from "./Menu";

type Datos = { friends: Amigo[]; cheered: Animado[]; groups: EstadoGrupo[]; roads: Caminos; icon: string; photo: string | null; error: string; connected: boolean };
type Sem = { km: number; steps: number; minutes: number; sessions: number };
/** Un día: lo mío siempre; lo suyo, si lo ha mandado (solo manda los 14 últimos y aquí se van guardando). */
type Dia = { date: string; mine: { km: number; steps: number; minutes: number }; theirs: { km: number; steps: number; minutes: number | null } | null };
/** Un logro suyo: conseguido (`theirs`, su día) o por conseguir (`now` de `target`). `mine`: si también es mío, mi día. */
type Suyo = { id: string; group: string; title: string; icon: string; theirs: string | null; mine: string | null; now: number; target: number; unit: string; /** Qué hay que hacer; vacío si su programa no lo manda. */ desc: string };
type Copia = { exercise: string; sets: number; amount: number; rest: number };
type Todo = {
  weeks: { from: string; mine: Sem | null; theirs: Sem | null; days: Dia[] }[]; stats: boolean;
  goals: { shared: boolean; list: Suyo[] };
  weight: [string, number][]; pressure: [string, number, number][]; waist: [string, number][]; copies: Copia[][];
};
export const COLORES = ["var(--peso)", "var(--comida)", "var(--fuerza)", "#e6b8ff"];

/** Abre la pantalla de una persona, desde cualquier sitio. */
export const verGente = (id: string, ver: (v: Vista) => void) => (localStorage.setItem("gente", id), ver("gente"));

/** Con quién camino: lo que comparte cada uno, al lado de lo mío. */
export default function Gente({ user, ver, ajustes }: { user: User; ver: (v: Vista) => void; ajustes: () => void }) {
  const { data: d, pedir } = usar<Datos>("get_share", { userId: user.id }, 5000);
  const [quien, setQuien] = useState(localStorage.getItem("gente") ?? "");
  const [grupo, setGrupo] = useState(localStorage.getItem("grupo") ?? "");
  if (!d) return null;
  // Los grupos que se ven y tienen a alguien: con más de uno, se elige cuál (o todos).
  const grupos = d.groups.filter((g) => d.friends.some((f) => f.groups.includes(g.id)));
  const g = grupos.find((x) => x.id === grupo);
  const gente = g ? d.friends.filter((f) => f.groups.includes(g.id)) : d.friends;
  const i = Math.max(0, gente.findIndex((f) => f.id === quien));
  const a = gente[i];
  // El color de cada uno es el mismo en todos los grupos y en el mapa.
  const color = (f: Amigo) => COLORES[Math.max(0, d.friends.indexOf(f)) % COLORES.length];
  if (!a) return (
    <>
      <h1>Juntos</h1>
      <p className="soft baja">{d.error ? frase(d.error) : d.connected ? "Estás conectado. Cuando entre alguien más con el mismo código, saldrá aquí." : "Camina con tu familia o tus amigos, cada uno con su programa."}</p>
      {!d.connected && <div className="fila"><button className="go" onClick={ajustes}>Configurarlo</button></div>}
    </>
  );
  const elige = (id: string) => (localStorage.setItem("gente", id), setQuien(id));
  const eligeGrupo = (id: string) => (localStorage.setItem("grupo", id), setGrupo(id));
  return (
    <>
      {d.error && <p className="error">{frase(d.error)}</p>}
      {grupos.length > 1 && <div className="filtros grupos-juntos" role="group" aria-label="Grupo">{[{ id: "", name: "Todos" }, ...grupos].map((x) => <button key={x.id} aria-pressed={(g?.id ?? "") === x.id} onClick={() => eligeGrupo(x.id)}>{x.name}</button>)}</div>}
      {gente.length > 1 && <div className="filtros">{gente.map((f) => <button key={f.id} aria-pressed={f === a} onClick={() => elige(f.id)}><Cara icono={cara(f)} /> {f.name}</button>)}</div>}
      <Persona key={a.id} a={a} user={user} color={color(a)} grupos={d.groups.filter((x) => a.groups.includes(x.id)).map((x) => x.name)} animado={d.cheered.find((c) => c.id === a.id)} ver={ver} />
      <NuestroCamino key={`c${a.id}`} c={d.roads.list.find((c) => c.id === a.id)} a={a} user={user} color={color(a)} icono={d.photo || d.icon} pedir={pedir} />
      <Detalle key={`d${a.id}`} a={a} user={user} color={color(a)} />
    </>
  );
}

function Persona({ a, color, grupos, animado, ver }: { a: Amigo; user: User; color: string; grupos: string[]; animado?: Animado; ver: (v: Vista) => void }) {
  const donde = a.stops.length > 1 ? lugar(a.stops, a.km) : "";
  return (
    <section className="bloque persona">
      <Avatar icono={cara(a)} color={color} />
      <div>
        <h1>{a.name}</h1>
        {grupos.length > 0 && <p className="soft">{grupos.join(" · ")}</p>}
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
  const nada = !a.exercise.length && !a.food.length && !a.routines.length && !t.stats && !t.goals.shared && !t.weight.length && !t.pressure.length && !t.waist.length;
  if (nada) return <p className="soft baja">{a.name} no comparte nada más por ahora.</p>;
  return (
    <>
      {(a.exercise.length > 0 || a.food.length > 0 || a.routines.length > 0 || a.activeDays.length > 0) && (
        <div className="listas su-dia">
          <section><h2>Hoy</h2>
            {a.exercise.length ? a.exercise.map((x, i) => <p key={i} className="linea dos-partes"><span>{x.name}</span><span className="soft">{x.detail}</span></p>) : <p className="soft">Aún no ha hecho ejercicio.</p>}
            {a.food.length > 0 && <><h2 className="sep">Come</h2>{a.food.map((x, i) => <p key={i} className="linea dos-partes"><span>{x.name}</span><span className="soft">{x.detail}</span></p>)}</>}
          </section>
          <SuSemana a={a} t={t} />
        </div>
      )}
      {t.stats && t.weeks.length > 0 && <Semanas t={t} a={a} color={color} />}
      {t.weight.length > 0 && <><h2 className="sep">Su peso</h2><Grafica clave="gente-peso" titulo={`Peso de ${a.name}`} decimales={2} unidad="kg" series={[{ nombre: "Peso", color, puntos: t.weight.map(([d, v]) => ({ ts: ts(d), v })) }]} /></>}
      {t.waist.length > 0 && <><h2 className="sep">Su cintura</h2><Grafica clave="gente-cintura" titulo={`Cintura de ${a.name}`} decimales={1} unidad="cm" series={[{ nombre: "Cintura", color, puntos: t.waist.map(([d, v]) => ({ ts: ts(d), v })) }]} /></>}
      {t.pressure.length > 0 && <><h2 className="sep">Su tensión</h2><Grafica clave="gente-tension" titulo={`Tensión de ${a.name}`} unidad="mmHg" limites={[{ v: 135, texto: "135", color: "var(--peso)", zona: true }, { v: 85, texto: "85", color: "var(--comida)" }]} series={[{ nombre: "Alta (SYS)", color: "var(--peso)", puntos: t.pressure.map(([d, v]) => ({ ts: ts(d), v })) }, { nombre: "Baja (DIA)", color: "var(--comida)", puntos: t.pressure.map(([d, , v]) => ({ ts: ts(d), v })) }]} /></>}
      {t.goals.shared && <Logros t={t} a={a} />}
    </>
  );
}

/** Su semana de lunes a domingo: un cuadrito por día, verde si se movió; lo que lleva y lo que lleva. */
function SuSemana({ a, t }: { a: Amigo; t: Todo }) {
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
    </section>
  );
}

const MEDIDAS = [["km", "Kilómetros"], ["steps", "Pasos"], ["minutes", "Minutos"]] as const;

/** Las últimas semanas, los dos lado a lado. Al pasar el ratón o tocar una semana, su burbuja; con un clic, sus días. */
function Semanas({ t, a, color }: { t: Todo; a: Amigo; color: string }) {
  const [que, setQue] = useRecuerda<(typeof MEDIDAS)[number][0]>("gente-medida", "km", (v) => MEDIDAS.some(([k]) => k === v));
  const [sobre, setSobre] = useState<number>();
  const [abierta, setAbierta] = useState<number>();
  useAtras(abierta !== undefined, () => setAbierta(undefined));
  const n = t.weeks.length;
  const semana = abierta === undefined ? undefined : t.weeks[abierta];
  const medida = que;
  const texto = (v: number) => (medida === "km" ? `${num(v)} km` : medida === "steps" ? `${v.toLocaleString("es")} pasos` : `${v} min`);
  const nombreSemana = (i: number) => (i === n - 1 ? "Esta semana" : `Semana del ${diaCorto(t.weeks[i].from)}`);
  const filtros = <div className="filtros">{MEDIDAS.map(([k, nombre]) => <button key={k} aria-pressed={medida === k} onClick={() => setQue(k)}>{nombre}</button>)}</div>;
  if (semana) {
    const md = que;
    // Sus minutos de cada día, solo si su programa los manda (Weight Tracker desde el 2026-12-18).
    const suyo = (d: Dia) => d.theirs?.[md] ?? null;
    // Siempre los 7, de lunes a domingo: los que aún no han llegado, vacíos.
    const dias: (Dia & { luego?: boolean })[] = Array.from({ length: 7 }, (_, i) => {
      const f = new Date(`${semana.from}T12:00`);
      f.setDate(f.getDate() + i);
      const date = `${f.getFullYear()}-${String(f.getMonth() + 1).padStart(2, "0")}-${String(f.getDate()).padStart(2, "0")}`;
      return semana.days.find((d) => d.date === date) ?? { date, mine: { km: 0, steps: 0, minutes: 0 }, theirs: null, luego: true };
    });
    const max = Math.max(1, ...dias.flatMap((d) => [d.mine[md], suyo(d) ?? 0]));
    const suma = (f: (d: Dia) => number) => dias.reduce((s, d) => s + f(d), 0);
    const yo = suma((d) => d.mine[md]);
    const el = suma((d) => suyo(d) ?? 0);
    const sinLoSuyo = semana.days.every((d) => suyo(d) === null);
    const etiqueta = (d: string) => new Date(`${d}T12:00`).toLocaleDateString("es", { weekday: "short", day: "numeric" }).replace(".", "");
    return (
      <section className="bloque semanas">
        <div className="cab"><div className="titulo-atras"><Accion ico="atras" titulo="Todas las semanas" donde="abajo" onClick={() => (setAbierta(undefined), setSobre(undefined))} /><h2>{nombreSemana(abierta!)}</h2></div>{filtros}</div>
        <div className="pares dias" role="img" aria-label={`${nombreSemana(abierta!)}, día a día: tú ${texto(yo)} y ${a.name} ${texto(el)}`} onPointerLeave={(e) => e.pointerType === "mouse" && setSobre(undefined)}>
          {dias.map((d, i) => (
            <div key={d.date} className={`${sobre === i ? "sobre" : ""} ${d.luego ? "por-llegar" : ""}`} onPointerEnter={() => !d.luego && setSobre(i)} onPointerDown={() => !d.luego && setSobre(i)}>
              <span><i style={{ height: `${(d.mine[md] / max) * 100}%`, background: "var(--cardio)" }} /><i style={{ height: `${((suyo(d) ?? 0) / max) * 100}%`, background: color }} /></span>
              <small>{etiqueta(d.date)}</small>
              {sobre === i && (
                <span className={`burbuja ${i >= 5 ? "a-la-izq" : i <= 1 ? "a-la-dcha" : ""}`}>
                  <b>{new Date(`${d.date}T12:00`).toLocaleDateString("es", { weekday: "long", day: "numeric", month: "long" })}</b>
                  <span><i style={{ background: "var(--cardio)" }} />Tú: {texto(d.mine[md])}</span>
                  <span><i style={{ background: color }} />{a.name}: {suyo(d) !== null ? texto(suyo(d)!) : "sin datos"}</span>
                </span>
              )}
            </div>
          ))}
        </div>
        <p className="leyenda"><span><i style={{ background: "var(--cardio)" }} />Tú: {texto(yo)}</span><span><i style={{ background: color }} />{a.name}: {sinLoSuyo ? "sin datos de esos días" : texto(el)}</span></p>
        {sinLoSuyo && <p className="soft">{semana.days.some((d) => d.theirs) ? `${a.name} aún no mandaba sus minutos de cada día.` : `${a.name} solo manda sus 14 últimos días. Desde ahora se van guardando aquí, así que con el tiempo se verán también las semanas de atrás.`}</p>}
      </section>
    );
  }
  const max = Math.max(1, ...t.weeks.flatMap((w) => [w.mine?.[que] ?? 0, w.theirs?.[que] ?? 0]));
  const ultima = t.weeks.at(-1)!;
  return (
    <section className="bloque semanas">
      <div className="cab"><h2>Semana a semana</h2>{filtros}</div>
      <div className="pares" role="img" aria-label={`Esta semana, tú ${texto(ultima.mine?.[que] ?? 0)} y ${a.name} ${texto(ultima.theirs?.[que] ?? 0)}`} onPointerLeave={(e) => e.pointerType === "mouse" && setSobre(undefined)}>
        {t.weeks.map((w, i) => (
          <div key={w.from} className={`abre ${sobre === i ? "sobre" : ""}`} title="Ver sus días" onPointerEnter={() => setSobre(i)} onPointerDown={() => setSobre(i)} onClick={() => (setAbierta(i), setSobre(undefined))}>
            <span><i style={{ height: `${((w.mine?.[que] ?? 0) / max) * 100}%`, background: "var(--cardio)" }} /><i style={{ height: `${((w.theirs?.[que] ?? 0) / max) * 100}%`, background: color }} /></span>
            <small>{diaCorto(w.from)}</small>
            {sobre === i && (
              <span className={`burbuja ${i > n * 0.7 ? "a-la-izq" : i < n * 0.3 ? "a-la-dcha" : ""}`}>
                <b>{nombreSemana(i)}</b>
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

type Orden = "temas" | "fecha" | "avance";
const ORDENES: Record<Orden, string> = { temas: "Por temas", fecha: "Más recientes", avance: "Más avanzados" };
/** Como en mi pantalla de logros: qué se ve y cómo se puede ordenar; el primero, el de por defecto. */
const FILTROS: [string, (m: Suyo) => boolean, Orden[]][] = [
  ["Todos", () => true, ["temas", "fecha", "avance"]],
  ["Conseguidos", (m) => !!m.theirs, ["fecha", "temas"]],
  ["Por conseguir", (m) => !m.theirs, ["avance", "temas"]],
  ["Los dos", (m) => !!m.theirs && !!m.mine, ["fecha", "temas"]],
];

/** Sus logros, igual que mi pantalla de logros: resumen, filtros, orden y por temas. */
function Logros({ t, a }: { t: Todo; a: Amigo }) {
  const [filtro, setFiltro] = useRecuerda("gente-logros-filtro", 0, (i) => i in FILTROS);
  const [orden, setOrden] = useRecuerda<Orden | "">("gente-logros-orden", "");
  const [busca, setBusca] = useState("");
  const todos = t.goals.list;
  const l = busca.trim() ? todos.filter((m) => coincide(busca, m.title, m.desc, m.group)) : todos;
  const van = todos.filter((m) => m.theirs).length;
  const juntos = todos.filter((m) => m.theirs && m.mine).length;
  const ultimo = todos.filter((m) => m.theirs).sort((x, y) => y.theirs!.localeCompare(x.theirs!))[0];
  const valor = (m: Suyo, v: number) => (m.unit === "km" ? num(v, v % 1 ? 1 : 0) : Math.floor(v).toLocaleString("es"));
  const avance = (m: Suyo) => (m.theirs ? -1 : m.now / m.target);
  const [, vale, ordenes] = FILTROS[filtro];
  const como = orden && ordenes.includes(orden) ? orden : ordenes[0];
  const lista = l.filter(vale);
  const enFila = [...lista].sort(como === "fecha" ? (x, y) => (y.theirs ?? "").localeCompare(x.theirs ?? "") || avance(y) - avance(x) : (x, y) => avance(y) - avance(x) || (y.theirs ?? "").localeCompare(x.theirs ?? ""));
  const cerca = busca.trim() ? [] : l.filter((m) => !m.theirs && m.now > 0).sort((x, y) => y.now / y.target - x.now / x.target).slice(0, 3);
  const ficha = (m: Suyo) => (
    <div key={m.id} className={`con-ayuda ${m.theirs ? "si" : ""}`} tabIndex={0} aria-description={m.desc || undefined}>
      {m.desc && <Ayuda titulo={m.title} texto={m.desc} />}
      <span className="icono" aria-hidden>{m.icon}</span>
      <div><b>{m.title}</b>
        {m.theirs
          ? <span className="soft">{diaCorto(m.theirs)}{m.mine && <strong className="tambien">Tú también, {diaCorto(m.mine)}</strong>}</span>
          : <><span className="soft">{valor(m, m.now)} de {valor(m, m.target)}{m.unit && ` ${m.unit}`}</span><span className="avanza"><i style={{ width: `${(m.now / m.target) * 100}%` }} /></span></>}
      </div>
    </div>
  );
  return (
    <>
      <h2 className="sep">Sus logros</h2>
      <div className="bloque resumen-logros">
        <p className="van"><b className="num">{van}</b> {van === 1 ? "logro" : "logros"}<span className="soft">{juntos} {juntos === 1 ? "lo tenéis" : "los tenéis"} los dos</span></p>
        <p className="pie-logros soft"><span>{ultimo && <>El último: {ultimo.icon} {ultimo.title}</>}</span></p>
      </div>
      <div className="preparar">
        <div className="filtros">{FILTROS.map(([n, f], i) => <button key={n} aria-pressed={i === filtro} onClick={() => setFiltro(i)}>{n} ({l.filter(f).length})</button>)}</div>
        <Elegir etiqueta="Orden de los logros" valor={como} opciones={ordenes.map((o) => ({ valor: o, texto: ORDENES[o] }))} cambia={(o) => setOrden(o as Orden)} />
      </div>
      <BuscaLogros que={busca} cambia={setBusca} />
      {busca.trim() && !lista.length && <p className="soft">Ningún logro con «{busca.trim()}».</p>}
      {!(busca.trim() && !lista.length) && como !== "temas" && (enFila.length ? <div className="logros">{enFila.map(ficha)}</div> : <p className="soft">{filtro === 1 ? `${a.name} aún no tiene ninguno.` : filtro === 2 ? `${a.name} no manda los que le faltan.` : filtro === 3 ? "Aún no tenéis ninguno los dos." : "Ninguno por ahora."}</p>)}
      {como === "temas" && filtro === 0 && cerca.length > 0 && <><h2 className="sep">Los que tiene más cerca</h2><div className="logros">{cerca.map(ficha)}</div></>}
      {como === "temas" && !lista.length && !busca.trim() && <p className="soft">{filtro === 2 ? `${a.name} no manda los que le faltan.` : filtro === 3 ? "Aún no tenéis ninguno los dos." : `${a.name} aún no tiene ninguno.`}</p>}
      {como === "temas" && [...new Set(lista.map((m) => m.group))].map((g) => {
        const suyos = l.filter((m) => m.group === g);
        return <section key={g}><h2 className="sep">{g} <span className="soft">{suyos.filter((m) => m.theirs).length} conseguidos</span></h2><div className="logros">{suyos.filter(vale).map(ficha)}</div></section>;
      })}
    </>
  );
}
