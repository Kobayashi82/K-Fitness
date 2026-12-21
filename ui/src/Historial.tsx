import { type FormEvent, type ReactNode, useState } from "react";
import { Elegir } from "./Combo";
import { COMO, type Como, type Ejercicio, type Estira, type Estirado, frase, hoyIso, invoke, isoDia, logica, num, porDia, OTROS, rato, type User, usar } from "./api";
import { Accion } from "./platos";
import Borrar from "./Borrar";
import Figura from "./Figura";
import Grafica from "./Grafica";
import { useVerMas } from "./VerMas";
import { useRecuerda } from "./recuerda";

type Hecho = { id: number; kind: string; ts: number; seconds: number; meters: number | null; incline: number | null; resistance: number | null; sets: number[]; source: string; route: string | null; played: number; kcal: number | null; /** De lo corrido, el paseo del mismo rato en la cinta. */ partOf: number | null; /** De lo estirado, qué. */ que?: string[];
  /** En la cinta, cuánto fue en llano y cuánto en cuesta (desde el 2026-12-21: los de antes solo tienen la media). */ hills?: Cuestas | null };
type Cuestas = { flat: number; hill: number; low: number; high: number };
type Rutas = { routes: { id: string; name: string }[] };
type Tipo = "" | "cardio" | "fuerza" | "estirar";

/** Lo estirado, como una cosa más del historial (con su id en negativo). Va aparte en los totales. */
const ESTIRAR = "stretch";
function useEstirado(user: User, cada?: number) {
  const { data, pedir } = usar<Estirado[]>("get_stretch_history", { userId: user.id }, cada);
  const { data: libro } = usar<Estira[]>("get_stretches");
  const l = (data ?? []).map((e): Hecho => ({ id: -e.id, kind: ESTIRAR, ts: e.ts, seconds: e.seconds, meters: null, incline: null, resistance: null, sets: [], source: "", route: null, played: 0, kcal: null, partOf: null, que: e.items.map(([id]) => libro?.find((x) => x.id === id)?.name ?? id) }));
  return { l, pedir };
}
const corto = (seg: number) => (seg < 60 ? `${seg} s` : rato(seg));

/** La cuesta de un rato en la cinta, dicha como fue: «18 min en llano y 1 min al 15 %». Sin gráfica, la media. */
function cuestaDe(h: Hecho) {
  const c = h.hills;
  if (!c) return h.incline && (h.meters ?? 0) > 0 ? `cuesta media del ${num(h.incline)} %` : "";
  if (c.hill < 30) return h.incline ? "en llano" : "";
  const pc = (v: number) => num(v, Number.isInteger(v) ? 0 : 1);
  const al = c.high - c.low < 1 ? `al ${pc(c.high)} %` : `del ${pc(c.low)} al ${pc(c.high)} %`;
  return c.flat < 30 ? `todo en cuesta, ${al}` : `${corto(c.flat)} en llano y ${corto(c.hill)} ${al}`;
}

/** La cuesta de un rato en la cinta y, al tocar el icono, su gráfica: cuesta y velocidad a lo largo del paseo. */
function Cuesta({ user, h }: { user: User; h: Hecho }) {
  const [ver, setVer] = useState(false);
  const [data, setData] = useState<[number, number, number][]>();
  const abre = () => (!ver && !data && void invoke<[number, number, number][]>("get_trace", { userId: user.id, id: h.id }).then(setData), setVer(!ver));
  const dice = cuestaDe(h);
  if (!h.hills) return null;
  const puntos = (i: 1 | 2) => (data ?? []).map((p) => ({ ts: h.ts + p[0], v: p[i] }));
  return (
    <>
      <p className="cuesta-hecho">{dice && <span>{dice[0].toUpperCase() + dice.slice(1)}</span>}<Accion ico="grafica" titulo={ver ? "Quitar la gráfica" : "Ver la cuesta y la velocidad"} className="de-fila" pulsado={ver} onClick={abre} /></p>
      {ver && data && <div className="grafica-paseo"><Grafica rato titulo="Cuesta y velocidad del paseo" decimales={1} series={[{ nombre: "Cuesta", color: "var(--fuerza)", unidad: "%", puntos: puntos(2) }, { nombre: "Velocidad", color: "var(--cardio)", unidad: "km/h", puntos: puntos(1) }]} /></div>}
    </>
  );
}
const DIA = 86400000;

