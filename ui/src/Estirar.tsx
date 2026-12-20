import { useEffect, useMemo, useRef, useState } from "react";
import { enVentana, type Estira, frase, invoke, type PasoEstira, reloj, type Sore, type User, usar } from "./api";
import { useRecuerda } from "./recuerda";
import { useAtras } from "./atras";
import Figura from "./Figura";
import { EX } from "./figura/movimientos";
import { type AjustesVoz, Locutor } from "./locutor";
import { Accion } from "./platos";
import guion from "./voz-guion.json";

type Propuesta = { steps: PasoEstira[]; minutes: number; since: number };

/** Abre los estiramientos. `done`: lo que se acaba de hacer, por si aún no está guardado. */
export function irEstirar(done: string[] = [], incline = 0) {
  sessionStorage.setItem("estirar", JSON.stringify({ done, incline }));
  dispatchEvent(new Event("estirar"));
}

/** Lo que se tarda: los de dos lados, dos veces, con lo de colocarse. Igual que `lasts` en core/src/stretch.rs. */
const dura = (l: PasoEstira[], de: Map<string, Estira>) => l.reduce((t, s) => t + (de.get(s.id)?.sides ? 2 * s.seconds + 14 : s.seconds + 8), 0);
const minutos = (s: number) => Math.max(1, Math.round(s / 60));
export const ZONAS: Record<string, string> = { piernas: "Piernas", brazos: "Brazos y pecho", abdomen: "Abdomen", espalda: "Glúteos y espalda" };

export default function Estirar({ user, salir }: { user: User; salir: () => void }) {
  const { data: libro } = usar<Estira[]>("get_stretches");
  const { data: voz, error: sinVoz } = usar<AjustesVoz>("get_voice");
  const [pasos, setPasos] = useState<PasoEstira[]>();
  const [fuera, setFuera] = useState<string[]>([]);
  const [corre, setCorre] = useState(false);
  const [msg, setMsg] = useState("");
  useEffect(() => {
    const { done = [], incline = 0, steps } = JSON.parse(sessionStorage.getItem("estirar") ?? "{}") as { done?: string[]; incline?: number; steps?: PasoEstira[] };
    sessionStorage.removeItem("estirar");
    // Uno suelto o unos elegidos, tal cual; si no, los que tocan con lo de hace un rato o, sin nada, uno de cada sitio.
    void (async () => {
      if (steps) return setPasos(steps);
      const o = await invoke<Propuesta | null>("get_stretch_offer", { userId: user.id });
      setPasos(o?.steps ?? (await invoke<PasoEstira[]>("propose_stretches", { userId: user.id, done, incline })));
    })().catch((e) => setMsg(frase(String(e))));
  }, []);
  if (msg) return <p className="error">{msg}</p>;
  if (!libro || !pasos || (!voz && !sinVoz)) return null;
  const de = new Map(libro.map((s) => [s.id, s]));
  const van = pasos.filter((s) => !fuera.includes(s.id));
  if (corre) return <Guiado user={user} pasos={van} de={de} voz={voz ?? { voz: "", voces: [], nivel: 1, contar: false, volumen: 100 }} salir={salir} />;
  return (
    <>
      <div className="cab"><h1>Estirar</h1><Accion ico="cerrar" titulo="Cerrar" sinAyuda onClick={salir} /></div>
      {pasos.length === 0 ? <p className="baja">Con lo que te duele hoy, mejor no estirar nada. Descansa esas zonas.</p> : <>
        <p className="soft baja">{van.length} {van.length === 1 ? "estiramiento" : "estiramientos"}, unos {minutos(dura(van, de))} min. Tiene que tirar, no doler. Toca uno para quitarlo.</p>
        {pasos.some((s) => s.soft) && <p className="ojo">Donde tienes agujetas, más corto y sin forzar.</p>}
        <div className="fila vamos"><button className="go" disabled={!van.length} onClick={() => setCorre(true)}>Empezar</button></div>
        <div className="fichas estirar-fichas">
          {pasos.map((s) => {
            const e = de.get(s.id)!;
            const no = fuera.includes(s.id);
            return (
              <button key={s.id} aria-pressed={!no} className={no ? "quitada" : ""} onClick={() => setFuera(no ? fuera.filter((x) => x !== s.id) : [...fuera, s.id])}>
                <Figura id={s.id} /><b>{e.name}</b><span className="soft">{no ? "Quitado" : `${s.seconds} s${e.sides ? " por lado" : ""}${s.soft ? ", suave" : ""}`}</span>
              </button>
            );
          })}
        </div>
      </>}
    </>
  );
}

