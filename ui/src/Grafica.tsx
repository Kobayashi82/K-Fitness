import { type PointerEvent, useEffect, useId, useRef, useState } from "react";
import { fechaHora, logica, mediaPorDias, num } from "./api";
import { useRecuerda } from "./recuerda";
import { Info } from "./platos";

type Punto = { ts: number; v: number };
type Serie = { nombre: string; color: string; puntos: Punto[]; /** Línea con la media de los 7 días anteriores, en vez de unir los puntos. */ media?: boolean; /** Si no es la de toda la gráfica. */ unidad?: string };
/** Una raya de referencia. `zona`: sombrea lo que queda por encima. `siCabe`: no estira la escala para que entre. */
type Limite = { v: number; texto: string; color?: string; zona?: boolean; siCabe?: boolean };
const DIA = 86400;
const RANGOS = [[7, "Semana"], [30, "Mes"], [90, "3 meses"], [365, "Año"], [0, "Todo"]] as const;

/** Media de los 7 días que acaban en cada punto: la tendencia, sin los saltos de cada día. */
const suaviza = (p: Punto[]) => p.map((x) => ({ ts: x.ts, v: mediaPorDias(p.filter((y) => y.ts > x.ts - 7 * DIA && y.ts <= x.ts))! }));
const corta = (t: number) => new Date(t * 1000).toLocaleDateString("es", { day: "numeric", month: "short" });

/** Marcas de fecha del eje de abajo: cada 1, 2, 7, 14… días, que quepan unas cinco. */
function fechas(t0: number, t1: number, ancho: number) {
  const caben = Math.max(3, Math.min(6, Math.floor(ancho / 80)));
  const dias = (t1 - t0) / DIA;
  const paso = [1, 2, 7, 14, 30, 61, 91, 182, 365].find((d) => dias / d <= caben) ?? 730;
  const ini = new Date(t0 * 1000);
  ini.setHours(0, 0, 0, 0);
  // Con pasos de una semana o más, desde un lunes; de un mes o más, desde el día 1.
  if (paso >= 30) ini.setDate(1);
  else if (paso >= 7) ini.setDate(ini.getDate() - ((ini.getDay() + 6) % 7));
  const l: number[] = [];
  for (const d = ini; d.getTime() / 1000 <= t1; paso >= 30 ? d.setMonth(d.getMonth() + Math.round(paso / 30.4)) : d.setDate(d.getDate() + paso)) {
    const t = d.getTime() / 1000;
    if (t >= t0) l.push(t);
  }
  return { l, meses: paso >= 30 };
}

const hora = (t: number) => new Date(t * 1000).toLocaleTimeString("es", { hour: "2-digit", minute: "2-digit" });

/** Marcas de hora para un rato (un paseo): cada 1, 2, 5, 10… minutos, que quepan unas cinco. */
function minutos(t0: number, t1: number, ancho: number) {
  const caben = Math.max(3, Math.min(6, Math.floor(ancho / 80)));
  const paso = ([1, 2, 5, 10, 15, 20, 30, 60].find((m) => (t1 - t0) / 60 / m <= caben) ?? 120) * 60;
  const l: number[] = [];
  for (let t = Math.ceil(t0 / paso) * paso; t <= t1; t += paso) l.push(t);
  return l;
}