const lunes = (d: Date) => {
  const x = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  x.setDate(x.getDate() - ((x.getDay() + 6) % 7));
  return x;
};
const suma = (v: number[]) => v.reduce((a, b) => a + b, 0);
const n = (s: string) => +s.replace(",", ".");

/** Una fila de lo hecho: una raya del color del cardio o de la fuerza, qué y sus detalles, y a la derecha lo principal. */
export function FilaHecho({ nombre, mas, cardio, estira, children }: { nombre: string; mas: string; cardio: boolean; estira?: boolean; children: ReactNode }) {
  return (
    <div className={`hecho-fila ${estira ? "e" : cardio ? "c" : "f"}`}>
      <span className="que-hecho"><b>{nombre}</b><small>{mas}</small></span>
      {children}
    </div>
  );
}

/** Las de los ejercicios se estiman por su dificultad y el tiempo: van con «unas». */
const estimada = (h: Hecho) => !(h.kind in OTROS);
const kcalDe = (hs: Hecho[]) => Math.round(suma(hs.map((h) => h.kcal ?? 0)));
const km0 = (hs: Hecho[]) => suma(hs.map((h) => h.meters ?? 0)) / 1000;
const km = (hs: Hecho[]) => suma(hs.map((h) => (h.kind === "bike" ? 0 : h.meters ?? 0))) / 1000;

/**
 * Lo hecho hoy, lo último primero: cada rato andando, corriendo o en bici, los ejercicios y los estiramientos. Los de una
 * sesión se guardan todos al acabarla, así que los que acaban a la vez van juntos. Lo andado y lo corrido en un mismo rato, también.
 */
