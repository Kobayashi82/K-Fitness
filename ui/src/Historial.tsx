import { useState } from "react";
import { type Ejercicio, invoke, num, rato, type User, usar } from "./api";
import Borrar from "./Borrar";
import Grafica from "./Grafica";

type Hecho = { id: number; kind: string; ts: number; seconds: number; meters: number | null; resistance: number | null; sets: number[] };
const OTROS: Record<string, string> = { walk: "Caminar", run: "Correr", bike: "Bicicleta" };
const DIA = 86400000;

export function Pestanas({ en, ver }: { en: "historial" | "peso" | "tension"; ver: (v: "historial" | "peso" | "tension") => void }) {
  return (
    <div className="filtros pestanas" role="tablist" aria-label="Historial">
      {([["historial", "Ejercicio"], ["peso", "Peso y báscula"], ["tension", "Tensión"]] as const).map(([v, t]) => <button key={v} role="tab" aria-selected={v === en} aria-pressed={v === en} onClick={() => ver(v)}>{t}</button>)}
    </div>
  );
}

const lunes = (d: Date) => {
  const x = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  x.setDate(x.getDate() - ((x.getDay() + 6) % 7));
  return x;
};

export default function Historial({ user }: { user: User }) {
  const { data: l, pedir } = usar<Hecho[]>("get_history", { userId: user.id });
  const { data: ej } = usar<Ejercicio[]>("get_exercises");
  const [cual, setCual] = useState("");
  const [todos, setTodos] = useState(false);
  if (!l || !ej) return null;
  const de = new Map(ej.map((e) => [e.id, e]));
  const nombre = (k: string) => de.get(k)?.name ?? OTROS[k] ?? k;
  const cardio = (k: string) => k in OTROS || !!de.get(k)?.cardio;
  const visto = l.filter((h) => !cual || h.kind === cual);

  // Las 12 últimas semanas, de la más antigua a esta.
  const hoy = lunes(new Date());
  const semanas = Array.from({ length: 12 }, (_, i) => {
    const desde = new Date(hoy);
    desde.setDate(desde.getDate() - 7 * (11 - i));
    const fin = new Date(desde);
    fin.setDate(fin.getDate() + 7);
    const suyos = l.filter((h) => h.ts * 1000 >= +desde && h.ts * 1000 < +fin);
    const min = (c: boolean) => suyos.filter((h) => cardio(h.kind) === c).reduce((t, h) => t + h.seconds / 60, 0);
    return { desde, c: min(true), f: min(false), km: suyos.reduce((t, h) => t + (h.kind === "bike" ? 0 : (h.meters ?? 0) / 1000), 0), dias: new Set(suyos.map((h) => new Date(h.ts * 1000).toDateString())).size };
  });
  const esta = semanas[11];
  const max = Math.max(150, ...semanas.map((s) => s.c + s.f));
  const e = de.get(cual);
  const dias = new Map<string, Hecho[]>();
  for (const h of visto) {
    const k = new Date(h.ts * 1000).toLocaleDateString("es", { weekday: "long", day: "numeric", month: "long" });
    dias.set(k, [...(dias.get(k) ?? []), h]);
  }
  const detalle = (h: Hecho) => (h.sets.length ? `${h.sets.join(", ")}${de.get(h.kind)?.unit === "seconds" ? " s" : ""}` : [h.meters && `${num(h.meters / 1000)} km`, rato(h.seconds), h.resistance && `resistencia ${h.resistance}`].filter(Boolean).join(", "));
  return (
    <>
      <h1>Ejercicio</h1>
      {l.length === 0 ? <p className="baja">Aquí irá saliendo todo lo que hagas: ejercicios, cinta y bici.</p> : (
        <>
          <div className="cuerpo">
            {[["Esta semana", rato((esta.c + esta.f) * 60)], ["Días activos", `${esta.dias} de 7`], ["Andado esta semana", `${num(esta.km)} km`], ["En total", `${l.length} ${l.length === 1 ? "actividad" : "actividades"}`]].map(([n, v]) => <div key={n}><p className="soft">{n}</p><p className="num">{v}</p></div>)}
          </div>
          <h2 className="sep">Minutos por semana</h2>
          <p className="leyenda"><i className="tramo f" /> Fuerza <i className="tramo c" /> Cardio</p>
          <div className="columnas" role="img" aria-label={`Minutos de las 12 últimas semanas. Esta, ${Math.round(esta.c + esta.f)}`}>
            <span className="meta" style={{ bottom: `${(150 / max) * 100}%` }}><small>150 min</small></span>
            {semanas.map((s) => (
              <div key={+s.desde} title={`Semana del ${s.desde.toLocaleDateString("es", { day: "numeric", month: "short" })}: ${Math.round(s.c + s.f)} min`}>
                {s.c + s.f >= 1 && <small>{Math.round(s.c + s.f)}</small>}<i className="f" style={{ height: `${(s.f / max) * 100}%` }} /><i className="c" style={{ height: `${(s.c / max) * 100}%` }} />
              </div>
            ))}
          </div>
          <p className="columnas-pie soft"><span>{semanas[0].desde.toLocaleDateString("es", { day: "numeric", month: "short" })}</span><span>Esta semana</span></p>

          <div className="cab sep"><h2>{cual ? nombre(cual) : "Todo lo que has hecho"}</h2>
            <select aria-label="Qué ejercicio" value={cual} onChange={(x) => setCual(x.target.value)}><option value="">Todo</option>{[...new Set(l.map((h) => h.kind))].sort((a, b) => nombre(a).localeCompare(nombre(b))).map((k) => <option key={k} value={k}>{nombre(k)}</option>)}</select></div>
          {cual && (
            <Grafica titulo={`Evolución: ${nombre(cual)}`} decimales={e ? 0 : 1}
              series={[{ nombre: nombre(cual), color: cardio(cual) ? "#f8cc4a" : "#ff8350", puntos: [...visto].reverse().map((h) => ({ ts: h.ts, v: e ? h.sets.reduce((a, b) => a + b, 0) : h.meters ? h.meters / 1000 : h.seconds / 60 })) }]} />
          )}
          {cual && <p className="soft nota">{e ? (e.unit === "reps" ? "Repeticiones en total, cada vez." : "Segundos en total, cada vez.") : "Kilómetros cada vez."}</p>}
          {[...dias].slice(0, todos ? undefined : 14).map(([d, hs]) => (
            <section key={d} className="dia-hecho"><h3>{d[0].toUpperCase() + d.slice(1)}</h3>
              {hs.map((h) => <p key={h.id} className="linea con-borrar"><span>{nombre(h.kind)}</span><b>{detalle(h)}</b><span /><Borrar que={`${nombre(h.kind)}, ${d}`} si={() => invoke("delete_activity", { userId: user.id, id: h.id }).then(pedir)} /></p>)}
            </section>
          ))}
          {!todos && dias.size > 14 && <button className="go b" onClick={() => setTodos(true)}>Ver los {dias.size - 14} días anteriores</button>}
          {l.length > 0 && l.at(-1)!.ts * 1000 < Date.now() - 84 * DIA && <p className="soft nota">La gráfica enseña 12 semanas; la lista, todo.</p>}
        </>
      )}
    </>
  );
}
