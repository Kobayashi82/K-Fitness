import { useState } from "react";
import { Elegir } from "./Combo";
import { diaCorto, type Ejercicio, type Logro, type Meta, num, OTROS, type Progreso as Datos, rato, type Silla, type User, usar } from "./api";

const PERIODOS = [[30, "Mes", "el mes anterior"], [365, "Año", "el año anterior"], [0, "Todo", ""]] as const;
const SEMANA = ["L", "M", "X", "J", "V", "S", "D"];
const DIAS = ["los lunes", "los martes", "los miércoles", "los jueves", "los viernes", "los sábados", "los domingos"];
const MOMENTOS = ["por la mañana", "por la tarde", "por la noche"];
const veces = (n: number) => `${n} ${n === 1 ? "vez" : "veces"}`;
const series = (n: number) => `${n} ${n === 1 ? "serie" : "series"}`;

/** Diferencia con el periodo anterior, ya escrita. */
function Cambio({ v, antes, texto, que }: { v: number; antes?: number; texto: (n: number) => string; que: string }) {
  if (antes === undefined || !que) return null;
  const d = v - antes;
  const t = texto(Math.abs(d));
  return <p className="soft cambia">{t === texto(0) ? `Igual que ${que}` : `${t} ${d > 0 ? "más" : "menos"} que ${que}`}</p>;
}

/** Las dos caras de la página: estadísticas y logros. */
function Caras({ logros, ver }: { logros: boolean; ver: (v: "progreso" | "logros") => void }) {
  return (
    <div className="filtros caras">
      <button aria-pressed={!logros} onClick={() => ver("progreso")}>Estadísticas</button>
      <button aria-pressed={logros} onClick={() => ver("logros")}>Logros</button>
    </div>
  );
}

export default function Progreso({ user, logros, recien, ver }: { user: User; logros: boolean; recien: string[]; ver: (v: "progreso" | "logros") => void }) {
  return <><h1>Progreso</h1><Caras logros={logros} ver={ver} />{logros ? <Logros key={recien.join()} user={user} recien={recien} /> : <Estadisticas user={user} />}</>;
}

