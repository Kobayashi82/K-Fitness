import { type FormEvent, useEffect, useRef, useState } from "react";
import { Elegir } from "./Combo";
import { type Camaras as Datos, frase, invoke, num, usar } from "./api";

const SITIOS = [{ valor: "ejercicio", texto: "Zona de ejercicio" }, { valor: "cinta", texto: "Cinta" }, { valor: "ejercicio+cinta", texto: "Ejercicio y cinta" }, { valor: "escritorio", texto: "Escritorio" }, { valor: "otro", texto: "Otro sitio" }];
const VISTAS = [{ valor: "lateral", texto: "Lateral" }, { valor: "frontal", texto: "Frontal" }, { valor: "otra", texto: "Otra" }];

/** Los móviles que hacen de cámara: buscarlos, decir dónde está cada uno y ver cómo queda. */
export default function Camaras() {
  const { data: d, pedir } = usar<Datos>("get_cameras", undefined, 1000);
  const [viendo, ver] = useState("");
  const [dir, setDir] = useState("");
  const [buscado, setBuscado] = useState(false);
  const [fallo, setFallo] = useState("");
  if (!d) return null;
  const haz = (cmd: string, args: Record<string, unknown>) => invoke(cmd, args).then(() => (setFallo(""), pedir()), (e) => setFallo(frase(String(e))));
  const buscar = (addr: string | null) => (setBuscado(true), haz("find_cameras", { addr }));
  const aMano = (e: FormEvent) => (e.preventDefault(), void buscar(dir));
  return (
    <div className="camaras">
      <p className="soft">Un móvil con K-Cámara abierta. Se enciende solo cuando hace falta y el vídeo no se guarda.</p>
      {d.cameras.map((c) => (
        <section key={c.id} className="bloque">
          <div className="datos">
            <Nombre valor={c.name} cambia={(name) => haz("save_camera", { ...c, name })} />
            <Elegir etiqueta={`Sitio de ${c.name}`} valor={c.place} opciones={SITIOS} cambia={(place) => haz("save_camera", { ...c, place })} />
            <Elegir etiqueta={`Vista de ${c.name}`} valor={c.view} opciones={VISTAS} cambia={(view) => haz("save_camera", { ...c, view })} />
            <button className="go b" aria-expanded={viendo === c.id} onClick={() => ver(viendo === c.id ? "" : c.id)}>{viendo === c.id ? "Dejar de ver" : "Ver"}</button>
            <Quitar alQuitar={() => (viendo === c.id && ver(""), void haz("remove_camera", { id: c.id }))} />
          </div>
          {viendo === c.id && <Directo id={c.id} alFallar={setFallo} />}
        </section>
      ))}
      {d.found.map((f) => (
        <section key={f.id} className="bloque nueva">
          <div className="datos"><div><h2>{f.model}</h2><p className="soft">Sin añadir. Batería al {f.battery} %.</p></div>
            <button className="go" onClick={() => haz("save_camera", { id: f.id, name: f.model, place: "ejercicio", view: "lateral" })}>Añadir</button></div>
        </section>
      ))}
      <div className="fila">
        <button className="go b" disabled={d.searching} onClick={() => buscar(null)}>{d.searching ? "Buscando…" : "Buscar cámaras"}</button>
        <form onSubmit={aMano}><input aria-label="Dirección de la cámara" placeholder="O su dirección" inputMode="decimal" value={dir} onChange={(e) => setDir(e.target.value)} /><button className="go b" disabled={d.searching || !dir.trim()}>Buscar ahí</button></form>
      </div>
      {buscado && !d.searching && !d.found.length && !fallo && <p className="soft" role="status">No hay ninguna nueva. Comprueba que K-Cámara esté abierta en el móvil y en esta misma wifi.</p>}
      {fallo && <p className="error" role="alert">{fallo}</p>}
    </div>
  );
}

function Nombre({ valor, cambia }: { valor: string; cambia: (v: string) => void }) {
  const [v, set] = useState(valor);
  const guarda = () => (v.trim() && v.trim() !== valor ? cambia(v.trim()) : set(valor));
  return <input className="nombre" aria-label="Nombre de la cámara" maxLength={30} value={v} onChange={(e) => set(e.target.value)} onBlur={guarda} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />;
}

function Quitar({ alQuitar }: { alQuitar: () => void }) {
  const [seguro, set] = useState(false);
  useEffect(() => {
    if (!seguro) return;
    const t = setTimeout(() => set(false), 4000);
    return () => clearTimeout(t);
  }, [seguro]);
  return <button className="enlace" onClick={() => (seguro ? alQuitar() : set(true))}>{seguro ? "¿Seguro?" : "Quitar"}</button>;
}

