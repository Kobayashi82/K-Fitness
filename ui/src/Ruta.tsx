import { type FormEvent, useEffect, useState } from "react";
import { type Amigo, fechaHora, frase, hace, invoke, num, puntosDe, rato, type Ruta as R, type User, usar } from "./api";
import Borrar from "./Borrar";
import Cinta from "./Cinta";
import Figura from "./Figura";

type Punto = [number, number];

/** Pasa el trazado a puntos del dibujo, y sabe dónde cae cada kilómetro. */
function plano(r: R) {
  const todos = r.legs.flat();
  const lat = todos.map((p) => p[0]);
  const lon = todos.map((p) => p[1]);
  const k = Math.cos(((Math.min(...lat) + Math.max(...lat)) / 2) * (Math.PI / 180));
  const [x0, x1, y0, y1] = [Math.min(...lon) * k, Math.max(...lon) * k, Math.min(...lat), Math.max(...lat)];
  const W = 1000;
  const H = 520;
  const M = 70;
  const s = Math.min((W - 2 * M) / (x1 - x0 || 1), (H - 2 * M) / (y1 - y0 || 1));
  const a = ([la, lo]: Punto): Punto => [(W - (x1 - x0) * s) / 2 + (lo * k - x0) * s, (H - (y1 - y0) * s) / 2 + (y1 - la) * s];
  const tramos = r.legs.map((l) => l.map(a));
  const largo = (l: Punto[]) => l.slice(1).reduce((t, p, i) => t + Math.hypot(p[0] - l[i][0], p[1] - l[i][1]), 0);
  /** Puntos desde el principio hasta un kilómetro. */
  const hasta = (km: number) => {
    const out: Punto[] = [tramos[0][0]];
    for (let i = 0; i < tramos.length; i++) {
      const [de, al] = [r.stops[i][1], r.stops[i + 1][1]];
      if (km >= al) {
        out.push(...tramos[i].slice(1));
        continue;
      }
      let queda = largo(tramos[i]) * Math.max(0, (km - de) / (al - de));
      for (let j = 1; j < tramos[i].length; j++) {
        const [p, q] = [tramos[i][j - 1], tramos[i][j]];
        const d = Math.hypot(q[0] - p[0], q[1] - p[1]);
        if (d >= queda) {
          out.push([p[0] + ((q[0] - p[0]) * queda) / (d || 1), p[1] + ((q[1] - p[1]) * queda) / (d || 1)]);
          break;
        }
        queda -= d;
        out.push(q);
      }
      break;
    }
    return out;
  };
  return { W, H, tramos, hasta, paradas: [tramos[0][0], ...tramos.map((t) => t.at(-1)!)] };
}

const linea = (p: Punto[]) => p.map((q, i) => `${i ? "L" : "M"}${q[0].toFixed(1)} ${q[1].toFixed(1)}`).join("");
const COLORES = ["var(--peso)", "var(--comida)", "var(--fuerza)", "#e6b8ff"];
type Datos = { current: R; places: [string, number][]; routes: { id: string; name: string; group: string; len: number; km: number }[]; friends: Amigo[]; cheers: number; error: string; connected: boolean };

