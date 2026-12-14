import { useEffect, useRef, useState } from "react";
import { type Cinta, enVentana, frase, type Guiada, invoke, num, type Objetivo, type Plan, reloj, type Tramo, type User, usar } from "./api";
import Figura from "./Figura";
import { type AjustesVoz, Locutor } from "./locutor";
import type { Vista } from "./Menu";

const media = (p: Tramo[]) => p.reduce((t, x) => t + (x.speed / 3.6) * x.seconds, 0);

/** Los tramos: el ancho es lo que duran; el alto, la velocidad. Debajo, la cuesta de cada uno. */
function Perfil({ parts, part, progress }: { parts: Tramo[]; part?: number; progress?: number }) {
  const max = Math.max(5, ...parts.map((p) => p.speed));
  return (
    <div className="perfil" role="img" aria-label={parts.map((p) => `${p.name}, ${num(p.speed)} km/h al ${p.incline} %`).join(". ")}>
      {parts.map((p, i) => (
        <div key={i} className={part === undefined ? "" : i < part ? "pasado" : i === part ? "este" : ""} style={{ flexGrow: p.seconds }}>
          <span><i style={{ height: `${(p.speed / max) * 100}%` }}><b>{num(p.speed)}</b></i></span>
          <em className={p.incline ? "sube" : ""}>{p.incline} %</em>
        </div>
      ))}
      {progress !== undefined && <u style={{ left: `${progress * 100}%` }} />}
    </div>
  );
}

export default function SesionCinta({ user, ver }: { user: User; ver: (v: Vista) => void }) {
  const { data: d, error, pedir } = usar<Cinta>("get_treadmill", { userId: user.id }, 500);
  if (error && !d) return <p className="error">{frase(error)}</p>;
  if (!d) return null;
  return d.guide ? <EnMarcha d={d} g={d.guide} pedir={pedir} salir={() => ver("hoy")} /> : <Preparar user={user} d={d} pedir={pedir} />;
}

function Preparar({ user, d, pedir }: { user: User; d: Cinta; pedir: () => void }) {
  const { data: plan } = usar<Plan | null>("get_plan", { userId: user.id });
  const toca = plan?.days.find((x) => x.date === plan.today)?.tasks.find((t) => !t.item && !t.done)?.minutes;
  const [elegido, elige] = useState<Objetivo>();
  const [msg, setMsg] = useState("");
  const goal = elegido ?? { km: false, amount: toca ?? 20 };
  const { data: g, error } = usar<Guiada>("belt_preview", { userId: user.id, goal });
  if (plan === undefined) return null;
  const pasa = (n: number) => elige({ ...goal, amount: goal.km ? Math.min(15, Math.max(0.5, goal.amount + n * 0.5)) : Math.min(120, Math.max(5, goal.amount + n * 5)) });
  const cambia = (km: boolean) => {
    if (km === goal.km) return;
    // El equivalente, para no empezar de cero al cambiar.
    const m = g ? media(g.parts) : 2000;
    const min = g ? g.parts.reduce((t, p) => t + p.seconds, 0) / 60 : 20;
    elige(km ? { km, amount: Math.max(0.5, Math.round(m / 500) / 2) } : { km, amount: Math.max(5, Math.round(min / 5) * 5) });
  };
  const vamos = () => invoke("belt_go", { userId: user.id, goal }).then(pedir, (e) => setMsg(frase(String(e))));
  return (
    <>
      <h1>Cinta</h1>
      <p className="soft baja">{toca ? `Hoy tocan ${toca} minutos. ` : ""}La app lleva la velocidad y la inclinación. Tú la arrancas, y puedes pararla o cambiarla con sus botones cuando quieras.</p>
      <div className="bloque preparar">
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
          <Perfil parts={g.parts} />
          <p className="leyenda"><i className="tramo c" /> Velocidad, en km/h <i className="tramo f" /> Cuesta, en %</p>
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
    if (g.state === "ending" && g.complete) return "fin";
    return null;
  }
  if (g.state !== "going") return null;
  if (a.moreSpeed !== g.moreSpeed || a.moreIncline !== g.moreIncline) return "cinta-ajuste";
  const sig = g.parts[g.part + 1];
  if (a.part !== g.part || a.left <= 10 || g.left > 10 || !sig) return null;
  const este = g.parts[g.part];
  if (sig.name === "Aflojar") return este.name === "Aflojar" ? null : "cinta-aflojar";
  if (sig.incline !== este.incline) return sig.incline > este.incline ? "cinta-cuesta" : "cinta-baja";
  return sig.speed === este.speed ? null : sig.speed > este.speed ? "cinta-rapido" : "cinta-suave";
}

const CLAVES = ["cinta-lista", "cinta-empieza", "cinta-rapido", "cinta-suave", "cinta-cuesta", "cinta-baja", "cinta-aflojar", "cinta-ajuste", "cinta-pausa", "fin"];

