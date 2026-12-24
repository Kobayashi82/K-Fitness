import { type FormEvent, useEffect, useState } from "react";
import { Buscar, Elegir, Fecha, Hora } from "./Combo";
import Camaras from "./Camaras";
import Compartir from "./Compartir";
import Despertador from "./Despertador";
import Picoteo from "./Picoteo";
import { Accion } from "./platos";
import { eligeTema, TEMAS, tema } from "./temas";
import Viaje from "./Viaje";
import Voz from "./Voz";
import { type AjustesEj, type Alimento, type Cinta, enVentana, frase, type Hoy, type Tendencia, hora, invoke, type NoGusta, num, type User, usar } from "./api";

type Props = { user: User; alGuardar: () => void; grupo?: string };

/** Por temas: tú y tu día; los aparatos; la comida; los demás; y el programa. */
const GRUPOS = [["perfil", "Perfil"], ["aspecto", "Aspecto"], ["avisos", "Avisos y horario"], ["despertador", "Despertador"], ["cinta", "Cinta y bici"], ["camaras", "Cámaras"], ["voz", "Voz"], ["comida", "Comida"], ["compartir", "Juntos"], ["ia", "Coach"], ["datos", "Tus datos"]] as const;
const RATOS = [["fuerza", "Tabla"], ["fuerza2", "Tabla, segunda parte"], ["cinta", "Caminar"]] as const;

