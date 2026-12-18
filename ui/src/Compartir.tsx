import { type FormEvent, useEffect, useState } from "react";
import { AVATARES, Cara, cara, fotoAvatar } from "./Avatares";
import { Accion } from "./platos";
import { type Amigo, type Casa, type Compartido, type EstadoGrupo, frase, type Grupo, hace, invoke, type QueComparto, type User, usar } from "./api";

type Datos = { share: Compartido; icon: string; friends: Amigo[]; groups: EstadoGrupo[]; road: string | null; error: string; connected: boolean; /** Cuándo contestó el servidor por última vez, en milisegundos. */ synced: number };
const COSAS = [
  ["exercise", "Ejercicio de hoy", "Lo que camines y los ejercicios que hagas"],
  ["routines", "Mis sesiones", "Las que has creado, con series y repeticiones"],
  ["food", "Comida de hoy", "Los platos que marques en el menú"],
  ["stats", "Resumen por semanas", "Kilómetros y minutos de las últimas 12"],
  ["achievements", "Logros", "Los que vayas consiguiendo"],
  ["weight", "Peso", "El de cada día, de los últimos 90"],
  ["pressure", "Tensión", "Las tomas de los últimos 90 días"],
  ["waist", "Cintura", "Las medidas de los últimos 90 días"],
] as const;

export default function Compartir({ user }: { user: User }) {
  const { data: d, pedir } = usar<Datos>("get_share", { userId: user.id }, 5000);
  return d ? <Cambiar key={JSON.stringify(d.share)} d={d} user={user} pedir={pedir} /> : null;
}

/** Lo que empieza compartiendo un grupo nuevo: la ruta, los km y los logros; lo de salud, apagado. */
const NUEVO: QueComparto = { exercise: false, routines: false, food: false, stats: true, achievements: true, weight: false, pressure: false, waist: false };

function Cambiar({ d, user, pedir }: { d: Datos; user: User; pedir: () => void }) {
  const [nombre, setNombre] = useState(d.share.name || user.name);
  const [nuevo, setNuevo] = useState({ name: d.share.groups.length ? "" : "Familia", code: "" });
  const [error, setError] = useState("");
  const guarda = (n: Partial<Compartido>) => invoke("set_share", { userId: user.id, share: { ...d.share, name: nombre, ...n } }).then(() => (setError(""), pedir(), true), (e) => (setError(frase(String(e))), false));
  const grupos = d.share.groups;
  const cambia = (id: string, n: Partial<Grupo>) => guarda({ groups: grupos.map((g) => (g.id === id ? { ...g, ...n } : g)) });
  // La foto es la elegida (si no se dice nada, sí: así se guardaba antes).
  const fotoSi = !!d.share.photo && d.share.photoOn !== false;
  return (
    <>
      <p className="soft nota">Os veis en la misma ruta aunque cada uno use su programa. Cada grupo (familia, amigos…) tiene su código, y todos los del grupo ponen el mismo. Es como una contraseña: pásalo solo en privado.</p>
      <div className="ajustes">
        <div><div><h2>Tu avatar</h2><p className="soft">Eres tú en el mapa, y así te ven los demás en el suyo. Con tu foto, quien no pueda ver fotos ve el último emoji que elegiste.</p></div>
          <div className="avatares foto" role="radiogroup" aria-label="Tu avatar, tu foto">
            {d.share.photo && <button type="button" role="radio" className="con-foto" aria-checked={fotoSi} aria-label="Tu foto" title="Tu foto" onClick={() => guarda({ photoOn: true })}><img src={d.share.photo} alt="" /></button>}
            <label className="subir-foto" title={d.share.photo ? "Cambiar la foto" : "Usar una foto tuya"}>
              <svg viewBox="0 0 24 24" aria-hidden><rect x="3.5" y="5.5" width="17" height="13" rx="2.5" /><circle cx="9" cy="10.5" r="1.6" /><path d="M5 17l4.5-4.5 3 3 2.5-2.5 4 4" /><path d="M18.5 2.5v5M16 5h5" /></svg>
              <input type="file" accept="image/*" aria-label={d.share.photo ? "Cambiar la foto" : "Usar una foto tuya"} onChange={(e) => {
                const f = e.target.files?.[0];
                e.target.value = "";
                if (f) void fotoAvatar(f).then((photo) => guarda({ photo, photoOn: true }), (x) => setError(String(x)));
              }} />
            </label>
            {d.share.photo && <Accion ico="papelera" className="quitar-foto" titulo="Quitar la foto" onClick={() => void guarda({ photo: "", photoOn: false })} />}
          </div></div>
        <div className="emojis-avatar">
          <div className="avatares" role="radiogroup" aria-label="Tu avatar, un emoji">
            {AVATARES.map(([i, n, id]) => <button key={id} type="button" role="radio" className="dibujo" aria-checked={i === d.icon && !fotoSi} aria-label={n} title={n} onClick={() => guarda({ icon: i, photoOn: false })}><img src={`/avatares/${id}.svg`} alt="" /></button>)}
          </div></div>
        <form onSubmit={(e: FormEvent) => (e.preventDefault(), void guarda({}))}>
          <div className="campos"><label>Cómo te verán<input required maxLength={40} value={nombre} onChange={(e) => setNombre(e.target.value)} /></label></div>
          <span className="fila"><button className="go">Guardar</button></span>
        </form>
        <MiCasa casa={d.share.home} guarda={(home) => guarda({ home })} />
      </div>
      {grupos.length > 0 && <Sincroniza d={d} pedir={pedir} />}
      {grupos.map((g) => <UnGrupo key={g.id} g={g} estado={d.groups.find((x) => x.id === g.id)} camino={d.road === g.id} cambia={(n) => cambia(g.id, n)} quita={() => guarda({ groups: grupos.filter((x) => x.id !== g.id) })} />)}
      <form className="ajustes nuevo-grupo" onSubmit={(e: FormEvent) => {
        e.preventDefault();
        void guarda({ groups: [...grupos, { ...NUEVO, id: "", name: nuevo.name, code: nuevo.code, hidden: false, hide: [] }] }).then((ok) => ok && setNuevo({ name: "", code: "" }));
      }}>
        <div><div><h2>{grupos.length ? "Añadir otro grupo" : "Entrar en un grupo"}</h2><p className="soft">{grupos.length ? "Amigos, el trabajo… Empieza compartiendo solo la ruta, los km y los logros; lo demás lo enciendes tú." : "Pon el código que te han pasado. Empieza compartiendo solo la ruta, los km y los logros; lo demás lo enciendes tú."}</p></div></div>
        <div className="campos">
          <label>Nombre del grupo<input required maxLength={30} value={nuevo.name} placeholder="Amigos" onChange={(e) => setNuevo({ ...nuevo, name: e.target.value })} /></label>
          <label>Código<input className="ancho" required autoComplete="off" spellCheck={false} value={nuevo.code} onChange={(e) => setNuevo({ ...nuevo, code: e.target.value.trim() })} /></label>
        </div>
        <span className="fila"><button className="go">Entrar</button></span>
      </form>
      {error && <p className="error" role="alert">{error}</p>}
    </>
  );
}