export function HechoHoy({ user, plan }: { user: User; plan: () => void }) {
  const { data: l, pedir } = usar<Hecho[]>("get_history", { userId: user.id }, 15000);
  const { data: ej } = usar<Ejercicio[]>("get_exercises");
  const { data: rutas } = usar<Rutas>("get_route", { userId: user.id });
  const estirado = useEstirado(user, 15000);
  if (!l || !ej) return null;
  const suyo = estirado.l.filter((h) => isoDia(logica(h.ts * 1000)) === hoyIso()).reverse();
  const de = new Map(ej.map((e) => [e.id, e]));
  const deHoy = l.filter((h) => isoDia(logica(h.ts * 1000)) === hoyIso());
  const corrido = (h: Hecho) => deHoy.filter((x) => x.partOf === h.id);
  const acaba = (h: Hecho) => h.ts + h.seconds + suma(corrido(h).map((x) => x.seconds));
  const hoy = deHoy.sort((a, b) => acaba(b) - acaba(a) || a.id - b.id);
  const grupos: Hecho[][] = [];
  for (const h of hoy) {
    if (h.partOf !== null && deHoy.some((x) => x.id === h.partOf)) continue;
    const g = grupos.at(-1);
    if (g && !(h.kind in OTROS) && !(g[0].kind in OTROS) && acaba(g[0]) - acaba(h) <= 60) g.push(h);
    else grupos.push([h, ...corrido(h)]);
  }
  grupos.forEach((g) => g.sort((a, b) => a.id - b.id));
  const kcal = kcalDe(hoy);
  const cifras: [string, string][] = [["Tiempo", rato(suma(hoy.map((h) => h.seconds)))]];
  if (km(hoy) > 0) cifras.push(["Distancia", `${num(km(hoy), 2)} km`]);
  if (kcal > 0) cifras.push(["Calorías", `${hoy.some((h) => h.kcal && estimada(h)) ? "unas " : ""}${kcal}`]);
  cifras.push([grupos.length === 1 ? "Sesión" : "Sesiones", `${grupos.length}`]);
  const una = (h: Hecho) => ({ user, h, e: de.get(h.kind), nombre: de.get(h.kind)?.name ?? OTROS[h.kind] ?? h.kind, cambiado: pedir });
  const tarjeta = (g: Hecho[]) => (g.length === 1
              ? <Tarjeta key={g[0].id} {...una(g[0])} ruta={rutas?.routes.find((r) => r.id === g[0].route)?.name} />
              : g[0].kind in OTROS ? (
                <article key={g[0].id} className="hecho-tarjeta sesion c">
                  <div className="cab-hecho"><h2>{g.some((h) => h.kind === "walk") && g.some((h) => h.kind === "run") ? "Caminar y correr" : OTROS[g[0].kind]}</h2>
                    <p className="soft">{[horas(g[0].ts, acaba(g[0])), "en la cinta", rutas?.routes.find((r) => r.id === g[0].route)?.name].filter(Boolean).join(" · ")}</p></div>
                  <Datos d={[["Distancia", num(km(g), 2), "km"], ["Tiempo", rato(suma(g.map((h) => h.seconds)))], ...(kcalDe(g) > 0 ? [["Calorías", `${kcalDe(g)}`, "kcal"] as Dato] : []), ...(g[0].incline && !g[0].hills ? [["Cuesta", num(g[0].incline), "%"] as Dato] : [])]} />
                  <Cuesta user={user} h={g[0]} />
                  <div className="de-la-sesion">{g.map((h) => <Mini key={h.id} {...una(h)} />)}</div>
                </article>
              ) : (
                <article key={g[0].id} className="hecho-tarjeta sesion f">
                  <div className="cab-hecho"><h2>Sesión de {g.length} ejercicios</h2><p className="soft">{horas(Math.min(...g.map(acaba)) - suma(g.map((h) => h.seconds)), acaba(g[0]))}</p></div>
                  <Datos d={[["Tiempo", rato(suma(g.map((h) => h.seconds)))], ["Series", `${suma(g.map((h) => h.sets.length))}`], ...(kcalDe(g) > 0 ? [["Calorías", `unas ${kcalDe(g)}`, "kcal"] as Dato] : [])]} />
                  <div className="de-la-sesion">{g.map((h) => <Mini key={h.id} {...una(h)} />)}</div>
                </article>
              ));
  const estirada = (h: Hecho) => (
    <article key={h.id} className="hecho-tarjeta e">
      <div className="muneco-hecho"><Figura id="est_costado" /></div>
      <div className="cab-hecho"><h2>Estiramientos</h2><p className="soft">{horas(h.ts, h.ts + h.seconds)} · {h.que!.join(", ")}</p></div>
      <Datos d={[["Tiempo", corto(h.seconds)], ["Estiramientos", `${h.que!.length}`]]} />
    </article>
  );
  // Todo junto, por cuándo se acabó: lo último, arriba.
  const todo = [...grupos.map((g) => ({ fin: Math.max(...g.map(acaba)), sale: () => tarjeta(g) })), ...suyo.map((h) => ({ fin: acaba(h), sale: () => estirada(h) }))].sort((a, b) => b.fin - a.fin);
  return (
    <>
      <h1>Hoy</h1>
      {!todo.length ? <p className="baja">Todavía nada. Aquí irá saliendo lo que hagas hoy. <button className="enlace dentro" onClick={plan}>Ver qué toca</button></p> : <>
        {hoy.length > 0 && <div className="cuerpo">{cifras.map(([n, v]) => <div key={n}><p className="soft">{n}</p><p className="num">{v}</p></div>)}</div>}
        <div className="hechos-hoy">{todo.map((x) => x.sale())}</div>
      </>}
    </>
  );
}

const reloj = (ts: number) => new Date(ts * 1000).toLocaleTimeString("es", { hour: "2-digit", minute: "2-digit" });
const horas = (de: number, a: number) => (reloj(de) === reloj(a) ? reloj(de) : `${reloj(de)} – ${reloj(a)}`);
type Dato = [nombre: string, valor: string, unidad?: string, abre?: () => void];

/** Las cifras de algo hecho: cada una con su nombre. Las que se pueden corregir, con puntos debajo. */
function Datos({ d }: { d: Dato[] }) {
  return (
    <dl className="datos-hecho">{d.map(([n, v, u, abre]) => {
      const cifra = <>{v}{u && <small> {u}</small>}</>;
      return <div key={n} className={n === "Calorías" ? "kcal" : ""}><dt>{n}</dt><dd className="num">{abre ? <button className="cifra-hecho" aria-label={`Corregir ${n.toLowerCase()}: ${v} ${u ?? ""}`} onClick={abre}>{cifra}</button> : cifra}</dd></div>;
    })}</dl>
  );
}