export default function Ajustes({ user, alGuardar, grupo: pedido }: Props) {
  const { data: h, pedir } = usar<Hoy>("get_today");
  const { data: cinta, pedir: leerCinta } = usar<Cinta>("get_treadmill", { userId: user.id }, 5000);
  const { data: ej, pedir: leerEj } = usar<AjustesEj>("get_exercise");
  const { data: horas, pedir: leerHoras } = usar<Record<string, number>>("get_hours");
  const [auto, setAuto] = useState<boolean>();
  const [color, setColor] = useState(tema);
  const [grupo, setGrupo] = useState<(typeof GRUPOS)[number][0]>(() => GRUPOS.find(([k]) => k === pedido)?.[0] ?? "avisos");
  const leer = () => invoke<boolean>("get_autostart").then(setAuto);
  useEffect(() => {
    if (enVentana) leer();
  }, []);
  if (!h) return null;
  const min = h.limit / 60;
  const limite = (m: number) => invoke("set_limit", { minutes: m }).then(pedir);
  return (
    <>
      <h1>Ajustes</h1>
      <div className="filtros grupos" role="tablist">{GRUPOS.map(([k, t]) => <button key={k} role="tab" aria-selected={grupo === k} aria-pressed={grupo === k} onClick={() => setGrupo(k)}>{t}</button>)}</div>
      {grupo === "comida" && <><Picoteo /><NoMeGusta user={user} /></>}
      {grupo === "avisos" && <div className="ajustes">
        <Viaje />
        <div>
          <h2>Avisarme de que me levante cada</h2>
          <span className="paso">
            <button aria-label="Menos tiempo" disabled={min <= 20} onClick={() => limite(min - 5)}>−</button>
            <b className="num">{min} min</b>
            <button aria-label="Más tiempo" disabled={min >= 120} onClick={() => limite(min + 5)}>+</button>
          </span>
        </div>
        <div>
          <h2>Avisos de hoy</h2>
          <button className="go b" onClick={() => invoke("set_paused", { paused: !h.paused }).then(pedir)}>{h.paused ? "Reanudar" : "Pausar hasta mañana"}</button>
        </div>
        {horas && RATOS.map(([k, t]) => (
          <div key={k}>
            <div><h2>Hora de partida: {t.toLowerCase()}</h2><p className="soft">{k === "fuerza2" ? "Solo si la sesión es larga y se parte en dos." : "Se mueve sola si has comido hace poco. Avisa 10 minutos antes."}</p></div>
            <Hora etiqueta={`Hora de ${t.toLowerCase()}`} valor={hora(horas[k])} cambia={(x) => void invoke("set_hour", { id: k, at: +x.slice(0, 2) * 60 + +x.slice(3) }).then(leerHoras)} />
          </div>
        ))}
        {enVentana && <div>
          <h2>Arrancar con Windows</h2>
          <button className="go b" onClick={() => invoke("set_autostart", { on: !auto }).then(leer)}>{auto ? "Activado" : "Desactivado"}</button>
        </div>}
      </div>}
      {grupo === "cinta" && <div className="ajustes">
        {ej && <div>
          <div><h2>Bici</h2><p className="soft">{ej.bike ? "El plan la propone algunos días y puedes apuntarla." : "No sale en el plan: los días que tocaba, toca caminar. Lo que ya hiciste se queda en el historial."}</p></div>
          <button className="go b" role="switch" aria-checked={ej.bike} aria-label="Hacer bici" onClick={() => invoke("set_bike", { on: !ej.bike }).then(leerEj)}>{ej.bike ? "Activado" : "Desactivado"}</button>
        </div>}
        {cinta && <div>
          <div><h2>Leer la cinta de andar</h2><p className="soft">{!cinta.on ? "Libre, para usarla con otra aplicación." : cinta.connected ? "Conectada." : "Buscándola. Tiene que estar encendida y sin otra aplicación conectada."}</p></div>
          <button className="go b" role="switch" aria-checked={cinta.on} aria-label="Leer la cinta de andar" onClick={() => invoke("set_treadmill", { on: !cinta.on }).then(leerCinta)}>{cinta.on ? "Activado" : "Desactivado"}</button>
        </div>}
        {ej && <div>
          <div><h2>Contar con la cámara</h2><p className="soft">{ej.camera ? "Solo cuenta lo que la cámara te ve andar. Con poca luz puede dejarse ratos." : "Cuenta lo que marca la cinta. La cámara de la cinta no se usa."}</p></div>
          <button className="go b" role="switch" aria-checked={ej.camera} aria-label="Contar con la cámara en la cinta" onClick={() => invoke("set_belt_camera", { on: !ej.camera }).then(leerEj)}>{ej.camera ? "Activado" : "Desactivado"}</button>
        </div>}
        {ej && <div>
          <div><h2>Cuestas de la ruta en la cinta</h2><p className="soft">La inclinación sigue el terreno por donde vas. Sin esto, las cuestas las pone la app.</p></div>
          <button className="go b" role="switch" aria-checked={ej.ground} aria-label="Cuestas de la ruta en la cinta" onClick={() => invoke("set_belt_ground", { on: !ej.ground }).then(leerEj)}>{ej.ground ? "Activado" : "Desactivado"}</button>
        </div>}
        {ej && <div>
          <div><h2>Lo andado jugando, también en la ruta</h2><p className="soft">Los kilómetros que andas con un juego (BodyLink) cuentan siempre en el plan, las calorías y el historial. Con esto, además, avanzan en la ruta. Se aplica también a lo ya andado.</p></div>
          <button className="go b" role="switch" aria-checked={ej.played} aria-label="Lo andado jugando, también en la ruta" onClick={() => invoke("set_route_played", { on: !ej.played }).then(leerEj)}>{ej.played ? "Activado" : "Desactivado"}</button>
        </div>}
        {ej && <div>
          <div><h2>Enseñar la ruta en la cinta</h2><p className="soft">Por dónde vas y cuánto falta para la siguiente parada.</p></div>
          <button className="go b" role="switch" aria-checked={ej.route} aria-label="Enseñar la ruta en la cinta" onClick={() => invoke("set_belt_route", { on: !ej.route }).then(leerEj)}>{ej.route ? "Activado" : "Desactivado"}</button>
        </div>}
        {ej && ([["speed", "Velocidad máxima andando", "km/h", 3, 12, 0.5], ["run", "Velocidad máxima al correr", "km/h", 5, 12, 0.5], ["incline", "Inclinación máxima en las cuestas de la app", "%", 0, 15, 1], ["route", "Inclinación máxima en las cuestas de la ruta", "%", 0, 15, 1]] as const).filter(([k]) => k === "speed" || k === "run" || (k === "route") === ej.ground).map(([k, t, u, min, max, d]) => (
          <div key={k}>
            <div><h2>{t}</h2><p className="soft">Lo más que pone la app. Con los botones puedes pasarlo.</p></div>
            <span className="paso">
              <button aria-label={`Menos: ${t}`} disabled={ej.caps[k] <= min} onClick={() => invoke("set_belt_caps", { caps: { ...ej.caps, [k]: ej.caps[k] - d } }).then(leerEj)}>−</button>
              <b className="num">{num(ej.caps[k], k === "speed" || k === "run" ? 1 : 0)} {u}</b>
              <button aria-label={`Más: ${t}`} disabled={ej.caps[k] >= max} onClick={() => invoke("set_belt_caps", { caps: { ...ej.caps, [k]: ej.caps[k] + d } }).then(leerEj)}>+</button>
            </span>
          </div>
        ))}
      </div>}
      {grupo === "camaras" && <Camaras />}
      {grupo === "voz" && <Voz />}
      {grupo === "despertador" && <Despertador />}
      {grupo === "compartir" && <Compartir key={`c${user.id}`} user={user} />}
      {grupo === "aspecto" && <div className="ajustes">
        <div>
          <h2>Tema</h2>
          <div className="opciones temas">{TEMAS.map((t) => <button key={t.id} aria-pressed={color === t.id} onClick={() => (eligeTema(t.id), setColor(t.id))}><i style={{ background: t.fondo, borderColor: t.figura.c }} />{t.nombre}</button>)}</div>
        </div>
        {ej && <div>
          <div><h2>Pantalla completa al hacer ejercicio</h2><p className="soft">En la ventana del PC. Al acabar vuelve a como estaba.</p></div>
          <button className="go b" role="switch" aria-checked={ej.fullscreen} aria-label="Pantalla completa al hacer ejercicio" onClick={() => invoke("set_exercise_fullscreen", { on: !ej.fullscreen }).then(leerEj)}>{ej.fullscreen ? "Activado" : "Desactivado"}</button>
        </div>}
      </div>}
      {grupo === "ia" && <Ia />}
      {grupo === "perfil" && <><Perfil key={user.id} user={user} alGuardar={alGuardar} /><Objetivo user={user} /></>}
      {grupo === "datos" && <><Automaticas /><Datos /></>}
    </>
  );
}

