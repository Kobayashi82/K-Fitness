import { useState } from "react";
import { ZONAS } from "./Estirar";
import { Accion, Ayuda } from "./platos";
import { Elegir } from "./Combo";
import { coincide, diaCorto, type Ejercicio, hoyIso, type Logro, type Meta, num, OTROS, type Progreso as Datos, rato, type Silla, type User, usar } from "./api";
import { useRecuerda } from "./recuerda";

const PERIODOS = [[7, "Semana", "la semana anterior"], [30, "Mes", "el mes anterior"], [365, "Año", "el año anterior"], [0, "Todo", ""]] as const;
const SEMANA = ["L", "M", "X", "J", "V", "S", "D"];
const DIAS = ["los lunes", "los martes", "los miércoles", "los jueves", "los viernes", "los sábados", "los domingos"];
const MOMENTOS = ["por la mañana", "por la tarde", "por la noche"];
/** Minutos a la semana que recomienda la OMS, como mínimo. */
const OMS = 150;
const veces = (n: number) => `${n} ${n === 1 ? "vez" : "veces"}`;
const series = (n: number) => `${n} ${n === 1 ? "serie" : "series"}`;
const semanas = (n: number) => (n === 1 ? "semana" : "semanas");
const fecha = (d: string) => new Date(`${d}T12:00`);
/** Días desde el primero con algo apuntado, contando hoy. */
const llevando = (d: string | null) => (d ? Math.round((fecha(hoyIso()).getTime() - fecha(d).getTime()) / 864e5) + 1 : 0);

/** Diferencia con el periodo anterior: una flecha y lo que ha cambiado. `alReves`: cuando menos es mejor. */
function Cambio({ v, antes, texto, que, alReves }: { v: number; antes?: number; texto: (n: number) => string; que: string; alReves?: boolean }) {
  if (antes === undefined || !que) return null;
  const d = v - antes;
  const t = texto(Math.abs(d));
  if (t === texto(0)) return <p className="delta soft">Igual que {que}</p>;
  return <p className="delta soft"><b className={d > 0 !== !!alReves ? "mejor" : "peor"}>{d > 0 ? "▲" : "▼"} {t}</b> {d > 0 ? "más" : "menos"} que {que}</p>;
}

export default function Progreso({ user, logros, recien }: { user: User; logros: boolean; recien: string[] }) {
  return logros ? <><h1>Logros</h1><Logros key={recien.join()} user={user} recien={recien} /></> : <Estadisticas user={user} />;
}

