import { useEffect, useMemo, useRef, useState } from "react";
import { type Agenda, type AjustesEj, type Animado, type Cinta, enVentana, frase, type Guiada, hms, invoke, type Lesiones, num, type Objetivo, type Plan, reloj, type Tramo, type User, usar, cuanto, enKm, llevado, llevas, quedaCardio, puntosDe, type Ruta } from "./api";
import Etapa from "./Etapa";
import Figura from "./Figura";
import { type AjustesVoz, Locutor } from "./locutor";
import guion from "./voz-guion.json";
import lugares from "./voz-lugares.json";
import { alSalir, type Dicho, esSitio, frasesLugar, pasea, porRuta, type Punto } from "./voz-logica";
import type { Vista } from "./Menu";
import { BotonSes } from "./platos";
import { Elegir } from "./Combo";
import { irEstirar } from "./Estirar";
import Ojo from "./Ojo";

/** Metros de unos tramos, al ritmo previsto. */
const media = (p: Tramo[]) => p.reduce((t, x) => t + (x.speed / 3.6) * x.seconds, 0);

/** Los tramos: el ancho es lo que duran; el alto, la velocidad. Debajo, la cuesta de cada uno. */
function Perfil({ parts, part, within = 0 }: { parts: Tramo[]; part?: number; within?: number }) {
  const max = Math.max(5, ...parts.map((p) => p.speed));
  return (
    <div className="perfil" role="img" aria-label={parts.map((p) => `${p.name}, ${num(p.speed)} km/h al ${p.incline} %`).join(". ")}>
      {parts.map((p, i) => (
        <div key={i} className={part === undefined ? "" : i < part ? "pasado" : i === part ? "este" : ""} style={{ flexGrow: p.seconds }}>
          <span><i style={{ height: `${(p.speed / max) * 100}%` }}><b>{num(p.speed)}</b></i></span>
          <em className={p.incline ? "sube" : ""}>{p.incline} %</em>
          {i === part && <u style={{ left: `${within * 100}%` }} />}
        </div>
      ))}
    </div>
  );
}

export default function SesionCinta({ user, ver }: { user: User; ver: (v: Vista) => void }) {
  const { data: d, error, pedir } = usar<Cinta>("get_treadmill", { userId: user.id }, 500);
  if (error && !d) return <p className="error">{frase(error)}</p>;
  if (!d) return null;
  return d.guide ? <EnMarcha user={user} d={d} g={d.guide} pedir={pedir} salir={() => ver("hoy")} /> : <Preparar user={user} d={d} pedir={pedir} />;
}

/** Con algo que se carga al andar: si conviene andar y cómo lo hará la app. */
function conCuidado({ now, back, belt, ways }: Lesiones) {
  const que = now.map((x) => x.name.toLowerCase()).join(" y ");
  if (belt === "mild") return `Volviendo poco a poco (${back.join(", ").toLowerCase()}): las cuestas, como mucho al 4 %.`;
  const mejor = ways.includes("walk") ? "" : ways.includes("bike") ? " Hoy te va mejor la bici." : " Hoy, mejor descansar.";
  return `Por lo que te has hecho (${que}), la app irá en llano, a tu ritmo y sin ratos rápidos.${mejor}`;
}

