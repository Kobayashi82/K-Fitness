import { Hora } from "./Combo";
import { invoke as tauri } from "@tauri-apps/api/core";
import { Accion } from "./platos";
import { useEffect, useRef, useState } from "react";
import { type Alarma, diaCorto, hora, invoke, usar } from "./api";
import { useAtras } from "./atras";
import Figura from "./Figura";

/** Ventana que suena. La música sube poco a poco durante un minuto. */
export function Sonando() {
  const [t, setT] = useState(new Date());
  useEffect(() => {
    const audio = new Audio();
    const empezo = Date.now();
    let url = "";
    let pitido: AudioContext | undefined;
    let vivo = true;
    // Si no hay música o falla, un tono suave: lo importante es que suene algo.
    const tono = () => {
      if (pitido || !vivo) return;
      pitido = new AudioContext();
      const g = pitido.createGain();
      g.connect(pitido.destination);
      g.gain.value = 0;
      for (let i = 0; i < 900; i++) {
        const o = pitido.createOscillator();
        const en = pitido.currentTime + i * 2;
        o.frequency.value = [523, 659, 784][i % 3];
        g.gain.setValueAtTime(0, en);
        g.gain.linearRampToValueAtTime(Math.min(0.6, 0.06 + i * 0.02), en + 0.15);
        g.gain.linearRampToValueAtTime(0, en + 1.3);
        o.connect(g);
        o.start(en);
        o.stop(en + 1.4);
      }
    };
    let fallos = 0;
    const siguiente = async () => {
      try {
        const datos = await tauri<ArrayBuffer>("alarm_song");
        if (!vivo) return;
        URL.revokeObjectURL(url);
        audio.src = url = URL.createObjectURL(new Blob([datos]));
        await audio.play();
        fallos = 0;
      } catch {
        if (++fallos < 4) siguiente();
        else tono();
      }
    };
    audio.volume = 0.04;
    audio.onended = siguiente;
    siguiente();
    const r = setInterval(() => {
      setT(new Date());
      audio.volume = Math.min(1, 0.04 + (Date.now() - empezo) / 60000);
    }, 500);
    return () => {
      vivo = false;
      clearInterval(r);
      audio.pause();
      URL.revokeObjectURL(url);
      pitido?.close();
    };
  }, []);
  return (
    <div className="sonando">
      <Figura id="despertar" />
      <div>
        <p className="soft">{t.toLocaleDateString("es", { weekday: "long", day: "numeric", month: "long" })}</p>
        <p className="num">{t.getHours()}:{String(t.getMinutes()).padStart(2, "0")}</p>
        <p>Siéntate primero en el borde de la cama y espera un momento antes de ponerte de pie.</p>
        <div className="fila">
          <button className="go" onClick={() => invoke("stop_alarm", { snooze: false })}>Ya estoy despierto</button>
          <button className="go b" onClick={() => invoke("stop_alarm", { snooze: true })}>10 minutos más</button>
        </div>
      </div>
    </div>
  );
}

const DIAS = ["L", "M", "X", "J", "V", "S", "D"];
const NOMBRES = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];

type Carpeta = { path: string; parent: string | null; folders: string[]; songs: string[] };

/** Lo último de una ruta: el nombre de la carpeta o de la canción. Vale con «\\» y con «/». */
const nombre = (p: string) => p.replace(/[\\/]+$/, "").split(/[\\/]/).at(-1) || p;
/** La carpeta donde está algo; de lo que hay en la raíz de un disco, el disco. */
const padre = (p: string) => p.replace(/[\\/]+$/, "").replace(/[\\/][^\\/]*$/, "").replace(/^([A-Za-z]:)$/, "$1\\");
const une = (a: string, b: string) => (/[\\/]$/.test(a) ? a + b : `${a}\\${b}`);
const iguales = (a: string, b: string) => {
  const n = (p: string) => p.toLowerCase().replaceAll("/", "\\").replace(/\\+$/, "");
  return n(a) === n(b);
};
/** Con miles de canciones en una carpeta, la página iría lenta: se enseñan las primeras. */
const CABEN = 300;