/** Cuándo se habló por última vez con el servidor, y volver a pedirlo ya. */
function Sincroniza({ d, pedir }: { d: Datos; pedir: () => void }) {
  // Lo último que había al pulsar: ha terminado cuando contestan todos los grupos.
  const [desde, setDesde] = useState<number>();
  const espera = desde !== undefined && d.synced <= desde;
  useEffect(() => {
    if (!espera) return;
    const cada = setInterval(pedir, 500);
    const basta = setTimeout(() => setDesde(undefined), 12000);
    return () => (clearInterval(cada), clearTimeout(basta));
  }, [espera]);
  return (
    <div className="ajustes">
      <div className="alto"><div><h2>Sincronizar</h2>
        <p className="soft" role="status">{espera ? "Enviando lo tuyo y trayendo lo suyo…" : `Va solo: lo tuyo sale en cuanto cambia y lo de los demás llega al momento. ${d.synced ? `Última vez: ${hace(new Date(d.synced).toISOString()).toLowerCase()}` : "Aún no ha conectado."}`}</p></div>
        <span className="fila">{espera && <span className="girando" />}<Accion ico="refrescar" titulo="Sincronizar ahora" donde="arriba-dcha" disabled={espera} onClick={() => void invoke("share_refresh").then(() => (setDesde(d.synced), pedir()))} /></span></div>
    </div>
  );
}