function Preparar({ user, d, pedir }: { user: User; d: Cinta; pedir: () => void }) {
  const { data: plan } = usar<Plan | null>("get_plan", { userId: user.id });
  // Lo que queda del día, de 5 en 5: si ya se ha andado algo, no se empieza de cero.
  const tarea = plan?.days.find((x) => x.date === plan.today)?.tasks.find((t) => !t.item && !t.done);
  // Los días por distancia, los km que quedan (en décimas, desde medio km); si no, los minutos.
  const porKm = !!tarea && enKm(tarea);
  const toca = tarea && (porKm ? Math.max(0.5, Math.round(quedaCardio(tarea) * 10) / 10) : Math.max(5, tarea.minutes - tarea.walked));
  const { data: ajustes, pedir: pedirAj } = usar<AjustesEj>("get_exercise");
  const { data: rutas, pedir: pedirRutas } = usar<{ current: { id: string }; routes: { id: string; name: string; len: number; km: number }[] }>("get_route", { userId: user.id });
  const { data: agenda } = usar<Agenda | null>("get_agenda", { userId: user.id });
  const { data: dano } = usar<Lesiones>("get_injuries", { userId: user.id });
  const corre = !dano || dano.ways.includes("run");
  const llano = dano?.belt === "flat";
  const [elegido, elige] = useState<Objetivo>();
  // Lo último puesto en cada modo: al volver a él, vuelve lo que había (no un redondeo de la equivalencia).
  const antes = useRef<{ km?: number; min?: number }>({});
  const [msg, setMsg] = useState("");
  // Desde Correr o Caminar en Ejercicio, lo que se pidió; si no, correr si hoy toca correr.
  const [modo] = useState(() => {
    const m = sessionStorage.getItem("cinta-modo");
    sessionStorage.removeItem("cinta-modo");
    return m;
  });
  const hoyCorre = modo ? modo === "run" : agenda?.slots.find((r) => r.id === "cinta")?.how === "run";
  const goal0 = elegido ?? { km: porKm, amount: toca ?? 20, run: hoyCorre };
  const goal = { ...goal0, run: !!goal0.run && corre };
  // `ground` solo para volver a pedirla al cambiar las cuestas.
  const enRuta = !!ajustes?.onRoute;
  const { data: g, error } = usar<Guiada>("belt_preview", { userId: user.id, goal, ground: ajustes?.ground, ruta: enRuta && rutas?.current.id });
  /** La ruta en la que cuenta la cinta (la elegida para todo), o ninguna: entonces va al historial y nada más. */
  const ponRuta = (id: string) => (id ? invoke("set_route", { userId: user.id, id }).then(() => invoke("set_belt_on_route", { on: true })) : invoke("set_belt_on_route", { on: false }))
    .then(() => (pedirAj(), pedirRutas()), (e) => setMsg(frase(String(e))));
  if (plan === undefined || agenda === undefined || !dano) return null;
  const pasa = (n: number) => elige({ ...goal, amount: goal.km ? Math.min(15, Math.max(0.5, goal.amount + n * 0.5)) : Math.min(120, Math.max(5, goal.amount + n * 5)) });
  const cambia = (km: boolean) => {
    if (km === goal.km) return;
    antes.current[goal.km ? "km" : "min"] = goal.amount;
    const ya = antes.current[km ? "km" : "min"];
    if (ya !== undefined) return elige({ km, amount: ya, run: goal.run });
    // El equivalente, para no empezar de cero al cambiar.
    const m = g ? media(g.parts) : 2000;
    const min = g ? g.parts.reduce((t, p) => t + p.seconds, 0) / 60 : 20;
    elige(km ? { km, amount: Math.max(0.5, Math.round(m / 100) / 10), run: goal.run } : { km, amount: Math.max(5, Math.round(min)), run: goal.run });
  };
  const vamos = () => invoke("belt_go", { userId: user.id, goal }).then(pedir, (e) => setMsg(frase(String(e))));
  const seguir = () => invoke("belt_carry_on").then(pedir, (e) => setMsg(frase(String(e))));
  const l = d.left;
  return (
    <>
      <h1>{goal.run ? "Correr en la cinta" : "Caminar en la cinta"}</h1>
      {l && (
        <div className="bloque seguir-cinta">
          <div className="cab"><h2>Sigue donde lo dejaste</h2>
            <p className="soft">{l.title} · llevas {l.goal.km ? `${num(l.meters / 1000, 2)} de ${num(l.goal.amount)} km` : `${Math.floor(l.seconds / 60)} de ${l.goal.amount} min`}: te {l.goal.km ? `quedan ${num(Math.max(0, l.goal.amount - l.meters / 1000), 2)} km` : `quedan ${Math.max(1, Math.round(l.goal.amount - l.seconds / 60))} min`}</p></div>
          <Perfil parts={l.parts} part={l.part} within={l.within} />
          <div className="fila vamos"><button className="go" disabled={!d.connected} onClick={seguir}>Seguir</button><span className="soft">{d.connected ? "Sigue en el tramo en que ibas." : "Cuando la cinta esté encendida."} O elige abajo otra sesión.</span></div>
        </div>
      )}
      <p className="soft baja">{tarea ? (llevado(tarea) > 0 ? `${llevas(tarea)}: quedan ${cuanto(tarea, toca)}. ` : `Hoy tocan ${cuanto(tarea, toca)}. `) : ""}{goal.run ? "Ratos cortos de trote con ratos andando entre medias, que se alargan cada vez que terminas una. " : ""}La app lleva la velocidad y la inclinación. Tú la arrancas, y puedes pararla o cambiarla con sus botones cuando quieras.</p>
      {dano.belt !== "none" && <p className="ojo">{conCuidado(dano)}</p>}
      <div className="bloque preparar">
        {corre && <div className="filtros"><button aria-pressed={!goal.run} onClick={() => elige({ ...goal, run: false })}>Caminar</button><button aria-pressed={!!goal.run} onClick={() => elige({ ...goal, run: true })}>Correr</button></div>}
        {rutas && <label className="ruta-cinta">Ruta<Elegir etiqueta="Ruta" valor={enRuta ? rutas.current.id : ""} cambia={(id) => void ponRuta(id)}
          opciones={[{ valor: "", texto: "Ninguna" }, ...rutas.routes.map((r) => ({ valor: r.id, texto: `${r.name} · ${num(Math.min(r.km, r.len), 1)} de ${num(r.len, 1)} km` }))]} /></label>}
        {ajustes && enRuta && !llano && <div className="filtros"><button aria-pressed={ajustes.ground} onClick={() => void invoke("set_belt_ground", { on: true }).then(pedirAj)}>Cuestas de la ruta</button><button aria-pressed={!ajustes.ground} onClick={() => void invoke("set_belt_ground", { on: false }).then(pedirAj)}>Cuestas del plan</button></div>}
        <div className="filtros"><button aria-pressed={!goal.km} onClick={() => cambia(false)}>Por tiempo</button><button aria-pressed={goal.km} onClick={() => cambia(true)}>Por distancia</button></div>
        <span className="paso"><button aria-label="Menos" onClick={() => pasa(-1)}>−</button><b className="num">{goal.km ? `${num(goal.amount)} km` : `${goal.amount} min`}</b><button aria-label="Más" onClick={() => pasa(1)}>+</button></span>
      </div>
      {error && <p className="error">{frase(error)}</p>}
      {!d.connected && <p className="ojo">{d.on ? "Buscando la cinta. Comprueba que esté encendida." : "La lectura de la cinta está desactivada en Ajustes."}</p>}
      <div className="fila vamos"><button className="go" disabled={!d.connected || !g} onClick={vamos}>Vamos</button><span className="soft">Engánchate la llave de seguridad a la ropa.</span></div>
      {msg && <p className="error" role="alert">{msg}</p>}
      {g && (
        <div className="bloque">
          <div className="cab"><h2>{g.title}</h2><p className="soft">{goal.km ? `Unos ${Math.round(g.parts.reduce((t, p) => t + p.seconds, 0) / 60)} minutos` : `Unos ${num(media(g.parts) / 1000)} km`}, hasta {num(Math.max(...g.parts.map((p) => p.speed)))} km/h{Math.max(...g.parts.map((p) => p.incline)) > 0 && ` y el ${Math.max(...g.parts.map((p) => p.incline))} %`}</p></div>
          {ajustes?.route && enRuta && <Etapa ruta={rutas?.current.id} user={user} metros={0} quedan={media(g.parts)} />}
          <Perfil parts={g.parts} />
          <p className="leyenda"><i className="tramo c" /> Velocidad, en km/h {g.parts.some((p) => p.incline) && <><i className="tramo f" /> Cuesta, en %</>}</p>
          <ol className="tramos-lista">{g.parts.map((p, i) => <li key={i}><span>{p.name}</span><span className="num">{reloj(p.seconds)}</span><b className="num">{num(p.speed)} km/h</b><b className={`num ${p.incline ? "sube" : ""}`}>{p.incline} %</b></li>)}</ol>
        </div>
      )}
    </>
  );
}