/** Las carpetas del PC, para elegir música desde la ventana o desde el móvil. Atrás vuelve a la anterior. */
function Explorar({ desde, lista, anadir, cerrar }: { desde: string; lista: string[]; anadir: (p: string) => void; cerrar: () => void }) {
  const [pila, setPila] = useState([desde]);
  const dir = pila.at(-1)!;
  const [c, setC] = useState<Carpeta>();
  const [error, setError] = useState("");
  const [escrito, setEscrito] = useState<string>();
  const ruta = useRef<HTMLInputElement>(null);
  // Si la ruta no cabe, lo que importa es el final: dónde se está.
  useEffect(() => {
    if (ruta.current && escrito === undefined) ruta.current.scrollLeft = ruta.current.scrollWidth;
  }, [c, escrito]);
  useEffect(() => {
    setEscrito(undefined);
    invoke<Carpeta>("browse_music", { dir }).then((d) => (setC(d), setError("")), (e) => (setC(undefined), setError(String(e))));
  }, [dir]);
  useAtras(true, () => {
    if (pila.length < 2) return void cerrar();
    setPila(pila.slice(0, -1));
    return true;
  });
  const ir = (d: string) => setPila([...pila, d]);
  const esta = (p: string) => lista.some((m) => iguales(m, p));
  const boton = (p: string) => esta(p) ? <span className="soft">Añadida</span> : <button className="enlace dentro" onClick={() => anadir(p)}>Añadir</button>;
  const arriba = c ? c.parent : dir ? padre(dir) === dir ? "" : padre(dir) : null;
  return (
    <div className="explorar">
      <form className="fila" onSubmit={(e) => (e.preventDefault(), escrito?.trim() && ir(escrito.trim().replace(/^"|"$/g, "")))}>
        <input ref={ruta} className="ancho" aria-label="Carpeta" placeholder="Discos del PC" value={escrito ?? c?.path ?? dir} onChange={(e) => setEscrito(e.target.value)} />
        {escrito !== undefined && <Accion ico="listo" principal titulo="Ir a esa carpeta" sinAyuda onClick={() => escrito?.trim() && ir(escrito.trim().replace(/^"|"$/g, ""))} />}
        <Accion ico="cerrar" titulo="Cerrar" sinAyuda onClick={cerrar} />
      </form>
      <div className="fila">
        {arriba !== null && <button className="go b chico" onClick={() => ir(arriba)}>Subir</button>}
        {c?.path && (esta(c.path) ? <span className="soft">Esta carpeta ya está en la lista</span> : <button className="go chico" onClick={() => anadir(c.path)}>Añadir esta carpeta</button>)}
      </div>
      {error && <p className="error" role="alert">{error}</p>}
      {c && (
        <div className="cosas">
          {c.folders.map((f) => (
            <p key={f}><button className="carpeta" onClick={() => ir(c.path ? une(c.path, f) : f)}>{f}<i aria-hidden> ›</i></button>{c.path && boton(une(c.path, f))}</p>
          ))}
          {c.songs.slice(0, CABEN).map((f) => <p key={f}><span>{f}</span>{boton(une(c.path, f))}</p>)}
          {c.songs.length > CABEN && <p className="soft">Y {c.songs.length - CABEN} canciones más: para todas, añade la carpeta.</p>}
          {c.path && c.folders.length + c.songs.length === 0 && <p className="soft">No hay carpetas ni música aquí.</p>}
        </div>
      )}
    </div>
  );
}