export function Perfil({ user, alGuardar }: { user?: User; alGuardar: () => void }) {
  const [v, set] = useState({ name: user?.name ?? "", sex: user?.sex ?? "", birthDate: user?.birthDate ?? "", heightCm: user ? String(user.heightCm) : "" });
  const [msg, setMsg] = useState("");
  const guardar = (e: FormEvent) => {
    e.preventDefault();
    if (!v.sex) return setMsg("Elige el sexo: hace falta para calcular las calorías.");
    if (!v.birthDate) return setMsg("Pon la fecha de nacimiento: hace falta para calcular las calorías.");
    invoke("save_user", { user: { ...v, id: user?.id ?? null, heightCm: +v.heightCm.replace(",", "."), color: user?.color ?? "#a6daf5" } })
      .then(() => (setMsg("Guardado"), alGuardar()), (x) => setMsg(String(x)));
  };
  return (
    <form className="bloque" onSubmit={guardar}>
      <div className="campos">
        <label>Nombre<input required value={v.name} onChange={(e) => set({ ...v, name: e.target.value })} /></label>
        <label>Sexo
          <Elegir etiqueta="Sexo" valor={v.sex} cambia={(x) => set({ ...v, sex: x })} opciones={[{ valor: "male", texto: "Hombre" }, { valor: "female", texto: "Mujer" }]} />
        </label>
        <label>Nacimiento<Fecha etiqueta="Nacimiento" hasta={new Date().getFullYear()} valor={v.birthDate} cambia={(x) => set({ ...v, birthDate: x })} /></label>
        <label>Altura (cm)<input required inputMode="decimal" value={v.heightCm} onChange={(e) => set({ ...v, heightCm: e.target.value })} /></label>
      </div>
      <div className="fila"><button className="go">Guardar</button><span role="status">{msg}</span></div>
    </form>
  );
}