/** Qué decir al cambiar algo. Como mucho, una cosa. */
function dice(a: Guiada | undefined, g: Guiada): string | null {
  if (!a || a.state !== g.state) {
    if (g.state === "waiting") return "cinta-lista";
    if (g.state === "going" && (a?.state === "taking" || a?.state === "waiting") && g.seconds < 30) return "cinta-empieza";
    if (g.state === "paused") return "cinta-pausa";
    if (g.state === "cooling") return "cinta-hecha";
    if (g.state === "ending" && g.complete) return "fin";
    return null;
  }
  if (g.state !== "going") return null;
  if (a.moreSpeed !== g.moreSpeed || a.moreIncline !== g.moreIncline) return "cinta-ajuste";
  const sig = g.parts[g.part + 1];
  if (a.part !== g.part || a.left <= 10 || g.left > 10 || !sig) return null;
  const este = g.parts[g.part];
  if (sig.name === "Aflojar") return este.name === "Aflojar" ? null : "cinta-aflojar";
  // En la ruta la cuesta cambia de uno en uno: solo se avisa si se va a notar.
  if (Math.abs(sig.incline - este.incline) >= (g.ground ? 2 : 1)) return sig.incline > este.incline ? "cinta-cuesta" : "cinta-baja";
  return Math.abs(sig.speed - este.speed) < 0.3 ? null : sig.speed > este.speed ? "cinta-rapido" : "cinta-suave";
}