export default function Ruta({ user, ajustes }: { user: User; ajustes: () => void }) {
  const { data: d, pedir } = usar<Datos>("get_route", { userId: user.id }, 4000);
  const [ahora, setAhora] = useState(0);
  const [elige, setElige] = useState(false);
  const [quien, setQuien] = useState<string>();
  if (!d) return null;
  const r = d.current;
  const len = r.stops.at(-1)![1];
  // Con lo que se esté andando ahora mismo en la cinta.
  const km = Math.min(len, (d.routes.find((x) => x.id === r.id)?.km ?? 0) + ahora / 1000);
  const p = plano(r);
  const puntos = puntosDe(r, d.places);
  const i = puntos.findIndex((x) => x.k > km);
  // En mi ruta, aunque ahora anden por otra, si alguna vez han pasado por aquí.
  const aqui = d.friends.map((f, i) => ({ f, color: COLORES[i % COLORES.length], km: f.route === r.id ? f.km : f.routes[r.id] })).filter((x) => x.km !== undefined) as { f: Amigo; color: string; km: number }[];
  const yo = p.hasta(km).at(-1)!;
  const juntos = km + aqui.reduce((t, x) => t + x.km, 0);
  // Cada nombre, donde no pise a los demás ni a los caminantes.
  const tapado = [yo, ...aqui.map((x) => p.hasta(x.km).at(-1)!)].map(([x, y]) => ({ x: x - 45, y: y - 45, w: 90, h: 90 }));
  const letras = r.stops.map(([n], i) => {
    const [x, y] = p.paradas[i];
    const w = n.length * (innerWidth <= 640 ? 15 : 10.5); // la letra del mapa es mayor en el móvil
    const sitios = [[15, -11, 0], [-15, -11, 1], [15, 25, 0], [-15, 25, 1], [0, -34, 2], [0, 44, 2]].map(([dx, dy, a]) => ({ dx, dy, a, caja: { x: x + dx - (a === 1 ? w : a === 2 ? w / 2 : 0), y: y + dy - 17, w, h: 22 } }));
    const libre = sitios.find(({ caja: c }) => c.x > 6 && c.x + c.w < p.W - 6 && c.y > 4 && tapado.every((t) => c.x > t.x + t.w || c.x + c.w < t.x || c.y > t.y + t.h || c.y + c.h < t.y));
    if (libre) tapado.push(libre.caja);
    return libre;
  });
  const abierto = d.friends.find((f) => f.id === quien);
  return (
    <>
      <Cinta user={user} cambia={pedir} anda={setAhora} />
      <div className="cab">
        <div><h1>{r.name}</h1>
          <p className="soft baja">{km >= len ? "Ruta terminada. Elige otra cuando quieras." : i > 0 ? `Hacia ${puntos[i].n}: ${num(km - puntos[i - 1].k, 2)} de ${num(puntos[i].k - puntos[i - 1].k, 2)} km. Ruta completa: ${num(km)} de ${num(len)} km.` : ""}{aqui.length > 0 && ` Entre todos, ${num(juntos)} km.`}</p></div>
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

      <svg className="mapa" viewBox={`0 0 ${p.W} ${p.H}`} role="img" aria-label={`Mapa de ${r.name}: vas por el kilómetro ${num(km)}`}>
        <g fill="none" strokeLinecap="round" strokeLinejoin="round">
          <path d={linea(p.tramos.flat())} stroke="var(--deep)" strokeWidth="22" />
          <path d={linea(p.tramos.flat())} stroke="var(--paint)" strokeWidth="2" strokeDasharray="2 9" />
          {aqui.map((x, i) => <path key={x.f.id} d={linea(p.hasta(x.km))} stroke={x.color} strokeWidth={5} transform={`translate(0 ${8 + i * 5})`} opacity=".9" />)}
          <path d={linea(p.hasta(km))} stroke="var(--cardio)" strokeWidth="12" />
        </g>
        {d.places.map(([n, k]) => {
          const [x, y] = p.hasta(k).at(-1)!;
          return <g key={n} className="pueblo"><circle cx={x} cy={y} r="5" fill={km >= k ? "var(--cardio)" : "var(--paint)"} /><title>{`${n}, km ${num(k)}`}</title></g>;
        })}
        {r.stops.map(([n, k], i) => {
          const [x, y] = p.paradas[i];
          const l = letras[i];
          return <g key={n}><circle cx={x} cy={y} r="8" fill={km >= k ? "var(--cardio)" : "var(--floor)"} stroke="var(--paint)" strokeWidth="3" />{l ? <text x={x + l.dx} y={y + l.dy} textAnchor={(["start", "end", "middle"] as const)[l.a]}>{n}</text> : <title>{n}</title>}</g>;
        })}
        {aqui.map((x, i) => {
          const [a, b] = p.hasta(x.km).at(-1)!;
          return <g key={x.f.id} transform={`translate(${a} ${b + 8 + i * 5})`}><circle r="13" fill={x.color} stroke="var(--deep)" strokeWidth="4" /><text className="yo" y="33" textAnchor="middle" style={{ fill: x.color }}>{x.f.name}</text></g>;
        })}
        <g transform={`translate(${yo[0]} ${yo[1]})`}><circle r="15" fill="var(--cardio)" stroke="var(--deep)" strokeWidth="4" /><text className="yo" y="-24" textAnchor="middle" style={{ fill: "var(--cardio)" }}>Tú</text></g>
      </svg>
      <p className="soft fuente">Trazado © OpenStreetMap. Alturas, Copernicus. Lugares, GeoNames</p>

      <div className="pistas">
        {[{ id: "yo", nombre: "Tú", km, color: "var(--cardio)", pasos: 0 }, ...aqui.map((x) => ({ id: x.f.id, nombre: x.f.name, km: x.km, color: x.color, pasos: x.f.todaySteps }))].map((x) => (
          <div key={x.id} className="carril">
            <div className="andador" style={{ left: `${Math.min(100, (x.km / len) * 100)}%` }}><Figura id="andar" /></div>
            <i style={{ width: `${Math.min(100, (x.km / len) * 100)}%`, background: x.color }} />
            <p><b>{x.nombre}</b> {num(x.km)} km{x.pasos > 0 && <span className="soft">, {x.pasos.toLocaleString("es")} pasos hoy</span>}</p>
          </div>
        ))}
      </div>

      <Andado key={r.id} user={user} ruta={r.id} km={km} cambia={pedir} />

      <div className="listas">
        <Apuntar user={user} hecho={pedir} />
        <div>
          <h2>Tu gente</h2>
          {d.error ? <p className="ojo">{frase(d.error)}</p> : d.friends.length === 0 && (
            <p className="soft">{d.connected ? "Estás conectado. Cuando entre alguien más con el mismo código, saldrá aquí." : "Camina con tu familia, cada uno con su programa."}</p>
          )}
          {!d.connected && <div className="fila"><button className="go b" onClick={ajustes}>Configurarlo</button></div>}
          {d.friends.map((f) => (
            <div key={f.id} className="linea gente">
              <button className="enlace dentro" aria-expanded={quien === f.id} onClick={() => setQuien(quien === f.id ? undefined : f.id)}>{f.name}</button>
              <span className="soft">{f.routeName}, {num(f.km)} km. {hace(f.updated)}</span>
              <Animo a={f} />
            </div>
          ))}
          {abierto && <Dia a={abierto} />}
          {d.cheers > 0 && <p className="soft baja">Te han animado {d.cheers} {d.cheers === 1 ? "vez" : "veces"}.</p>}
        </div>
      </div>
    </>
  );
}

