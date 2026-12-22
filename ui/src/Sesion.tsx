import { type RefObject, useEffect, useMemo, useRef, useState } from "react";
import { type Ejercicio, enVentana, frase, invoke, type Item, reloj, type User, usar } from "./api";
import { cantidad } from "./Entrenar";
import Figura from "./Figura";
import { EX } from "./figura/movimientos";
import { type AjustesVoz, Locutor } from "./locutor";
import Ojo from "./Ojo";
import { ordenar } from "./orden";
import guion from "./voz-guion.json";
import { type Dicho, elogia, type Momento, sinElogio, toca } from "./voz-logica";

type Marcha = { k: number; fase: "pronto" | "haz" | "descanso"; t: number };
type Hecho = { exercise: string; seconds: number; sets: number[] };

const PRONTO = 5;
/** Lo que ve la cámara de la zona de ejercicio. */
type Cuenta = { state: "none" | "opening" | "unseen" | "on"; n: number; /** Aguanta la postura, o se mueve: si no, el reloj se para. */ hold?: boolean; /** Ya sabe cómo estás colocado. */ ready?: boolean; /** El último fallo, y cuántos van. */ fault?: string; faults?: number };
/** Frases de los fallos que ve la cámara: van en el guion, para poder decirlas. Primero, la propia del ejercicio. */
const fallo = (f: string, e: string) => ((g: Record<string, string[]>) => g[`camara-${f}:${e}`] ?? g[`camara-${f}`])(guion)?.[0] ?? "";
/** El mismo fallo no se repite antes de estos segundos, según lo que se quiera que hable. */
const OTRA_VEZ = [14, 9, 6];
/** Sin noticias del móvil durante estos segundos, la serie sigue por tiempo. */
const PERDIDO = 8;
const seg = () => performance.now() / 1000;
const ritmo = (id: string) => EX[id].s as number;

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

type Props = { user: User; items: Item[]; ejercicios: Map<string, Ejercicio>; atras: RefObject<() => boolean>; cerrar: () => void; alternar?: boolean; estirar: (done: string[]) => void; /** Guarda los puntos que ve la cámara, para afinarla: va por tiempo y no se apunta nada. */ grabar?: boolean };

export default function Sesion(p: Props) {
  const { data, error } = usar<AjustesVoz>("get_voice");
  return data || error ? <Marchando {...p} voz={data ?? { voz: "", voces: [], nivel: 1, contar: false, volumen: 100 }} /> : null;
}