const CLAVES = [...Object.keys(guion).filter((k) => k.startsWith("cinta-")), "fin"];

/** Cuánto se ha subido o bajado con los botones sobre lo previsto: lo que hay que deshacer para volver a ello. */
function Ajuste({ g }: { g: Guiada }) {
  const dato = (n: string, v: number, d: number, u: string) => {
    const cero = Math.abs(v) < 0.5 / 10 ** d;
    return <><dt>{n}</dt><dd className={`num ${cero ? "" : v > 0 ? "mas" : "menos"}`}>{cero ? "0" : `${v > 0 ? "+" : "−"}${num(Math.abs(v), d)}`} <small>{u}</small></dd></>;
  };
  return <dl className="ajuste-cinta" aria-label="Diferencia con lo previsto" title="Diferencia con lo previsto">{dato("Velocidad", g.moreSpeed, 1, "km/h")}{dato("Cuesta", g.moreIncline, 0, "%")}</dl>;
}

function EnMarcha({ user, d, g, pedir, salir }: { user: User; d: Cinta; g: Guiada; pedir: () => void; salir: () => void }) {
  const { data: voz } = usar<AjustesVoz>("get_voice");
  const { data: ajustes } = usar<AjustesEj>("get_exercise");
  const { data: ruta } = usar<{ current: Ruta; places: [string, number][]; played: boolean; routes: { id: string; km: number }[] }>("get_route", { userId: user.id }, 10000);
  const locutor = useRef<Locutor>(undefined);
  const antes = useRef<Guiada>(undefined);
  // Cuándo habló por última vez.
  const callada = useRef(0);
  // Lo que espera a que se calle para decirse; lo de la ruta no se pierde porque a la vez cambie el tramo.
  const cola = useRef<{ d: Dicho; hasta: number }[]>([]);
  // Los sitios de la ruta y hasta qué kilómetro se ha contado ya.
  const puntos = useMemo<Punto[]>(() => (ruta ? puntosDe(ruta.current, ruta.places).filter((p) => esSitio(p.n)) : []), [ruta?.current.id, ruta?.places.length]);
  const por = useRef<{ id: string; km: number }>(undefined);
  const saludo = useRef(false);
  const [dicho, setDicho] = useState("");
  const [seguro, setSeguro] = useState(false);
  const [msg, setMsg] = useState("");
  useEffect(() => {
    if (!voz) return;
    // Habla solo el PC: con el móvil abierto a la vez se oiría doble.
    const l = new Locutor(enVentana ? voz : { ...voz, voz: "" });
    locutor.current = l;
    l.prepara(CLAVES);
    for (const p of puntos) l.anade(frasesLugar(p.n, lugares));
    return () => void setTimeout(() => l.cierra(), 5000);
  }, [voz]);
  useEffect(() => {
    for (const p of puntos) locutor.current?.anade(frasesLugar(p.n, lugares));
  }, [puntos]);
  useEffect(() => {
    if (!voz) return;
    const a = antes.current;
    const en = (x: Guiada) => ({ seconds: x.seconds, meters: x.meters, km: x.goal.km, amount: x.goal.amount });
    const manda = dice(a, g);
    antes.current = g;
    if (a?.state !== "going") callada.current = performance.now();
    const ahora = performance.now();
    const apunta = (d: Dicho | null) => d && cola.current.push({ d, hasta: ahora + 25000 });
    if (g.state === "going") {
      const rutaId = ruta && ajustes?.onRoute ? ruta.current.id : "";
      if (ruta && rutaId) {
        const hecho = ruta.routes.find((r) => r.id === rutaId)?.km ?? 0;
        const km = hecho + Math.max(0, (d.walk?.meters ?? 0) - (ruta.played ? 0 : (d.walk?.played ?? 0))) / 1000;
        const p = por.current;
        // Al guardarse un paseo puede ir un momento hacia atrás; un salto grande no se ha andado ahora.
        if (p?.id !== rutaId || km - p.km > 0.15) por.current = { id: rutaId, km };
        else if (km > p.km) {
          apunta(porRuta(p.km, km, puntos, voz.nivel, ruta.current.stops.at(-1)?.[1]));
          p.km = km;
        }
        if (!saludo.current && voz.nivel > 0 && g.seconds >= 50) {
          saludo.current = true;
          apunta(alSalir(km, puntos));
        }
      }
      const c = a?.state === "going" ? pasea(en(a), en(g), voz.nivel, cola.current.length ? 0 : (ahora - callada.current) / 1000) : null;
      if (c) apunta({ clave: c, prioridad: 2 });
    } else if (g.state !== "taking") cola.current = [];
    cola.current = cola.current.filter((x) => x.hasta > ahora);
    const toca = manda ? { clave: manda, prioridad: 3 as const } : !locutor.current?.habla && ahora - callada.current > 4000 ? cola.current.shift()?.d : undefined;
    if (toca) callada.current = ahora;
    const t = toca && locutor.current?.decir(toca);
    if (t) setDicho(t);
  }, [g, voz]);
  // Alguien me anima mientras ando. Lo de antes de empezar, no.
  const { data: gente } = usar<{ cheered: Animado[] }>("get_share", { userId: user.id }, 3000);
  const ultimo = useRef<string>(undefined);
  useEffect(() => {
    if (!gente) return;
    const at = gente.cheered[0]?.at ?? "";
    const nuevo = ultimo.current !== undefined && at > ultimo.current;
    ultimo.current = at;
    if (!nuevo) return;
    callada.current = performance.now();
    const t = locutor.current?.decir({ clave: "cinta-te-animan", prioridad: 2 });
    setDicho(`${gente.cheered[0].icon} ${gente.cheered[0].name} te anima. ${t ?? ""}`);
  }, [gente]);
  // La cámara ve que la cinta va sola.
  const sola = d.walking === false && (d.walk?.speed ?? 0) > 0 && g.state === "going";
  useEffect(() => {
    if (!sola) return;
    const avisa = () => locutor.current?.decir({ clave: "cinta-no-andas", prioridad: 3 });
    avisa();
    const t = setInterval(avisa, 30000);
    return () => clearInterval(t);
  }, [sola]);
  useEffect(() => {
    if (!dicho) return;
    const t = setTimeout(() => setDicho(""), 6000);
    return () => clearTimeout(t);
  }, [dicho]);
  useEffect(() => {
    if (!seguro) return;
    const t = setTimeout(() => setSeguro(false), 4000);
    return () => clearTimeout(t);
  }, [seguro]);
  useEffect(() => {
    let w: WakeLockSentinel | undefined;
    navigator.wakeLock?.request("screen").then((x) => (w = x), () => {});
    return () => void w?.release();
  }, []);

  const haz = (what: string) => invoke("belt_do", { what }).then(pedir, (e) => setMsg(frase(String(e))));
  const cerrar = () => invoke("belt_do", { what: "close" }).then(() => (dispatchEvent(new Event("apuntado")), salir()), (e) => setMsg(frase(String(e))));
  const este = g.parts[g.part];
  const sig = g.parts[g.part + 1];
  const w = d.walk;
  const meta = g.goal.km ? g.goal.amount * 1000 : g.goal.amount * 60;
  const queda = Math.max(0, meta - (g.goal.km ? g.meters : g.seconds));
  // Lo que queda por andar, según lo previsto: para saber dónde acabará.
  const faltan = media(g.parts.slice(g.part + 1)) + media([este]) * (1 - g.within);
  const suave = g.state === "cooling";
  // Por distancia, lo que se tardará en lo que falta, a este ritmo.
  const quedaTiempo = suave ? g.cool : g.goal.km ? g.left + g.parts.slice(g.part + 1).reduce((t, p) => t + p.seconds, 0) : queda;
  const quieta = ["waiting", "paused", "parked"].includes(g.state);
  const texto = !d.connected && !quieta ? "Sin señal de la cinta. Si quieres pararla, usa su botón."
    : !d.connected && g.state !== "parked" ? "Buscando la cinta. Comprueba que esté encendida."
    : g.state === "waiting" ? "Súbete, engánchate la llave y pulsa el botón de arrancar de la cinta."
    : g.state === "paused" ? "En pausa. Para seguir, ahora o más tarde, arranca la cinta."
    : g.state === "parked" ? "Es de otro día. Pulsa «Seguir» y luego arranca la cinta."
    : g.state === "taking" ? "Enseguida la llevo yo."
    : g.state === "ending" ? "Parando. No te bajes hasta que se quede quieta."
    : suave ? dicho || "Ya está hecho. Un rato suave y paro la cinta."
    : d.walking === false && (w?.speed ?? 0) > 0 ? "No te veo andar: la sesión espera y no cuenta."
    : dicho || (g.moreSpeed || g.moreIncline ? "Seguimos con tu ajuste." : sig ? "" : "Último tramo.");

  if (g.state === "done") return <Resumen g={g} msg={msg} seguir={() => void haz("reopen")} cerrar={() => void cerrar()} estirar={() => void invoke("belt_do", { what: "close" }).then(() => irEstirar([g.title.startsWith("Correr") ? "run" : "walk"], media(g.parts) && Math.max(...g.parts.map((p) => p.incline))), (e) => setMsg(frase(String(e))))} />;
  const cifras: [string, string, string][] = [
    ["Velocidad", num(w?.speed ?? 0), "km/h"],
    ["Cuesta", num(w?.incline ?? 0, 0), "%"],
    ["Llevas", hms(g.seconds), ""],
    ["Quedan", hms(quedaTiempo), ""],
    ["Distancia", num(g.meters / 1000, 2), g.goal.km ? `de ${num(g.goal.amount)} km` : "km"],
    ["Calorías", num(g.kcal, 0), ""],
    ...(w?.pulse ? [["Pulso aproximado", `${w.pulse}`, ""] as [string, string, string]] : []),
  ];
  return (
    <div className="ses cardio guiada">
      <div className="st"><h1>{g.title}</h1></div>
      <dl className="marcador">{cifras.map(([n, v, u]) => <div key={n}><dt>{n}</dt><dd className="num">{v}{u && <small> {u}</small>}</dd></div>)}</dl>
      <div className="ahora">
        <p><b>{quieta ? (g.state === "waiting" ? "Preparada" : "En pausa") : g.state === "ending" ? "Parando" : suave ? "Hecho: rato suave" : este.name}</b>{g.state === "going" && sig && <> Cambia en <span className="num">{reloj(g.left)}</span> <span className="soft">a {sig.name.toLowerCase()}, {num(sig.speed)} km/h{sig.incline ? ` al ${sig.incline} %` : ""}</span></>}</p>
        {g.state === "parked" && <button className="go" onClick={() => haz("resume")}>Seguir</button>}
      </div>
      <Perfil parts={g.parts} part={g.part} within={g.within} />
      {ajustes?.route && ajustes.onRoute ? <Etapa user={user} metros={w?.meters ?? 0} quedan={faltan} hoy /> : <div />}
      <div className="dicho"><Figura id={(w?.speed ?? 0) >= 7 ? "correr" : "cinta"} vel={quieta || !d.connected ? 0 : (w?.speed ?? 0)} cuesta={w?.incline ?? 0} /><p role="status">{msg || texto}</p>
        {!suave && <Ajuste g={g} />}
        <div className="botones-ses">
          <Ojo sitio="cinta" />
          {(g.moreSpeed || g.moreIncline) && (g.state === "going" || g.state === "taking") ? <BotonSes ico="volver" texto="Lo previsto" onClick={() => void haz("plan").then(() => locutor.current?.decir({ clave: "cinta-previsto", prioridad: 3 }))} /> : null}
          {quieta ? <BotonSes ico="luego" texto="Seguir luego" onClick={() => void invoke("belt_do", { what: "later" }).then(salir, (e) => setMsg(frase(String(e))))} /> : <BotonSes ico="ocultar" texto="Ocultar" onClick={salir} />}
          {g.state !== "ending" && <BotonSes ico="parar" texto={suave ? "Parar ya" : seguro ? "¿Seguro?" : "Terminar"} rojo={seguro} onClick={() => (seguro || suave ? haz("end") : setSeguro(true))} />}
        </div>
      </div>
    </div>
  );
}

