import { type FormEvent, useEffect, useState } from "react";
import { Elegir } from "./Combo";
import { type Camaras as Datos, frase, invoke, num, usar } from "./api";
import { useMirada } from "./Ojo";

const SITIOS = [{ valor: "ejercicio", texto: "Zona de ejercicio" }, { valor: "cinta", texto: "Cinta" }, { valor: "ejercicio+cinta", texto: "Ejercicio y cinta" }, { valor: "escritorio", texto: "Escritorio" }, { valor: "otro", texto: "Otro sitio" }];
const VISTAS = [{ valor: "lateral", texto: "Lateral" }, { valor: "frontal", texto: "Frontal" }, { valor: "otra", texto: "Otra" }];

/** Los móviles que hacen de cámara: buscarlos, decir dónde está cada uno y ver cómo queda. */
export default function Camaras() {
  const { data: d, pedir } = usar<Datos>("get_cameras", undefined, 1000);
  const [viendo, ver] = useState("");
  const [dir, setDir] = useState("");
  const [buscado, setBuscado] = useState(false);
  const [fallo, setFallo] = useState("");
  // Al entrar, pregunta en silencio: así se sabe qué versión tiene cada una.
  useEffect(() => void invoke("find_cameras", { addr: null }).catch(() => {}), []);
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
            <button className="go b" aria-expanded={viendo === c.id} aria-pressed={viendo === c.id} onClick={() => ver(viendo === c.id ? "" : c.id)}>Ver</button>
            <Quitar alQuitar={() => (viendo === c.id && ver(""), void haz("remove_camera", { id: c.id }))} />
          </div>
          {c.place === "escritorio" && <p className="soft">{c.chair == null ? "Mira la silla un momento cada poco, para saber si estás sentado." : c.chair ? "Te veo en la silla." : "La silla está vacía."}</p>}
          {c.update !== "no" && <Nueva id={c.id} aMano={c.update === "hand"} alFallar={setFallo} />}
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
      <Instalar />
      {buscado && !d.searching && !d.found.length && !fallo && <p className="soft" role="status">No hay ninguna nueva. Comprueba que K-Cámara esté abierta en el móvil y en esta misma wifi.</p>}
      {fallo && <p className="error" role="alert">{fallo}</p>}
    </div>
  );
}

/** La app del móvil es más vieja que la que trae K-Fitness. */
function Nueva({ id, aMano, alFallar }: { id: string; aMano: boolean; alFallar: (e: string) => void }) {
  const [pedida, setPedida] = useState(false);
  if (aMano) return <p className="soft">Hay una versión nueva de K-Cámara. Esta es tan vieja que hay que instalarla a mano, con el código de abajo.</p>;
  return (
    <div className="fila"><button className="go b" onClick={() => invoke("update_camera", { id }).then(() => (setPedida(true), alFallar("")), (e) => alFallar(frase(String(e))))}>Actualizar K-Cámara</button>
      {pedida && <span className="soft" role="status">Bajándola. Si el móvil pide permiso, acéptalo en su pantalla.</span>}</div>
  );
}

/** Para poner K-Cámara en un móvil, sin cable. */
function Instalar() {
  const [a, setA] = useState<{ url: string; version: string; qr: string }>();
  const [fallo, setFallo] = useState("");
  if (!a) return <div className="fila"><button className="go b" onClick={() => invoke<typeof a>("camera_app").then(setA, (e) => setFallo(frase(String(e))))}>Instalar en un móvil</button>{fallo && <span className="error" role="alert">{fallo}</span>}</div>;
  return (
    <section className="bloque instalar">
      <div ref={(x) => { if (x) x.innerHTML = atob(a.qr); }} role="img" aria-label="Código QR para bajar K-Cámara" />
      <div><h2>K-Cámara {a.version}</h2>
        <ol><li><span>Con el móvil en la wifi de casa, escanea el código o abre <a href={a.url}>{a.url}</a>. Si dice que no es compatible, prueba con la <a href={a.url.replace("K-Camara.apk", "K-Camara-ligera.apk")}>versión ligera</a>.</span></li><li>Instálala, ábrela y dale permiso para la cámara.</li><li>Pulsa «Quitar el ahorro de batería» en la app. En un Xiaomi, activa también su inicio automático.</li><li>Vuelve aquí y pulsa «Buscar cámaras».</li></ol>
        <button className="enlace" onClick={() => setA(undefined)}>Cerrar</button></div>
    </section>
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

/** Lo que ve la cámara, con el esqueleto. Mientras está abierto, la cámara está encendida. */
function Directo({ id, alFallar }: { id: string; alFallar: (e: string) => void }) {
  const [solo, setSolo] = useState(false);
  const { lienzo, m } = useMirada(id, solo, alFallar);
  const orden = (cmd: string, mas: Record<string, unknown> = {}) => invoke(cmd, { id, ...mas }).then(() => alFallar(""), (e) => alFallar(frase(String(e))));
  const texto = !m || m.stage === "off" || m.stage === "opening" ? "Encendiendo la cámara…" : m.stage === "lost" ? "No la encuentro. Comprueba que K-Cámara esté abierta y en la misma wifi." : "";
  return (
    <div className="directo">
      <canvas ref={lienzo} width={640} height={480} hidden={!!texto} role="img" aria-label="Lo que ve la cámara, con el esqueleto" />
      {texto && <p role="status">{texto}</p>}
      {m?.stage === "on" && <p className="soft cifras">
        <span>{num(m.fps, 0)} imágenes por segundo</span><span>Retraso: {num(m.delay, 0)} ms</span><span>Batería: {m.battery} %, {num(m.heat)} °C</span>
        {m.walking && <span>Andando</span>}
        {m.chair != null && <span>{m.chair ? "Hay alguien en la silla" : "Silla vacía"}</span>}
        {!m.local && <span>Fuera de casa solo se ve el esqueleto.</span>}
      </p>}
      <div className="fila">
        {m?.local !== false && <button className="go b" aria-pressed={solo} onClick={() => setSolo(!solo)}>Solo el esqueleto</button>}
        <span className="dos" role="group" aria-label="Cámara">{[false, true].map((delante) => <button key={`${delante}`} className="go b" aria-pressed={m?.stage === "on" && m.mirror === delante} disabled={m?.stage !== "on"} onClick={() => m?.mirror !== delante && orden("flip_camera")}>{delante ? "Delantera" : "Trasera"}</button>)}</span>
        <button className="go b" onClick={() => orden("turn_camera", { how: "once" })}>Girar</button>
        <button className="go b" aria-pressed={m?.stage === "on" && !m.turned} disabled={m?.stage !== "on"} onClick={() => orden("turn_camera", { how: m?.turned ? "auto" : "keep" })}>Giro automático</button>
      </div>
    </div>
  );
}