function Estadisticas({ user }: { user: User }) {
  const [dias, setDias] = useState(30);
  const [todos, setTodos] = useState(false);
  const { data: d, error } = usar<Datos>("get_progress", { userId: user.id, days: dias });
  const { data: ej } = usar<Ejercicio[]>("get_exercises");
  if (error) return <p className="error">{error}</p>;
  if (!d || !ej) return null;
  const de = new Map(ej.map((e) => [e.id, e]));
  const nombre = (k: string) => de.get(k)?.name ?? OTROS[k] ?? k;
  const que = PERIODOS.find((p) => p[0] === dias)![2];
  const { totals: t, before: a } = d;
  const maxVeces = d.kinds[0]?.times ?? 1;
  const maxZona = Math.max(1, ...d.zones.map((z) => z.sets));
  const olvidada = d.zones.filter((z) => z.ago === null || z.ago > 10);
  const mejor = (l: number[]) => l.indexOf(Math.max(...l));
  const record = (k: string) => d.records.find((r) => r.kind === k);
  const deEjercicios = d.records.filter((r) => de.has(r.kind)).sort((x, y) => y.date.localeCompare(x.date));
  const sueltos = ([["paseo", "Paseo más largo", (v: number) => `${num(v)} km`], ["rato", "Más tiempo andando", rato], ["semana", "Mejor semana", rato]] as const).filter(([k]) => record(k));
  const cantidad = (k: Datos["kinds"][0]) => {
    const e = de.get(k.kind);
    return e ? `${series(k.sets)}, ${e.unit === "reps" ? `${k.amount} repeticiones` : rato(k.amount)}` : [k.km > 0 && `${num(k.km)} km`, rato(k.seconds)].filter(Boolean).join(", ");
  };
  return (
    <>
      <div className="filtros periodo">{PERIODOS.map(([n, x]) => <button key={n} aria-pressed={dias === n} onClick={() => setDias(n)}>{x}</button>)}</div>
      {t.times === 0 ? <p className="baja">{d.records.length ? "No hay nada apuntado en este tiempo." : "Aquí saldrán tus estadísticas en cuanto hagas el primer ejercicio o el primer paseo."}</p> : (
        <>
          <div className="cuerpo">
            <div><p className="soft">Días activos</p><p className="num">{t.days}</p><Cambio v={t.days} antes={a?.days} texto={String} que={que} /></div>
            <div><p className="soft">Tiempo</p><p className="num">{rato(t.seconds)}</p><Cambio v={t.seconds} antes={a?.seconds} texto={rato} que={que} /></div>
            <div><p className="soft">Andado</p><p className="num">{num(t.km)} km</p><Cambio v={t.km} antes={a?.km} texto={(n) => `${num(n)} km`} que={que} /></div>
            <div><p className="soft">Series</p><p className="num">{t.sets}</p><Cambio v={t.sets} antes={a?.sets} texto={String} que={que} /></div>
          </div>

          <h2 className="sep">Lo que más haces</h2>
          <div className="ranking">
            {d.kinds.slice(0, todos ? undefined : 6).map((k) => (
              <div key={k.kind}><b>{nombre(k.kind)}</b><span>{veces(k.times)}</span>
                <i className={k.kind in OTROS || de.get(k.kind)?.cardio ? "c" : "f"} style={{ width: `${(k.times / maxVeces) * 100}%` }} /><span className="soft">{cantidad(k)}</span></div>
            ))}
          </div>
          {d.kinds.length > 6 && <button className="enlace" onClick={() => setTodos(!todos)}>{todos ? "Ver menos" : `Ver los ${d.kinds.length}`}</button>}

          <h2 className="sep">La tabla, por zonas</h2>
          {d.zones.every((z) => z.sets === 0) ? <p className="bloque">En este tiempo aún no has hecho ningún ejercicio de la tabla: {d.zones.map((z) => z.name.toLowerCase()).join(", ").replace(/, ([^,]*)$/, " y $1")}, sin trabajar. Cardio: {rato(d.cardio)}.</p> : <>
          <div className="ranking">
            {d.zones.map((z) => (
              <div key={z.name}><b>{z.name}</b><span>{series(z.sets)}</span><i className="f" style={{ width: `${(z.sets / maxZona) * 100}%` }} />
                <span className="soft">{z.ago === null ? "Aún sin trabajar" : z.ago === 0 ? "La última, hoy" : z.ago === 1 ? "La última, ayer" : `La última, hace ${z.ago} días`}</span></div>
            ))}
          </div>
          <p className="soft nota">Cardio aparte: {rato(d.cardio)}.{olvidada.length > 0 && olvidada.length < d.zones.length && ` Lo que más falta te hace: ${olvidada.map((z) => z.name.toLowerCase()).join(" y ")}.`}</p></>}
        </>
      )}

      {d.records.length > 0 && (
        <>
          <h2 className="sep">Constancia</h2>
          <div className="cuerpo">
            <div><p className="soft">Racha</p><p className="num">{d.streak} {d.streak === 1 ? "semana" : "semanas"}</p><p className="soft cambia">Con 3 días activos o más</p></div>
            <div><p className="soft">Mejor racha</p><p className="num">{d.best_streak} {d.best_streak === 1 ? "semana" : "semanas"}</p></div>
            {t.times >= 5 && <div className="doble"><p className="soft">Cuándo sueles hacerlo</p><p className="cuando">Sobre todo {DIAS[mejor(d.weekdays)]} y {MOMENTOS[mejor(d.moments)]}</p></div>}
          </div>
          <Calendario dias={d.calendar} />

          <h2 className="sep">Tus récords</h2>
          {sueltos.length > 0 && <div className="cuerpo">{sueltos.map(([k, n, f]) => <div key={k}><p className="soft">{n}</p><p className="num">{f(record(k)!.value)}</p><p className="soft cambia">{k === "semana" && "La del "}{diaCorto(record(k)!.date)}</p></div>)}</div>}
          {deEjercicios.length > 0 && <div className="bloque">{deEjercicios.map((r) => <p key={r.kind} className="linea"><span>{nombre(r.kind)}</span><b>{r.value} {de.get(r.kind)!.unit === "reps" ? (r.value === 1 ? "repetición" : "repeticiones") : "s"}</b><span className="soft">{diaCorto(r.date)}</span></p>)}</div>}
          {deEjercicios.length > 0 && <p className="soft nota">Lo más que has hecho en una sola serie, y cuándo.</p>}
        </>
      )}

      {d.chair && <EnLaSilla s={d.chair} antes={d.chair_before} que={que} />}
    </>
  );
}

