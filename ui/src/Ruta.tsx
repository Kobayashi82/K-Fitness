import { type CSSProperties, type FormEvent, type PointerEvent as PE, useEffect, useState } from "react";
import { type Amigo, fechaHora, frase, invoke, num, puntosDe, rato, type Ruta as R, type User, usar } from "./api";
import { Avatar, lugar, OtraRuta } from "./Avatares";
import Borrar from "./Borrar";
import Cinta from "./Cinta";
import { Apuntar } from "./Actividades";
import Figura from "./Figura";
import { COLORES, verGente } from "./Gente";
import Juntos, { type Mio } from "./Juntos";
import Mapa, { alturaEn, desnivel, metros } from "./Mapa";
import type { Vista } from "./Menu";

/** Que un texto centrado en un punto no se salga por los lados. */
const borde = (f: number) => (f < 0.08 ? "0%" : f > 0.92 ? "-100%" : "-50%");
type Datos = { current: R; places: [string, number][]; heights: [number, number][]; routes: { id: string; name: string; group: string; len: number; km: number }[]; friends: Amigo[]; mine: Mio | null; met: [string, number] | null; icon: string; error: string; connected: boolean; played: boolean };

export default function Ruta({ user, ver }: { user: User; ver: (v: Vista) => void }) {
  const { data: d, pedir } = usar<Datos>("get_route", { userId: user.id }, 4000);
  const [ahora, setAhora] = useState(0);
  const [elige, setElige] = useState(false);
  // A quién se acerca el mapa: a nadie (toda la ruta), a todos los que andan por ella o a uno.
  const [cerca, setCerca] = useState("");
  if (!d) return null;
  const r = d.current;
  const len = r.stops.at(-1)![1];
  // Con lo que se esté andando ahora mismo en la cinta.
  const km = Math.min(len, (d.routes.find((x) => x.id === r.id)?.km ?? 0) + ahora / 1000);
  const puntos = puntosDe(r, d.places);
  const i = puntos.findIndex((x) => x.k > km);
  // En mi ruta, aunque ahora anden por otra, si alguna vez han pasado por aquí.
  const aqui = d.friends.map((f, i) => ({ f, color: COLORES[i % COLORES.length], km: f.route === r.id ? f.km : f.routes[r.id] })).filter((x) => x.km !== undefined) as { f: Amigo; color: string; km: number }[];
  const gente = [{ id: "yo", nombre: "Tú", icono: d.icon, km, color: "var(--cardio)", pasos: 0 }, ...aqui.map((x) => ({ id: x.f.id, nombre: x.f.name, icono: x.f.icon, km: Math.min(len, x.km), color: x.color, pasos: x.f.todaySteps }))];
  const fuera = d.friends.map((f, i) => ({ f, color: COLORES[i % COLORES.length] })).filter((x) => x.f.route !== r.id);
  const juntos = km + aqui.reduce((t, x) => t + x.km, 0);
  const sig = puntos.find((x) => x.k > km);
  const subida = sig && desnivel(d.heights, km, sig.k);
  return (
    <>
      <Cinta user={user} cambia={pedir} anda={setAhora} />
      <div className="cab">
        <div><h1>{r.name}</h1>
          <p className="soft baja">{km >= len ? "Ruta terminada. Elige otra cuando quieras." : i > 0 ? `Hacia ${puntos[i].n}: ${num(km - puntos[i - 1].k, 2)} de ${num(puntos[i].k - puntos[i - 1].k, 2)} km${subida && subida.sube > 20 ? `, con ${metros(subida.sube)} de subida` : ""}. Ruta completa: ${num(km)} de ${num(len)} km.` : ""}{aqui.length > 0 && ` Entre todos, ${num(juntos)} km.`}</p></div>
        <button className="go b" onClick={() => setElige(!elige)}>{elige ? "Cerrar" : "Cambiar de ruta"}</button>
      </div>

      {elige && (
        <div className="rutas">
          {[...new Set(d.routes.map((x) => x.group))].map((g) => (
            <section key={g}><h2>{g}</h2>
              {d.routes.filter((x) => x.group === g).map((x) => (
                <button key={x.id} className="linea" aria-pressed={x.id === r.id} onClick={() => invoke("set_route", { userId: user.id, id: x.id }).then(() => (setElige(false), pedir()))}>
                  <span>{x.name}</span><span className="soft">{x.km > 0 ? `${num(x.km)} de ` : ""}{num(x.len)} km</span></button>
              ))}</section>
          ))}
          <p className="soft nota">Cada ruta guarda lo andado. Lo que camines cuenta en la que esté elegida.</p>
        </div>
      )}

      <Mapa key={`m${r.id}`} r={r} places={d.places} heights={d.heights} gente={gente} cerca={cerca}>
        <p className="soft fuente">{/^Camino/.test(r.name) ? "Trazado, IGN y FEAACS" : "Trazado © OpenStreetMap"}. Alturas, IGN. Lugares, GeoNames</p>
      </Mapa>
      <div className="zonas">
        <div className="vistas">
          <button aria-pressed={!gente.some((x) => x.id === cerca) && cerca !== "todos"} onClick={() => setCerca("")}>Toda la ruta</button>
          {aqui.length > 0 && <button aria-pressed={cerca === "todos"} onClick={() => setCerca("todos")}>{aqui.length === 1 ? "Los dos" : "Todos"}</button>}
        </div>
        {gente.map((x) => {
          const dif = x.km - km;
          return (
            <button key={x.id} className="ficha-mapa" aria-pressed={cerca === x.id} onClick={() => setCerca(cerca === x.id ? "" : x.id)}>
              <Avatar icono={x.icono} color={x.color} />
              <span><b>{x.nombre}</b> km {num(x.km)}<small>{lugar(r.stops, x.km)}</small>
                {x.id !== "yo" && <small>{Math.abs(dif) < 0.05 ? "a tu lado" : `${num(Math.abs(dif))} km por ${dif > 0 ? "delante de" : "detrás de"} ti`}</small>}</span>
            </button>
          );
        })}
        {d.friends.map((f) => <button key={f.id} className="ver-todo" onClick={() => verGente(f.id, ver)}>Ver todo lo de {f.name}</button>)}
      </div>

      <Perfil h={d.heights} len={len} km={km} puntos={puntos} icono={d.icon} otros={gente.slice(1)} />

      {fuera.map((x) => <OtraRuta key={x.f.id} a={x.f} color={x.color} />)}

      {aqui.length > 0 && <div className="pistas">
        {gente.map((x) => (
          <div key={x.id} className="carril">
            <div className="andador" style={{ left: `${Math.min(100, (x.km / len) * 100)}%` }}><Figura id="andar" /></div>
            <i style={{ width: `${Math.min(100, (x.km / len) * 100)}%`, background: x.color }} />
            <p><b>{x.icono} {x.nombre}</b> {num(x.km)} km{x.pasos > 0 && <span className="soft">, {x.pasos.toLocaleString("es")} pasos hoy</span>}</p>
          </div>
        ))}
      </div>}

      {d.mine && d.friends.length > 0 && <Juntos yo={d.mine} juntados={d.met} icono={d.icon} gente={d.friends} colores={COLORES} />}

      <Andado key={r.id} user={user} ruta={r.id} km={km} jugado={d!.played} cambia={pedir} />

      <section className="bloque andado"><h2>Apuntar un paseo de fuera</h2><p className="soft">Lo que andes o corras fuera de casa también avanza aquí. La bici, en Mi plan.</p><Apuntar user={user} kind="walk" hecho={pedir} /></section>
    </>
  );
}

