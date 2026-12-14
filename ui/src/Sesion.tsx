import { type RefObject, useEffect, useMemo, useRef, useState } from "react";
import { type Ejercicio, enVentana, frase, invoke, type Item, reloj, type User, usar } from "./api";
import { cantidad } from "./Entrenar";
import Figura from "./Figura";
import { EX } from "./figura-dibujo";
import { type AjustesVoz, Locutor } from "./locutor";
import { type Momento, toca } from "./voz-logica";

type Marcha = { i: number; serie: number; fase: "pronto" | "haz" | "descanso"; t: number };
type Hecho = { exercise: string; seconds: number; sets: number[] };

const PRONTO = 5;
const ritmo = (id: string) => EX[id as keyof typeof EX].s;

/** Un pitido corto: en una plancha no se mira la pantalla. */
function pitido(alto: boolean) {
  try {
    const c = new AudioContext();
    const o = c.createOscillator();
    const g = c.createGain();
    o.frequency.value = alto ? 880 : 587;
    g.gain.setValueAtTime(0.15, c.currentTime);
    g.gain.exponentialRampToValueAtTime(0.001, c.currentTime + 0.35);
    o.connect(g).connect(c.destination);
    o.start();
    o.stop(c.currentTime + 0.36);
    o.onended = () => void c.close();
  } catch { /* sin sonido se puede seguir */ }
}

type Props = { user: User; items: Item[]; ejercicios: Map<string, Ejercicio>; atras: RefObject<() => boolean>; cerrar: () => void };

export default function Sesion(p: Props) {
  const { data, error } = usar<AjustesVoz>("get_voice");
  return data || error ? <Marchando {...p} voz={data ?? { voz: "", voces: [], nivel: 1, contar: false, volumen: 100 }} /> : null;
}

