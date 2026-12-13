import { useState } from "react";
import { num } from "./api";

type Punto = { ts: number; v: number };
type Serie = { nombre: string; color: string; puntos: Punto[]; /** Línea con la media de los 7 días anteriores, en vez de unir los puntos. */ media?: boolean };
const DIA = 86400;
const RANGOS = [[30, "Un mes"], [90, "3 meses"], [0, "Todo"]] as const;

/** Media de los 7 días que acaban en cada punto: la tendencia, sin los saltos de cada día. */
const suaviza = (p: Punto[]) => p.map((x) => {
  const v = p.filter((y) => y.ts > x.ts - 7 * DIA && y.ts <= x.ts);
  return { ts: x.ts, v: v.reduce((a, y) => a + y.v, 0) / v.length };
});

export default function Grafica({ series, limites = [], decimales = 0, titulo }: { series: Serie[]; limites?: { v: number; texto: string }[]; decimales?: number; titulo: string }) {
  const [rango, setRango] = useState<number>(30);
  const ahora = Date.now() / 1000;
  const ven = series.map((s) => ({ ...s, linea: s.media ? suaviza(s.puntos) : s.puntos })).map((s) => {
    const dentro = (p: Punto) => !rango || p.ts > ahora - rango * DIA;
    return { ...s, puntos: s.puntos.filter(dentro), linea: s.linea.filter(dentro) };
  });
  const todos = ven.flatMap((s) => s.puntos);
  const W = 1000;
  const H = 330;
  const [L, R, A, B] = [64, 18, 20, 40];
  const botones = <div className="filtros">{RANGOS.map(([d, t]) => <button key={d} aria-pressed={rango === d} onClick={() => setRango(d)}>{t}</button>)}</div>;
  if (!todos.length) return <div className="grafica">{botones}<p className="soft">No hay datos en este tiempo.</p></div>;

  const vs = [...todos.map((p) => p.v), ...limites.map((l) => l.v)];
  let [lo, hi] = [Math.min(...vs), Math.max(...vs)];
  const aire = Math.max((hi - lo) * 0.12, decimales ? 0.6 : 4);
  [lo, hi] = [lo - aire, hi + aire];
  const paso = [0.5, 1, 2, 5, 10, 20, 50].find((s) => (hi - lo) / s <= 5) ?? 100;
  const t0 = rango ? ahora - rango * DIA : Math.min(...todos.map((p) => p.ts)) - DIA / 2;
  const x = (t: number) => L + ((t - t0) / (ahora - t0)) * (W - L - R);
  const y = (v: number) => A + ((hi - v) / (hi - lo)) * (H - A - B);
  const marcas = Array.from({ length: 8 }, (_, i) => Math.ceil(lo / paso) * paso + i * paso).filter((v) => v < hi);
  const dia = (t: number) => new Date(t * 1000).toLocaleDateString("es", { day: "numeric", month: "short" });
  return (
    <div className="grafica">
      <div className="cab">{botones}{series.length > 1 && <p className="leyenda">{series.map((s) => <span key={s.nombre}><i style={{ background: s.color }} />{s.nombre}</span>)}</p>}</div>
      <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={titulo}>
        {marcas.map((v) => <g key={v}><path d={`M${L} ${y(v)}H${W - R}`} stroke="#f5f1e4" strokeWidth="2" opacity=".22" /><text x={L - 10} y={y(v) + 6} textAnchor="end">{num(v, paso < 1 ? 1 : 0)}</text></g>)}
        {limites.map((l) => <g key={l.v}><path d={`M${L} ${y(l.v)}H${W - R}`} stroke="#f8cc4a" strokeWidth="3" strokeDasharray="4 9" strokeLinecap="round" /><text x={W - R} y={y(l.v) - 8} textAnchor="end" style={{ fill: "#f8cc4a" }}>{l.texto}</text></g>)}
        {ven.map((s) => (
          <g key={s.nombre}>
            <path d={s.linea.map((p, i) => `${i ? "L" : "M"}${x(p.ts).toFixed(1)} ${y(p.v).toFixed(1)}`).join("")} fill="none" stroke={s.color} strokeWidth="6" strokeLinejoin="round" strokeLinecap="round" />
            {s.puntos.map((p, i) => <circle key={i} cx={x(p.ts)} cy={y(p.v)} r={s.media ? 5 : 7} fill={s.color} opacity={s.media ? 0.55 : 1}><title>{`${dia(p.ts)}: ${num(p.v, decimales)}`}</title></circle>)}
          </g>
        ))}
        <text x={L} y={H - 8}>{dia(t0)}</text><text x={W - R} y={H - 8} textAnchor="end">Hoy</text>
      </svg>
    </div>
  );
}