const PRONTO = 7;
const LADO = 5;
const CLAVES = Object.keys(guion).filter((k) => k.startsWith("estira-"));

/** Uno detrás de otro: colocarse, aguantar respirando y, los de un lado, cambiar al otro. */
function Guiado({ user, pasos, de, voz, salir }: { user: User; pasos: PasoEstira[]; de: Map<string, Estira>; voz: AjustesVoz; salir: () => void }) {
  const turnos = useMemo(() => pasos.flatMap((p) => (de.get(p.id)!.sides ? [{ p, lado: 0 }, { p, lado: 1 }] : [{ p, lado: 0 }])), []);
  const m = useRef<{ k: number; haz: boolean; t: number }>({ k: 0, haz: false, t: 0 });
  const hecho = useRef<Record<string, number>>({});
  const total = useRef(0);
  const tic = useRef(0);
  const guardado = useRef(false);
  const [pausa, setPausa] = useState(false);
  const [fin, setFin] = useState(false);
  const [msg, setMsg] = useState("");
  const [, pinta] = useState(0);
  const locutor = useRef<Locutor>(undefined);
  const dicho = useRef<{ texto: string; hasta: number }>(undefined);
  const di = (clave: string, luego?: string) => {
    const texto = locutor.current?.decir({ clave, luego, prioridad: 3 });
    if (texto) dicho.current = { texto, hasta: total.current + (texto.length > 45 ? 7 : 4) };
  };
  const presenta = (k: number) => {
    const { p, lado } = turnos[k];
    if (lado) return di("estira-lado");
    const suelo = de.get(p.id)!.floor && (k === 0 || !de.get(turnos[k - 1].p.id)!.floor);
    di(suelo ? "estira-suelo" : k === 0 ? "estira-empieza" : `estira:${p.id}`, suelo || k === 0 ? `estira:${p.id}` : undefined);
  };
  useEffect(() => {
    const l = new Locutor(enVentana ? voz : { ...voz, voz: "" });
    locutor.current = l;
    l.prepara([...CLAVES, ...pasos.map((p) => `estira:${p.id}`)]);
    presenta(0);
    return () => void setTimeout(() => l.cierra(), 6000);
  }, []);
  const prepara = (k: number) => (turnos[k].lado ? LADO : PRONTO);
  const sigue = () => {
    const k = m.current.k + 1;
    if (k >= turnos.length) return setFin(true);
    m.current = { k, haz: false, t: 0 };
    presenta(k);
  };
  useEffect(() => {
    if (pausa || fin) return void (tic.current = 0);
    tic.current ||= performance.now();
    const r = setInterval(() => {
      const ahora = performance.now();
      const dt = Math.min(1, (ahora - tic.current) / 1000);
      tic.current = ahora;
      const x = m.current;
      const { p } = turnos[x.k];
      total.current += dt;
      const antes = x.t;
      x.t += dt;
      if (!x.haz) {
        if (x.t >= prepara(x.k)) {
          m.current = { ...x, haz: true, t: 0 };
          if (!turnos[x.k].lado || voz.nivel > 1) di(p.soft ? "estira-suave" : "estira-ya");
        }
      } else {
        hecho.current[p.id] = (hecho.current[p.id] ?? 0) + dt;
        const pasa = (s: number) => antes < s && x.t >= s;
        if (voz.nivel > 0 && p.seconds >= 25 && pasa(p.seconds / 2)) di("estira-animo");
        else if (pasa(p.seconds - 5)) di("estira-acaba");
        if (x.t >= p.seconds) sigue();
      }
      pinta((n) => n + 1);
    }, 100);
    return () => clearInterval(r);
  });
  useEffect(() => {
    if (pausa) locutor.current?.calla();
  }, [pausa]);
  // Al acabar, o al dejarlo, se apunta solo lo que se haya aguantado.
  const guarda = () => {
    const items = Object.entries(hecho.current).map(([id, s]) => [id, Math.round(s)] as const).filter(([, s]) => s >= 5);
    if (guardado.current || !items.length) return;
    guardado.current = true;
    invoke("add_stretch", { userId: user.id, seconds: Math.max(1, Math.round(total.current)), items }).then(() => dispatchEvent(new Event("apuntado")), (e) => ((guardado.current = false), setMsg(frase(String(e)))));
  };
  useEffect(() => {
    if (!fin) return;
    guarda();
    if (hecho.current[turnos[turnos.length - 1].p.id]) di("estira-fin");
  }, [fin]);
  const alSalir = useRef(guarda);
  alSalir.current = guarda;
  useEffect(() => () => alSalir.current(), []);
  useAtras(!fin, () => setFin(true));
  useEffect(() => {
    if (!enVentana) return;
    void invoke("exercise_fullscreen", { on: true });
    return () => void invoke("exercise_fullscreen", { on: false });
  }, []);
  useEffect(() => {
    let w: WakeLockSentinel | undefined;
    navigator.wakeLock?.request("screen").then((x) => (w = x), () => {});
    return () => void w?.release();
  }, []);

  const x = m.current;
  const { p, lado } = turnos[x.k];
  const e = de.get(p.id)!;
  if (fin) {
    const l = Object.entries(hecho.current).filter(([, s]) => s >= 5);
    return (
      <>
        <h1>{l.length ? "Estirado" : "Lo dejamos aquí"}</h1>
        {l.length > 0 && <>
          <div className="cuerpo">{[["Tiempo", reloj(total.current)], [l.length === 1 ? "Estiramiento" : "Estiramientos", `${l.length}`]].map(([n, v]) => <div key={n}><p className="soft">{n}</p><p className="num">{v}</p></div>)}</div>
          <p className="baja">Queda en tu historial.{e.floor ? " Siéntate un momento antes de ponerte de pie." : ""}</p>
        </>}
        {msg && <p className="error" role="alert">{msg} <button className="enlace dentro" onClick={() => (setMsg(""), guarda())}>Guardar otra vez</button></p>}
        <div className="fila"><button className="go" onClick={salir}>Hecho</button></div>
      </>
    );
  }
  const mov = EX[p.id];
  const [a, b] = mov.aguanta!;
  // Colocándose, el muñeco entra en la postura; aguantando, respira en ella.
  const momento = () => {
    const y = m.current;
    const t = y.t + (tic.current ? Math.min(1, (performance.now() - tic.current) / 1000) : 0);
    if (b - a === 1) return y.haz ? t / (mov.s as number) : 0;
    return y.haz ? a + (b - a) * (0.5 - 0.5 * Math.cos((2 * Math.PI * t) / 7)) : a * Math.min(1, t / (prepara(y.k) - 1));
  };
  const queda = x.haz ? p.seconds - x.t : prepara(x.k) - x.t;
  const luego = turnos.slice(x.k + 1).find((y) => y.p !== p);
  const parte = x.haz ? Math.min(1, x.t / p.seconds) : 0;
  const n = pasos.indexOf(p);
  return (
    <div className="ses estirando">
      <div className="st"><h1>{e.name}</h1><span className="soft">{n + 1} de {pasos.length}</span><span className="num">{reloj(total.current)}</span>
        <button onClick={() => setPausa(!pausa)}>{pausa ? "Seguir" : "Pausa"}</button><button onClick={() => setFin(true)}>Terminar</button></div>
      <div className="sm">
        <div className="esc">
          <Figura id={lado ? `${p.id}~` : p.id} grande t={momento} />
          <p className="voz" role="status">{dicho.current && dicho.current.hasta > total.current ? dicho.current.texto : e.tips[x.haz ? Math.min(2, 1 + Math.floor(parte * 2)) : 0]}</p>
        </div>
        <div className="cont">
          <p>{x.haz ? (p.soft ? "Aguanta, muy suave" : "Aguanta") : lado ? "Cambia de lado" : "Colócate"}</p>
          <p className="num">{Math.max(0, Math.ceil(queda))}</p>
          <p>{e.sides ? `${lado ? "Segundo" : "Primer"} lado` : e.muscle}</p>
          <button className="go" onClick={() => (x.haz ? sigue() : (m.current = { ...x, haz: true, t: 0 }), pinta((q) => q + 1))}>{x.haz ? "Siguiente" : "Ya"}</button>
        </div>
      </div>
      <div className="sb">
        <div className="series">
          {(e.sides ? [0, 1] : [0]).map((l) => (
            <div key={l} className={`serie ${l === lado ? "act" : ""}`}><span className="num">{l + 1}</span><div className="cel"><i><b style={{ transform: `scaleX(${l < lado ? 1 : l === lado ? parte : 0})` }} /></i></div></div>
          ))}
        </div>
        {luego && <div className="luego"><Figura id={luego.p.id} /><div><p className="soft">Después</p><p>{de.get(luego.p.id)!.name}</p></div></div>}
      </div>
    </div>
  );
}

