import { type FormEvent, useEffect, useState } from "react";
import { type Amigo, type Caminos, type EstadoGrupo, fechaHora, frase, invoke, num, type Oferta, puntosDe, rato, type Ruta as R, type User, usar } from "./api";
import { Avatar, lugar, cara } from "./Avatares";
import { useAtras } from "./atras";
import Borrar from "./Borrar";
import Cinta from "./Cinta";
import { Apuntar } from "./Actividades";
import Figura from "./Figura";
import { COLORES, verGente } from "./Gente";
import Juntos, { type Mio } from "./Juntos";
import Mapa, { desnivel, metros, type Propia } from "./Mapa";
import Mapa3D from "./Mapa3D";
import type { Pasado } from "./mapa3d/cuentas";
import type { Vista } from "./Menu";
import NuevaRuta, { type Hecha } from "./NuevaRuta";
import Ofertas from "./Ofertas";
import Perfil, { type Enlace } from "./Perfil";
import { Accion } from "./platos";
import { useVerMas } from "./VerMas";

type Datos = { current: R; places: [string, number][]; heights: [number, number][]; routes: { id: string; name: string; group: string; len: number; km: number }[]; friends: Amigo[]; groups?: EstadoGrupo[]; roads?: Caminos; mine: Mio | null; met: [string, number] | null; icon: string; photo: string | null; error: string; connected: boolean; played: boolean; maps?: string[]; /** De lo que hace falta para verla en 3D, lo que hay y el total. */ ground?: [number, number] | null; fine?: boolean; world?: boolean; made?: Mia[]; offers?: Oferta[]; past?: Pasado };
/** Una ruta hecha en el programa, y por dónde va lo que falta por preparar. */
type Mia = Propia & { name: string; by: string; share: boolean; maps: boolean; ready: boolean; spain: boolean | null; job: { step: string; done: number; total: number; error: string } | null };