type Paseo = { id: number; kind: string; ts: number; seconds: number; meters: number | null; route: string | null; played: number };

/** Los paseos que suman en esta ruta, para corregirlos o quitarlos. */
function Andado({ user, ruta, km, jugado, cambia }: { user: User; ruta: string; km: number; jugado: boolean; cambia: () => void }) {
  const { data, pedir } = usar<Paseo[]>("get_history", { userId: user.id });
  const [todos, setTodos] = useState(false);
  const [edita, setEdita] = useState<{ id: number; km: string; min: string }>();
  const [msg, setMsg] = useState("");
  // Al guardarse o apuntarse otro, sale aquí.
  useEffect(() => void pedir(), [km]);
  // Lo andado jugando suma aquí solo si se ha marcado en Ajustes.
  const suma = (p: Paseo) => (p.meters ?? 0) - (jugado ? 0 : p.played);
  const l = data?.filter((p) => p.route === ruta && suma(p) > 0);
  if (!l?.length) return null;
  const n = (s: string) => +s.replace(",", ".");
  const listo = () => (setEdita(undefined), setMsg(""), pedir(), cambia());
  const guarda = (e: FormEvent) => {
    e.preventDefault();
    invoke("fix_walk", { userId: user.id, id: edita!.id, seconds: Math.round(n(edita!.min) * 60), km: n(edita!.km) }).then(listo, (x) => setMsg(frase(String(x))));
  };
  return (
    <section className="bloque andado">
      <h2>Lo andado en esta ruta</h2>
      {l.slice(0, todos ? undefined : 5).map((p) => edita?.id === p.id ? (
        <form key={p.id} className="linea editando" onSubmit={guarda}>
          <label>Kilómetros<input required autoFocus inputMode="decimal" value={edita.km} onChange={(e) => setEdita({ ...edita, km: e.target.value })} /></label>
          <label>Minutos<input required inputMode="decimal" value={edita.min} onChange={(e) => setEdita({ ...edita, min: e.target.value })} /></label>
          <button className="go">Guardar</button><button type="button" className="enlace dentro" onClick={() => (setEdita(undefined), setMsg(""))}>Cancelar</button>
          {msg && <p className="error" role="alert">{msg}</p>}
        </form>
      ) : (
        <p key={p.id} className="linea">
          <span>{fechaHora(p.ts)}</span><b className="num">{num(suma(p) / 1000, 2)} km</b><span className="soft">{rato(p.seconds)}</span>
          <button className="enlace dentro" aria-label={`Editar el paseo del ${fechaHora(p.ts)}`} onClick={() => setEdita({ id: p.id, km: num(p.meters! / 1000, 2), min: num(p.seconds / 60) })}>Editar</button>
          <Borrar que={`el paseo del ${fechaHora(p.ts)}`} si={() => invoke("delete_activity", { userId: user.id, id: p.id }).then(listo)} />
        </p>
      ))}
      {!todos && l.length > 5 && <button className="enlace" onClick={() => setTodos(true)}>Ver los {l.length - 5} anteriores</button>}
    </section>
  );
}