function Marchando({ user, items, ejercicios, atras, cerrar, voz, alternar = true, estirar, grabar = false }: Props & { voz: AjustesVoz }) {
  const turnos = useMemo(() => ordenar(items, (i) => ejercicios.get(items[i].exercise)!.floor, alternar), []);
  const m = useRef<Marcha>({ k: 0, fase: "pronto", t: 0 });
  const de = (k: number) => turnos[Math.min(k, turnos.length - 1)];
  const hechos = useRef<Hecho[]>(items.map((i) => ({ exercise: i.exercise, seconds: 0, sets: [] })));
  const total = useRef(0);
  // Cuándo se sumó tiempo por última vez. Entre medias, el muñeco sigue desde ahí.
  const tic = useRef(0);
  const [pausa, setPausa] = useState(false);
  const [fin, setFin] = useState(false);
  const [, pinta] = useState(0);
  // Con cámara, la serie avanza solo con las repeticiones que ve: si no ve a nadie, espera. Por tiempo, si se pide o si
  // se pierde el móvil. `k`, el turno que está mirando; `hay`, cuándo contestó por última vez; `visto`, cuándo le vio.
  const cam = useRef({ k: -1, n: 0, hay: -99, visto: -99, abriendo: false, porTiempo: -1, usada: false, listo: false, aguanta: false, fallo: "", fallos: 0, cuando: -99, aviso: -99, serie: -1, desde: 0, dicho: "", elogio: sinElogio() });
  const intento = useRef(`${Date.now()}`);
  const locutor = useRef<Locutor>(undefined);
  const antes = useRef<Momento>(null);
  const dicho = useRef<{ texto: string; hasta: number }>(undefined);
  useEffect(() => {
    const l = new Locutor(voz);
    locutor.current = l;
    const suyos = [...new Set(items.map((i) => i.exercise))];
    // Las de la cinta, no; las que son de un ejercicio, solo las de los de hoy.
    const claves = Object.keys(guion).filter((k) => !/^(cinta|ruta|estira)/.test(k));
    l.prepara(claves.filter((k) => !k.startsWith("camara-") && (!/^(ejercicio|luego|consejo):/.test(k) || suyos.includes(k.split(":")[1]))));
    l.prepara([...new Set(claves.filter((k) => k.startsWith("camara-")).map((k) => k.split(":")[0]))], suyos);
    // Al terminar, la última frase acaba de sonar.
    return () => void setTimeout(() => l.cierra(), 5000);
  }, []);
  atras.current = () => {
    if (fin || !hechos.current.some((h) => h.sets.length)) return cerrar(), false;
    setFin(true);
    return true;
  };

  const { i: actual, serie: laSerie } = de(m.current.k);
  const item = items[actual];
  const e = ejercicios.get(item.exercise)!;
  const reps = e.unit === "reps";
  // Estos necesitan saber primero a qué altura se está de pie.
  const dePie = ["sentadilla", "sentarse", "zancada", "paso_atras"].includes(e.id);
  const dura = reps ? item.amount * ritmo(e.id) : item.amount;
  // La repetición cuenta al volver arriba, un poco antes de que acabe el movimiento.
  const cuentaCam = () => !grabar && m.current.fase === "haz" && cam.current.k === m.current.k && cam.current.porTiempo !== m.current.k;
  const llevo = () => reps && cuentaCam() ? Math.min(item.amount, cam.current.n) : Math.min(item.amount, Math.floor(m.current.t / (reps ? ritmo(e.id) : 1) + (reps ? 0.12 : 0)));

  /** Lo que queda de esta serie, sin la cámara. */
  const porTiempo = () => {
    cam.current.porTiempo = m.current.k;
    if (reps) m.current = { ...m.current, t: cam.current.n * ritmo(e.id) };
  };
  /** Acaba la serie con lo que se lleve hecho. */
  const cierra = () => {
    const x = m.current;
    const n = llevo();
    if (n > 0) hechos.current[actual].sets.push(n);
    if (!voz.voz) pitido(false);
    const sig = turnos[x.k + 1];
    if (!sig) return setFin(true);
    // Al cambiar de ejercicio se descansa menos: el otro ya ha descansado mientras.
    const cambia = sig.i !== actual;
    const baja = e.floor && !ejercicios.get(items[sig.i].exercise)!.floor;
    m.current = { k: x.k, fase: "descanso", t: baja ? Math.max(item.rest, 60) : cambia ? Math.min(item.rest, 30) : item.rest };
  };
  const sigue = () => {
    m.current = { k: Math.min(m.current.k + 1, turnos.length - 1), fase: "pronto", t: 0 };
  };

  /** Lo que la cámara echa en falta: no se está mirando la pantalla, así que se dice. */
  const queja = (): string | null => {
    const y = cam.current;
    if (!cuentaCam()) return null;
    // Desde que empezó la serie, aunque el reloj esté parado.
    if (y.serie !== m.current.k) Object.assign(y, { serie: m.current.k, desde: seg(), dicho: "", elogio: sinElogio() });
    const lleva = seg() - y.desde;
    if (lleva < 2) return null;
    if (y.cuando > y.aviso && (y.fallo !== y.dicho || seg() - y.aviso > OTRA_VEZ[voz.nivel])) return `camara-${(y.dicho = y.fallo)}`;
    if (seg() - y.aviso < 12) return null;
    return seg() - Math.max(y.visto, y.desde) > 4 ? "camara-no-te-veo" : dePie && !y.listo && lleva > 4 ? "camara-quieto" : null;
  };
  const habla = (ahora: Momento) => {
    const q = queja();
    // Lo que sale bien también se dice, salvo que toque algo más importante.
    const bien = q || !cuentaCam() || ahora.fase !== "haz" ? null : elogia(cam.current.elogio, seg(), reps ? cam.current.n : Math.floor(m.current.t), cam.current.fallos, reps, voz.nivel);
    const t = toca(antes.current, ahora, voz.nivel, voz.contar && !!voz.voz);
    const d: Dicho | null = q ? { clave: q, prioridad: 3 } : bien && (!t || t.prioridad < 3) ? { clave: bien, prioridad: 2 } : t;
    if (q) cam.current.aviso = seg();
    antes.current = ahora;
    const texto = d && locutor.current?.decir(d, d.clave.startsWith("camara-") ? ahora.ejercicio : "");
    if (texto) dicho.current = { texto, hasta: total.current + (texto.length > 45 ? 6 : 4) };
  };
  useEffect(() => {
    if (pausa) locutor.current?.calla();
  }, [pausa]);
  useEffect(() => {
    if (fin || pausa) return;
    let vivo = true;
    void (async () => {
      while (vivo) {
        const x = m.current;
        // En el descanso, ya mira hacia el ejercicio que viene.
        const k = x.fase === "descanso" ? Math.min(x.k + 1, turnos.length - 1) : x.k;
        const clave = `${intento.current}-${k}`;
        const haz = x.fase === "haz";
        const c = await invoke<Cuenta>("count_reps", { exercise: items[de(k).i].exercise, key: clave, run: haz, record: grabar }).catch(() => undefined);
        const y = cam.current;
        y.abriendo = c?.state === "opening";
        if (c?.state === "on" || c?.state === "unseen") {
          if (y.k !== k) Object.assign(y, { k, n: 0, fallos: 0, aguanta: false });
          y.hay = seg();
          if (c.state === "on") {
            if ((c.faults ?? 0) > y.fallos) Object.assign(y, { fallo: c.fault ?? "", cuando: seg() });
            Object.assign(y, { n: Math.max(y.n, c.n), visto: seg(), listo: !!c.ready, aguanta: !!c.hold, fallos: c.faults ?? 0 });
          }
          if (haz) y.usada = true;
        }
        await new Promise((r) => setTimeout(r, !c || c.state === "none" ? 2000 : 120));
      }
    })();
    return () => void (vivo = false);
  }, [fin, pausa]);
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
      hechos.current[de(x.k).i].seconds += dt;
      if (x.fase === "descanso") {
        x.t -= dt;
        if (x.t <= 0) sigue();
      } else {
        // Por tiempo y con cámara, el reloj solo corre mientras se aguanta la postura.
        if (reps || !cuentaCam() || (cam.current.aguanta && seg() - cam.current.visto < 1.5)) x.t += dt;
        if (x.fase === "pronto" && x.t >= PRONTO && !(cam.current.abriendo && x.t < PRONTO + PERDIDO)) (!voz.voz && pitido(true), (m.current = { ...x, fase: "haz", t: 0 }));
        else if (x.fase === "haz" && cuentaCam()) {
          if (reps ? cam.current.n >= item.amount : x.t >= dura) cierra();
          else if (seg() - cam.current.hay > PERDIDO) porTiempo();
        } else if (x.fase === "haz" && x.t >= dura) cierra();
      }
      const y = m.current;
      const { i: yi, serie: ys } = de(y.k);
      const it = items[yi];
      const ej = ejercicios.get(it.exercise)!;
      const r = ej.unit === "reps";
      const prox = turnos[y.k + 1];
      const sale = y.fase === "descanso" && ej.floor && !!prox && !ejercicios.get(items[prox.i].exercise)!.floor;
      habla({ fase: y.fase, ejercicio: it.exercise, serie: ys, series: it.sets, total: it.amount, reps: r, queda: y.fase === "descanso" ? y.t : 0, descanso: it.rest, incorporarse: sale,
        cambia: y.k > 0 && de(y.k - 1).i !== yi, ultimo: turnos.slice(y.k).every((x) => x.i === yi) && turnos.some((x) => x.i !== yi), siguiente: prox && prox.i !== yi ? items[prox.i].exercise : undefined, hechas: y.k + 1, todas: turnos.length,
        n: y.fase !== "haz" ? 0 : r && cuentaCam() ? Math.min(it.amount, cam.current.n) : r ? Math.min(it.amount, Math.floor(y.t / ritmo(ej.id) + 0.12)) : Math.ceil(it.amount - y.t) });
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

  if (fin && grabar) return <><h1>Grabado</h1><p className="baja">Gracias. Se han guardado los puntos del cuerpo, sin imágenes, y no se ha apuntado nada en tu historial.</p><div className="fila"><button className="go" onClick={cerrar}>Volver</button></div></>;
  if (fin) return <Resumen user={user} items={items} hechos={hechos.current} ejercicios={ejercicios} cerrar={cerrar} estirar={estirar} camara={cam.current.usada} />;

  const x = m.current;
  const descanso = x.fase === "descanso";
  const prox = turnos[x.k + 1];
  const despues = prox && ejercicios.get(items[prox.i].exercise)!;
  // En el descanso se enseña lo que viene.
  const enseña = descanso && despues ? despues : e;
  const n = llevo();
  const pronto = x.fase === "pronto";
  const conCamara = cuentaCam();
  const parte = conCamara && reps ? n / item.amount : x.t / dura;
  const perdido = conCamara && seg() - cam.current.visto > 2;
  const incorpora = descanso && e.floor && despues && !despues.floor;
  const vuelta = alternar && items.length > 1 ? `Vuelta ${laSerie + 1} de ${Math.max(...items.map((y) => y.sets))}` : "";
  return (
    <div className={`ses ${e.cardio ? "cardio" : ""}`}>
      <div className="st"><h1>{enseña.name}</h1>{vuelta && <span className="soft">{vuelta}</span>}<span className="num">{reloj(total.current)}</span>
        <button onClick={() => setPausa(!pausa)}>{pausa ? "Seguir" : "Pausa"}</button><button onClick={() => setFin(true)}>Terminar</button></div>
      <div className="sm">
        <div className="esc">
          <Ojo sitio="ejercicio" />
          <Figura id={enseña.id} grande t={x.fase === "haz" ? () => (m.current.t + (tic.current && Math.min(1, (performance.now() - tic.current) / 1000))) / ritmo(e.id) : pronto || pausa ? () => 0 : undefined} />
          <p className="voz" role="status">{dicho.current && dicho.current.hasta > total.current ? dicho.current.texto : incorpora ? "Siéntate un momento y levántate despacio, apoyándote en algo." : descanso ? "Respira. Bebe un poco de agua si quieres." : perdido ? "No te veo. Ponte donde te vea la cámara, al menos de los hombros a las rodillas." : conCamara && seg() - cam.current.cuando < 3 ? fallo(cam.current.fallo, e.id) : conCamara && dePie && !cam.current.listo ? "Quédate de pie y quieto un momento." : conCamara && !reps && !cam.current.aguanta ? "El reloj espera a que estés en postura." : e.tips[pronto ? 0 : Math.min(2, Math.floor(parte * 3))]}</p>
        </div>
        <div className={`cont ${descanso ? "desc" : ""}`}>
          <p>{descanso ? "Descanso" : pronto ? (x.t >= PRONTO ? "Encendiendo la cámara" : "Prepárate") : `Serie ${laSerie + 1} de ${item.sets}${!conCamara ? "" : reps ? ", te cuenta la cámara" : ", te mira la cámara"}`}</p>
          <p className="num">{Math.ceil(descanso ? x.t : pronto ? Math.max(0, PRONTO - x.t) : reps ? n : item.amount - x.t)}</p>
          <p>{descanso ? (despues ? `Luego, ${despues.name.toLowerCase()}${prox.i === actual ? `, serie ${prox.serie + 1}` : ""}` : "Última") : pronto ? `${item.sets} × ${cantidad(e, item.amount)}` : reps ? `de ${item.amount}. Faltan ${item.amount - n}` : "segundos para acabar"}</p>
          <button className="go" onClick={() => (descanso ? sigue() : pronto ? (m.current = { ...x, fase: "haz", t: 0 }) : cierra(), pinta((q) => q + 1))}>{descanso ? "Saltar descanso" : pronto ? "Ya" : "Serie terminada"}</button>
          {conCamara && <button className="enlace" onClick={() => (porTiempo(), pinta((q) => q + 1))}>Contar por tiempo</button>}
        </div>
      </div>
      <div className="sb">
        <div className="series">
          {Array.from({ length: item.sets }, (_, k) => {
            const hecha = hechos.current[actual].sets[k];
            return (
              <div key={k} className={`serie ${k === laSerie ? "act" : ""}`}><span className="num">{k + 1}</span>
                <div className="cel">{Array.from({ length: reps ? Math.min(item.amount, 30) : 1 }, (_, j) => {
                  const ahora = k === laSerie && x.fase === "haz";
                  const lleno = reps ? +(j < (hecha ?? (ahora ? n : 0))) : hecha !== undefined ? hecha / item.amount : ahora ? x.t / dura : 0;
                  return <i key={j}><b style={{ transform: `scaleX(${lleno})` }} /></i>;
                })}</div></div>
            );
          })}
        </div>
        {despues && <div className="luego"><Figura id={despues.id} /><div><p className="soft">Después</p><p>{despues.name}, serie {prox.serie + 1} de {items[prox.i].sets}</p></div></div>}
      </div>
    </div>
  );
}