function Estadisticas({ user }: { user: User }) {
  const [dias, setDias] = useRecuerda("progreso-dias", 30, (d) => PERIODOS.some(([n]) => n === d));
  const [todos, setTodos] = useState(false);
  const { data: d, error } = usar<Datos>("get_progress", { userId: user.id, days: dias });
  const { data: ej } = usar<Ejercicio[]>("get_exercises");
  const titulo = <h1>Estadísticas</h1>;
  if (error) return <>{titulo}<p className="error">{error}</p></>;
  if (!d || !ej) return titulo;
  const de = new Map(ej.map((e) => [e.id, e]));
  const nombre = (k: string) => de.get(k)?.name ?? OTROS[k] ?? k;
  const que = PERIODOS.find((p) => p[0] === dias)![2];
  const { totals: t, before: a } = d;
  const maxZona = Math.max(1, ...d.zones.map((z) => z.sets));
  const olvidada = d.zones.filter((z) => z.ago === null || z.ago > 10);
  const mejor = (l: number[]) => l.indexOf(Math.max(...l));
  const record = (k: string) => d.records.find((r) => r.kind === k);
  const sueltos = ([["paseo", "Paseo más largo", (v: number) => `${num(v)} km`], ["rato", "Más rato andando", rato], ["semana", "Mejor semana", rato]] as const).filter(([k]) => record(k));
  // El cardio arriba (andar, correr, bici y los de la tabla que son cardio); dentro de cada grupo, por veces.
  const esCardio = (k: string) => k in OTROS || !!de.get(k)?.cardio;
  const lista = [...d.kinds].sort((x, y) => Number(esCardio(y.kind)) - Number(esCardio(x.kind))).slice(0, todos ? undefined : 6);
  return (
    <>
      {titulo}
      {d.records.length === 0 ? (
        <p className="baja">Aquí saldrán tus estadísticas en cuanto hagas el primer ejercicio o el primer paseo.</p>
      ) : (
        <Racha d={d} />
      )}

      {d.records.length > 0 && (
        <>
          <div className="cab actividad-cab">
            <h2>Tu actividad</h2>
            <div className="filtros">{PERIODOS.map(([n, x]) => <button key={n} aria-pressed={dias === n} onClick={() => setDias(n)}>{x}</button>)}</div>
          </div>
          {t.times === 0 ? <p className="bloque">No hay nada apuntado en este tiempo.</p> : (
            <>
              <div className="cuerpo">
                <div><p className="soft">Días activos</p><p className="num">{t.days}</p><Cambio v={t.days} antes={a?.days} texto={String} que={que} /></div>
                <div><p className="soft">Tiempo</p><p className="num">{rato(t.seconds)}</p><Cambio v={t.seconds} antes={a?.seconds} texto={rato} que={que} /></div>
                <div><p className="soft">Andado</p><p className="num">{num(t.km)} km</p><Cambio v={t.km} antes={a?.km} texto={(n) => `${num(n)} km`} que={que} /></div>
                <div><p className="soft">Series de fuerza</p><p className="num">{t.sets}</p><Cambio v={t.sets} antes={a?.sets} texto={String} que={que} /></div>
              </div>
              <Barras d={d} dias={dias} cuando={t.times >= 5 && llevando(d.since) > 14 ? `Sueles hacerlo sobre todo ${DIAS[mejor(d.weekdays)]} y ${MOMENTOS[mejor(d.moments)]}.` : ""} />

              <h2 className="sep">Fuerza, por zonas</h2>
              {d.zones.every((z) => z.sets === 0) ? <p className="bloque">En este tiempo aún no has hecho ningún ejercicio de fuerza.</p> : <>
                <div className="ranking zonas-fuerza">
                  {d.zones.map((z) => (
                    <div key={z.name}><b>{z.name}</b><i className="f" style={{ width: `${(z.sets / maxZona) * 100}%` }} /><span>{series(z.sets)}</span>
                      <span className={`soft ${z.ago === null || z.ago > 10 ? "falta" : ""}`}>{z.ago === null ? "Aún sin trabajar" : z.ago === 0 ? "La última, hoy" : z.ago === 1 ? "La última, ayer" : `La última, hace ${z.ago} días`}</span></div>
                  ))}
                </div>
                {olvidada.length > 0 && olvidada.length < d.zones.length && <p className="soft nota">Lo que más falta te hace: {olvidada.map((z) => z.name.toLowerCase()).join(" y ")}.</p>}
              </>}

              <h2 className="sep">Tus ejercicios</h2>
              <div className="bloque ejercicios-progreso">
                {lista.map((k) => {
                  const e = de.get(k.kind);
                  const r = record(k.kind);
                  const unidad = (n: number) => (e?.unit === "reps" ? `${n} ${n === 1 ? "repetición" : "repeticiones"}` : `${n} s`);
                  return (
                    <div key={k.kind} className={e ? "" : "sin-grafica"}>
                      <p><b>{nombre(k.kind)}</b><span className="soft">{veces(k.times)}{e ? ` · ${series(k.sets)}` : ` · ${rato(k.seconds)}`}</span></p>
                      {e && r ? <Linea v={r.steps} /> : <span />}
                      {e && r ? (
                        <p className="lo-mejor"><b>{unidad(r.value)}</b><span className="soft">{r.first < r.value ? `Mejor serie; empezaste con ${r.first}` : "Tu mejor serie"}</span></p>
                      ) : (
                        <p className="lo-mejor"><b>{num(k.km)} km</b><span className="soft">en total</span></p>
                      )}
                    </div>
                  );
                })}
              </div>
              {d.kinds.length > 6 && <button className="enlace" onClick={() => setTodos(!todos)}>{todos ? "Ver menos" : `Ver los ${d.kinds.length}`}</button>}
            </>
          )}

          {d.stretch && <Estiramientos s={d.stretch} que={que} />}

          {sueltos.length > 0 && <>
            <h2 className="sep">Tus récords andando</h2>
            <div className="cuerpo records">{sueltos.map(([k, n, f]) => <div key={k}><p className="soft">{n}</p><p className="num">{f(record(k)!.value)}</p><p className="soft cambia">{k === "semana" && "La del "}{diaCorto(record(k)!.date)}</p></div>)}</div>
          </>}
        </>
      )}

      {d.chair && <EnLaSilla s={d.chair} antes={d.chair_before} que={que} />}
    </>
  );
}