/** Al acabar de hacer ejercicio, mientras el cuerpo está caliente. Con «Ahora no», por ese ya no sale más. */
export function ProponEstirar({ user }: { user: User }) {
  const { data: o, pedir } = usar<Propuesta | null>("get_stretch_offer", { userId: user.id }, 15000);
  const { data: libro } = usar<Estira[]>("get_stretches");
  useEffect(() => {
    addEventListener("apuntado", pedir);
    return () => removeEventListener("apuntado", pedir);
  }, []);
  if (!o || !libro) return null;
  const musculos = [...new Set(o.steps.map((s) => libro.find((x) => x.id === s.id)!.name.split(/,| en | de pie| por /)[0].toLowerCase()))];
  return (
    <section className="bloque en-viaje propon-estirar">
      <Figura id={o.steps[0].id} />
      <div>
        <h2>Estira ahora, {o.minutes} min</h2>
        <p className="soft">Aún estás caliente: {musculos.slice(0, 4).join(", ")}{musculos.length > 4 ? ` y ${musculos.length - 4} más` : ""}.</p>
      </div>
      <div className="viaje-datos">
        <button className="go" onClick={() => irEstirar()}>Estirar</button>
        <button className="go b" onClick={() => void invoke("refuse_stretch", { userId: user.id, since: o.since }).then(pedir)}>Ahora no</button>
      </div>
    </section>
  );
}

