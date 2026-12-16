import { type CSSProperties, type FormEvent, type PointerEvent as PE, useEffect, useState } from "react";
import { type Amigo, fechaHora, frase, hace, invoke, num, puntosDe, rato, type Ruta as R, type User, usar } from "./api";
import Borrar from "./Borrar";
import Cinta from "./Cinta";
import { Apuntar } from "./Actividades";
import Figura from "./Figura";
import Juntos, { type Mio } from "./Juntos";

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
type Sobre = { n: string; k: number; parada: boolean; x: number; y: number; yo?: boolean };

const linea = (p: Punto[]) => p.map((q, i) => `${i ? "L" : "M"}${q[0].toFixed(1)} ${q[1].toFixed(1)}`).join("");
const COLORES = ["var(--peso)", "var(--comida)", "var(--fuerza)", "#e6b8ff"];
type Datos = { current: R; places: [string, number][]; heights: [number, number][]; routes: { id: string; name: string; group: string; len: number; km: number }[]; friends: Amigo[]; mine: Mio | null; cheers: number; error: string; connected: boolean; played: boolean };

export default function Ruta({ user, ajustes }: { user: User; ajustes: () => void }) {
  const { data: d, pedir } = usar<Datos>("get_route", { userId: user.id }, 4000);
  const [ahora, setAhora] = useState(0);
  const [elige, setElige] = useState(false);
  const [quien, setQuien] = useState<string>();
  const [sobre, setSobre] = useState<Sobre>();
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
      <svg className="mapa" viewBox={`0 0 ${p.W} ${p.H}`} role="img" aria-label={`Mapa de ${r.name}: vas por el kilómetro ${num(km)}`}>
        <g fill="none" strokeLinecap="round" strokeLinejoin="round">
          <path d={linea(p.tramos.flat())} stroke="var(--deep)" strokeWidth="22" />
          <path d={linea(p.tramos.flat())} stroke="var(--paint)" strokeWidth="2" strokeDasharray="2 9" />
          {aqui.map((x, i) => <path key={x.f.id} d={linea(p.hasta(x.km))} stroke={x.color} strokeWidth={5} transform={`translate(0 ${8 + i * 5})`} opacity=".9" />)}
          <path d={linea(p.hasta(km))} stroke="var(--cardio)" strokeWidth="12" />
        </g>
        {d.places.map(([n, k]) => {
          const [x, y] = p.hasta(k).at(-1)!;
          return <g key={n} className="pueblo punto" {...pasa({ n, k, parada: false, x, y })}><circle cx={x} cy={y} r="18" fill="transparent" /><circle cx={x} cy={y} r="5" fill={km >= k ? "var(--cardio)" : "var(--paint)"} /></g>;
        })}
        {r.stops.map(([n, k], i) => {
          const [x, y] = p.paradas[i];
          const l = letras[i];
          return <g key={n} className="punto" {...pasa({ n, k, parada: true, x, y })}><circle cx={x} cy={y} r="20" fill="transparent" /><circle cx={x} cy={y} r="8" fill={km >= k ? "var(--cardio)" : "var(--floor)"} stroke="var(--paint)" strokeWidth="3" />{l && <text x={x + l.dx} y={y + l.dy} textAnchor={(["start", "end", "middle"] as const)[l.a]}>{n}</text>}</g>;
        })}
        {aqui.map((x, i) => {
          const [a, b] = p.hasta(x.km).at(-1)!;
          return <g key={x.f.id} transform={`translate(${a} ${b + 8 + i * 5})`}><circle r="13" fill={x.color} stroke="var(--deep)" strokeWidth="4" /><text className="yo" y="33" textAnchor="middle" style={{ fill: x.color }}>{x.f.name}</text></g>;
        })}
        <g className="punto" transform={`translate(${yo[0]} ${yo[1]})`} {...pasa({ n: "Tú", k: km, parada: false, x: yo[0], y: yo[1], yo: true })}><circle r="15" fill="var(--cardio)" stroke="var(--deep)" strokeWidth="4" /><text className="yo" y="-24" textAnchor="middle" style={{ fill: "var(--cardio)" }}>Tú</text></g>
      </svg>
      {sobre && <Globo s={sobre} km={km} h={d.heights} W={p.W} H={p.H} />}
      </div>
      <p className="soft fuente">Trazado © OpenStreetMap. Alturas, Copernicus. Lugares, GeoNames</p>

      <Perfil h={d.heights} len={len} km={km} puntos={puntos} otros={aqui.map((x) => ({ nombre: x.f.name, km: x.km, color: x.color }))} />

      {aqui.length > 0 && <div className="pistas">
        {[{ id: "yo", nombre: "Tú", km, color: "var(--cardio)", pasos: 0 }, ...aqui.map((x) => ({ id: x.f.id, nombre: x.f.name, km: x.km, color: x.color, pasos: x.f.todaySteps }))].map((x) => (
          <div key={x.id} className="carril">
            <div className="andador" style={{ left: `${Math.min(100, (x.km / len) * 100)}%` }}><Figura id="andar" /></div>
            <i style={{ width: `${Math.min(100, (x.km / len) * 100)}%`, background: x.color }} />
            <p><b>{x.nombre}</b> {num(x.km)} km{x.pasos > 0 && <span className="soft">, {x.pasos.toLocaleString("es")} pasos hoy</span>}</p>
          </div>
        ))}
      </div>}

      {d.mine && d.friends.length > 0 && <Juntos yo={d.mine} gente={d.friends} colores={COLORES} />}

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

function Animo({ a }: { a: Amigo }) {
  const [si, setSi] = useState(false);
  return <button className="go b chico" disabled={si} onClick={() => invoke("cheer", { to: a.id }).then(() => (setSi(true), setTimeout(() => setSi(false), 60000)))}>{si ? "Enviado" : "Animar"}</button>;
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
function Globo({ s, km, h, W, H }: { s: Sobre; km: number; h: [number, number][]; W: number; H: number }) {
  const alt = alturaEn(h, s.k);
  const falta = s.k - km;
  const tramo = falta > 0.01 ? desnivel(h, km, s.k) : null;
  return (
    <div className={`globo ${s.y / H < 0.3 ? "debajo" : ""}`} role="tooltip" style={{ left: `${(s.x / W) * 100}%`, top: `${(s.y / H) * 100}%`, "--tx": s.x / W < 0.2 ? "-12%" : s.x / W > 0.8 ? "-88%" : "-50%" } as CSSProperties}>
      <b>{s.yo ? "Vas por aquí" : s.n}</b>
      <small>{s.yo ? `Kilómetro ${num(km, 2)}` : `${s.parada ? "Parada" : "De paso"}, en el km ${num(s.k)}`}{alt !== null && ` · ${metros(alt)} de altura`}</small>
      {!s.yo && <small>{falta <= 0.01 ? "Ya has pasado por aquí." : `Te faltan ${num(falta, falta < 10 ? 2 : 1)} km${tramo && (tramo.sube > 5 || tramo.baja > 5) ? `: subes ${metros(tramo.sube)} y bajas ${metros(tramo.baja)}` : ""}.`}</small>}
    </div>
  );
}

type Otro = { nombre: string; km: number; color: string };

/** El perfil de la ruta: la altura en cada kilómetro, lo andado pintado y las paradas. Al pasar por encima, la altura. */
function Perfil({ h, len, km, puntos, otros }: { h: [number, number][]; len: number; km: number; puntos: { n: string; k: number; parada: boolean }[]; otros: Otro[] }) {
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
          {otros.map((o) => <circle key={o.nombre} cx={px(o.km)} cy={py(alturaEn(h, o.km) ?? lo)} r="7" fill={o.color} stroke="var(--deep)" strokeWidth="3" vectorEffect="non-scaling-stroke" />)}
          <line x1={px(km)} x2={px(km)} y1={py(yoAlt)} y2={H - abajo} stroke="var(--paint)" strokeWidth="2" vectorEffect="non-scaling-stroke" />
          {x !== undefined && <line x1={x} x2={x} y1={arriba - 10} y2={H - abajo} stroke="var(--paint)" strokeWidth="1.5" vectorEffect="non-scaling-stroke" />}
        </svg>
        {/* Fuera del SVG, para que el texto no se estire con el dibujo. */}
        <span className="perfil-yo" style={{ left: `${(px(km) / W) * 100}%`, top: `${(py(yoAlt) / H) * 100}%` }}><i />Tú</span>
        {paradas.map((p, n) => <span key={p.n} className={`perfil-parada ${n % 2 ? "abajo" : ""}`} style={{ left: `${(px(p.k) / W) * 100}%`, "--tx": borde(px(p.k) / W) } as CSSProperties}>{p.n}</span>)}
        {kx !== undefined && (
          <span className="perfil-dato" style={{ left: `${(x! / W) * 100}%`, "--tx": borde(x! / W) } as CSSProperties}>km {num(kx)} · {metros(alturaEn(h, kx) ?? 0)}{(() => { const c = puntos.reduce((a, b) => (Math.abs(b.k - kx) < Math.abs(a.k - kx) ? b : a)); return Math.abs(c.k - kx) < len / 60 ? ` · ${c.n}` : ""; })()}</span>
        )}
      </div>
      <p className="soft">{km >= len ? "Ruta terminada." : `Estás a ${metros(yoAlt)}.`} Pasa el dedo o el ratón por el perfil para ver la altura de cada sitio.</p>
    </section>
  );
}