/** Una copia de todo, para guardarla o pasarla a otro PC; y cargar una. Cargar, solo en la ventana del PC. */
function Datos() {
  const [msg, setMsg] = useState("");
  const [guardada, setGuardada] = useState("");
  const [copia, setCopia] = useState<{ path: string; name: string } | null>(null);
  const [cargando, setCargando] = useState(false);
  const guardar = () => invoke<string | null>("export_data").then((p) => p && setGuardada(`Guardada en ${p}`), (e) => setGuardada(frase(String(e))));
  const elegir = () => (setMsg(""), invoke<{ path: string; name: string } | null>("pick_backup").then(setCopia, (e) => (setCopia(null), setMsg(frase(String(e))))));
  const cargar = () => {
    if (!copia) return;
    setCargando(true);
    invoke("import_data", { path: copia.path }).then(
      () => setMsg("Hecho. K-Fitness se cierra y vuelve a abrirse en unos segundos con los datos nuevos."),
      (e) => (setMsg(frase(String(e))), setCargando(false)),
    );
  };
  return (
    <div className="ajustes">
      <div>
        <div><h2>Guardar una copia</h2><p className="soft">De todo: perfil, pesadas, tensión, cintura, ejercicio, comidas, ajustes y logros. Con ella se recupera todo tal como está ahora.</p>{guardada && <p className="hecho-msg" role="status">{guardada}</p>}</div>
        {enVentana ? <button className="go b" onClick={guardar}>Guardar</button> : <a className="go b" href="/datos/exportar" download>Guardar</a>}
      </div>
      <div>
        <div><h2>Cargar una copia</h2><p className="soft">{enVentana
          ? "Cambia todos tus datos por los de una copia. Los de ahora se guardan antes en otra, en la carpeta de los datos. Después K-Fitness se cierra y vuelve a abrirse."
          : "Solo desde la ventana de K-Fitness en el PC: desde aquí cualquiera de la red de casa podría cambiarte los datos."}</p></div>
        {enVentana && <button className="go b" onClick={elegir} disabled={cargando}>Elegir copia</button>}
      </div>
      {copia && (
        <div className="bloque">
          <p><b>¿Cambiar todos tus datos por los de «{copia.name}»?</b> Lo que hayas apuntado desde que se hizo esa copia no estará, pero queda guardado en la copia de antes.</p>
          <div className="fila"><button className="go" disabled={cargando} onClick={cargar}>Sí, cambiar mis datos</button><button className="go b" disabled={cargando} onClick={() => setCopia(null)}>No</button></div>
        </div>
      )}
      {msg && <p role="status">{msg}</p>}
    </div>
  );
}

type ConfigIa = { kind: "llama-swap" | "ollama"; url: string; model: string; start: string; gpuSwap: boolean; gpuUrl: string; resource: string; priority: "inmediata" | "rapida" | "fondo" };
const SERVIDORES = { "llama-swap": { nombre: "Llama-Swap", url: "http://127.0.0.1:8082" }, ollama: { nombre: "Ollama", url: "http://127.0.0.1:11434" } } as const;
const PRIORIDADES = [["inmediata", "Inmediata"], ["rapida", "Rápida"], ["fondo", "De fondo"]] as const;