type Una = { user: User; h: Hecho; e?: Ejercicio; nombre: string; cambiado: () => void };

/** Un rato de cardio, o un ejercicio suelto: el muñeco, cuándo y sus cifras. */
function Tarjeta({ user, h, e, nombre, ruta, cambiado }: Una & { ruta?: string }) {
  const { form, abre, msg } = useCorregir(user, h, e, nombre, cambiado);
  const m = h.meters ?? 0;
  const d: Dato[] = h.sets.length
    ? [[e?.unit === "seconds" ? "Segundos" : "Repeticiones", `${suma(h.sets)}`, "", abre], ["Series", `${h.sets.length}`, h.sets.join(" · ")], ["Tiempo", rato(h.seconds)]]
    : [["Tiempo", rato(h.seconds), "", abre]];
  if (m > 0) d.unshift(["Distancia", num(m / 1000, 2), "km", abre]);
  if (h.kcal) d.push(["Calorías", `${estimada(h) ? "unas " : ""}${Math.round(h.kcal)}`, "kcal"]);
  if (m > 0 && h.seconds > 0) d.push(["Velocidad", num((m / h.seconds) * 3.6), "km/h"]);
  if (h.incline && m > 0 && !h.hills) d.push(["Cuesta", num(h.incline), "%"]);
  if (h.resistance) d.push(["Resistencia", `${h.resistance}`]);
  const mas = [
    horas(h.ts, h.ts + h.seconds),
    h.source === "treadmill" ? "en la cinta" : h.kind in OTROS && "apuntado a mano",
    ruta, h.played > 0 && (h.played >= m * 0.95 ? "jugando" : `${num(h.played / 1000, 2)} km jugando`),
  ].filter(Boolean).join(" · ");
  return (
    <article className={`hecho-tarjeta ${h.kind in OTROS || e?.cardio ? "c" : "f"}`}>
      <div className="muneco-hecho"><Figura id={COMO[h.kind as Como]?.figura ?? h.kind} /></div>
      <div className="cab-hecho"><h2>{nombre}</h2><p className="soft">{mas}</p></div>
      {form ? <div className="corrige-hecho">{form}</div> : <><Datos d={d} /><Cuesta user={user} h={h} /></>}
      {msg && <p className="error" role="alert">{msg}</p>}
    </article>
  );
}

/** Un ejercicio dentro de una sesión, o lo andado o lo corrido de un mismo rato. */
function Mini({ user, h, e, nombre, cambiado }: Una) {
  const { form, abre, msg } = useCorregir(user, h, e, nombre, cambiado);
  return (
    <div className={form ? "corrigiendo" : ""}>
      <div className="muneco-mini"><Figura id={COMO[h.kind as Como]?.figura ?? h.kind} /></div>
      <div><b>{nombre}</b>
        {form ?? (h.kind in OTROS ? <><button className="cifra-hecho num" aria-label={`Corregir: ${nombre}, ${num((h.meters ?? 0) / 1000, 2)} km`} onClick={abre}>{num((h.meters ?? 0) / 1000, 2)}<small> km</small></button>
          <span className="soft">{rato(h.seconds)}{h.seconds > 0 && ` · ${num(((h.meters ?? 0) / h.seconds) * 3.6)} km/h`}</span>
          {!!h.kcal && <span className="kcal-mini">{Math.max(1, Math.round(h.kcal))} kcal</span>}</> : <><button className="cifra-hecho num" aria-label={`Corregir: ${nombre}, ${suma(h.sets)}`} onClick={abre}>{suma(h.sets)}<small> {e?.unit === "seconds" ? "segundos" : "repeticiones"}</small></button>
          <span className="soft">{h.sets.length} {h.sets.length === 1 ? "serie" : "series"}{h.sets.length > 1 && `: ${h.sets.join(", ")}`} · {rato(h.seconds).replaceAll(" ", "\u00a0")}</span>
          {!!h.kcal && <span className="kcal-mini">unas {Math.max(1, Math.round(h.kcal))} kcal</span>}</>)}
        {msg && <p className="error" role="alert">{msg}</p>}</div>
    </div>
  );
}