type Otro = { id: string; nombre: string; icono: string; km: number; color: string };

/** El perfil de la ruta: la altura en cada kilómetro, lo andado pintado y las paradas. Al pasar por encima, la altura. */
function Perfil({ h, len, km, puntos, icono, otros }: { icono: string; h: [number, number][]; len: number; km: number; puntos: { n: string; k: number; parada: boolean }[]; otros: Otro[] }) {
  const [x, setX] = useState<number>();
  if (h.length < 2) return null;
  const W = 1000, H = 190, arriba = 34, abajo = 22;
  const alts = h.map((p) => p[1]);
  const [lo, hi] = [Math.min(...alts), Math.max(...alts)];
  const px = (k: number) => (k / len) * W;
  const py = (m: number) => arriba + (1 - (m - lo) / (hi - lo || 1)) * (H - arriba - abajo);
  const area = (hasta: number) => {
    const l = h.filter((p) => p[0] <= hasta);
    const fin = alturaEn(h, hasta) ?? lo;
    return `M0 ${H - abajo}` + [...l, [hasta, fin]].map(([k, m]) => `L${px(k).toFixed(1)} ${py(m).toFixed(1)}`).join("") + `L${px(hasta).toFixed(1)} ${H - abajo}Z`;
  };
  const yoAlt = alturaEn(h, km) ?? lo;
  const kx = x === undefined ? undefined : (x / W) * len;
  const paradas = puntos.filter((p) => p.parada);
  const mueve = (e: PE<SVGSVGElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    setX(Math.max(0, Math.min(W, ((e.clientX - r.left) / r.width) * W)));
  };
  const t = desnivel(h, 0, len);
  return (
    <section className="bloque perfil-ruta">
      <div className="cab"><h2>El terreno</h2><p className="soft">De {metros(lo)} a {metros(hi)} · en total, {metros(t.sube)} de subida y {metros(t.baja)} de bajada</p></div>
      <div className="perfil-caja">
        <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" onPointerMove={mueve} onPointerDown={mueve} onPointerLeave={(e) => e.pointerType === "mouse" && setX(undefined)} role="img" aria-label={`Perfil de la ruta: de ${metros(lo)} a ${metros(hi)}`}>
          <path d={area(len)} fill="var(--alza)" />
          <path d={area(Math.min(km, len))} fill="var(--cardio)" opacity=".85" />
          {paradas.map((p) => <line key={p.n} x1={px(p.k)} x2={px(p.k)} y1={arriba - 6} y2={H - abajo} stroke="var(--paint)" strokeOpacity=".35" strokeDasharray="3 5" vectorEffect="non-scaling-stroke" />)}
          <line x1={px(km)} x2={px(km)} y1={py(yoAlt)} y2={H - abajo} stroke="var(--paint)" strokeWidth="2" vectorEffect="non-scaling-stroke" />
          {x !== undefined && <line x1={x} x2={x} y1={arriba - 10} y2={H - abajo} stroke="var(--paint)" strokeWidth="1.5" vectorEffect="non-scaling-stroke" />}
        </svg>
        {/* Fuera del SVG, para que el texto no se estire con el dibujo. */}
        {[...otros, { id: "yo", nombre: "Tú", icono, km, color: "var(--cardio)" }].map((o) => <span key={o.id} className="perfil-cara" title={`${o.nombre}, km ${num(o.km)}`} style={{ left: `${(px(o.km) / W) * 100}%`, top: `${(py(alturaEn(h, o.km) ?? lo) / H) * 100}%` }}><Avatar icono={o.icono} color={o.color} /></span>)}
        {paradas.map((p, n) => <span key={p.n} className={`perfil-parada ${n % 2 ? "abajo" : ""}`} style={{ left: `${(px(p.k) / W) * 100}%`, "--tx": borde(px(p.k) / W) } as CSSProperties}>{p.n}</span>)}
        {kx !== undefined && (
          <span className="perfil-dato" style={{ left: `${(x! / W) * 100}%`, "--tx": borde(x! / W) } as CSSProperties}>km {num(kx)} · {metros(alturaEn(h, kx) ?? 0)}{(() => { const c = puntos.reduce((a, b) => (Math.abs(b.k - kx) < Math.abs(a.k - kx) ? b : a)); return Math.abs(c.k - kx) < len / 60 ? ` · ${c.n}` : ""; })()}</span>
        )}
      </div>
      <p className="soft">{km >= len ? "Ruta terminada." : `Estás a ${metros(yoAlt)}.`} Pasa el dedo o el ratón por el perfil para ver la altura de cada sitio.</p>
    </section>
  );
}