type Mirada = { stage: "off" | "opening" | "on" | "lost"; n: number; mirror: boolean; fps: number; delay: number; battery: number; heat: number; local: boolean; walking: boolean | null; pose: [number, number, number][] | null; jpeg: string | null };
const HUESOS = [[11, 12], [23, 24], [11, 23], [12, 24], [11, 13], [13, 15], [12, 14], [14, 16], [23, 25], [25, 27], [24, 26], [26, 28], [27, 29], [29, 31], [27, 31], [28, 30], [30, 32], [28, 32]];
const ARTICULACIONES = [0, 11, 12, 13, 14, 15, 16, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32];

/** Lo que ve la cámara, con el esqueleto. Mientras está abierto, la cámara está encendida. */
function Directo({ id, alFallar }: { id: string; alFallar: (e: string) => void }) {
  const lienzo = useRef<HTMLCanvasElement>(null);
  const [m, setM] = useState<Mirada>();
  const [solo, setSolo] = useState(false);
  const sinFoto = useRef(solo);
  sinFoto.current = solo;
  useEffect(() => {
    let vivo = true;
    let n = 0;
    let cifras = 0;
    const pinta = async (d: Mirada) => {
      const c = lienzo.current;
      const x = c?.getContext("2d");
      if (!c || !x) return;
      const foto = d.jpeg ? await createImageBitmap(new Blob([Uint8Array.from(atob(d.jpeg), (l) => l.charCodeAt(0))], { type: "image/jpeg" })) : undefined;
      if (foto && (c.width !== foto.width || c.height !== foto.height)) [c.width, c.height] = [foto.width, foto.height];
      const [w, h] = [c.width, c.height];
      x.setTransform(d.mirror ? -1 : 1, 0, 0, 1, d.mirror ? w : 0, 0);
      x.clearRect(0, 0, w, h);
      if (foto && !sinFoto.current) x.drawImage(foto, 0, 0);
      foto?.close();
      const p = d.pose;
      if (!p) return;
      const s = getComputedStyle(c);
      const [izq, der, centro] = ["--comida", "--cardio", "--paint"].map((v) => s.getPropertyValue(v).trim() || "#fff");
      x.lineWidth = 5;
      x.lineCap = "round";
      for (const [a, b] of HUESOS) {
        x.globalAlpha = Math.min(p[a][2], p[b][2]) > 0.5 ? 1 : 0.28;
        x.strokeStyle = a % 2 !== b % 2 ? centro : a % 2 ? izq : der;
        x.beginPath();
        x.moveTo(p[a][0] * w, p[a][1] * h);
        x.lineTo(p[b][0] * w, p[b][1] * h);
        x.stroke();
      }
      x.fillStyle = centro;
      for (const i of ARTICULACIONES) {
        x.globalAlpha = p[i][2] > 0.5 ? 1 : 0.28;
        x.beginPath();
        x.arc(p[i][0] * w, p[i][1] * h, 5, 0, 7);
        x.fill();
      }
      x.globalAlpha = 1;
    };
    void (async () => {
      while (vivo) {
        try {
          const d = await invoke<Mirada>("look_camera", { id, after: n });
          if (!vivo) return;
          if (d.stage === "on" && d.n !== n) await pinta(d);
          n = d.n;
          if (Date.now() - cifras > 500) (setM(d), (cifras = Date.now()));
        } catch (e) {
          if (vivo) alFallar(frase(String(e)));
          await new Promise((r) => setTimeout(r, 1500));
        }
        await new Promise((r) => setTimeout(r, 35));
      }
    })();
    return () => void (vivo = false);
  }, [id]);
  const texto = !m || m.stage === "off" || m.stage === "opening" ? "Encendiendo la cámara…" : m.stage === "lost" ? "No la encuentro. Comprueba que K-Cámara esté abierta y en la misma wifi." : "";
  return (
    <div className="directo">
      <canvas ref={lienzo} width={640} height={480} hidden={!!texto} role="img" aria-label="Lo que ve la cámara, con el esqueleto" />
      {texto && <p role="status">{texto}</p>}
      {m?.stage === "on" && <p className="soft cifras">
        <span>{num(m.fps, 0)} imágenes por segundo</span><span>Retraso: {num(m.delay, 0)} ms</span><span>Batería: {m.battery} %, {num(m.heat)} °C</span>
        {m.walking && <span>Andando</span>}
        {!m.local && <span>Fuera de casa solo se ve el esqueleto.</span>}
      </p>}
      <div className="fila">
        {m?.local !== false && <button className="go b" aria-pressed={solo} onClick={() => setSolo(!solo)}>Solo el esqueleto</button>}
        <button className="go b" onClick={() => invoke("flip_camera", { id }).then(() => alFallar(""), (e) => alFallar(frase(String(e))))}>Cambiar entre trasera y delantera</button>
      </div>
    </div>
  );
}