/** El diario de lo hecho: filtros, semanas con sus totales y cada día con lo suyo. Lo principal se toca para corregirlo. */
export default function Historial({ user }: { user: User }) {
  const { data: l0, pedir } = usar<Hecho[]>("get_history", { userId: user.id });
  const { data: ej } = usar<Ejercicio[]>("get_exercises");
  const { data: rutas } = usar<Rutas>("get_route", { userId: user.id });
  const estirado = useEstirado(user);
  const [tipo0, setTipo] = useRecuerda<Tipo>("historial-tipo", "");
  const [cual0, setCual] = useRecuerda("historial-ejercicio", "");
  const de = new Map((ej ?? []).map((e) => [e.id, e]));
  const nombre = (k: string) => de.get(k)?.name ?? OTROS[k] ?? (k === ESTIRAR ? "Estiramientos" : k);
  const cardio = (k: string) => k in OTROS || !!de.get(k)?.cardio;
  const l = l0 && [...l0, ...estirado.l].sort((a, b) => b.ts - a.ts);
  // Lo recordado que ya no está (se borró todo lo de ese tipo) no deja la lista vacía.
  const tipo = tipo0 === "estirar" && !estirado.l.length ? "" : tipo0;
  const cual = l?.some((h) => h.kind === cual0) ? cual0 : "";
  const vale = (h: Hecho) => !tipo || (h.kind === ESTIRAR ? tipo === "estirar" : tipo !== "estirar" && cardio(h.kind) === (tipo === "cardio"));
  const visto = (l ?? []).filter((h) => (cual ? h.kind === cual : vale(h)));
  // Por semanas, de la más reciente a la más antigua; dentro, por días.
  const semanas: { desde: Date; dias: [string, Hecho[]][] }[] = [];
  for (const h of visto) {
    // De madrugada, todavía el día anterior, como en todo el programa.
    const d = logica(h.ts * 1000);
    const desde = lunes(d);
    let s = semanas.at(-1);
    if (!s || +s.desde !== +desde) semanas.push((s = { desde, dias: [] }));
    const k = d.toLocaleDateString("es", { weekday: "long", day: "numeric", month: "long" });
    const dia = s.dias.at(-1);
    if (dia?.[0] === k) dia[1].push(h);
    else s.dias.push([k, [h]]);
  }
  const [vistas, mas] = useVerMas(semanas, 4);
  if (!l || !ej) return null;
  const e = de.get(cual);
  // La bici sin distancia, por minutos.
  const enKm = visto.some((h) => h.meters);
  const totales = (todo: Hecho[], dias?: number, hs = todo.filter((h) => h.kind !== ESTIRAR), es = suma(todo.filter((h) => h.kind === ESTIRAR).map((h) => h.seconds))) => [
    hs.length > 0 && rato(suma(hs.map((h) => h.seconds))),
    es > 0 && `${corto(es)} estirando`,
    dias !== undefined && `${dias} ${dias === 1 ? "día" : "días"}`,
    km(hs) > 0 && `${num(km(hs))} km`,
    kcalDe(hs) > 0 && `${hs.some((h) => h.kcal && estimada(h)) ? "unas " : ""}${kcalDe(hs)} kcal`,
  ].filter(Boolean).join(" · ");
  const opciones = [...new Set(l.filter((h) => h.kind !== ESTIRAR && vale(h)).map((h) => h.kind))].sort((a, b) => nombre(a).localeCompare(nombre(b)));
  return (
    <>
      <h1>Historial</h1>
      {l.length === 0 ? <p className="baja">Aquí irá saliendo todo lo que hagas: ejercicios, cinta y bici.</p> : (
        <>
          <div className="filtros-historial">
            <div className="filtros">
              {([["", "Todo"], ["cardio", "Cardio"], ["fuerza", "Fuerza"], ...(estirado.l.length ? [["estirar", "Estirar"] as const] : [])] as const).map(([t, x]) => <button type="button" key={t} aria-pressed={!cual && tipo === t} onClick={() => (setTipo(t), setCual(""))}>{x}</button>)}
            </div>
            <Elegir etiqueta="Un ejercicio" placeholder="Un ejercicio" valor={cual} cambia={setCual} opciones={[{ valor: "", texto: "Todos" }, ...opciones.map((k) => ({ valor: k, texto: nombre(k) }))]} />
          </div>
          {cual && (
            <Grafica clave="historial" porDias titulo={`Evolución: ${nombre(cual)}`} decimales={e ? 0 : 1}
              series={[{ nombre: nombre(cual), color: cardio(cual) ? "var(--cardio)" : "var(--fuerza)", puntos: porDia(visto, (hs: Hecho[]) => (e ? suma(hs.flatMap((h) => h.sets)) : enKm ? km0(hs) : suma(hs.map((h) => h.seconds)) / 60)) }]} />
          )}
          {cual && <p className="soft nota">{e ? (e.unit === "reps" ? "Repeticiones de cada día, todas juntas." : "Segundos de cada día, todos juntos.") : enKm ? "Kilómetros de cada día, todos juntos." : "Minutos de cada día, todos juntos."}</p>}
          {visto.length === 0 && <p className="soft">Nada de esto todavía.</p>}
          {vistas.map((s) => (
            <section key={+s.desde} className="bloque semana-hecha">
              <div className="cab"><h2>{+s.desde === +lunes(logica()) ? "Esta semana" : `Semana del ${s.desde.toLocaleDateString("es", { day: "numeric", month: "short" })}`}</h2>
                <p className="soft">{totales(s.dias.flatMap(([, hs]) => hs), s.dias.length)}</p></div>
              {s.dias.map(([d, hs]) => (
                <div key={d} className="dia-de-semana">
                  <h3>{d[0].toUpperCase() + d.slice(1)}{hs.length > 1 && <span className="soft"> · {totales(hs)}</span>}</h3>
                  {hs.map((h) => h.kind === ESTIRAR ? (
                    <FilaHecho key={h.id} nombre="Estiramientos" mas={`${reloj(h.ts)} · ${h.que!.join(", ")}`} cardio={false} estira>
                      <span className="iconos-de-fila"><b className="cuanto-hecho">{corto(h.seconds)}</b><Borrar icono que="estos estiramientos" si={() => void invoke("delete_stretch", { userId: user.id, id: -h.id }).then(estirado.pedir)} /></span>
                    </FilaHecho>
                  ) : <Fila key={h.id} user={user} h={h} de={de} nombre={nombre(h.kind)} cardio={cardio(h.kind)} ruta={rutas?.routes.find((r) => r.id === h.route)?.name} cambiado={pedir} />)}
                </div>
              ))}
            </section>
          ))}
          {mas}
          {l.at(-1)!.ts * 1000 < Date.now() - 84 * DIA && !cual && <p className="soft nota">Los totales y las gráficas de todo el tiempo, en Progreso → Estadísticas.</p>}
        </>
      )}
    </>
  );
}

