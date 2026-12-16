import { invoke as tauri } from "@tauri-apps/api/core";
import { type ChangeEvent, type FormEvent, useEffect, useState } from "react";
import { Buscar, Elegir } from "./Combo";
import Camaras from "./Camaras";
import Compartir from "./Compartir";
import Despertador from "./Despertador";
import Picoteo from "./Picoteo";
import { eligeTema, TEMAS, tema } from "./temas";
import Voz from "./Voz";
import { type AjustesEj, type Alimento, type Cinta, enVentana, type Hoy, hora, invoke, type NoGusta, num, type User, usar } from "./api";

type Props = { user: User; alGuardar: () => void; grupo?: string };

const GRUPOS = [["avisos", "Avisos y horario"], ["ejercicio", "Ejercicio"], ["comida", "Comida"], ["cinta", "Cinta"], ["camaras", "Cámaras"], ["voz", "Voz"], ["despertador", "Despertador"], ["compartir", "Caminar juntos"], ["aspecto", "Aspecto"], ["perfil", "Perfil"], ["datos", "Tus datos"]] as const;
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
            <input type="time" aria-label={`Hora de ${t.toLowerCase()}`} value={hora(horas[k])} onChange={(e) => e.target.value && invoke("set_hour", { id: k, at: +e.target.value.slice(0, 2) * 60 + +e.target.value.slice(3) }).then(leerHoras)} />
          </div>
        ))}
        {enVentana && <div>
          <h2>Arrancar con Windows</h2>
          <button className="go b" onClick={() => invoke("set_autostart", { on: !auto }).then(leer)}>{auto ? "Activado" : "Desactivado"}</button>
        </div>}
      </div>}
      {grupo === "ejercicio" && <div className="ajustes">
        {ej && <div>
          <div><h2>Pantalla completa al hacer ejercicio</h2><p className="soft">En la ventana del PC. Al acabar vuelve a como estaba.</p></div>
          <button className="go b" role="switch" aria-checked={ej.fullscreen} aria-label="Pantalla completa al hacer ejercicio" onClick={() => invoke("set_exercise_fullscreen", { on: !ej.fullscreen }).then(leerEj)}>{ej.fullscreen ? "Activado" : "Desactivado"}</button>
        </div>}
      </div>}
      {grupo === "cinta" && <div className="ajustes">
        {cinta && <div>
          <div><h2>Leer la cinta de andar</h2><p className="soft">{!cinta.on ? "Libre, para usarla con otra aplicación." : cinta.connected ? "Conectada." : "Buscándola. Tiene que estar encendida y sin otra aplicación conectada."}</p></div>
          <button className="go b" role="switch" aria-checked={cinta.on} aria-label="Leer la cinta de andar" onClick={() => invoke("set_treadmill", { on: !cinta.on }).then(leerCinta)}>{cinta.on ? "Activado" : "Desactivado"}</button>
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
        {ej && ([["speed", "Velocidad máxima en la cinta", "km/h", 3, 12, 0.5], ["incline", "Inclinación máxima en las cuestas de la app", "%", 0, 15, 1], ["route", "Inclinación máxima en las cuestas de la ruta", "%", 0, 15, 1]] as const).filter(([k]) => k === "speed" || (k === "route") === ej.ground).map(([k, t, u, min, max, d]) => (
          <div key={k}>
            <div><h2>{t}</h2><p className="soft">Lo más que pone la app. Con los botones puedes pasarlo.</p></div>
            <span className="paso">
              <button aria-label={`Menos: ${t}`} disabled={ej.caps[k] <= min} onClick={() => invoke("set_belt_caps", { caps: { ...ej.caps, [k]: ej.caps[k] - d } }).then(leerEj)}>−</button>
              <b className="num">{num(ej.caps[k], k === "speed" ? 1 : 0)} {u}</b>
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
      </div>}
      {grupo === "perfil" && <Perfil key={user.id} user={user} alGuardar={alGuardar} />}
      {grupo === "datos" && <Datos />}
    </>
  );
}

export function Perfil({ user, alGuardar }: { user?: User; alGuardar: () => void }) {
  const [v, set] = useState({ name: user?.name ?? "", sex: user?.sex ?? "", birthDate: user?.birthDate ?? "", heightCm: user ? String(user.heightCm) : "" });
  const [msg, setMsg] = useState("");
  const guardar = (e: FormEvent) => {
    e.preventDefault();
    if (!v.sex) return setMsg("Elige el sexo: hace falta para calcular las calorías.");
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
        <label>Nacimiento<input required type="date" value={v.birthDate} onChange={(e) => set({ ...v, birthDate: e.target.value })} /></label>
        <label>Altura (cm)<input required inputMode="decimal" value={v.heightCm} onChange={(e) => set({ ...v, heightCm: e.target.value })} /></label>
      </div>
      <div className="fila"><button className="go">Guardar</button><span role="status">{msg}</span></div>
    </form>
  );
}

/** Una copia de todo, para guardarla o pasarla a otro PC; y cargar una. Cargar, solo en la ventana del PC. */
function Datos() {
  const [msg, setMsg] = useState("");
  const [archivo, setArchivo] = useState<File>();
  const [cargando, setCargando] = useState(false);
  const guardar = () => invoke<string>("export_data").then((p) => setMsg(`Guardada en ${p}`), (e) => setMsg(String(e)));
  const elegir = (e: ChangeEvent<HTMLInputElement>) => (setMsg(""), setArchivo(e.target.files?.[0]));
  const cargar = async () => {
    if (!archivo) return;
    setCargando(true);
    try {
      await tauri<string>("import_data", new Uint8Array(await archivo.arrayBuffer()));
      setMsg("Hecho. K-Fitness se cierra y vuelve a abrirse en unos segundos con los datos nuevos.");
    } catch (e) {
      setMsg(String(e));
      setCargando(false);
    }
  };
  return (
    <div className="ajustes">
      <div>
        <div><h2>Exportar</h2><p className="soft">Una copia de todo: perfil, pesadas, tensión, cintura, ejercicio, comidas, ajustes y logros. Es un archivo <b>.db</b>; con él se recupera todo tal como está ahora.</p></div>
        {enVentana ? <button className="go b" onClick={guardar}>Guardar en Descargas</button> : <a className="go b" href="/datos/exportar" download>Descargar</a>}
      </div>
      <div>
        <div><h2>Importar</h2><p className="soft">{enVentana
          ? "Cambia todos tus datos por los de una copia. Los de ahora se guardan antes en otra copia, en la carpeta de los datos. Después K-Fitness se cierra y vuelve a abrirse."
          : "Solo desde la ventana de K-Fitness en el PC: desde aquí cualquiera de la red de casa podría cambiarte los datos."}</p></div>
        {enVentana && <input type="file" accept=".db" aria-label="Copia de K-Fitness para importar" onChange={elegir} disabled={cargando} />}
      </div>
      {archivo && enVentana && (
        <div className="bloque">
          <p><b>¿Cambiar todos tus datos por los de «{archivo.name}»?</b> Lo que hayas apuntado desde que se hizo esa copia no estará, pero queda guardado en la copia de antes.</p>
          <div className="fila"><button className="go" disabled={cargando} onClick={cargar}>Sí, cambiar mis datos</button><button className="go b" disabled={cargando} onClick={() => setArchivo(undefined)}>No</button></div>
        </div>
      )}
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
  const añadir = (e: FormEvent) => {
    e.preventDefault();
    const f = compra.find((x) => x.name.toLowerCase() === nuevo.trim().toLowerCase());
    if (!f) return setFallo("Elige un ingrediente de la lista.");
    void poner("ingredient", f.id, true).then(() => setNuevo(""));
  };
  const lista = (kind: string, l: [string, string][]) => <div className="gustos">{l.map(([id, n]) => <span key={id} className="linea-gusto">{n}<button className="enlace dentro" onClick={() => poner(kind, id, false)} aria-label={`Quitar ${n}`}>Quitar</button></span>)}</div>;
  return (
    <div className="ajustes">
      <div>
        <h2>Ingredientes que no te gustan</h2>
        <p className="soft">No saldrá ninguna receta que los lleve. Las que ya estaban en el menú se cambian.</p>
        {lista("ingredient", d.ingredients)}
        <form className="fila" onSubmit={añadir}>
          <Buscar valor={nuevo} cambia={setNuevo} placeholder="Añadir uno" etiqueta="Ingrediente que no te gusta" opciones={compra.map((f) => f.name)} />
          <button className="go b">Añadir</button>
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