/** El modelo del PC para el coach y las calorías: Llama-Swap u Ollama, cuál de sus modelos y si se pide turno a GPU Swap. */
function Ia() {
  const { data: guardada, pedir } = usar<ConfigIa>("get_ai");
  const [c, set] = useState<ConfigIa>();
  const [modelos, setModelos] = useState<string[]>();
  const [msg, setMsg] = useState("");
  const [prueba, setPrueba] = useState<{ ok: boolean; text: string }[] | "probando">();
  const v = c ?? guardada;
  const url = v?.url;
  useEffect(() => {
    if (!enVentana || !url) return;
    setModelos(undefined);
    const t = setTimeout(() => void invoke<string[]>("ai_models", { url }).then(setModelos, (e) => (setModelos([]), setMsg(frase(String(e))))), 400);
    return () => clearTimeout(t);
  }, [url]);
  if (!v) return null;
  if (!enVentana) return <p className="soft nota">Solo desde la ventana de K-Fitness en el PC. Ahora: {SERVIDORES[v.kind].nombre}, {v.model}{v.gpuSwap ? ", con turno de GPU Swap" : ""}.</p>;
  const cambia = (n: Partial<ConfigIa>) => (setMsg(""), set({ ...v, ...n }));
  const guardar = (e: FormEvent) => {
    e.preventDefault();
    invoke("set_ai", { ai: v }).then(() => (setMsg("Guardado"), set(undefined), pedir()), (x) => setMsg(frase(String(x))));
  };
  const lista = modelos && !modelos.includes(v.model) && v.model ? [v.model, ...modelos] : modelos ?? [v.model];
  return (
    <form className="ajustes" onSubmit={guardar}>
      <div>
        <div><h2>Servidor</h2><p className="soft">Los dos hablan igual: cambia la dirección y la lista de modelos.</p></div>
        <span className="filtros">{(Object.keys(SERVIDORES) as ConfigIa["kind"][]).map((k) => <button type="button" key={k} aria-pressed={v.kind === k} onClick={() => k !== v.kind && cambia({ kind: k, url: SERVIDORES[k].url, model: "", start: k === "ollama" ? "" : v.start })}>{SERVIDORES[k].nombre}</button>)}</span>
      </div>
      <div>
        <div><h2>Dirección</h2></div>
        <input value={v.url} onChange={(e) => cambia({ url: e.target.value })} aria-label="Dirección del servidor" />
      </div>
      <div>
        <div><h2>Modelo</h2><p className="soft">{modelos === undefined ? "Buscando los modelos…" : modelos.length === 0 ? "No contesta, o no tiene modelos: escríbelo a mano." : `${modelos.length} disponibles.`}{v.kind === "llama-swap" && " Con «:nothink» contesta sin razonar, más rápido."}</p></div>
        {modelos && modelos.length > 0
          ? <Buscar etiqueta="Modelo" valor={v.model} cambia={(x) => cambia({ model: x })} opciones={lista} />
          : <input value={v.model} onChange={(e) => cambia({ model: e.target.value })} aria-label="Modelo" />}
      </div>
      <div>
        <div><h2>Arrancarlo si no contesta</h2><p className="soft">El programa que lo pone en marcha (un .vbs, .bat o .exe). Vacío, no se arranca.</p></div>
        <input value={v.start} onChange={(e) => cambia({ start: e.target.value })} aria-label="Programa que lo arranca" placeholder="Sin arrancar" />
      </div>
      <div>
        <div><h2>Pedir turno a GPU Swap</h2><p className="soft">Antes de usar el modelo se pide la gráfica, para no pisar a otros programas. Si GPU Swap no está en marcha, se sigue sin turno.</p></div>
        <button type="button" className="go b" role="switch" aria-checked={v.gpuSwap} aria-label="Pedir turno a GPU Swap" onClick={() => cambia({ gpuSwap: !v.gpuSwap })}>{v.gpuSwap ? "Activado" : "Desactivado"}</button>
      </div>
      {v.gpuSwap && <>
        <div><div><h2>Dirección de GPU Swap</h2></div><input value={v.gpuUrl} onChange={(e) => cambia({ gpuUrl: e.target.value })} aria-label="Dirección de GPU Swap" /></div>
        <div><div><h2>Qué se le pide</h2><p className="soft">El nombre del recurso en GPU Swap.</p></div><input value={v.resource} onChange={(e) => cambia({ resource: e.target.value })} aria-label="Recurso de GPU Swap" /></div>
        <div><div><h2>Prioridad</h2></div><span className="filtros">{PRIORIDADES.map(([k, t]) => <button type="button" key={k} aria-pressed={v.priority === k} onClick={() => cambia({ priority: k })}>{t}</button>)}</span></div>
      </>}
      <div className="fila"><button className="go" disabled={!c}>Guardar</button><button type="button" className="go b" disabled={prueba === "probando"} onClick={() => (setPrueba("probando"), invoke<{ ok: boolean; text: string }[]>("ai_test", { ai: v }).then(setPrueba, (e) => setPrueba([{ ok: false, text: frase(String(e)) }])))}>{prueba === "probando" ? "Probando…" : "Probar la conexión"}</button><span role="status">{msg}</span></div>
      {prueba === "probando" && <p className="soft">Si el modelo no está cargado, la primera vez tarda (unos 20 segundos con Qwen4).</p>}
      {Array.isArray(prueba) && <ul className="prueba-ia">{prueba.map((x) => <li key={x.text} className={x.ok ? "bien" : "mal"}>{x.text}</li>)}</ul>}
    </form>
  );
}

