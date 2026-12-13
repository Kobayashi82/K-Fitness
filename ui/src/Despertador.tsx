import { invoke as tauri } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { type Alarma, hora, invoke, usar } from "./api";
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
      <Figura id="silla" />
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

export default function Despertador() {
  const { data, pedir } = usar<Alarma>("get_alarm");
  const [msg, setMsg] = useState("");
  const [musica, setMusica] = useState<string>();
  if (!data) return null;
  const { tomorrow, ...a } = data;
  const cambia = (n: Partial<Alarma>) =>
    invoke("set_alarm", { alarm: { ...a, ...n } }).then(() => (setMsg(""), pedir()), (e) => setMsg(String(e)));
  const manana = a.skip === tomorrow;
  return (
    <>
      <h2 className="sep">Despertador</h2>
      <p className="soft nota">La Raspberry enciende el PC unos minutos antes y K-Fitness te despierta con música. Si ya estás usando el PC, no suena. Deja puesta también la alarma del móvil.</p>
      <div className="ajustes">
        <div>
          <h2>Despertarme</h2>
          <button className="go b" onClick={() => cambia({ enabled: !a.enabled })}>{a.enabled ? "Activado" : "Desactivado"}</button>
        </div>
        <div>
          <h2>Hora</h2>
          <input type="time" aria-label="Hora del despertador" value={hora(a.minute)}
            onChange={(e) => e.target.value && cambia({ minute: +e.target.value.slice(0, 2) * 60 + +e.target.value.slice(3) })} />
        </div>
        <div>
          <h2>Días</h2>
          <span className="dias">
            {DIAS.map((d, i) => (
              <button key={d} role="checkbox" aria-checked={a.days[i]} aria-label={NOMBRES[i]} onClick={() => cambia({ days: a.days.map((x, j) => (i === j ? !x : x)) })}>{d}</button>
            ))}
          </span>
        </div>
        {a.enabled && (
          <div>
            <h2>Mañana</h2>
            <button className="go b" onClick={() => cambia({ skip: manana ? null : tomorrow })}>{manana ? "No suena. Volver a ponerlo" : "Saltar solo mañana"}</button>
          </div>
        )}
        <div>
          <h2>Volumen</h2>
          <input type="range" aria-label="Volumen del despertador" min="5" max="100" step="5" defaultValue={a.volume} onPointerUp={(e) => cambia({ volume: +e.currentTarget.value })} onKeyUp={(e) => cambia({ volume: +e.currentTarget.value })} />
        </div>
        <form onSubmit={(e) => (e.preventDefault(), cambia({ music: (musica ?? a.music).trim() }))}>
          <h2>Carpeta de música</h2>
          <span className="fila"><input className="ancho" aria-label="Carpeta de música en el PC" value={musica ?? a.music} onChange={(e) => setMusica(e.target.value)} /><button className="go b">Guardar</button></span>
        </form>
        <div>
          <h2>Probar cómo suena en el PC</h2>
          <button className="go b" onClick={() => invoke("test_alarm").catch((e) => setMsg(String(e)))}>Probar</button>
        </div>
      </div>
      {msg && <p className="error" role="alert">{msg}</p>}
    </>
  );
}