/** `fijo`: un periodo fijo, sin botones para cambiarlo (el informe). `unidad`: para la burbuja. */
export default function Grafica({ series, limites = [], decimales = 0, titulo, fijo, unidad = "", ayuda, clave, porDias, rato }: { series: Serie[]; limites?: Limite[]; decimales?: number; titulo: string; fijo?: number; unidad?: string; /** Un «?» con lo que hay que saber para leerla. */ ayuda?: { titulo: string; texto?: string }; /** Con qué nombre se recuerda el periodo elegido (si no, por su título). */ clave?: string; /** Un punto por día: la burbuja dice el día, sin hora. */ porDias?: boolean;
  /** Un rato, como un paseo: de su primer punto al último, por horas y sin botones; las líneas, sin puntos. */ rato?: boolean }) {
  const [elegido, setRango] = useRecuerda<number>(`grafica-${clave ?? titulo}`, 30, (d) => RANGOS.some(([n]) => n === d));
  const rango = fijo ?? elegido;
  const [ancho, setAncho] = useState(900);
  const [sobre, setSobre] = useState<number>();
  const caja = useRef<HTMLDivElement>(null);
  const id = useId().replace(/:/g, "");
  useEffect(() => {
    const el = caja.current;
    if (!el) return;
    const o = new ResizeObserver(([e]) => setAncho(Math.max(240, Math.round(e.contentRect.width))));
    o.observe(el);
    return () => o.disconnect();
  }, []);
  const ahora = Date.now() / 1000;
  const chico = ancho < 560;
  // La semana son 7 días enteros, hasta el final de hoy.
  const hoy = (porDias ? logica() : new Date()).setHours(0, 0, 0, 0) / 1000;
  const semana = rango === 7;
  const cuando = series.flatMap((s) => s.puntos.map((p) => p.ts));
  const desde = rato ? Math.min(...cuando) : semana ? hoy - 6 * DIA : rango ? ahora - rango * DIA : 0;
  const hasta = rato ? Math.max(...cuando, desde + 60) : semana ? hoy + DIA : ahora;
  const ven = series.map((s) => ({ ...s, linea: s.media ? suaviza(s.puntos) : s.puntos })).map((s) => {
    const dentro = (p: Punto) => p.ts >= desde;
    return { ...s, puntos: s.puntos.filter(dentro), linea: s.linea.filter(dentro) };
  });
  const todos = ven.flatMap((s) => s.puntos);
  const botones = fijo !== undefined || rato ? null : <div className="filtros">{RANGOS.map(([d, t]) => <button key={d} aria-pressed={rango === d} onClick={() => (setRango(d), setSobre(undefined))}>{t}</button>)}</div>;
  const leyenda = (series.length > 1 || ayuda) && (
    <p className="leyenda">{series.length > 1 && series.map((s) => <span key={s.nombre}><i style={{ background: s.color }} />{s.nombre}</span>)}{ayuda && <Info titulo={ayuda.titulo} texto={ayuda.texto} donde="arriba-dcha" />}</p>
  );
  if (!todos.length) return <div className="grafica" ref={caja}>{(botones || leyenda) && <div className="cab">{botones}{leyenda}</div>}<p className="soft vacia">No hay datos en este tiempo.</p></div>;

  // Tamaño de verdad, en píxeles: las rayas y las letras salen siempre igual de finas.
  const W = ancho;
  const H = chico ? 220 : 280;
  const conTexto = limites.some((l) => l.texto);
  const [L, R, A, B] = [chico ? 34 : 42, conTexto ? (chico ? 36 : 44) : 8, 12, 26];
  const vs = [...todos.map((p) => p.v), ...limites.filter((l) => !l.siCabe).map((l) => l.v)];
  let [lo, hi] = [Math.min(...vs), Math.max(...vs)];
  const aire = Math.max((hi - lo) * 0.15, decimales ? 0.5 : 4);
  [lo, hi] = [lo - aire, hi + aire];
  // Un rato no baja de cero si nada lo hace: no hay cuesta ni velocidad negativa.
  if (rato && Math.min(...vs) >= 0) lo = Math.max(lo, 0);
  const paso = [0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 25, 50].find((s) => (hi - lo) / s <= (chico ? 4 : 5)) ?? 100;
  const t0 = desde || Math.min(...todos.map((p) => p.ts)) - DIA / 2;
  const x = (t: number) => L + ((t - t0) / (hasta - t0)) * (W - L - R);
  const y = (v: number) => A + ((hi - v) / (hi - lo)) * (H - A - B);
  const marcas = Array.from({ length: 12 }, (_, i) => Math.ceil(lo / paso) * paso + i * paso).filter((v) => v < hi);
  const dec = paso < 0.5 ? 1 : paso < 1 ? 1 : 0;
  const dias = semana ? Array.from({ length: 7 }, (_, i) => hoy - (6 - i) * DIA) : [];
  const eje = semana || rato ? null : fechas(t0, hasta, W - L - R);
  const ejeHoras = rato ? minutos(t0, hasta, W - L - R) : [];
  const lim = limites.filter((l) => l.v > lo && l.v < hi);
  const camino = (p: Punto[]) => p.map((q, i) => `${i ? "L" : "M"}${x(q.ts).toFixed(1)} ${y(q.v).toFixed(1)}`).join("");
  // Un relleno suave debajo, solo con una serie: con dos se mezclarían.
  const relleno = ven.length === 1 && ven[0].linea.length > 1;

  // La burbuja: el día más cercano al puntero.
  const ts = [...new Set(todos.map((p) => p.ts))].sort((a, b) => a - b);
  const mueve = (e: PointerEvent<SVGSVGElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const px = ((e.clientX - r.left) / r.width) * W;
    let mejor = ts[0];
    for (const t of ts) if (Math.abs(x(t) - px) < Math.abs(x(mejor) - px)) mejor = t;
    setSobre(Math.abs(x(mejor) - px) < 60 ? mejor : undefined);
  };
  const enSobre = sobre !== undefined && ts.includes(sobre) ? sobre : undefined;
  const valores = enSobre === undefined ? [] : ven.flatMap((s) => {
    const p = s.puntos.find((q) => q.ts === enSobre);
    const m = s.media ? s.linea.find((q) => q.ts === enSobre) : undefined;
    return p ? [{ s, p, m }] : [];
  });
  const fmt = (v: number, u = unidad) => `${num(v, decimales)}${u && ` ${u}`}`;

  return (
    <div className="grafica" ref={caja}>
      {(botones || leyenda) && <div className="cab">{botones}{leyenda}</div>}
      <div className="lienzo">
        <svg viewBox={`0 0 ${W} ${H}`} width={W} height={H} role="img" aria-label={titulo} onPointerMove={mueve} onPointerDown={mueve} onPointerLeave={(e) => e.pointerType === "mouse" && setSobre(undefined)}>
          <defs>{relleno && <linearGradient id={`g${id}`} x1="0" x2="0" y1="0" y2="1"><stop offset="0" stopColor={ven[0].color} stopOpacity=".28" /><stop offset="1" stopColor={ven[0].color} stopOpacity="0" /></linearGradient>}</defs>
          {lim.filter((l) => l.zona).map((l) => <rect key={`z${l.v}`} className="zona" style={{ color: l.color }} x={L} y={A} width={W - L - R} height={y(l.v) - A} />)}
          {marcas.map((v) => <g key={v} className="rejilla"><path d={`M${L} ${y(v).toFixed(1)}H${W - R}`} /><text x={L - 8} y={y(v) + 4} textAnchor="end">{num(v, dec)}</text></g>)}
          {dias.map((t, i) => <text key={t} className="eje" x={x(t + DIA / 2)} y={H - 6} textAnchor="middle">{i === 6 ? "Hoy" : new Date(t * 1000).toLocaleDateString("es", { weekday: "short" }).replace(".", "")}</text>)}
          {eje && eje.l.map((t, i) => <text key={t} className="eje" x={x(t)} y={H - 6} textAnchor={i === 0 && x(t) - L < 30 ? "start" : "middle"}>{eje.meses ? new Date(t * 1000).toLocaleDateString("es", { month: "short" }).replace(".", "") : corta(t).replace(".", "")}</text>)}
          {ejeHoras.map((t, i) => <text key={t} className="eje" x={x(t)} y={H - 6} textAnchor={i === 0 && x(t) - L < 30 ? "start" : "middle"}>{hora(t)}</text>)}
          {lim.map((l) => <g key={l.v} className="limite" style={{ color: l.color ?? "var(--soft)" }}><path d={`M${L} ${y(l.v).toFixed(1)}H${W - R}`} />{l.texto && <text x={W - R + 6} y={y(l.v) + 4}>{l.texto}</text>}</g>)}
          {relleno && <path d={`${camino(ven[0].linea)}V${H - B}H${x(ven[0].linea[0].ts).toFixed(1)}Z`} fill={`url(#g${id})`} />}
          {ven.map((s) => (
            <g key={s.nombre} style={{ color: s.color }}>
              {s.linea.length > 1 && <path className="trazo" d={camino(s.linea)} />}
              {!rato && s.puntos.map((p, i) => <circle key={i} className={s.media ? "suelto" : "punto"} cx={x(p.ts)} cy={y(p.v)} r={s.media ? 2.5 : 3.5} />)}
            </g>
          ))}
          {enSobre !== undefined && <g className="guia-x"><path d={`M${x(enSobre).toFixed(1)} ${A}V${H - B}`} />{valores.map(({ s, p, m }) => <circle key={s.nombre} style={{ color: s.color }} cx={x(enSobre)} cy={y(m?.v ?? p.v)} r="5" />)}</g>}
        </svg>
        {enSobre !== undefined && valores.length > 0 && (
          <span className={`burbuja ${x(enSobre) > W * 0.7 ? "a-la-izq" : x(enSobre) < W * 0.3 ? "a-la-dcha" : ""}`} style={{ left: `${(x(enSobre) / W) * 100}%`, top: Math.max(0, Math.min(...valores.map(({ p, m }) => y(m?.v ?? p.v))) - 10) }}>
            <b>{rato ? hora(enSobre) : porDias ? logica(enSobre * 1000).toLocaleDateString("es", { weekday: "long", day: "numeric", month: "short" }).replace(/^./, (c) => c.toUpperCase()) : fechaHora(enSobre)}</b>
            {valores.map(({ s, p, m }) => <span key={s.nombre}>{valores.length > 1 && <i style={{ background: s.color }} />}{valores.length > 1 && `${s.nombre}: `}{fmt(p.v, s.unidad ?? unidad)}{m && Math.abs(m.v - p.v) >= 10 ** -decimales / 2 && <small> · tendencia {fmt(m.v)}</small>}</span>)}
          </span>
        )}
      </div>
    </div>
  );
}