function Marchando({ user, items, ejercicios, atras, cerrar, voz }: Props & { voz: AjustesVoz }) {
  const m = useRef<Marcha>({ i: 0, serie: 0, fase: "pronto", t: 0 });
  const hechos = useRef<Hecho[]>(items.map((i) => ({ exercise: i.exercise, seconds: 0, sets: [] })));
  const total = useRef(0);
  // Cuándo se sumó tiempo por última vez. Entre medias, el muñeco sigue desde ahí.
  const tic = useRef(0);
  const [pausa, setPausa] = useState(false);
  const [fin, setFin] = useState(false);
  const [, pinta] = useState(0);
  const locutor = useRef<Locutor>(undefined);
  const antes = useRef<Momento>(null);
  const dicho = useRef<{ texto: string; hasta: number }>(undefined);
  useEffect(() => {
    const l = new Locutor(voz);
    locutor.current = l;
    l.prepara(["ya", "otra-serie", "ultima-serie", "mitad", "quedan-3", "ultima", "quedan-10", "serie-hecha", "descanso", "incorporarse", "descanso-acaba", "animo", "fin", ...items.map((i) => `ejercicio:${i.exercise}`)]);
    // Al terminar, la última frase acaba de sonar.
    return () => void setTimeout(() => l.cierra(), 5000);
  }, []);
  atras.current = () => {
    if (fin || !hechos.current.some((h) => h.sets.length)) return cerrar(), false;
    setFin(true);
    return true;
  };

  const item = items[m.current.i];
  const e = ejercicios.get(item.exercise)!;
  const reps = e.unit === "reps";
  const dura = reps ? item.amount * ritmo(e.id) : item.amount;
  // La repetición cuenta al volver arriba, un poco antes de que acabe el movimiento.
  const llevo = () => Math.min(item.amount, Math.floor(m.current.t / (reps ? ritmo(e.id) : 1) + (reps ? 0.12 : 0)));

  /** Acaba la serie con lo que se lleve hecho. */
  const cierra = () => {
    const x = m.current;
    const n = llevo();
    if (n > 0) hechos.current[x.i].sets.push(n);
    if (!voz.voz) pitido(false);
    const otra = x.serie + 1 < item.sets;
    if (!otra && x.i + 1 >= items.length) return setFin(true);
    const baja = !otra && e.floor && !ejercicios.get(items[x.i + 1].exercise)!.floor;
    m.current = { i: x.i, serie: x.serie, fase: "descanso", t: otra ? item.rest : Math.max(item.rest, baja ? 60 : 30) };
  };
  const sigue = () => {
    const x = m.current;
    const otra = x.serie + 1 < items[x.i].sets;
    m.current = { i: otra ? x.i : x.i + 1, serie: otra ? x.serie + 1 : 0, fase: "pronto", t: 0 };
  };

  const habla = (ahora: Momento) => {
    const d = toca(antes.current, ahora, voz.nivel, voz.contar && !!voz.voz);
    antes.current = ahora;
    const texto = d && locutor.current?.decir(d);
    if (texto) dicho.current = { texto, hasta: total.current + 4 };
  };
  useEffect(() => {
    if (pausa) locutor.current?.calla();
  }, [pausa]);
  useEffect(() => {
    if (fin && antes.current) habla({ ...antes.current, fase: "fin" });
  }, [fin]);

  useEffect(() => {
    if (pausa || fin) return void (tic.current = 0);
    tic.current ||= performance.now();
    const r = setInterval(() => {
      const ahora = performance.now();
      const dt = Math.min(1, (ahora - tic.current) / 1000);
      tic.current = ahora;
      const x = m.current;
      total.current += dt;
      hechos.current[x.i].seconds += dt;
      if (x.fase === "descanso") {
        x.t -= dt;
        if (x.t <= 0) sigue();
      } else {
        x.t += dt;
        if (x.fase === "pronto" && x.t >= PRONTO) (!voz.voz && pitido(true), (m.current = { ...x, fase: "haz", t: 0 }));
        else if (x.fase === "haz" && x.t >= dura) cierra();
      }
      const y = m.current;
      const it = items[y.i];
      const ej = ejercicios.get(it.exercise)!;
      const r = ej.unit === "reps";
      const sale = y.fase === "descanso" && y.serie + 1 >= it.sets && ej.floor && !!items[y.i + 1] && !ejercicios.get(items[y.i + 1].exercise)!.floor;
      habla({ fase: y.fase, ejercicio: it.exercise, serie: y.serie, series: it.sets, total: it.amount, reps: r, queda: y.fase === "descanso" ? y.t : 0, descanso: it.rest, incorporarse: sale,
        n: y.fase !== "haz" ? 0 : r ? Math.min(it.amount, Math.floor(y.t / ritmo(ej.id) + 0.12)) : Math.ceil(it.amount - y.t) });
      pinta((n) => n + 1);
    }, 100);
    return () => clearInterval(r);
  });
  useEffect(() => {
    if (!enVentana) return;
    void invoke("exercise_fullscreen", { on: true });
    return () => void invoke("exercise_fullscreen", { on: false });
  }, []);
  useEffect(() => {
    // Que no se apague la pantalla a mitad de serie.
    let w: WakeLockSentinel | undefined;
    navigator.wakeLock?.request("screen").then((x) => (w = x), () => {});
    return () => void w?.release();
  }, []);

  if (fin) return <Resumen user={user} hechos={hechos.current} ejercicios={ejercicios} cerrar={cerrar} />;

  const x = m.current;
  const descanso = x.fase === "descanso";
  const ultima = x.serie + 1 >= item.sets;
  const despues = items[x.i + 1] && ejercicios.get(items[x.i + 1].exercise)!;
  const enseña = descanso && ultima && despues ? despues : e;
  const n = llevo();
  const pronto = x.fase === "pronto";
  const incorpora = descanso && ultima && e.floor && despues && !despues.floor;
  return (
    <div className={`ses ${e.cardio ? "cardio" : ""}`}>
      <div className="st"><h1>{enseña.name}</h1><span className="num">{reloj(total.current)}</span>
        <button onClick={() => setPausa(!pausa)}>{pausa ? "Seguir" : "Pausa"}</button><button onClick={() => setFin(true)}>Terminar</button></div>
      <div className="sm">
        <div className="esc">
          <Figura id={enseña.id} grande t={x.fase === "haz" ? () => (m.current.t + (tic.current && Math.min(1, (performance.now() - tic.current) / 1000))) / ritmo(e.id) : pronto || pausa ? () => 0 : undefined} />
          <p className="voz" role="status">{dicho.current && dicho.current.hasta > total.current ? dicho.current.texto : incorpora ? "Siéntate un momento y levántate despacio, apoyándote en algo." : descanso ? "Respira. Bebe un poco de agua si quieres." : e.tips[pronto ? 0 : Math.min(2, Math.floor((x.t / dura) * 3))]}</p>
        </div>
        <div className={`cont ${descanso ? "desc" : ""}`}>
          <p>{descanso ? "Descanso" : pronto ? "Prepárate" : `Serie ${x.serie + 1} de ${item.sets}`}</p>
          <p className="num">{Math.ceil(descanso ? x.t : pronto ? PRONTO - x.t : reps ? n : item.amount - x.t)}</p>
          <p>{descanso ? (ultima && despues ? `Luego, ${despues.name.toLowerCase()}` : `Luego, serie ${x.serie + 2}`) : pronto ? `${item.sets} × ${cantidad(e, item.amount)}` : reps ? `de ${item.amount}. Faltan ${item.amount - n}` : "segundos para acabar"}</p>
          <button className="go" onClick={() => (descanso ? sigue() : pronto ? (m.current = { ...x, fase: "haz", t: 0 }) : cierra(), pinta((k) => k + 1))}>{descanso ? "Saltar descanso" : pronto ? "Ya" : "Serie terminada"}</button>
        </div>
      </div>
      <div className="sb">
        <div className="series">
          {Array.from({ length: item.sets }, (_, k) => {
            const hecha = hechos.current[x.i].sets[k];
            return (
              <div key={k} className={`serie ${k === x.serie ? "act" : ""}`}><span className="num">{k + 1}</span>
                <div className="cel">{Array.from({ length: reps ? Math.min(item.amount, 30) : 1 }, (_, j) => {
                  const actual = k === x.serie && x.fase === "haz";
                  const lleno = reps ? +(j < (hecha ?? (actual ? n : 0))) : hecha !== undefined ? hecha / item.amount : actual ? x.t / dura : 0;
                  return <i key={j}><b style={{ transform: `scaleX(${lleno})` }} /></i>;
                })}</div></div>
            );
          })}
        </div>
        {despues && <div className="luego"><Figura id={despues.id} /><div><p className="soft">Después</p><p>{despues.name}, {items[x.i + 1].sets} × {cantidad(despues, items[x.i + 1].amount)}</p></div></div>}
      </div>
    </div>
  );
}

