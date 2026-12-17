import { useState } from "react";
import { Elegir } from "./Combo";
import { type Ejercicio, invoke, num, OTROS, rato, type User, usar, logica } from "./api";
import Borrar from "./Borrar";
import Grafica from "./Grafica";

type Hecho = { id: number; kind: string; ts: number; seconds: number; meters: number | null; incline: number | null; resistance: number | null; sets: number[]; source: string; route: string | null; played: number; kcal: number | null };
type Rutas = { routes: { id: string; name: string }[] };
const DIA = 86400000;

const lunes = (d: Date) => {
  const x = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  x.setDate(x.getDate() - ((x.getDay() + 6) % 7));
  return x;
};

export default function Historial({ user }: { user: User }) {
  const { data: l, pedir } = usar<Hecho[]>("get_history", { userId: user.id });
  const { data: ej } = usar<Ejercicio[]>("get_exercises");
  const { data: rutas } = usar<Rutas>("get_route", { userId: user.id });
  const [cual, setCual] = useState("");
  const [todos, setTodos] = useState(false);
  if (!l || !ej) return null;
  const de = new Map(ej.map((e) => [e.id, e]));
  const nombre = (k: string) => de.get(k)?.name ?? OTROS[k] ?? k;
  const cardio = (k: string) => k in OTROS || !!de.get(k)?.cardio;
  const visto = l.filter((h) => !cual || h.kind === cual);

  // Las 12 últimas semanas, de la más antigua a esta.
  const hoy = lunes(logica());
  const semanas = Array.from({ length: 12 }, (_, i) => {
    const desde = new Date(hoy);
    desde.setDate(desde.getDate() - 7 * (11 - i));
    const fin = new Date(desde);
    fin.setDate(fin.getDate() + 7);
    const suyos = l.filter((h) => h.ts * 1000 >= +desde && h.ts * 1000 < +fin);
    const min = (c: boolean) => suyos.filter((h) => cardio(h.kind) === c).reduce((t, h) => t + h.seconds / 60, 0);
    return { desde, c: min(true), f: min(false), km: suyos.reduce((t, h) => t + (h.kind === "bike" ? 0 : (h.meters ?? 0) / 1000), 0), bici: suyos.filter((h) => h.kind === "bike").reduce((t, h) => t + h.seconds / 60, 0), dias: new Set(suyos.map((h) => new Date(h.ts * 1000).toDateString())).size };
  });
  const esta = semanas[11];
  const max = Math.max(150, ...semanas.map((s) => s.c + s.f));
  const e = de.get(cual);
  const dias = new Map<string, Hecho[]>();
  for (const h of visto) {
    const k = new Date(h.ts * 1000).toLocaleDateString("es", { weekday: "long", day: "numeric", month: "long" });
    dias.set(k, [...(dias.get(k) ?? []), h]);
  }
  const unidad = (h: Hecho) => (de.get(h.kind)?.unit === "seconds" ? "segundos" : "repeticiones");
  const suma = (v: number[]) => v.reduce((a, b) => a + b, 0);
  /** Lo principal, en grande. */
  const detalle = (h: Hecho) => (h.sets.length ? `${suma(h.sets)} ${unidad(h)}` : [h.meters && `${num(h.meters / 1000, 2)} km`, rato(h.seconds)].filter(Boolean).join(", "));
  /** Todo lo demás que se sepa. */
  const mas = (h: Hecho) => {
    const m = h.meters ?? 0;
    const ruta = rutas?.routes.find((r) => r.id === h.route)?.name;
    return [
      new Date(h.ts * 1000).toLocaleTimeString("es", { hour: "2-digit", minute: "2-digit" }),
      h.sets.length > 0 && `${h.sets.length} ${h.sets.length === 1 ? "serie" : "series"} (${h.sets.join(", ")})`,
      h.sets.length > 0 && rato(h.seconds),
      m > 0 && h.seconds > 0 && `${num((m / h.seconds) * 3.6)} km/h de media`,
      !!h.incline && m > 0 && `cuesta media del ${num(h.incline)} %, ${Math.round((m * h.incline) / 100)} m de subida`,
      h.kcal && `${Math.round(h.kcal)} kcal`,
      h.resistance && `resistencia ${h.resistance}`,
      ruta && `ruta ${ruta}`,
      h.played > 0 && (h.played >= m * 0.95 ? "jugando" : `${num(h.played / 1000, 2)} km jugando`),
      h.source === "treadmill" ? "en la cinta" : h.kind in OTROS && "apuntado a mano",
    ].filter(Boolean).join(" · ");
  };
  const delDia = (hs: Hecho[]) => [rato(suma(hs.map((h) => h.seconds))), suma(hs.map((h) => (h.kind === "bike" ? 0 : h.meters ?? 0))) > 0 && `${num(suma(hs.map((h) => (h.kind === "bike" ? 0 : h.meters ?? 0))) / 1000, 2)} km`, suma(hs.map((h) => h.kcal ?? 0)) > 0 && `${Math.round(suma(hs.map((h) => h.kcal ?? 0)))} kcal`].filter(Boolean).join(", ");
  return (
    <>
      <h1>Historial</h1>
      {l.length === 0 ? <p className="baja">Aquí irá saliendo todo lo que hagas: ejercicios, cinta y bici.</p> : (
        <>
          <div className="cuerpo">
            {[["Esta semana", rato((esta.c + esta.f) * 60)], ["Días activos", `${esta.dias} de 7`], ["Andado esta semana", `${num(esta.km)} km`], ["Bici esta semana", rato(esta.bici * 60)], ["En total", `${l.length} ${l.length === 1 ? "actividad" : "actividades"}`]].map(([n, v]) => <div key={n}><p className="soft">{n}</p><p className="num">{v}</p></div>)}
          </div>
          <h2 className="sep">Minutos por semana</h2>
          <div className="bloque">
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
          </div>

          <div className="cab sep"><h2>{cual ? nombre(cual) : "Todo lo que has hecho"}</h2>
            <Elegir etiqueta="Qué ejercicio" valor={cual} cambia={setCual} opciones={[{ valor: "", texto: "Todo" }, ...[...new Set(l.map((h) => h.kind))].sort((a, b) => nombre(a).localeCompare(nombre(b))).map((k) => ({ valor: k, texto: nombre(k) }))]} /></div>
          {cual && (
            <Grafica titulo={`Evolución: ${nombre(cual)}`} decimales={e ? 0 : 1}
              series={[{ nombre: nombre(cual), color: cardio(cual) ? "var(--cardio)" : "var(--fuerza)", puntos: [...visto].reverse().map((h) => ({ ts: h.ts, v: e ? h.sets.reduce((a, b) => a + b, 0) : h.meters ? h.meters / 1000 : h.seconds / 60 })) }]} />
          )}
          {cual && <p className="soft nota">{e ? (e.unit === "reps" ? "Repeticiones en total, cada vez." : "Segundos en total, cada vez.") : "Kilómetros cada vez."}</p>}
          {[...dias].slice(0, todos ? undefined : 14).map(([d, hs]) => (
            <section key={d} className="dia-hecho"><h3>{d[0].toUpperCase() + d.slice(1)}{hs.length > 1 && <span> {delDia(hs)}</span>}</h3>
              {hs.map((h) => <p key={h.id} className="linea con-borrar"><span>{nombre(h.kind)}<small className="soft">{mas(h)}</small></span><b>{detalle(h)}</b><span /><Borrar que={`${nombre(h.kind)}, ${d}`} si={() => invoke("delete_activity", { userId: user.id, id: h.id }).then(pedir)} /></p>)}
            </section>
          ))}
          {!todos && dias.size > 14 && <button className="go b" onClick={() => setTodos(true)}>Ver los {dias.size - 14} días anteriores</button>}
          {l.length > 0 && l.at(-1)!.ts * 1000 < Date.now() - 84 * DIA && <p className="soft nota">La gráfica enseña 12 semanas; la lista, todo.</p>}
        </>
      )}
    </>
  );
}