function EnLaSilla({ s, antes, que }: { s: Silla; antes: Silla | null; que: string }) {
  return (
    <>
      <h2 className="sep">En la silla</h2>
      <div className="cuerpo">
        <div><p className="soft">Sentado al día</p><p className="num">{rato(s.seconds)}</p><Cambio v={s.seconds} antes={antes?.seconds} texto={rato} que={que} /></div>
        <div><p className="soft">Te levantas al día</p><p className="num">{num(s.stands, 0)} {Math.round(s.stands) === 1 ? "vez" : "veces"}</p><Cambio v={s.stands} antes={antes?.stands} texto={(n) => num(n, 0)} que={que} /></div>
        <div><p className="soft">El rato más largo</p><p className="num">{rato(s.longest)}</p><Cambio v={s.longest} antes={antes?.longest} texto={rato} que={que} /></div>
      </div>
      <p className="soft nota">Las dos primeras son medias de los días en que has usado el PC.</p>
    </>
  );
}

/** Medio año: una columna por semana, una casilla por día. */
function Calendario({ dias }: { dias: [string, number][] }) {
  const nivel = (m: number) => (m === 0 ? 0 : m < 15 ? 1 : m < 30 ? 2 : 3);
  const activos = dias.filter(([, m]) => m > 0).length;
  return (
    <div className="calendario">
      <div className="letras soft" aria-hidden>{SEMANA.map((l) => <span key={l}>{l}</span>)}</div>
      <div className="casillas" role="img" aria-label={`${activos} días activos en el último medio año`}>
        {dias.map(([f, m]) => <i key={f} className={`n${nivel(m)}`} title={`${diaCorto(f)}: ${m ? `${m} min` : "nada"}`} />)}
      </div>
      <p className="soft escala"><span>{diaCorto(dias[0][0])}</span><span>Nada <i className="n0" /><i className="n1" /><i className="n2" /><i className="n3" /> 30 min o más</span></p>
    </div>
  );
}

type Orden = "temas" | "fecha" | "avance";
const ORDENES: Record<Orden, string> = { temas: "Por temas", fecha: "Más recientes", avance: "Más avanzados" };
/** Qué se ve y cómo se puede ordenar; el primero, el de por defecto. */
const FILTROS: [string, (m: Meta) => boolean, Orden[]][] = [
  ["Todos", () => true, ["temas", "fecha", "avance"]],
  ["Conseguidos", (m) => !!m.date, ["fecha", "temas"]],
  ["Por conseguir", (m) => !m.date, ["avance", "temas"]],
];