type Paseo = { id: number; kind: string; ts: number; seconds: number; meters: number | null; route: string | null };

/** Los paseos que suman en esta ruta, para corregirlos o quitarlos. */
function Andado({ user, ruta, km, cambia }: { user: User; ruta: string; km: number; cambia: () => void }) {
  const { data, pedir } = usar<Paseo[]>("get_history", { userId: user.id });
  const [todos, setTodos] = useState(false);
  const [edita, setEdita] = useState<{ id: number; km: string; min: string }>();
  const [msg, setMsg] = useState("");
  // Al guardarse o apuntarse otro, sale aquí.
  useEffect(() => void pedir(), [km]);
  const l = data?.filter((p) => p.route === ruta && p.meters);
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
          <span>{fechaHora(p.ts)}</span><b className="num">{num(p.meters! / 1000, 2)} km</b><span className="soft">{rato(p.seconds)}</span>
          <button className="enlace dentro" aria-label={`Editar el paseo del ${fechaHora(p.ts)}`} onClick={() => setEdita({ id: p.id, km: num(p.meters! / 1000, 2), min: num(p.seconds / 60) })}>Editar</button>
          <Borrar que={`el paseo del ${fechaHora(p.ts)}`} si={() => invoke("delete_activity", { userId: user.id, id: p.id }).then(listo)} />
        </p>
      ))}
      {!todos && l.length > 5 && <button className="enlace" onClick={() => setTodos(true)}>Ver los {l.length - 5} anteriores</button>}
    </section>
  );
}

function Animo({ a }: { a: Amigo }) {
  const [si, setSi] = useState(false);
  return <button className="go b chico" disabled={si} onClick={() => invoke("cheer", { to: a.id }).then(() => (setSi(true), setTimeout(() => setSi(false), 60000)))}>{si ? "Enviado" : "Animar"}</button>;
}

function Dia({ a }: { a: Amigo }) {
  const partes = [["Hoy", a.exercise], ["Come", a.food], ["Sus sesiones", a.routines], ["Logros", a.achievements]] as const;
  const algo = a.week || partes.some(([, l]) => l.length);
  return (
    <div className="ojo">
      {!algo && <p>{a.name} no comparte nada más por ahora.</p>}
      {a.week && <p>{frase(a.week)}</p>}
      {partes.filter(([, l]) => l.length).map(([t, l]) => <div key={t}><h2>{t}</h2>{l.map((x, i) => <p key={i}>{x.name}{x.detail && <span className="soft">: {x.detail}</span>}</p>)}</div>)}
    </div>
  );
}

function Apuntar({ user, hecho }: { user: User; hecho: () => void }) {
  const vacio = { kind: "walk", km: "", min: "", res: "", dias: "0" };
  const [v, set] = useState(vacio);
  const [msg, setMsg] = useState("");
  const n = (s: string) => +s.replace(",", ".");
  const guardar = (e: FormEvent) => {
    e.preventDefault();
    const activity = { kind: v.kind, seconds: Math.round(n(v.min) * 60), km: v.km ? n(v.km) : null, resistance: v.res ? Math.round(n(v.res)) : null, daysAgo: +v.dias };
    invoke("add_activity", { userId: user.id, activity }).then(() => (set({ ...vacio, kind: v.kind }), setMsg("Apuntado."), hecho()), (x) => setMsg(frase(String(x))));
  };
  return (
    <form onSubmit={guardar}>
      <h2>Apuntar lo que has hecho</h2>
      <div className="campos estrechos">
        <label>Qué<select value={v.kind} onChange={(e) => set({ ...v, kind: e.target.value })}><option value="walk">Caminar o correr</option><option value="bike">Bicicleta</option></select></label>
        <label>Cuándo<select value={v.dias} onChange={(e) => set({ ...v, dias: e.target.value })}><option value="0">Hoy</option><option value="1">Ayer</option><option value="2">Anteayer</option></select></label>
        <label>Kilómetros<input inputMode="decimal" required={v.kind === "walk"} value={v.km} onChange={(e) => set({ ...v, km: e.target.value })} /></label>
        <label>Minutos<input inputMode="decimal" required value={v.min} onChange={(e) => set({ ...v, min: e.target.value })} /></label>
        {v.kind === "bike" && <label>Resistencia<input inputMode="numeric" value={v.res} onChange={(e) => set({ ...v, res: e.target.value })} /></label>}
      </div>
      <div className="fila"><button className="go">Apuntar</button><span role="status">{msg}</span></div>
      {v.kind === "bike" && <p className="soft nota">La bici queda en tu historial, pero no avanza en la ruta.</p>}
    </form>
  );
}