export default function Ruta({ user, ver }: { user: User; ver: (v: Vista, items?: undefined, apartado?: string) => void }) {
  const { data: d, pedir } = usar<Datos>("get_route", { userId: user.id }, 4000);
  const [ahora, setAhora] = useState(0);
  const [elige, setElige] = useState(false);
  const [apunta, setApunta] = useState(false);
  // Crear una ruta, o la mía que se está cambiando.
  const [edita, setEdita] = useState<Hecha | "nueva">();
  const [creada, setCreada] = useState("");
  // El grupo que se ve en el mapa, el mismo que en Juntos.
  const [grupo, setGrupo] = useState(localStorage.getItem("grupo") ?? "");
  useAtras(!!edita, () => setEdita(undefined));
  // A quién se acerca el mapa: a nadie (toda la ruta), a todos los que andan por ella, a uno o, con «mano», adonde se lleve.
  const [cerca, setCerca] = useState("");
  // El kilómetro que se señala, en el mapa o en el perfil: sale en los dos.
  const [mira, setMira] = useState<number>();
  // El mapa y el terreno enseñan el mismo tramo: lo que se mueve a mano en uno lo sigue el otro (su decisión, 2026-12-18).
  const [enlace, setEnlace] = useState<Enlace>();
  const enlaza = (k: [number, number], de: Enlace["de"]) => setEnlace((e) => ({ k, de, n: (e?.n ?? 0) + 1 }));
  // Mientras se vuelve a ver lo andado en el mapa, por dónde va cada uno: también en el terreno.
  const [paso, setPaso] = useState<Record<string, number>>();
  const [en3d, setEn3d] = useState(() => !!localStorage.getItem("mapa-3d"));
  /** Al pasar de un mapa al otro, el nuevo se pone en el tramo que se estaba viendo. */
  const cambia3d = (si: boolean) => {
    if (si) localStorage.setItem("mapa-3d", "1");
    else localStorage.removeItem("mapa-3d");
    setMira(undefined);
    if (cerca === "mano" && enlace) enlaza(enlace.k, "perfil");
    setPaso(undefined);
    setEn3d(si);
  };
  if (!d) return null;
  const r = d.current;
  const len = r.stops.at(-1)![1];
  if (edita) return <NuevaRuta ruta={edita === "nueva" ? undefined : edita} familia={d.friends.length > 0 || d.connected} cerrar={() => setEdita(undefined)} hecha={(id) => (setEdita(undefined), setCreada(id), setElige(true), pedir())} />;
  const mias = new Map(d.made?.map((m) => [m.id, m]));
  const propia = mias.get(r.id);
  // Con lo que se esté andando ahora mismo en la cinta.
  const km = Math.min(len, (d.routes.find((x) => x.id === r.id)?.km ?? 0) + ahora / 1000);
  const puntos = puntosDe(r, d.places);
  const i = puntos.findIndex((x) => x.k > km);
  // En mi ruta, aunque ahora anden por otra, si alguna vez han pasado por aquí.
  const grupos = (d.groups ?? []).filter((g) => d.friends.some((f) => f.groups.includes(g.id)));
  const g = grupos.find((x) => x.id === grupo);
  // Cada uno con su color de siempre, aunque se vea solo un grupo.
  const colorDe = (f: Amigo) => COLORES[d.friends.indexOf(f) % COLORES.length];
  const amigos = g ? d.friends.filter((f) => f.groups.includes(g.id)) : d.friends;
  const aqui = amigos.map((f) => ({ f, color: colorDe(f), km: f.route === r.id ? f.km : f.routes[r.id] })).filter((x) => x.km !== undefined) as { f: Amigo; color: string; km: number }[];
  const gente = [{ id: "yo", nombre: "Tú", icono: d.photo || d.icon, km, color: "var(--cardio)", pasos: 0 }, ...aqui.map((x) => ({ id: x.f.id, nombre: x.f.name, icono: cara(x.f), km: Math.min(len, x.km), color: x.color, pasos: x.f.todaySteps }))];
  const juntos = km + aqui.reduce((t, x) => t + x.km, 0);
  const hay3d = !!d.ground && d.ground[0] >= d.ground[1];
  const delMapa = { r, places: d.places, heights: d.heights, gente, cerca, setCerca, vistas: d.maps ?? [], fina: d.fine ?? true, fuera: !!d.world, propia, mira, setMira, enlace, enlaza };
  const sig = puntos.find((x) => x.k > km);
  const subida = sig && desnivel(d.heights, km, sig.k);
  const fila = (x: Datos["routes"][number]) => (
    <button key={x.id} className="linea" aria-pressed={x.id === r.id} onClick={() => invoke("set_route", { userId: user.id, id: x.id }).then(() => (setElige(false), pedir()))}>
      <span>{x.name}</span><span className="soft">{x.km > 0 ? `${num(x.km)} de ` : ""}{num(x.len)} km</span></button>
  );
  return (
    <>
      <Cinta user={user} cambia={pedir} anda={setAhora} />
      <div className="cab con-boton">
        <div><h1>{r.name}</h1>
          <p className="soft baja">{km >= len ? "Ruta terminada. Elige otra cuando quieras." : i > 0 ? `Hacia ${puntos[i].n}: ${num(km - puntos[i - 1].k, 2)} de ${num(puntos[i].k - puntos[i - 1].k, 2)} km${subida && subida.sube > 20 ? `, con ${metros(subida.sube)} de subida` : ""}. Ruta completa: ${num(km)} de ${num(len)} km.` : ""}{aqui.length > 0 && ` Entre todos, ${num(juntos)} km.`}</p></div>
        <Accion ico={elige ? "cerrar" : "ruta"} sinAyuda={elige} titulo={elige ? "Cerrar" : "Cambiar de ruta"} donde="izquierda" onClick={() => setElige(!elige)} />
      </div>

      <Ofertas l={d.offers ?? []} user={user} hecho={() => (setElige(true), pedir())} />
      {propia?.job && <p className="soft baja">{enMarcha(propia)}</p>}

      {elige && (
        <div className="rutas">
          <section className="propias">
            <div className="cab"><h2>Rutas propias</h2><Accion ico="mas" titulo="Nueva ruta" texto="Por sitios, pulsando en el mapa o con un GPX" donde="izquierda" onClick={() => setEdita("nueva")} /></div>
            {mias.size === 0 && <p className="soft">Crea la tuya escribiendo los sitios, pulsando en el mapa o con un archivo GPX. También salen aquí las que añadas de tu gente.</p>}
            <div className="lista-propias">{d.routes.filter((x) => mias.has(x.id)).map((x) => (
              <div key={x.id} className="fila-ruta">{fila(x)}
                <MiRuta m={mias.get(x.id)!} nombre={x.name} nueva={x.id === creada} familia={d.friends.length > 0} pedir={pedir} cambia={() => invoke<Hecha>("route_get", { id: x.id }).then(setEdita)} /></div>
            ))}</div>
          </section>
          {[...new Set(d.routes.filter((x) => !mias.has(x.id)).map((x) => x.group))].map((g) => (
            <section key={g}><h2>{g}</h2>{d.routes.filter((x) => x.group === g).map(fila)}</section>
          ))}
          <p className="soft nota">Cada ruta guarda lo andado. Lo que camines cuenta en la que esté elegida.</p>
        </div>
      )}

      {grupos.length > 1 && <div className="filtros grupos-juntos" role="group" aria-label="Grupo que se ve en el mapa">{[{ id: "", name: "Todos" }, ...grupos].map((x) => <button key={x.id} aria-pressed={(g?.id ?? "") === x.id} onClick={() => (localStorage.setItem("grupo", x.id), setGrupo(x.id))}>{x.name}</button>)}</div>}
      {en3d && hay3d ? <Mapa3D key={`3${r.id}${propia?.rev ?? ""}`} {...delMapa} plano={() => cambia3d(false)} pasado={d.past} paso={setPaso} /> : <Mapa key={`m${r.id}${propia?.rev ?? ""}`} {...delMapa} en3d={d.ground ? { falta: hay3d ? undefined : Math.floor((d.ground[0] / d.ground[1]) * 100), cambia: () => cambia3d(true) } : undefined} />}
      <Perfil key={`p${r.id}${d.heights.length}`} ruta={r.id} h={d.heights} len={len} puntos={puntos} gente={gente} cerca={cerca} setCerca={setCerca} mira={mira} setMira={setMira} enlace={enlace} enlaza={enlaza} paso={en3d ? paso : undefined} />

      {aqui.length > 0 && <EnRuta gente={gente} len={len} paradas={r.stops} cerca={cerca} setCerca={setCerca} ver={(id) => verGente(id, ver)} />}

      {d.mine && amigos.length > 0 && <Juntos yo={d.mine} icono={d.photo || d.icon} gente={amigos} colores={amigos.map(colorDe)} caminos={d.roads?.list ?? []} ajustes={() => ver("ajustes", undefined, "compartir")} ver={(id) => verGente(id, ver)} />}

      <Andado key={r.id} user={user} ruta={r.id} km={km} jugado={d!.played} cambia={pedir} />

      <section className="bloque andado">
        <div className="cab"><h2>Apuntar un paseo de fuera</h2><Accion ico={apunta ? "cerrar" : "mas"} sinAyuda={apunta} titulo={apunta ? "Cerrar" : "Apuntar un paseo"} donde="izquierda" onClick={() => setApunta(!apunta)} /></div>
        {apunta && <><p className="soft">Lo que andes o corras fuera de casa también avanza aquí.</p><Apuntar user={user} kind="walk" hecho={() => (setApunta(false), pedir())} /></>}
      </section>
    </>
  );
}

