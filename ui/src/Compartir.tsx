import { type FormEvent, useState } from "react";
import { AVATARES, fotoAvatar } from "./Avatares";
import { Accion } from "./platos";
import { type Amigo, type Compartido, frase, invoke, type User, usar } from "./api";

type Datos = { share: Compartido; icon: string; friends: Amigo[]; error: string; connected: boolean };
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

function Cambiar({ d, user, pedir }: { d: Datos; user: User; pedir: () => void }) {
  const [v, set] = useState({ code: d.share.code, name: d.share.name || user.name });
  const [error, setError] = useState("");
  const guarda = (n: Partial<Compartido>) => invoke("set_share", { userId: user.id, share: { ...d.share, ...v, ...n } }).then(() => (setError(""), pedir()), (e) => setError(frase(String(e))));
  const on = d.share.enabled;
  // La foto es la elegida (si no se dice nada, sí: así se guardaba antes).
  const fotoSi = !!d.share.photo && d.share.photoOn !== false;
  return (
    <>
      <p className="soft nota">Os veis en la misma ruta aunque cada uno use su programa. Todos los de la familia ponen el mismo código. Es como una contraseña: pásalo solo en privado.</p>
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
        <form onSubmit={(e: FormEvent) => (e.preventDefault(), guarda({ enabled: true }))}>
          <div className="campos">
            <label>Código de familia<input className="ancho" required autoComplete="off" spellCheck={false} value={v.code} onChange={(e) => set({ ...v, code: e.target.value.trim() })} /></label>
            <label>Cómo te verán<input required maxLength={40} value={v.name} onChange={(e) => set({ ...v, name: e.target.value })} /></label>
          </div>
          <span className="fila"><button className="go">{on ? "Guardar" : "Conectar"}</button>{on && <button type="button" className="go b" onClick={() => guarda({ enabled: false })}>Desconectar</button>}</span>
        </form>
        {on && <p className={d.error ? "error baja" : "soft baja"} role="status">{d.error ? frase(d.error) : d.connected ? `Conectado.${d.friends.length ? ` Con ${d.friends.map((f) => f.name).join(", ")}.` : " Todavía no hay nadie más."}` : "Conectando…"}</p>}
        {on && (
          <div className="alto"><div><h2>Siempre se ve</h2><p className="soft">Tu nombre y tu avatar, la ruta y sus kilómetros, los pasos aproximados y cuántos logros tienes</p></div></div>
        )}
        {on && COSAS.map(([k, t, p]) => (
          <div key={k} className="alto"><div><h2>{t}</h2><p className="soft">{p}</p></div>
            <button className="go b" role="switch" aria-checked={d.share[k]} aria-label={t} onClick={() => guarda({ [k]: !d.share[k] })}>{d.share[k] ? "Se comparte" : "No se comparte"}</button></div>
        ))}
      </div>
      {error && <p className="error" role="alert">{error}</p>}
    </>
  );
}