/** El peso al que quiere llegar: solo para decir hacia cuándo, a su ritmo. */
function Objetivo({ user }: { user: User }) {
  const { data, pedir } = usar<Tendencia>("get_trend", { userId: user.id });
  const [kg, setKg] = useState<string>();
  const [msg, setMsg] = useState("");
  if (!data) return null;
  const valor = kg ?? (data.goal !== null ? num(data.goal) : "");
  const guardar = (e: FormEvent) => {
    e.preventDefault();
    const w = valor.trim() ? +valor.replace(",", ".") : null;
    invoke("set_goal_weight", { userId: user.id, weight: w }).then(() => (setMsg(w === null ? "Quitado" : "Guardado"), setKg(undefined), pedir()), (x) => setMsg(frase(String(x))));
  };
  return (
    <form className="bloque" onSubmit={guardar}>
      <div className="campos"><label>Peso objetivo (kg)<input inputMode="decimal" placeholder="Sin objetivo" value={valor} onChange={(e) => setKg(e.target.value)} /></label></div>
      <p className="soft">Opcional. Con él, en Salud → Peso te digo hacia cuándo llegarías a tu ritmo. Déjalo vacío para quitarlo.</p>
      <div className="fila"><button className="go">Guardar</button><span role="status">{msg}</span></div>
    </form>
  );
}

type Auto = { on: boolean; every: number; dir: string; keep: number; extras: boolean };
type Copias = { auto: Auto; last: { at: number; ok: boolean; text: string } | null };
const CADA: [number, string][] = [[1, "Cada día"], [3, "Cada 3 días"], [7, "Cada semana"], [14, "Cada 2 semanas"], [30, "Cada mes"]];

/** Copias automáticas: cada cuánto, dónde, cuántas y si también los mapas y las voces. */
function Automaticas() {
  const { data, pedir } = usar<Copias>("get_backup", undefined, 15000);
  const [msg, setMsg] = useState("");
  const [copiando, setCopiando] = useState(false);
  if (!data) return null;
  const a = data.auto;
  const pon = (x: Partial<Auto>) => invoke("set_backup", { auto: { ...a, ...x } }).then(() => (setMsg(""), pedir()), (e) => setMsg(frase(String(e))));
  const carpeta = () => invoke<string | null>("pick_backup_dir").then((d) => void (d && pon({ dir: d })), (e) => setMsg(frase(String(e))));
  const ahora = () => (setCopiando(true), invoke<string>("backup_now").then((t) => setMsg(`${t}.`), (e) => setMsg(frase(String(e)))).finally(() => (setCopiando(false), pedir())));
  const l = data.last;
  return (
    <div className="ajustes">
      <div>
        <div><h2>Copias automáticas</h2><p className="soft">{l ? `${l.ok ? "Última" : "La última falló"}: ${new Date(l.at * 1000).toLocaleString("es", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })}. ${frase(l.text)}` : "Aún no se ha hecho ninguna."}</p></div>
        <button className="go b" role="switch" aria-checked={a.on} aria-label="Copias automáticas" onClick={() => pon({ on: !a.on })}>{a.on ? "Activado" : "Desactivado"}</button>
      </div>
      {a.on && <>
        <div>
          <h2>Cada cuánto</h2>
          <Elegir etiqueta="Cada cuánto" valor={String(a.every)} cambia={(x) => pon({ every: +x })} opciones={CADA.map(([v, t]) => ({ valor: String(v), texto: t }))} />
        </div>
        <div>
          <div><h2>Dónde</h2><p className="soft">{a.dir}\K-Fitness. Mejor en otro disco: si este falla, la copia sigue ahí.</p></div>
          {enVentana ? <button className="go b" onClick={carpeta}>Cambiar</button> : <span className="soft">Se cambia desde el PC</span>}
        </div>
        <div>
          <div><h2>Copias de los datos que se guardan</h2><p className="soft">Las más antiguas se borran. Ocupan muy poco.</p></div>
          <span className="paso">
            <button aria-label="Menos copias" disabled={a.keep <= 3} onClick={() => pon({ keep: a.keep - 1 })}>−</button>
            <b className="num">{a.keep}</b>
            <button aria-label="Más copias" disabled={a.keep >= 90} onClick={() => pon({ keep: a.keep + 1 })}>+</button>
          </span>
        </div>
        <div>
          <div><h2>También mapas, voces y lugares</h2><p className="soft">Unos 1,2 GB la primera vez; después, solo lo que cambie. Cuestan de volver a bajar o a grabar.</p></div>
          <button className="go b" role="switch" aria-checked={a.extras} aria-label="También mapas, voces y lugares" onClick={() => pon({ extras: !a.extras })}>{a.extras ? "Activado" : "Desactivado"}</button>
        </div>
        <div>
          <h2>Hacer una ahora</h2>
          <button className="go b" disabled={copiando} onClick={ahora}>{copiando ? "Copiando…" : "Copiar ahora"}</button>
        </div>
      </>}
      {msg && <p role="status">{msg}</p>}
    </div>
  );
}