/** Los conseguidos, con su fecha, y los demás, con lo que falta. `recien`: los del aviso, si se viene de él. */
function Logros({ user, recien }: { user: User; recien: string[] }) {
  const [filtro, setFiltro] = useState(recien.length ? 1 : 0);
  const [orden, setOrden] = useState<Orden>();
  const { data: todos, error } = usar<Meta[]>("get_goals", { userId: user.id });
  if (error) return <p className="error">{error}</p>;
  if (!todos) return null;
  // El de tenerlos todos va en el resumen, no en la lista.
  const corona = todos.find((m) => m.id === "todos");
  const l = todos.filter((m) => m !== corona);
  // Los de las rutas propias son aparte: no cuentan para la corona.
  const todosLos = l.filter((m) => m.group !== "Rutas propias");
  const van = todosLos.filter((m) => m.date).length;
  const ultimo = l.filter((m) => m.date).sort((a, b) => +recien.includes(b.id) - +recien.includes(a.id) || b.date!.localeCompare(a.date!))[0];
  const valor = (m: Meta, v: number) => (m.unit === "km" ? num(v, v % 1 ? 1 : 0) : Math.floor(v).toLocaleString("es"));
  const avance = (m: Meta) => (m.date ? -1 : m.now / m.target);
  const [, vale, ordenes] = FILTROS[filtro];
  const como = orden && ordenes.includes(orden) ? orden : ordenes[0];
  const lista = l.filter(vale);
  const nuevo = (m: Meta) => +recien.includes(m.id);
  const enFila = [...lista].sort(como === "fecha" ? (a, b) => nuevo(b) - nuevo(a) || (b.date ?? "").localeCompare(a.date ?? "") || avance(b) - avance(a) : (a, b) => avance(b) - avance(a) || (b.date ?? "").localeCompare(a.date ?? ""));
  const cerca = l.filter((m) => !m.date && m.now > 0).sort((a, b) => b.now / b.target - a.now / a.target).slice(0, 3);
  const ficha = (m: Meta) => (
    <div key={m.id} className={m.date ? "si" : ""}>
      <span className="icono" aria-hidden>{m.icon}</span>
      <div><b>{m.title}</b>
        {m.date ? <span className="soft">{recien.includes(m.id) && <strong className="recien">Nuevo</strong>}{diaCorto(m.date)}</span> : m.group === "Secretos" ? <span className="soft">Sabrás cuál es cuando lo consigas</span> : !m.unit ? <span className="soft">Aún no</span> : <><span className="soft">{valor(m, m.now)} de {valor(m, m.target)} {m.unit}</span><span className="avanza"><i style={{ width: `${(m.now / m.target) * 100}%` }} /></span></>}
      </div>
    </div>
  );
  return (
    <>
      <div className={`bloque resumen-logros ${corona?.date ? "si" : ""}`}>
        <p className="van"><b className="num">{van}</b> de {todosLos.length} logros<span className="soft">{van === todosLos.length ? "100" : Math.min(99, Math.round((van / todosLos.length) * 100))} %</span></p>
        <div className="linea-logros"><div className="avanza" role="progressbar" aria-label="Logros conseguidos" aria-valuemin={0} aria-valuemax={todosLos.length} aria-valuenow={van}><i style={{ width: `${(van / todosLos.length) * 100}%` }} /></div><span className="icono" title="Todos los logros" aria-hidden>👑</span></div>
        <p className="pie-logros soft"><span>{ultimo && <>El último: {ultimo.icon} {ultimo.title}</>}</span><span>{corona?.date ? <b>Todos los logros, {diaCorto(corona.date)}</b> : "La corona, al tenerlos todos"}</span></p>
      </div>
      <div className="preparar">
        <div className="filtros">{FILTROS.map(([n, f], i) => <button key={n} aria-pressed={i === filtro} onClick={() => setFiltro(i)}>{n} ({l.filter(f).length})</button>)}</div>
        <Elegir etiqueta="Orden de los logros" valor={como} opciones={ordenes.map((o) => ({ valor: o, texto: ORDENES[o] }))} cambia={(o) => setOrden(o as Orden)} />
      </div>
      {como !== "temas" && (enFila.length ? <div className="logros">{enFila.map(ficha)}</div> : <p className="soft">{filtro === 1 ? "Aún no tienes ninguno. El primero está a un kilómetro o a un ejercicio." : "No queda ninguno: los tienes todos."}</p>)}
      {como === "temas" && filtro === 0 && cerca.length > 0 && <><h2 className="sep">Los que tienes más cerca</h2><div className="logros">{cerca.map(ficha)}</div></>}
      {como === "temas" && [...new Set(lista.map((m) => m.group))].map((g) => {
        const suyos = l.filter((m) => m.group === g);
        return <section key={g}><h2 className="sep">{g} <span className="soft">{suyos.filter((m) => m.date).length} de {suyos.length}</span></h2><div className="logros">{suyos.filter(vale).map(ficha)}</div></section>;
      })}
    </>
  );
}

/** Aviso de los logros nuevos. Se queda hasta que se cierra, en el PC o en el móvil. */
export function Nuevos({ l, ver, cerrar }: { l: Logro[]; ver: () => void; cerrar: () => void }) {
  if (!l.length) return null;
  return (
    <div className="nuevo" role="status">
      <span className="icono" aria-hidden>{l.length === 1 ? l[0].icon : "🏅"}</span>
      <div><b>{l.length === 1 ? "Logro conseguido" : `${l.length} logros conseguidos`}</b><p>{l.slice(0, 3).map((x) => x.title).join(" · ")}{l.length > 3 && ` y ${l.length - 3} más`}</p></div>
      <button className="go chico" onClick={ver}>Ver</button>
      <button className="enlace" onClick={cerrar}>Cerrar</button>
    </div>
  );
}