type EnLaRuta = { id: string; nombre: string; icono: string; km: number; color: string; pasos: number };

/** Quién va por dónde, en una fila cada uno: los de esta ruta (tocar la fila acerca el mapa) y los que van por otra. */
/** Solo esta ruta: quien va por otra sale en la suya (su decisión, 2026-12-18). */
function EnRuta({ gente, len, paradas, cerca, setCerca, ver }: { gente: EnLaRuta[]; len: number; paradas: [string, number][]; cerca: string; setCerca: (c: string) => void; ver: (id: string) => void }) {
  const yo = gente[0].km;
  const filas = [
    ...gente.map((x) => {
      const dif = x.km - yo;
      const donde = lugar(paradas, x.km);
      const frente = x.id === "yo" ? "" : Math.abs(dif) < 0.05 ? "a tu lado" : `${num(Math.abs(dif))} km por ${dif > 0 ? "delante" : "detrás"}`;
      return { ...x, de: len, aqui: true, texto: [donde, frente, x.pasos > 0 && `${x.pasos.toLocaleString("es")} pasos hoy`].filter(Boolean).join(" · ") };
    }),
  ];
  return (
    <section className="bloque en-ruta">
      <h2>Quién va por dónde</h2>
      {filas.map((x) => (
        <div key={x.id} className={`persona-ruta ${x.aqui ? "" : "otra"}`} aria-current={cerca === x.id || undefined}>
          <button className="quien-va" disabled={!x.aqui} aria-pressed={x.aqui ? cerca === x.id : undefined} title={x.aqui ? "Verle en el mapa" : undefined} onClick={() => setCerca(cerca === x.id ? "" : x.id)}>
            <Avatar icono={x.icono} color={x.color} />
            <span><b>{x.nombre}</b><small>{x.texto}</small></span>
          </button>
          <div className="carril-mini" role="img" aria-label={`${x.nombre}: km ${num(x.km)} de ${num(x.de)}`}>
            <i style={{ width: `${Math.min(100, (x.km / x.de) * 100)}%`, background: x.color }} />
            <span className="andador-mini" style={{ left: `${Math.min(100, (x.km / x.de) * 100)}%` }}><Figura id="andar" /></span>
          </div>
          <b className="num km-ruta">{num(x.km)} km</b>
          {x.id === "yo" ? <span /> : <Accion ico="ficha" className="de-fila" titulo={`Todo lo de ${x.nombre}`} donde="izquierda" onClick={() => ver(x.id)} />}
        </div>
      ))}
    </section>
  );
}