/** Un grupo: cómo va, su gente (cada uno se puede ocultar), lo que le comparto, y cambiarlo, ocultarlo o salir. */
function UnGrupo({ g, estado, camino, cambia, quita }: { g: Grupo; estado?: EstadoGrupo; camino: boolean; cambia: (n: Partial<Grupo>) => Promise<boolean>; quita: () => void }) {
  const [edita, setEdita] = useState<{ name: string; code: string }>();
  const [salir, setSalir] = useState(false);
  const [que, setQue] = useState(false);
  const gente = estado?.people ?? [];
  const cuantas = COSAS.filter(([k]) => g[k]).length;
  return (
    <div className={`ajustes grupo-juntos ${g.hidden ? "oculto" : ""}`}>
      <div className="alto"><div><h2>{g.name}{camino && <span className="soft"> · camino de Londres a Lanjarón</span>}</h2>
        <p className={estado?.error ? "error" : "soft"} role="status">{estado?.error ? frase(estado.error) : !estado ? "Conectando…" : gente.length ? `Con ${gente.map((p) => p.name).join(", ")}.` : "Conectado. Todavía no hay nadie más."}</p></div>
        <span className="fila">
          <button className="go b" role="switch" aria-checked={!g.hidden} onClick={() => void cambia({ hidden: !g.hidden })} title={g.hidden ? "No sale en Juntos ni en el mapa, pero ellos te siguen viendo" : "Sale en Juntos y en el mapa"}>{g.hidden ? "Grupo oculto" : "Se ve"}</button>
          <Accion ico="lapiz" titulo="Cambiar el nombre o el código" onClick={() => setEdita(edita ? undefined : { name: g.name, code: g.code })} />
          <Accion ico="papelera" titulo="Salir del grupo" texto="Te borra de su lista" onClick={() => setSalir(!salir)} />
        </span></div>
      {salir && <div className="alto"><p>¿Salir de «{g.name}»? Dejarás de verlos y ellos a ti.</p><span className="fila"><button className="go salir-grupo" onClick={quita}>Salir</button><button className="go b" onClick={() => setSalir(false)}>No</button></span></div>}
      {edita && (
        <form onSubmit={(e: FormEvent) => (e.preventDefault(), void cambia(edita).then((ok) => ok && setEdita(undefined)))}>
          <div className="campos">
            <label>Nombre del grupo<input required maxLength={30} value={edita.name} onChange={(e) => setEdita({ ...edita, name: e.target.value })} /></label>
            <label>Código<input className="ancho" required autoComplete="off" spellCheck={false} value={edita.code} onChange={(e) => setEdita({ ...edita, code: e.target.value.trim() })} /></label>
          </div>
          <span className="fila"><button className="go">Guardar</button><button type="button" className="go b" onClick={() => setEdita(undefined)}>Cancelar</button></span>
        </form>
      )}
      {!g.hidden && gente.map((p) => (
        <div key={p.id} className="alto persona-grupo"><div className="con-cara"><Cara icono={cara(p)} /><h2>{p.name}</h2></div>
          <button className="go b" role="switch" aria-checked={p.shown} aria-label={`Ver a ${p.name}`} onClick={() => void cambia({ hide: p.shown ? [...g.hide, p.id] : g.hide.filter((h) => h.toLowerCase() !== p.id.toLowerCase()) })}>{p.shown ? "Se ve" : "Oculto"}</button></div>
      ))}
      <div className="alto"><div><h2>Qué compartes con {g.name}</h2><p className="soft">Siempre: tu nombre y tu avatar, la ruta y sus km, los pasos aproximados y cuántos logros tienes. Además, {cuantas} de {COSAS.length} cosas.</p></div>
        <button className="go b" aria-expanded={que} onClick={() => setQue(!que)}>{que ? "Cerrar" : "Elegir"}</button></div>
      {que && COSAS.map(([k, t, p]) => (
        <div key={k} className="alto"><div><h2>{t}</h2><p className="soft">{p}</p></div>
          <button className="go b" role="switch" aria-checked={g[k]} aria-label={`${t}, con ${g.name}`} onClick={() => void cambia({ [k]: !g[k] })}>{g[k] ? "Se comparte" : "No se comparte"}</button></div>
      ))}
    </div>
  );
}

/** Dónde vivo: el pueblo o la ciudad, elegido de lo que sale al buscar. De aquí salen mis caminos con cada uno. */
function MiCasa({ casa, guarda }: { casa: Casa; guarda: (c: Casa) => Promise<boolean> }) {
  const [q, setQ] = useState("");
  const [sitios, setSitios] = useState<{ name: string; detail: string; at: [number, number] }[]>();
  const [aviso, setAviso] = useState("");
  const busca = (e: FormEvent) => {
    e.preventDefault();
    void invoke<typeof sitios>("route_find", { q }).then((l) => (setSitios(l ?? []), setAviso(l?.length ? (l.length > 1 ? "Hay varios: elige el tuyo." : "") : `No encuentro «${q.trim()}». Prueba con el pueblo más cercano.`)), (x) => setAviso(frase(String(x))));
  };
  return (
    <>
      <div className="alto"><div><h2>Dónde vives</h2><p className="soft">{casa?.name ? `${casa.name}. ` : ""}El pueblo o la ciudad, nunca la calle: de ahí sale tu camino con cada uno, y lo ven los de tus grupos.</p></div></div>
      <form className="fila buscar-casa" onSubmit={busca}>
        <input value={q} placeholder={casa?.name ? "Otro sitio" : "Tu pueblo o tu ciudad"} aria-label="Dónde vives" onChange={(e) => setQ(e.target.value)} />
        <button className="go b" disabled={!q.trim()}>Buscar</button>
      </form>
      {aviso && <p className="soft">{aviso}</p>}
      {sitios && sitios.length > 0 && <div className="sitios-casa">{sitios.map((s, i) => <button key={i} className="go b" onClick={() => void guarda({ name: s.name, lat: s.at[0], lon: s.at[1] }).then((ok) => ok && (setSitios(undefined), setQ(""), setAviso("")))}><b>{s.name}</b> <small>{s.detail}</small></button>)}</div>}
    </>
  );
}