/** Las zonas, dichas en una frase. */
const ZONA: Record<string, string> = { piernas: "piernas", brazos: "brazos y pecho", abdomen: "abdomen", espalda: "glúteos y espalda" };
/** «Un poco más de piernas y un poco menos de abdomen.» */
function proxima(l: [string, number][]) {
  const de = (sube: boolean) => l.filter(([, n]) => n > 0 === sube).map(([z]) => ZONA[z] ?? z).join(", ");
  return `La próxima vez te tocará ${[de(true) && `un poco más de ${de(true)}`, de(false) && `un poco menos de ${de(false)}`].filter(Boolean).join(" y ")}.`;
}

function Resumen({ user, items, hechos, ejercicios, cerrar, estirar, camara }: { user: User; items: Item[]; estirar: (done: string[]) => void; hechos: Hecho[]; ejercicios: Map<string, Ejercicio>; cerrar: () => void; camara: boolean }) {
  const [l, setL] = useState(() => hechos.filter((h) => h.sets.length));
  const [error, setError] = useState("");
  const guardando = useRef(false);
  const [sensacion, setSensacion] = useState<number>();
  const min = useMemo(() => Math.round(l.reduce((t, h) => t + h.seconds, 0) / 60), [l]);
  const [cambio, setCambio] = useState<{ texto: string; luego: () => void }>();
  // Lo que se pedía y lo hecho, ya corregido: de ahí sale si la próxima vez toca más o menos.
  const cuenta = useRef<{ exercise: string; asked: [number, number]; sets: number[] }[]>(undefined);
  const guardar = async (luego = cerrar) => {
    if (guardando.current) return;
    guardando.current = true;
    try {
      const quedan = [...l];
      cuenta.current ??= l.map((h) => {
        const i = items.find((x) => x.exercise === h.exercise)!;
        return { exercise: h.exercise, asked: [i.sets, i.amount], sets: h.sets };
      });
      while (quedan.length) {
        const h = quedan[0];
        const sets = h.sets.filter((n) => n > 0);
        if (sets.length) await invoke("add_activity", { userId: user.id, activity: { kind: h.exercise, seconds: Math.max(1, Math.round(h.seconds)), sets } });
        // Si falla a medias, al repetir no se apunta dos veces lo ya guardado.
        quedan.shift();
        setL([...quedan]);
      }
      const mueve = await invoke<[string, number][]>("session_feedback", { userId: user.id, did: cuenta.current, feel: sensacion ?? 0 });
      if (mueve.length) setCambio({ texto: proxima(mueve), luego });
      else luego();
    } catch (x) {
      setError(frase(String(x)));
    } finally {
      guardando.current = false;
    }
  };
  if (cambio) return <><h1>Guardado</h1><p className="baja">{cambio.texto}</p><div className="fila"><button className="go" onClick={cambio.luego}>Vale</button></div></>;
  if (!hechos.some((h) => h.sets.length)) return <><h1>Lo dejamos aquí</h1><p className="baja">No hay ninguna serie que guardar.</p><div className="fila"><button className="go" onClick={cerrar}>Volver</button></div></>;
  return (
    <>
      <h1>Hecho</h1>
      <p className="soft baja">{min > 0 ? `${min} ${min === 1 ? "minuto" : "minutos"}. ` : ""}{camara ? "Unas series las ha contado la cámara y el resto va por tiempo" : "El programa cuenta por tiempo"}: si hiciste más o menos, corrígelo aquí.</p>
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
      <div className="fila"><button className="go" onClick={() => void guardar()}>Guardar</button><button className="go b" onClick={() => void guardar(() => (cerrar(), estirar(hechos.filter((h) => h.sets.length).map((h) => h.exercise))))}>Guardar y estirar</button><button className="enlace" onClick={cerrar}>No guardar</button></div>
    </>
  );
}