/** Qué se está preparando, o qué ha fallado. */
const enMarcha = ({ job: j }: Mia) => (!j ? "" : j.error ? `No se ha podido preparar del todo: ${j.error}. Lo vuelvo a probar dentro de un rato.` : `${j.step || "En cola"}${j.total ? `, ${Math.floor((j.done / j.total) * 100)} %` : ""}…`);

/** Lo que se puede hacer con una ruta propia. */
function MiRuta({ m, nombre, nueva, familia, cambia, pedir }: { m: Mia; nombre: string; nueva: boolean; familia: boolean; cambia: () => void; pedir: () => void }) {
  const [como, setComo] = useState<string>();
  const llama = (name: string) => void invoke("route_alias", { id: m.id, name }).then(() => (setComo(undefined), pedir()));
  const pon = (x: { share?: boolean; maps?: boolean }) => void invoke("route_set", { id: m.id, share: null, maps: null, ...x }).then(pedir);
  return (<>
    <span className="iconos-fila">
      <button className="icono-fila" aria-label={`Cambiar el nombre de ${nombre}, solo para ti`} title="Cambiarle el nombre, solo para ti" aria-expanded={como !== undefined} onClick={() => setComo(como === undefined ? nombre : undefined)}><svg viewBox="0 0 24 24" aria-hidden><path d="M4.500 19.500l1-4.300L16 4.700a1.900 1.900 0 0 1 2.700 0l.6.600a1.900 1.900 0 0 1 0 2.700L8.800 18.500zM14 6.700l3.300 3.300" /></svg></button>
      <Borrar icono que={`la ruta ${nombre}`} si={() => void invoke("route_delete", { id: m.id }).then(pedir)} />
    </span>
    <div className={`mi-ruta ${nueva ? "recien-hecha" : ""}`}>
      {como !== undefined && (
        <form className="fila renombra" onSubmit={(e) => (e.preventDefault(), llama(como))}>
          <input autoFocus maxLength={60} value={como} placeholder={m.name} aria-label="Cómo la llamas tú" onChange={(e) => setComo(e.target.value)} />
          <span className="acciones-casa">
            <Accion ico="listo" principal titulo="Guardar" donde="arriba" onClick={() => llama(como)} />
            {nombre !== m.name && <Accion ico="volver" titulo={`Volver a «${m.name}»`} donde="arriba" onClick={() => llama("")} />}
            <Accion ico="cerrar" titulo="Cerrar" sinAyuda onClick={() => setComo(undefined)} />
          </span>
          <p className="soft">Solo lo ves tú: a los demás les sigue saliendo «{m.name}».</p>
        </form>
      )}
      {m.job && <p className="soft">{enMarcha(m)}</p>}
      {m.by && <p className="soft">La ha hecho {m.by}</p>}
      <div className="fila">
        {!m.by && <Accion ico="ruta" className="de-fila" titulo="Cambiar el recorrido" donde="arriba" onClick={cambia} />}
        {!m.by && familia && <label className="marca"><input type="checkbox" checked={m.share} onChange={() => pon({ share: !m.share })} />Compartida</label>}
        {!m.maps && <Accion ico="descargar" className="de-fila" titulo="Bajar sus mapas" texto="Para verla sin internet" donde="arriba" onClick={() => pon({ maps: true })} />}
      </div>
    </div></>
  );
}