/** Corregir algo hecho (km y minutos, o las series) o borrarlo. `form`: las casillas, mientras se corrige. */
function useCorregir(user: User, h: Hecho, e: Ejercicio | undefined, nombre: string, cambiado: () => void) {
  const [edita, setEdita] = useState<{ km: string; min: string; series: string }>();
  const [msg, setMsg] = useState("");
  const unidad = e?.unit === "seconds" ? "segundos" : "repeticiones";
  const m = h.meters ?? 0;
  const abre = () => (setMsg(""), setEdita({ km: h.meters ? num(m / 1000, 2) : "", min: num(h.seconds / 60, 0), series: h.sets.join(", ") }));
  const listo = () => (setMsg(""), cambiado());
  /** Guarda lo que haya en las casillas, si ha cambiado y vale; si no vale, vuelve lo que había. */
  const guarda = (ev?: FormEvent) => {
    ev?.preventDefault();
    if (!edita) return;
    if (h.sets.length) {
      const sets = edita.series.split(/[^\d]+/).filter(Boolean).map(Number);
      if (!sets.length || sets.some((x) => !(x > 0))) return abre();
      if (sets.join() === h.sets.join()) return;
      return void invoke("fix_activity", { userId: user.id, id: h.id, sets }).then(listo, (x) => setMsg(frase(String(x))));
    }
    const [k, mi] = [n(edita.km), n(edita.min)];
    if (!(mi > 0) || (h.meters !== null && !(k > 0))) return abre();
    if ((h.meters === null || Math.abs(k * 1000 - m) < 5) && Math.abs(mi * 60 - h.seconds) < 30) return;
    invoke("fix_activity", { userId: user.id, id: h.id, seconds: Math.round(mi * 60), km: h.meters === null ? null : k }).then(listo, (x) => setMsg(frase(String(x))));
  };
  const form = edita && (
      <span className="editar-compra">
        {h.sets.length > 0 ? (
          <form className="paso-compra series-hecho" onSubmit={guarda}>
            <input autoFocus aria-label={`${unidad} de cada serie, separadas por comas`} value={edita.series} onChange={(ev) => setEdita({ ...edita, series: ev.target.value })} onBlur={() => guarda()} /><small>{unidad === "segundos" ? "s" : "rep."}</small>
          </form>
        ) : (
          <>
            {h.meters !== null && (
              <form className="paso-compra" onSubmit={guarda}>
                <input autoFocus inputMode="decimal" aria-label="Kilómetros" value={edita.km} onChange={(ev) => setEdita({ ...edita, km: ev.target.value })} onBlur={() => guarda()} /><small>km</small>
              </form>
            )}
            <form className="paso-compra" onSubmit={guarda}>
              <input autoFocus={h.meters === null} inputMode="decimal" aria-label="Minutos" value={edita.min} onChange={(ev) => setEdita({ ...edita, min: ev.target.value })} onBlur={() => guarda()} /><small>min</small>
            </form>
          </>
        )}
        <span className="acciones-casa">
          <Borrar icono que={nombre} si={() => void invoke("delete_activity", { userId: user.id, id: h.id }).then(() => (setEdita(undefined), listo()))} />
          <Accion ico="cerrar" titulo="Cerrar" sinAyuda onClick={() => (setEdita(undefined), setMsg(""))} />
        </span>
      </span>
  );
  return { form, abre, msg: edita ? msg : "" };
}