/** Lo estirado en el periodo, por zonas: aparte, porque no cuenta para los minutos ni para la racha. */
function Estiramientos({ s, que }: { s: NonNullable<Datos["stretch"]>; que: string }) {
  const max = Math.max(1, ...s.areas.map(([, n]) => n));
  const [v, dias, seg] = s.before ?? [];
  return (
    <>
      <h2 className="sep">Estiramientos</h2>
      {s.times === 0 ? <p className="bloque">En este tiempo no has estirado.</p> : <>
        <div className="cuerpo">
          <div><p className="soft">Veces</p><p className="num">{s.times}</p><Cambio v={s.times} antes={v} texto={String} que={que} /></div>
          <div><p className="soft">Días</p><p className="num">{s.days}</p><Cambio v={s.days} antes={dias} texto={String} que={que} /></div>
          <div><p className="soft">Tiempo</p><p className="num">{rato(s.seconds)}</p><Cambio v={s.seconds} antes={seg} texto={rato} que={que} /></div>
        </div>
        <div className="ranking zonas-fuerza zonas-estirar">{s.areas.map(([a, n]) => <div key={a}><b>{ZONAS[a]}</b><i style={{ width: `${(n / max) * 100}%` }} /><span>{n ? (n < 60 ? `${n} s` : rato(n)) : "Nada"}</span></div>)}</div>
        {s.top && <p className="soft nota">El que más haces: {s.top[0].toLowerCase()}, {veces(s.top[1])}.</p>}
      </>}
    </>
  );
}

/** Lo que no depende del periodo: la racha, esta semana y el calendario. */
function Racha({ d }: { d: Datos }) {
  const ultimo = d.calendar[d.calendar.length - 1];
  const hoy = (fecha(ultimo[0]).getDay() + 6) % 7;
  const semana = d.calendar.slice(-(hoy + 1));
  const activos = semana.filter(([, m]) => m > 0).length;
  return (
    <section className="bloque racha">
      <div className="racha-cab">
        <div>
          <p className="soft">Racha</p>
          <p className="num">{d.streak} <small>{semanas(d.streak)}</small></p>
          <p className="soft">{d.streak ? "seguidas" : "Una semana cuenta"} con 3 días activos o más, sin contar las de viaje{d.best_streak > d.streak && ` · Tu mejor: ${d.best_streak}`}</p>
        </div>
        <div className="esta-semana">
          <p className="soft">Esta semana</p>
          <div className="puntos">
            {SEMANA.map((l, i) => <span key={l} className={i > hoy ? "aun-no" : semana[i]?.[1] ? "si" : ""}><i />{l}</span>)}
          </div>
          <p className="soft">{activos >= 3 ? "Semana cumplida" : `${activos} de 3 días`}</p>
        </div>
      </div>
      <Calendario dias={d.calendar} />
    </section>
  );
}

/** Minutos por día, semana o mes, con el cardio y la fuerza uno encima del otro. */
function Barras({ d, dias, cuando }: { d: Datos; dias: number; cuando: string }) {
  const [sobre, setSobre] = useState<number>();
  const b = d.bars;
  if (!b.length) return null;
  const n = b.length;
  const semanal = d.by === "week";
  const total = (x: Datos["bars"][0]) => x.cardio + x.strength;
  const max = Math.max(semanal ? OMS * 1.1 : 1, ...b.map(total));
  const titulo = { day: "Minutos cada día", week: "Minutos cada semana", month: "Minutos cada mes" }[d.by];
  const mes = (f: string, largo?: boolean) => fecha(f).toLocaleDateString("es", { month: largo ? "long" : "short", year: largo ? "numeric" : undefined }).replace(".", "");
  const etiqueta = (x: Datos["bars"][0], i: number) => {
    const f = fecha(x.from);
    if (d.by === "day") return n <= 7 ? SEMANA[(f.getDay() + 6) % 7] : f.getDay() === 1 || i === 0 ? String(f.getDate()) : "";
    if (d.by === "week") return f.getDate() <= 7 && (n <= 26 || f.getMonth() % 2 === 0) ? mes(x.from) : "";
    return n <= 12 || f.getMonth() % 3 === 0 ? mes(x.from) : "";
  };
  const nombre = (x: Datos["bars"][0], i: number) =>
    d.by === "day" ? (i === n - 1 ? "Hoy" : fecha(x.from).toLocaleDateString("es", { weekday: "long", day: "numeric", month: "short" })) : d.by === "week" ? (i === n - 1 ? "Esta semana" : `Semana del ${diaCorto(x.from)}`) : mes(x.from, true);
  // Solo desde que hay algo apuntado: lo de antes no eran días sin hacer nada.
  const desde = llevando(d.since);
  const largo = Math.max(7, Math.min(dias || desde, desde));
  // De los segundos, y no de las barras: van redondeadas, y no saldría lo mismo que en «Tiempo».
  const media = Math.round((d.totals.seconds / 60 / largo) * 7);
  return (
    <section className="bloque barras-tiempo">
      <div className="cab">
        <h2>{titulo}</h2>
        <p className="leyenda"><span><i className="c" />Cardio</span><span><i className="f" />Fuerza</span></p>
      </div>
      <div className="cols" role="img" aria-label={`${titulo}: de media, ${media} minutos a la semana`} onPointerLeave={(e) => e.pointerType === "mouse" && setSobre(undefined)}>
        {semanal && <div className="oms" style={{ bottom: `${(OMS / max) * 100}%` }}><span>{OMS} min</span></div>}
        {b.map((x, i) => (
          <div key={x.from} className={sobre === i ? "sobre" : ""} onPointerEnter={() => setSobre(i)} onPointerDown={() => setSobre(i)}>
            <span className="pila"><i className="c" style={{ height: `${(x.cardio / max) * 100}%` }} /><i className="f" style={{ height: `${(x.strength / max) * 100}%` }} /></span>
            <small>{etiqueta(x, i)}</small>
            {sobre === i && (
              <span className={`burbuja ${i > n * 0.7 ? "a-la-izq" : i < n * 0.3 ? "a-la-dcha" : ""}`}>
                <b>{nombre(x, i)}</b>
                {total(x) === 0 ? <span>Nada</span> : <>
                  {x.cardio > 0 && <span><i className="c" />Cardio: {rato(x.cardio * 60)}</span>}
                  {x.strength > 0 && <span><i className="f" />Fuerza: {rato(x.strength * 60)}</span>}
                </>}
              </span>
            )}
          </div>
        ))}
      </div>
      <p className="soft nota">{desde < 7 ? `En tu primera semana llevas ${rato(media * 60)}` : `De media, ${rato(media * 60)} a la semana`}{media < OMS ? `; la OMS recomienda al menos ${OMS} min` : ", por encima de los 150 min de la OMS"}. {cuando}</p>
    </section>
  );
}