const DUELE = ["", "Agujetas", "Duele mucho"];

/** Las agujetas de hoy: se dicen con su icono en la racha (`abierto`), y ajustan la tabla y los estiramientos de ese día. */
export function Agujetas({ user, abierto, cerrar, cambiado }: { user: User; abierto: boolean; cerrar: () => void; cambiado: () => void }) {
  const { data: hoy, pedir } = usar<Sore>("get_soreness", { userId: user.id }, 60000);
  const [v, setV] = useState<Sore>();
  const [msg, setMsg] = useState("");
  if (!hoy) return null;
  const tiene = Object.entries(hoy);
  const deja = () => (setV(undefined), setMsg(""), cerrar());
  const manda = (areas: Sore) => invoke("set_soreness", { userId: user.id, areas }).then(() => (deja(), pedir(), cambiado()), (e) => setMsg(frase(String(e))));
  if (!abierto) {
    if (!tiene.length) return null;
    const fuerte = tiene.some(([, n]) => n > 1);
    return (
      <section className="bloque en-viaje agujetas">
        <div><h2>Hoy, con cuidado</h2>
          <p className="soft">{tiene.map(([a, n]) => `${ZONAS[a]}: ${DUELE[n].toLowerCase()}`).join(" · ")}. {fuerte ? "Lo que duele mucho hoy no se trabaja ni se estira. Si no se va en unos días, consúltalo." : "La tabla va más suave en esa zona. Moverse un poco ayuda."}</p></div>
        <div className="viaje-datos"><button className="go b" onClick={() => void manda({})}>Ya no tengo</button></div>
      </section>
    );
  }
  const de = v ?? hoy;
  return (
    <section className="bloque en-viaje agujetas lesion">
      <Accion ico="cerrar" className="cerrar-receta" titulo="Cerrar" sinAyuda onClick={deja} />
      <div><h2>¿Dónde tienes agujetas?</h2>
        <p className="soft">Otro toque, si duele mucho. Vale para hoy.</p>
        {msg && <p className="error" role="alert">{msg}</p>}</div>
      <div className="zonas-agujetas">
        {Object.entries(ZONAS).map(([a, n]) => (
          <button key={a} className={`go b duele-${de[a] ?? 0}`} aria-label={`${n}: ${DUELE[de[a] ?? 0] || "bien"}`} onClick={() => {
            const { [a]: ya = 0, ...otras } = de;
            setV(ya === 2 ? otras : { ...otras, [a]: ya + 1 });
          }}>{n}{de[a] ? <small>{DUELE[de[a]]}</small> : null}</button>
        ))}
        <button className="go" disabled={!v} onClick={() => void manda(de)}>Guardar</button>
      </div>
    </section>
  );
}

