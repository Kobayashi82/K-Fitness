import { type CSSProperties, type FormEvent, type PointerEvent as PE, useEffect, useState } from "react";
import { type Amigo, type Animado, fechaHora, frase, hace, invoke, num, puntosDe, rato, type Ruta as R, type User, usar } from "./api";
import { Avatar, lugar, OtraRuta } from "./Avatares";
import Borrar from "./Borrar";
import Cinta from "./Cinta";
import { Apuntar } from "./Actividades";
import Figura from "./Figura";
import Juntos, { type Mio } from "./Juntos";

type Punto = [number, number];

/** Pasa el trazado a puntos del dibujo, y sabe dónde cae cada kilómetro. */
function plano(r: R, alto: number) {
  const todos = r.legs.flat();
  const lat = todos.map((p) => p[0]);
  const lon = todos.map((p) => p[1]);
  const k = Math.cos(((Math.min(...lat) + Math.max(...lat)) / 2) * (Math.PI / 180));
  const [x0, x1, y0, y1] = [Math.min(...lon) * k, Math.max(...lon) * k, Math.min(...lat), Math.max(...lat)];
  const W = 1000;
  const M = 80;
  const s = Math.min((W - 2 * M) / (x1 - x0 || 1), (alto - 2 * M) / (y1 - y0 || 1));
  // Solo lo alto que haga falta: sin franjas vacías.
  const H = Math.max(380, (y1 - y0) * s + 2 * M);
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

/** Altura en un kilómetro, entre los dos puntos conocidos más cercanos. */
const alturaEn = (h: [number, number][], km: number) => {
  if (!h.length) return null;
  const i = h.findIndex((p) => p[0] >= km);
  if (i <= 0) return i === 0 ? h[0][1] : h.at(-1)![1];
  const [a, b] = [h[i - 1], h[i]];
  return a[1] + ((b[1] - a[1]) * (km - a[0])) / (b[0] - a[0] || 1);
};
/** Lo que se sube y se baja entre dos kilómetros. */
const desnivel = (h: [number, number][], de: number, a: number) => {
  const l = [[de, alturaEn(h, de) ?? 0], ...h.filter((p) => p[0] > de && p[0] < a), [a, alturaEn(h, a) ?? 0]];
  let sube = 0, baja = 0;
  for (let i = 1; i < l.length; i++) {
    const d = l[i][1] - l[i - 1][1];
    if (d > 0) sube += d; else baja -= d;
  }
  return { sube: Math.round(sube), baja: Math.round(baja) };
};
/** Que un texto centrado en un punto no se salga por los lados. */
const borde = (f: number) => (f < 0.08 ? "0%" : f > 0.92 ? "-100%" : "-50%");
const metros = (m: number) => `${Math.round(m).toLocaleString("es")} m`;
type Sobre = { n: string; k: number; parada: boolean; x: number; y: number; yo?: boolean; otro?: string };

const linea = (p: Punto[]) => p.map((q, i) => `${i ? "L" : "M"}${q[0].toFixed(1)} ${q[1].toFixed(1)}`).join("");
const COLORES = ["var(--peso)", "var(--comida)", "var(--fuerza)", "#e6b8ff"];
type Datos = { current: R; places: [string, number][]; heights: [number, number][]; routes: { id: string; name: string; group: string; len: number; km: number }[]; friends: Amigo[]; mine: Mio | null; met: [string, number] | null; icon: string; cheers: number; cheered: Animado[]; error: string; connected: boolean; played: boolean };

export default function Ruta({ user, ajustes }: { user: User; ajustes: () => void }) {
  const { data: d, pedir } = usar<Datos>("get_route", { userId: user.id }, 4000);
  const [ahora, setAhora] = useState(0);
  const [elige, setElige] = useState(false);
  const [quien, setQuien] = useState<string>();
  const [sobre, setSobre] = useState<Sobre>();
  // A quién se acerca el mapa: a nadie (toda la ruta), a todos los que andan por ella o a uno.
  const [cerca, setCerca] = useState("");
  if (!d) return null;
  const r = d.current;
  const len = r.stops.at(-1)![1];
  // Con lo que se esté andando ahora mismo en la cinta.
  const km = Math.min(len, (d.routes.find((x) => x.id === r.id)?.km ?? 0) + ahora / 1000);
  const movil = innerWidth <= 640;
  const p = plano(r, movil ? 900 : 560);
  const puntos = puntosDe(r, d.places);
  const i = puntos.findIndex((x) => x.k > km);
  // En mi ruta, aunque ahora anden por otra, si alguna vez han pasado por aquí.
  const aqui = d.friends.map((f, i) => ({ f, color: COLORES[i % COLORES.length], km: f.route === r.id ? f.km : f.routes[r.id] })).filter((x) => x.km !== undefined) as { f: Amigo; color: string; km: number }[];
  const gente = [{ id: "yo", nombre: "Tú", icono: d.icon, km, color: "var(--cardio)", pasos: 0 }, ...aqui.map((x) => ({ id: x.f.id, nombre: x.f.name, icono: x.f.icon, km: Math.min(len, x.km), color: x.color, pasos: x.f.todaySteps }))]
    .map((x) => ({ ...x, en: p.hasta(x.km).at(-1)! }));
  const fuera = d.friends.map((f, i) => ({ f, color: COLORES[i % COLORES.length] })).filter((x) => x.f.route !== r.id);
  // El trozo del mapa que se ve. Al acercarse, letras y trazos no crecen: se dividen por lo mismo (z).
  const foco = cerca === "todos" ? gente : gente.filter((x) => x.id === cerca);
  const vista = (() => {
    if (!foco.length) return { x: 0, y: 0, w: p.W, h: p.H };
    const xs = foco.map((g) => g.en[0]), ys = foco.map((g) => g.en[1]);
    const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    const w = Math.min(p.W, Math.max(p.W * 0.3, (x1 - x0) * 1.6, ((y1 - y0) * 1.8 * p.W) / p.H));
    const h = (w * p.H) / p.W;
    const dentro = (c: number, t: number, max: number) => Math.max(0, Math.min(max - t, c - t / 2));
    return { x: dentro((x0 + x1) / 2, w, p.W), y: dentro((y0 + y1) / 2, h, p.H), w, h };
  })();
  const z = vista.w / p.W;
  const u = z * (movil ? 1.9 : 1);
  // Si dos caen en el mismo sitio, el segundo se aparta y una raya señala dónde está de verdad.
  const caras: { x: number; y: number }[] = [];
  for (const g of gente) {
    const [x0, y0] = g.en;
    const libre = (c: { x: number; y: number }) => caras.every((o) => Math.hypot(o.x - c.x, o.y - c.y) >= 70 * u);
    // Abajo, arriba y a los lados, cada vez más lejos, sin salirse de lo que se ve.
    const sitios = [{ x: x0, y: y0 }, ...[1, 2, 3].flatMap((n) => [[0, 1], [0, -1], [1, 0], [-1, 0]].map(([a, b]) => ({ x: x0 + a * n * 90 * u, y: y0 + b * n * 90 * u })))];
    const { x, y } = sitios.find((c, i) => libre(c) && (i === 0 || (c.x > vista.x + 40 * u && c.x < vista.x + vista.w - 40 * u && c.y > vista.y + 30 * u && c.y < vista.y + vista.h - 60 * u))) ?? sitios[0];
    caras.push({ x, y });
  }
  const juntos = km + aqui.reduce((t, x) => t + x.km, 0);
  // Cada nombre, donde no pise a los demás ni a los caminantes.
  const tapado = [...caras.map(({ x, y }) => ({ x: x - 50 * u, y: y - 32 * u, w: 100 * u, h: 86 * u })), ...p.paradas.map(([x, y]) => ({ x: x - 10 * z, y: y - 10 * z, w: 20 * z, h: 20 * z }))];
  const letras = r.stops.map(([n], i) => {
    const [x, y] = p.paradas[i];
    if (x < vista.x || x > vista.x + vista.w || y < vista.y || y > vista.y + vista.h) return undefined;
    const w = n.length * (movil ? 17 : 10.5) * z; // la letra del mapa es mayor en el móvil
    const sitios = [[15, -11, 0], [-15, -11, 1], [15, 25, 0], [-15, 25, 1], [0, -34, 2], [0, 44, 2]].map(([dx, dy, a]) => ({ dx: dx * z, dy: dy * z, a, caja: { x: x + dx * z - (a === 1 ? w : a === 2 ? w / 2 : 0), y: y + dy * z - 17 * u, w, h: 22 * u } }));
    const libre = sitios.find(({ caja: c }) => c.x > vista.x + 6 * z && c.x + c.w < vista.x + vista.w - 6 * z && c.y > vista.y + 4 * z && tapado.every((t) => c.x > t.x + t.w || c.x + c.w < t.x || c.y > t.y + t.h || c.y + c.h < t.y));
    if (libre) tapado.push(libre.caja);
    return libre;
  });
  const abierto = d.friends.find((f) => f.id === quien);
  // Al pasar el ratón o al tocar un punto sale su globo.
  const pasa = (x: Sobre) => ({ onPointerEnter: (e: PE) => e.pointerType === "mouse" && setSobre(x), onPointerLeave: (e: PE) => e.pointerType === "mouse" && setSobre(undefined), onClick: () => setSobre(x), style: { cursor: "pointer" } });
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

      <div className="mapa-caja" onPointerDown={(e) => !(e.target as Element).closest(".punto") && setSobre(undefined)}>
      <svg className="mapa" viewBox={`${vista.x} ${vista.y} ${vista.w} ${vista.h}`} style={{ "--z": z } as CSSProperties} role="img" aria-label={`Mapa de ${r.name}: vas por el kilómetro ${num(km)}`}>
        <g fill="none" strokeLinecap="round" strokeLinejoin="round">
          <path d={linea(p.tramos.flat())} stroke="var(--deep)" className="suelo" strokeWidth={22 * z} />
          <path d={linea(p.tramos.flat())} stroke="var(--paint)" strokeWidth={2 * z} strokeDasharray={`${2 * z} ${9 * z}`} />
          {/* Del que más lleva al que menos: cada color asoma desde donde se queda el de detrás. */}
          {[...gente].sort((a, b) => b.km - a.km).map((x) => <path key={x.id} d={linea(p.hasta(x.km))} stroke={x.color} strokeWidth={12 * z} />)}
        </g>
        {d.places.map(([n, k]) => {
          const [x, y] = p.hasta(k).at(-1)!;
          return <g key={n} className="pueblo punto" {...pasa({ n, k, parada: false, x, y })}><circle cx={x} cy={y} r={18 * z} fill="transparent" /><circle cx={x} cy={y} r={5 * z} fill={km >= k ? "var(--cardio)" : "var(--paint)"} /></g>;
        })}
        {r.stops.map(([n, k], i) => {
          const [x, y] = p.paradas[i];
          const l = letras[i];
          return <g key={n} className="punto" {...pasa({ n, k, parada: true, x, y })}><circle cx={x} cy={y} r={20 * z} fill="transparent" /><circle cx={x} cy={y} r={8 * z} fill={km >= k ? "var(--cardio)" : "var(--floor)"} stroke="var(--paint)" strokeWidth={3 * z} />{l && <text x={x + l.dx} y={y + l.dy} textAnchor={(["start", "end", "middle"] as const)[l.a]}>{n}</text>}</g>;
        })}
        {gente.map((x, i) => {
          const { x: a, y: b } = caras[i];
          return (
            <g key={x.id} className="punto" {...pasa({ n: x.nombre, k: x.km, parada: false, x: a, y: b - 14 * u, ...(x.id === "yo" ? { yo: true } : { otro: lugar(r.stops, x.km) }) })}>
              {(a !== x.en[0] || b !== x.en[1]) && <><line x1={x.en[0]} y1={x.en[1]} x2={a} y2={b} stroke={x.color} strokeWidth={3 * u} /><circle cx={x.en[0]} cy={x.en[1]} r={5 * u} fill={x.color} /></>}
              <g transform={`translate(${a} ${b}) scale(${u})`}><circle r="25" fill="var(--floor)" stroke={x.color} strokeWidth="5" /><text className="cara" textAnchor="middle" dominantBaseline="central">{x.icono}</text><text className="quien" y="46" textAnchor="middle" style={{ fill: x.color }}>{x.nombre}</text></g>
            </g>
          );
        }).reverse()}
      </svg>
      {sobre && <Globo s={sobre} km={km} h={d.heights} vista={vista} />}
        <p className="soft fuente">Trazado © OpenStreetMap. Alturas, Copernicus. Lugares, GeoNames</p>
      </div>
      <div className="zonas">
        <div className="vistas">
          <button aria-pressed={!foco.length} onClick={() => (setCerca(""), setSobre(undefined))}>Toda la ruta</button>
          {aqui.length > 0 && <button aria-pressed={cerca === "todos"} onClick={() => (setCerca("todos"), setSobre(undefined))}>{aqui.length === 1 ? "Los dos" : "Todos"}</button>}
        </div>
        {gente.map((x) => {
          const dif = x.km - km;
          return (
            <button key={x.id} className="ficha-mapa" aria-pressed={cerca === x.id} onClick={() => (setCerca(cerca === x.id ? "" : x.id), setSobre(undefined))}>
              <Avatar icono={x.icono} color={x.color} />
              <span><b>{x.nombre}</b> km {num(x.km)}<small>{lugar(r.stops, x.km)}</small>
                {x.id !== "yo" && <small>{Math.abs(dif) < 0.05 ? "a tu lado" : `${num(Math.abs(dif))} km por ${dif > 0 ? "delante de" : "detrás de"} ti`}</small>}</span>
            </button>
          );
        })}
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

      <div className="listas">
        <div><h2>Apuntar un paseo de fuera</h2><p className="soft">Lo que andes o corras fuera de casa también avanza aquí. La bici, en Mi plan.</p><Apuntar user={user} kind="walk" hecho={pedir} /></div>
        <div>
          <h2>Tu gente</h2>
          {d.error ? <p className="ojo">{frase(d.error)}</p> : d.friends.length === 0 && (
            <p className="soft">{d.connected ? "Estás conectado. Cuando entre alguien más con el mismo código, saldrá aquí." : "Camina con tu familia, cada uno con su programa."}</p>
          )}
          {!d.connected && <div className="fila"><button className="go b" onClick={ajustes}>Configurarlo</button></div>}
          {d.friends.map((f) => (
            <div key={f.id} className="linea gente">
              <button className="enlace dentro" aria-expanded={quien === f.id} onClick={() => setQuien(quien === f.id ? undefined : f.id)}>{f.icon} {f.name}</button>
              <span className="soft">{f.routeName}, {num(f.km)} km. {hace(f.updated)}</span>
              <Animo a={f} debe={!!d.cheered.find((c) => c.id === f.id)?.owed} />
              {d.cheered.filter((c) => c.id === f.id).map((c) => <span key={c.at} className="soft animado">👏 Te ha animado {hace(c.at).toLowerCase()}</span>)}
            </div>
          ))}
          {abierto && <Dia a={abierto} />}
          {d.cheers > 0 && <p className="soft baja">Te han animado {d.cheers} {d.cheers === 1 ? "vez" : "veces"}.</p>}
        </div>
      </div>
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

function Animo({ a, debe }: { a: Amigo; debe: boolean }) {
  const [si, setSi] = useState(false);
  return <button className="go b chico" disabled={si} onClick={() => invoke("cheer", { to: a.id }).then(() => (setSi(true), setTimeout(() => setSi(false), 60000)))}>{si ? "Enviado" : debe ? "Devolvérselo" : "Animar"}</button>;
}

function Dia({ a }: { a: Amigo }) {
  const partes = [["Hoy", a.exercise], ["Come", a.food], ["Sus sesiones", a.routines], ["Logros", a.achievements], ["Salud", a.health]] as const;
  const algo = a.week || partes.some(([, l]) => l.length);
  return (
    <div className="ojo">
      {!algo && <p>{a.name} no comparte nada más por ahora.</p>}
      {a.week && <p>{frase(a.week)}</p>}
      {partes.filter(([, l]) => l.length).map(([t, l]) => <div key={t}><h2>{t}</h2>{l.map((x, i) => <p key={i}>{x.name}{x.detail && <span className="soft">: {x.detail}</span>}</p>)}</div>)}
    </div>
  );
}

/** El globo de un punto del mapa: dónde está, a qué altura, y cuánto falta o cuándo se pasó. */
function Globo({ s, km, h, vista }: { s: Sobre; km: number; h: [number, number][]; vista: { x: number; y: number; w: number; h: number } }) {
  const [x, y] = [(s.x - vista.x) / vista.w, (s.y - vista.y) / vista.h];
  const alt = alturaEn(h, s.k);
  const falta = s.k - km;
  const tramo = falta > 0.01 ? desnivel(h, km, s.k) : null;
  return (
    <div className={`globo ${y < 0.3 ? "debajo" : ""}`} role="tooltip" style={{ left: `${x * 100}%`, top: `${y * 100}%`, "--tx": x < 0.2 ? "-12%" : x > 0.8 ? "-88%" : "-50%" } as CSSProperties}>
      <b>{s.yo ? "Vas por aquí" : s.n}</b>
      <small>{s.yo || s.otro !== undefined ? `Kilómetro ${num(s.k, 2)}` : `${s.parada ? "Parada" : "De paso"}, en el km ${num(s.k)}`}{alt !== null && ` · ${metros(alt)} de altura`}</small>
      {s.otro !== undefined && <><small className="lugar">{s.otro}</small><small>{Math.abs(falta) < 0.05 ? "Va a tu lado." : falta > 0 ? `Te lleva ${num(falta)} km.` : `Le llevas ${num(-falta)} km.`}</small></>}
      {!s.yo && s.otro === undefined && <small>{falta <= 0.01 ? "Ya has pasado por aquí." : `Te faltan ${num(falta, falta < 10 ? 2 : 1)} km${tramo && (tramo.sube > 5 || tramo.baja > 5) ? `: subes ${metros(tramo.sube)} y bajas ${metros(tramo.baja)}` : ""}.`}</small>}
    </div>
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