function Resumen({ user, hechos, ejercicios, cerrar }: { user: User; hechos: Hecho[]; ejercicios: Map<string, Ejercicio>; cerrar: () => void }) {
  const [l, setL] = useState(() => hechos.filter((h) => h.sets.length));
  const [error, setError] = useState("");
  const guardando = useRef(false);
  const [sensacion, setSensacion] = useState<number>();
  const min = useMemo(() => Math.round(l.reduce((t, h) => t + h.seconds, 0) / 60), [l]);
  const guardar = async () => {
    if (guardando.current) return;
    guardando.current = true;
    try {
      const quedan = [...l];
      while (quedan.length) {
        const h = quedan[0];
        const sets = h.sets.filter((n) => n > 0);
        if (sets.length) await invoke("add_activity", { userId: user.id, activity: { kind: h.exercise, seconds: Math.max(1, Math.round(h.seconds)), sets } });
        // Si falla a medias, al repetir no se apunta dos veces lo ya guardado.
        quedan.shift();
        setL([...quedan]);
      }
      if (sensacion) await invoke("session_feedback", { userId: user.id, exercises: hechos.filter((h) => h.sets.length).map((h) => h.exercise), feel: sensacion });
      cerrar();
    } catch (x) {
      setError(frase(String(x)));
    } finally {
      guardando.current = false;
    }
  };
  if (!hechos.some((h) => h.sets.length)) return <><h1>Lo dejamos aquí</h1><p className="baja">No hay ninguna serie que guardar.</p><div className="fila"><button className="go" onClick={cerrar}>Volver</button></div></>;
  return (
    <>
      <h1>Hecho</h1>
      <p className="soft baja">{min > 0 ? `${min} ${min === 1 ? "minuto" : "minutos"}. ` : ""}El programa cuenta por tiempo: si hiciste más o menos, corrígelo aquí.</p>
      <div className="ajustes">
        {l.map((h, i) => (
          <div key={h.exercise + i}><h2>{ejercicios.get(h.exercise)!.name}</h2>
            <span className="fila">{h.sets.map((n, k) => (
              <input key={k} className="mini" inputMode="numeric" aria-label={`Serie ${k + 1} de ${ejercicios.get(h.exercise)!.name}`} value={n || ""}
                onChange={(ev) => setL(l.map((y, j) => (j === i ? { ...y, sets: y.sets.map((z, q) => (q === k ? Math.min(999, +ev.target.value.replace(/\D/g, "")) : z)) } : y)))} />
            ))}<span className="soft">{ejercicios.get(h.exercise)!.unit === "reps" ? "repeticiones" : "segundos"}</span></span></div>
        ))}
      </div>
      <h2>¿Cómo ha sido?</h2>
      <div className="opciones">{([[1, "Fácil"], [0, "Bien"], [-1, "Dura"]] as const).map(([v, t]) => <button key={v} aria-pressed={sensacion === v} onClick={() => setSensacion(v)}>{t}</button>)}</div>
      {error && <p className="error" role="alert">{error}</p>}
      <div className="fila"><button className="go" onClick={guardar}>Guardar</button><button className="enlace" onClick={cerrar}>No guardar</button></div>
    </>
  );
}