type Paseo = { id: number; kind: string; ts: number; seconds: number; meters: number | null; route: string | null; played: number };

/** Los paseos que suman en esta ruta. Como en la cesta: se toca lo andado y se corrige ahí mismo (se guarda con Intro o al
 * salir de la casilla), con la papelera y cerrar al lado. */
function Andado({ user, ruta, km, jugado, cambia }: { user: User; ruta: string; km: number; jugado: boolean; cambia: () => void }) {
  const { data, pedir } = usar<Paseo[]>("get_history", { userId: user.id });
  const [edita, setEdita] = useState<{ id: number; km: string; min: string }>();
  const [msg, setMsg] = useState("");
  // Al guardarse o apuntarse otro, sale aquí.
  useEffect(() => void pedir(), [km]);
  // Lo andado jugando suma aquí solo si se ha marcado en Ajustes.
  const suma = (p: Paseo) => (p.meters ?? 0) - (jugado ? 0 : p.played);
  const l = data?.filter((p) => p.route === ruta && suma(p) > 0) ?? [];
  const [vistos, mas] = useVerMas(l, 6);
  if (!l.length) return null;
  const n = (s: string) => +s.replace(",", ".");
  const listo = () => (setMsg(""), pedir(), cambia());
  const abre = (p: Paseo) => (setMsg(""), setEdita({ id: p.id, km: num(p.meters! / 1000, 2), min: num(p.seconds / 60, 0) }));
  /** Guarda lo que haya en las casillas, si ha cambiado y vale; si no vale, vuelve lo que había. */
  const guarda = (p: Paseo, e?: FormEvent) => {
    e?.preventDefault();
    if (!edita) return;
    const [k, m] = [n(edita.km), n(edita.min)];
    if (!(k > 0) || !(m > 0)) return abre(p);
    if (Math.abs(k * 1000 - p.meters!) < 5 && Math.abs(m * 60 - p.seconds) < 30) return;
    invoke("fix_walk", { userId: user.id, id: p.id, seconds: Math.round(m * 60), km: k }).then(listo, (x) => setMsg(frase(String(x))));
  };
  return (
    <section className="bloque andado">
      <div className="cab"><h2>Lo andado en esta ruta</h2><p className="soft">{l.length} {l.length === 1 ? "paseo" : "paseos"}, {num(l.reduce((t, p) => t + suma(p), 0) / 1000, 1)} km</p></div>
      {vistos.map((p) => (
        <div key={p.id} className={`fila-compra fila-andado ${edita?.id === p.id ? "editando" : ""}`}>
          <span className="cuando-andado">{fechaHora(p.ts)}</span>
          {edita?.id === p.id ? (
            <span className="editar-compra">
              <form className="paso-compra" onSubmit={(e) => guarda(p, e)}>
                <input autoFocus inputMode="decimal" aria-label="Kilómetros" value={edita.km} onChange={(e) => setEdita({ ...edita, km: e.target.value })} onBlur={() => guarda(p)} /><small>km</small>
              </form>
              <form className="paso-compra" onSubmit={(e) => guarda(p, e)}>
                <input inputMode="decimal" aria-label="Minutos" value={edita.min} onChange={(e) => setEdita({ ...edita, min: e.target.value })} onBlur={() => guarda(p)} /><small>min</small>
              </form>
              <span className="acciones-casa">
                <Borrar icono que={`el paseo del ${fechaHora(p.ts)}`} si={() => invoke("delete_activity", { userId: user.id, id: p.id }).then(() => (setEdita(undefined), listo()))} />
                <Accion ico="cerrar" titulo="Cerrar" donde="arriba-dcha" onClick={() => (setEdita(undefined), setMsg(""))} />
              </span>
            </span>
          ) : (
            <button className="cantidad-compra" aria-label={`Corregir el paseo del ${fechaHora(p.ts)}`} onClick={() => abre(p)}>{num(suma(p) / 1000, 2)} km · {rato(p.seconds)}</button>
          )}
          {edita?.id === p.id && msg && <p className="error fallo-compra" role="alert">{msg}</p>}
        </div>
      ))}
      {mas}
    </section>
  );
}