/** Lo que se ha cambiado la mayor parte del tiempo, si la próxima lo va a tener en cuenta («1 km/h más rápido y con 2 % menos de cuesta»). */
function aprende(g: Guiada) {
  // Cortada antes, solo se aprende a ir más suave.
  const [v, c] = [g.usualSpeed, g.usualIncline].map((x) => (g.complete ? x : Math.min(0, x)));
  if (g.seconds < 60) return "";
  return [Math.abs(v) > 0.05 && `${num(Math.abs(v))} km/h más ${v > 0 ? "rápido" : "despacio"}`, Math.abs(c) >= 0.5 && `con ${num(Math.abs(c), 0)} % ${c > 0 ? "más" : "menos"} de cuesta`].filter(Boolean).join(" y ");
}

/**
 * Al terminar: lo hecho y, si se cortó antes, «Seguir» donde se quedó. Al salir sin pulsar nada (otra página, se cierra
 * la ventana) se cierra igual: si no, saldría otra vez al volver a la cinta.
 */
function Resumen({ g, msg, seguir, cerrar, estirar }: { g: Guiada; msg: string; seguir: () => void; cerrar: () => void; estirar: () => void }) {
  const ya = useRef(false);
  useEffect(() => () => {
    if (!ya.current) void invoke("belt_do", { what: "close" }).then(() => dispatchEvent(new Event("apuntado")), () => {});
  }, []);
  return (
    <>
      <h1>{g.complete ? "Hecho" : "Lo dejamos aquí"}</h1>
      <div className="cuerpo">{[["Distancia", `${num(g.meters / 1000, 2)} km`], ["Tiempo", hms(g.seconds)], ["Calorías", num(g.kcal, 0)]].map(([n, v]) => <div key={n}><p className="soft">{n}</p><p className="num">{v}</p></div>)}</div>
      <p className="baja">{aprende(g) ? `La mayor parte del tiempo has ido ${aprende(g)}: la próxima saldrá así.` : g.complete ? "La próxima subirá un poquito." : ""}{g.seconds >= 60 ? " El paseo queda en tu historial." : ""}</p>
      {msg && <p className="error" role="alert">{msg}</p>}
      <div className="botones-ses resumen-ses">
        {!g.complete && <BotonSes ico="empezar" texto="Seguir" onClick={() => ((ya.current = true), seguir())} />}
        {g.seconds >= 300 && <BotonSes ico="estirar" texto="Estirar" onClick={() => ((ya.current = true), estirar())} />}
        <BotonSes ico="listo" texto="Hecho" onClick={() => ((ya.current = true), cerrar())} />
      </div>
    </>
  );
}