/** El catálogo: cada uno con su ficha, y la tanda entera. */
export function CatalogoEstirar() {
  const { data: libro } = usar<Estira[]>("get_stretches");
  const [abierto, abrir] = useState<string>();
  const [zona, setZona] = useRecuerda("estirar-zona", "", (z) => !z || z in ZONAS);
  useAtras(!!abierto, () => abrir(undefined));
  if (!libro) return null;
  const e = libro.find((x) => x.id === abierto);
  return (
    <>
      <div className="filtros">{["", ...Object.keys(ZONAS)].map((z) => <button key={z} aria-pressed={z === zona} onClick={() => setZona(z)}>{z ? ZONAS[z] : "Todos"}</button>)}</div>
      <div className="fila vamos"><button className="go" onClick={() => irEstirar()}>Estirar ahora</button><span className="soft">Elige los que te van con lo que hayas hecho. Mejor en caliente.</span></div>
      <div className={e ? "catalogo con" : "catalogo"}>
        <div className="fichas">
          {libro.filter((x) => !zona || x.area === zona).map((x) => (
            <button key={x.id} aria-expanded={abierto === x.id} onClick={() => abrir(abierto === x.id ? undefined : x.id)}>
              <Figura id={x.id} /><b>{x.name}</b><span className="soft">{x.muscle}</span>
            </button>
          ))}
        </div>
        {e && (
          <aside key={e.id} className="receta ficha" ref={(x) => x?.scrollIntoView({ block: innerWidth < 1100 ? "start" : "nearest", behavior: "smooth" })}>
            <Accion ico="cerrar" className="cerrar-receta" titulo="Cerrar" sinAyuda onClick={() => abrir(undefined)} />
            <Figura id={e.id} />
            <h1>{e.name}</h1>
            <p className="soft">{e.muscle}. 30 segundos{e.sides ? " con cada lado" : ""}.{e.gear ? ` Necesitas: ${e.gear.toLowerCase()}.` : ""}</p>
            <ol>{e.tips.map((t) => <li key={t}>{t}</li>)}</ol>
            <p className="soft nota">Tiene que tirar, no doler. Sin rebotes y sin aguantar el aire.</p>
            <div className="fila"><button className="go" onClick={() => {
              sessionStorage.setItem("estirar", JSON.stringify({ steps: [{ id: e.id, seconds: 30, soft: false }] }));
              dispatchEvent(new Event("estirar"));
            }}>Hacerlo ahora</button></div>
          </aside>
        )}
      </div>
    </>
  );
}