export default function Despertador() {
  const { data, pedir } = usar<Alarma>("get_alarm");
  const [msg, setMsg] = useState("");
  const [explorar, setExplorar] = useState(false);
  if (!data) return null;
  const { tomorrow, sources, away, ...a } = data;
  const deViaje = away && away.from < tomorrow;
  const cambia = (n: Partial<Alarma>) =>
    invoke("set_alarm", { alarm: { ...a, ...n } }).then(() => (setMsg(""), pedir()), (e) => setMsg(String(e)));
  const manana = a.skip === tomorrow;
  return (
    <>
      <p className="soft nota">La Raspberry enciende el PC unos minutos antes y K-Fitness te despierta con música en cuanto arranca. Si has usado el PC en la media hora de antes, no suena: sale el resumen del día. El día empieza a las 5:00. Deja puesta también la alarma del móvil.</p>
      {deViaje && a.enabled && <p className="nota"><b>Estás de viaje: no suena {away.until ? `hasta después del ${diaCorto(away.until)}` : "hasta que vuelvas"}.</b> Se cambia en Avisos y horario.</p>}
      <div className="ajustes">
        <div>
          <h2>Despertarme</h2>
          <button className="go b" onClick={() => cambia({ enabled: !a.enabled })}>{a.enabled ? "Activado" : "Desactivado"}</button>
        </div>
        <div>
          <h2>Hora</h2>
          <Hora etiqueta="Hora del despertador" valor={hora(a.minute)} cambia={(x) => cambia({ minute: +x.slice(0, 2) * 60 + +x.slice(3) })} />
        </div>
        <div>
          <h2>Días</h2>
          <span className="dias">
            {DIAS.map((d, i) => (
              <button key={d} role="checkbox" aria-checked={a.days[i]} aria-label={NOMBRES[i]} onClick={() => cambia({ days: a.days.map((x, j) => (i === j ? !x : x)) })}>{d}</button>
            ))}
          </span>
        </div>
        {a.enabled && !deViaje && (
          <div>
            <h2>Mañana</h2>
            <button className="go b" onClick={() => cambia({ skip: manana ? null : tomorrow })}>{manana ? "No suena. Volver a ponerlo" : "Saltar solo mañana"}</button>
          </div>
        )}
        <div>
          <h2>Volumen</h2>
          <input type="range" aria-label="Volumen del despertador" min="5" max="100" step="5" defaultValue={a.volume} onPointerUp={(e) => cambia({ volume: +e.currentTarget.value })} onKeyUp={(e) => cambia({ volume: +e.currentTarget.value })} />
        </div>
        <div className="musica">
          <h2>Música</h2>
          <p className="soft">Cada vez que suena elige al azar entre todas las canciones de la lista, las de las carpetas y las sueltas. Si no hay nada, suena un tono suave.</p>
          {sources.map((m) => (
            <p key={m.path} className="cancion">
              <span><b>{m.folder ? nombre(m.path) : nombre(m.path).replace(/\.\w{2,4}$/, "")}</b><small className="soft">{m.path}</small></span>
              <span className={m.songs ? "soft" : "error"}>{!m.songs ? "No se encuentra" : m.folder ? `Carpeta, ${m.songs === 1 ? "1 canción" : `${m.songs} canciones`}` : "Canción"}</span>
              <button className="enlace dentro" aria-label={`Quitar ${nombre(m.path)}`} onClick={() => cambia({ music: a.music.filter((x) => x !== m.path) })}>Quitar</button>
            </p>
          ))}
          {explorar
            ? <Explorar desde={a.music.length ? padre(a.music.at(-1)!) : ""} lista={a.music} anadir={(p) => cambia({ music: [...a.music, p] })} cerrar={() => setExplorar(false)} />
            : <button className="go b" onClick={() => setExplorar(true)}>Añadir carpetas o canciones</button>}
        </div>
        <div>
          <h2>Probar cómo suena en el PC</h2>
          <button className="go b" onClick={() => invoke("test_alarm").catch((e) => setMsg(String(e)))}>Probar</button>
        </div>
      </div>
      {msg && <p className="error" role="alert">{msg}</p>}
    </>
  );
}