function EnMarcha({ d, g, pedir, salir }: { d: Cinta; g: Guiada; pedir: () => void; salir: () => void }) {
  const { data: voz } = usar<AjustesVoz>("get_voice");
  const locutor = useRef<Locutor>(undefined);
  const antes = useRef<Guiada>(undefined);
  const [dicho, setDicho] = useState("");
  const [seguro, setSeguro] = useState(false);
  const [msg, setMsg] = useState("");
  useEffect(() => {
    if (!voz) return;
    // Habla solo el PC: con el móvil abierto a la vez se oiría doble.
    const l = new Locutor(enVentana ? voz : { ...voz, voz: "" });
    locutor.current = l;
    l.prepara(CLAVES);
    return () => void setTimeout(() => l.cierra(), 5000);
  }, [voz]);
  useEffect(() => {
    if (!voz) return;
    const c = dice(antes.current, g);
    antes.current = g;
    const t = c && locutor.current?.decir({ clave: c, prioridad: 3 });
    if (t) setDicho(t);
  }, [g, voz]);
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
  const quieta = ["waiting", "paused", "parked"].includes(g.state);
  const texto = !d.connected ? "Sin señal de la cinta. Si quieres pararla, usa su botón."
    : g.state === "waiting" ? "Súbete, engánchate la llave y pulsa el botón de arrancar de la cinta."
    : g.state === "paused" ? "En pausa. Cuando quieras seguir, pulsa el botón de arrancar."
    : g.state === "parked" ? "Lleva un rato parada. Pulsa «Seguir» y luego arranca la cinta."
    : g.state === "taking" ? "Enseguida la llevo yo."
    : g.state === "ending" ? "Parando. No te bajes hasta que se quede quieta."
    : dicho || (sig ? `Luego, ${sig.name.toLowerCase()}: ${num(sig.speed)} km/h${sig.incline ? ` al ${sig.incline} %` : ""}` : "Último tramo.");

  if (g.state === "done")
    return (
      <>
        <h1>{g.complete ? "Hecho" : "Lo dejamos aquí"}</h1>
        <div className="cuerpo">{[["Distancia", `${num(g.meters / 1000, 2)} km`], ["Tiempo", reloj(g.seconds)]].map(([n, v]) => <div key={n}><p className="soft">{n}</p><p className="num">{v}</p></div>)}</div>
        <p className="baja">{g.moreSpeed < -0.05 || g.moreIncline < -0.5 ? "La próxima será un poco más suave." : g.complete && g.moreSpeed > 0.05 ? "Has ido más rápido de lo previsto: la próxima lo tendrá en cuenta." : g.complete ? "La próxima subirá un poquito." : ""}{g.seconds >= 60 ? " El paseo queda en tu historial." : ""}</p>
        {msg && <p className="error" role="alert">{msg}</p>}
        <div className="fila"><button className="go" onClick={cerrar}>Terminar</button></div>
      </>
    );
  return (
    <div className="ses cardio guiada">
      <div className="st"><h1>{g.title}</h1><span className="num">{reloj(g.seconds)}</span>
        <button onClick={salir}>Ocultar</button>
        {g.state !== "ending" && <button className={seguro ? "seguro" : ""} onClick={() => (seguro ? haz("end") : setSeguro(true))}>{seguro ? "¿Seguro?" : "Terminar"}</button>}</div>
      <div className="sm">
        <div className="esc">
          <Figura id={(w?.speed ?? 0) >= 7 ? "correr" : "cinta"} grande t={quieta || !d.connected ? () => 0 : undefined} />
          <p className="voz" role="status">{msg || texto}</p>
        </div>
        <div className="cont">
          <p>{quieta ? (g.state === "waiting" ? "Preparada" : "En pausa") : g.state === "ending" ? "Parando" : este.name}</p>
          <p className="num">{num(w?.speed ?? 0)}</p>
          <p>km/h, al {num(w?.incline ?? 0, 0)} %{g.state === "going" && <><br /><span className="soft">Cambia en {reloj(g.left)}</span></>}</p>
          {g.state === "parked" && <button className="go" onClick={() => haz("resume")}>Seguir</button>}
        </div>
      </div>
      <div className="abajo">
        <Perfil parts={g.parts} part={g.part} progress={g.progress} />
        <dl>{[["Quedan", g.goal.km ? `${num(queda / 1000, 2)} km` : reloj(queda)], ["Distancia", `${num(g.meters / 1000, 2)} km`], ["Calorías", `${w?.kcal ?? 0}`], ...(w?.pulse ? [["Pulso aproximado", `${w.pulse}`]] : [])].map(([n, v]) => <div key={n}><dt>{n}</dt><dd className="num">{v}</dd></div>)}</dl>
      </div>
    </div>
  );
}