/** Una actividad: tocando lo principal se corrige (km y minutos, o las series), como en la cesta y en Lo andado. */
function Fila({ user, h, de, nombre, cardio, ruta, cambiado }: { user: User; h: Hecho; de: Map<string, Ejercicio>; nombre: string; cardio: boolean; ruta?: string; cambiado: () => void }) {
  const e = de.get(h.kind);
  const unidad = e?.unit === "seconds" ? "segundos" : "repeticiones";
  const m = h.meters ?? 0;
  const principal = h.sets.length ? `${suma(h.sets)} ${unidad}` : [h.meters && `${num(m / 1000, 2)} km`, rato(h.seconds)].filter(Boolean).join(" · ");
  const mas = [
    new Date(h.ts * 1000).toLocaleTimeString("es", { hour: "2-digit", minute: "2-digit" }),
    h.sets.length > 0 && `${h.sets.length} ${h.sets.length === 1 ? "serie" : "series"} (${h.sets.join(", ")})`,
    h.sets.length > 0 && rato(h.seconds),
    m > 0 && h.seconds > 0 && `${num((m / h.seconds) * 3.6)} km/h`,
    cuestaDe(h),
    h.kcal && `${estimada(h) ? "unas " : ""}${Math.max(1, Math.round(h.kcal))} kcal`,
    h.resistance && `resistencia ${h.resistance}`,
    ruta && `ruta ${ruta}`,
    h.played > 0 && (h.played >= m * 0.95 ? "jugando" : `${num(h.played / 1000, 2)} km jugando`),
    h.source === "treadmill" ? "en la cinta" : h.kind in OTROS && "apuntado a mano",
  ].filter(Boolean).join(" · ");
  const { form, abre, msg } = useCorregir(user, h, e, nombre, cambiado);
  return (
    <FilaHecho nombre={nombre} mas={mas} cardio={cardio}>
      {form ?? <button className="cantidad-compra" aria-label={`Corregir: ${nombre}, ${principal}`} onClick={abre}>{principal}</button>}
      {msg && <p className="error fallo-compra" role="alert">{msg}</p>}
    </FilaHecho>
  );
}