/** La mejor serie de cada día, de los últimos: una línea sin ejes, solo para ver si sube. */
function Linea({ v }: { v: number[] }) {
  if (v.length < 2) return <span />;
  const lo = Math.min(...v), hi = Math.max(...v);
  const y = (x: number) => 26 - ((x - lo) / (hi - lo || 1)) * 22;
  const p = v.map((x, i) => `${(i / (v.length - 1)) * 100},${y(x)}`).join(" ");
  return (
    <svg className="linea-ej" viewBox="0 0 100 30" preserveAspectRatio="none" aria-hidden>
      <polyline points={p} vectorEffect="non-scaling-stroke" />
    </svg>
  );
}

function EnLaSilla({ s, antes, que }: { s: Silla; antes: Silla | null; que: string }) {
  return (
    <>
      <h2 className="sep">En la silla</h2>
      <div className="cuerpo">
        <div><p className="soft">Sentado al día</p><p className="num">{rato(s.seconds)}</p><Cambio v={s.seconds} antes={antes?.seconds} texto={rato} que={que} alReves /></div>
        <div><p className="soft">Te levantas al día</p><p className="num">{num(s.stands, 0)} {Math.round(s.stands) === 1 ? "vez" : "veces"}</p><Cambio v={s.stands} antes={antes?.stands} texto={(n) => num(n, 0)} que={que} /></div>
        <div><p className="soft">El rato más largo</p><p className="num">{rato(s.longest)}</p><Cambio v={s.longest} antes={antes?.longest} texto={rato} que={que} alReves /></div>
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
      <p className="soft escala"><span>Desde el {diaCorto(dias[0][0])}</span><span>Nada <i className="n0" /><i className="n1" /><i className="n2" /><i className="n3" /> 30 min o más</span></p>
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
  const [suyo, setSuyo] = useRecuerda("logros-filtro", 0, (i) => i in FILTROS);
  const [orden, setOrden] = useRecuerda<Orden | "">("logros-orden", "");
  // Al venir del aviso, los conseguidos con los nuevos primero, sin cambiar lo que se tenía elegido.
  const [aviso, setAviso] = useState(recien.length > 0);
  const filtro = aviso ? 1 : suyo;
  const setFiltro = (i: number) => (setAviso(false), setSuyo(i));
  const [busca, setBusca] = useState("");
  const { data: todos, error } = usar<Meta[]>("get_goals", { userId: user.id });
  if (error) return <p className="error">{error}</p>;
  if (!todos) return null;
  // El de tenerlos todos va en el resumen, no en la lista.
  const corona = todos.find((m) => m.id === "todos");
  const todosMenos = todos.filter((m) => m !== corona);
  const l = busca.trim() ? todosMenos.filter((m) => coincide(busca, m.title, m.desc, m.group)) : todosMenos;
  // Los de las rutas propias son aparte: no cuentan para la corona.
  const todosLos = todosMenos.filter((m) => m.group !== "Rutas propias");
  const van = todosLos.filter((m) => m.date).length;
  /** Lo más reciente primero: por día y, dentro del día, por la hora (los de antes no la tienen). */
  const reciente = (a: Meta, b: Meta) => (b.date ?? "").localeCompare(a.date ?? "") || (b.at ?? 0) - (a.at ?? 0);
  const ultimo = todosMenos.filter((m) => m.date).sort((a, b) => +recien.includes(b.id) - +recien.includes(a.id) || reciente(a, b))[0];
  const valor = (m: Meta, v: number) => (m.unit === "km" ? num(v, v % 1 ? 1 : 0) : Math.floor(v).toLocaleString("es"));
  const avance = (m: Meta) => (m.date ? -1 : m.now / m.target);
  const [, vale, ordenes] = FILTROS[filtro];
  const como = !aviso && orden && ordenes.includes(orden) ? orden : ordenes[0];
  const lista = l.filter(vale);
  const nuevo = (m: Meta) => +recien.includes(m.id);
  const enFila = [...lista].sort(como === "fecha" ? (a, b) => nuevo(b) - nuevo(a) || reciente(a, b) || avance(b) - avance(a) : (a, b) => avance(b) - avance(a) || reciente(a, b));
  const cerca = busca.trim() ? [] : l.filter((m) => !m.date && m.now > 0).sort((a, b) => b.now / b.target - a.now / a.target).slice(0, 3);
  const ficha = (m: Meta) => (
    <div key={m.id} className={`con-ayuda ${m.date ? "si" : ""}`} tabIndex={0} aria-description={m.desc || undefined}>
      {m.desc && <Ayuda titulo={m.title} texto={m.desc} />}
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
        <Elegir etiqueta="Orden de los logros" valor={como} opciones={ordenes.map((o) => ({ valor: o, texto: ORDENES[o] }))} cambia={(o) => (aviso && setFiltro(1), setOrden(o as Orden))} />
      </div>
      <BuscaLogros que={busca} cambia={setBusca} />
      {busca.trim() && !lista.length && <p className="soft">Ningún logro con «{busca.trim()}».</p>}
      {como !== "temas" && (enFila.length ? <div className="logros">{enFila.map(ficha)}</div> : !busca.trim() && <p className="soft">{filtro === 1 ? "Aún no tienes ninguno. El primero está a un kilómetro o a un ejercicio." : "No queda ninguno: los tienes todos."}</p>)}
      {como === "temas" && filtro === 0 && cerca.length > 0 && <><h2 className="sep">Los que tienes más cerca</h2><div className="logros">{cerca.map(ficha)}</div></>}
      {como === "temas" && [...new Set(lista.map((m) => m.group))].map((g) => {
        const suyos = l.filter((m) => m.group === g);
        const delTema = todosMenos.filter((m) => m.group === g);
        return <section key={g}><h2 className="sep">{g} <span className="soft">{delTema.filter((m) => m.date).length} de {delTema.length}</span></h2><div className="logros">{suyos.filter(vale).map(ficha)}</div></section>;
      })}
    </>
  );
}

/** Buscar entre los logros: por el nombre, lo que hay que hacer o el tema. */
export function BuscaLogros({ que, cambia }: { que: string; cambia: (q: string) => void }) {
  return <input type="search" className="buscador" placeholder="Busca: pasos, cinta, báscula…" aria-label="Buscar un logro" enterKeyHint="search" value={que}
    onChange={(e) => cambia(e.target.value)} onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), e.currentTarget.blur())} />;
}

/** Aviso de los logros nuevos. Se queda hasta que se cierra, en el PC o en el móvil. */
export function Nuevos({ l, ver, cerrar }: { l: Logro[]; ver: () => void; cerrar: () => void }) {
  if (!l.length) return null;
  return (
    <div className="nuevo" role="status">
      <span className="icono" aria-hidden>{l.length === 1 ? l[0].icon : "🏅"}</span>
      <div><b>{l.length === 1 ? "Logro conseguido" : `${l.length} logros conseguidos`}</b><p>{l.slice(0, 3).map((x) => x.title).join(" · ")}{l.length > 3 && ` y ${l.length - 3} más`}</p></div>
      <button className="go chico" onClick={ver}>Ver</button>
      <Accion ico="cerrar" titulo="Cerrar" sinAyuda onClick={cerrar} />
    </div>
  );
}
