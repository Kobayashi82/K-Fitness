import { type FormEvent, useEffect, useState } from "react";
import { type Amigo, fechaHora, frase, invoke, num, puntosDe, rato, type Ruta as R, type User, usar } from "./api";
import { Avatar, lugar, OtraRuta } from "./Avatares";
import Borrar from "./Borrar";
import Cinta from "./Cinta";
import { Apuntar } from "./Actividades";
import Figura from "./Figura";
import { COLORES, verGente } from "./Gente";
import Juntos, { type Mio } from "./Juntos";
import Mapa, { desnivel, metros } from "./Mapa";
import type { Vista } from "./Menu";
import Perfil from "./Perfil";

type Datos = { current: R; places: [string, number][]; heights: [number, number][]; routes: { id: string; name: string; group: string; len: number; km: number }[]; friends: Amigo[]; mine: Mio | null; met: [string, number] | null; icon: string; error: string; connected: boolean; played: boolean; maps?: string[] };

export default function Ruta({ user, ver }: { user: User; ver: (v: Vista) => void }) {
  const { data: d, pedir } = usar<Datos>("get_route", { userId: user.id }, 4000);
  const [ahora, setAhora] = useState(0);
  const [elige, setElige] = useState(false);
  // A quién se acerca el mapa: a nadie (toda la ruta), a todos los que andan por ella, a uno o, con «mano», adonde se lleve.
  const [cerca, setCerca] = useState("");
  // El kilómetro que se señala, en el mapa o en el perfil: sale en los dos.
  const [mira, setMira] = useState<number>();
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

      <Mapa key={`m${r.id}`} r={r} places={d.places} heights={d.heights} gente={gente} cerca={cerca} setCerca={setCerca} vistas={d.maps ?? []} mira={mira} setMira={setMira}>
        {/^Camino/.test(r.name) ? "Trazado, IGN y FEAACS" : "Trazado © OpenStreetMap"}. Alturas, IGN. Lugares, GeoNames
      </Mapa>
      <div className="zonas">
        <div className="vistas">
          <button aria-pressed={cerca !== "mano" && !gente.some((x) => x.id === cerca) && cerca !== "todos"} onClick={() => setCerca("")}>Toda la ruta</button>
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

      <Perfil key={`p${r.id}`} ruta={r.id} h={d.heights} len={len} puntos={puntos} gente={gente} cerca={cerca} mira={mira} setMira={setMira} />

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