/** Platos e ingredientes que no salen en el menú. */
function NoMeGusta({ user }: { user: User }) {
  const { data: d, pedir } = usar<NoGusta>("get_dislikes", { userId: user.id });
  const { data: foods } = usar<Alimento[]>("get_foods");
  const [nuevo, setNuevo] = useState("");
  const [fallo, setFallo] = useState("");
  if (!d || !foods) return null;
  const poner = (kind: string, id: string, on: boolean) => invoke("set_dislike", { userId: user.id, kind, id, on }).then(() => (setFallo(""), pedir()), (e) => setFallo(String(e)));
  const compra = foods.filter((f) => f.pack && !d.ingredients.some(([i]) => i === f.id)).sort((a, b) => a.name.localeCompare(b.name));
  const añadir = (e?: FormEvent) => {
    e?.preventDefault();
    const f = compra.find((x) => x.name.toLowerCase() === nuevo.trim().toLowerCase());
    if (!f) return setFallo("Elige un ingrediente de la lista.");
    void poner("ingredient", f.id, true).then(() => setNuevo(""));
  };
  const lista = (kind: string, l: [string, string][]) => <div className="gustos">{l.map(([id, n]) => <span key={id} className="linea-gusto">{n}<button className="quitar-gusto" onClick={() => poner(kind, id, false)} aria-label={`Quitar ${n}`} title="Quitar"><svg viewBox="0 0 24 24" aria-hidden><path d="M7 7l10 10M17 7L7 17" /></svg></button></span>)}</div>;
  return (
    <div className="ajustes no-gusta">
      <div>
        <h2>Ingredientes que no te gustan</h2>
        <p className="soft">No saldrá ninguna receta que los lleve. Las que ya estaban en el menú se cambian.</p>
        {lista("ingredient", d.ingredients)}
        <form className="fila anadir-gusto" onSubmit={añadir}>
          <Buscar valor={nuevo} cambia={setNuevo} placeholder="Añadir uno" etiqueta="Ingrediente que no te gusta" opciones={compra.map((f) => f.name)} />
          <Accion ico="mas" titulo="Añadir" sinAyuda disabled={!nuevo.trim()} onClick={() => añadir()} />
        </form>
      </div>
      <div>
        <h2>Platos que no te gustan</h2>
        {d.recipes.length ? lista("recipe", d.recipes) : <p className="soft">Ninguno. Se marcan desde la receta, con «No me gusta».</p>}
      </div>
      {fallo && <p className="error" role="alert">{fallo}</p>}
    </div>
  );
}
