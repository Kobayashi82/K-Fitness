import { useState } from "react";
import { Cara, cara } from "./Avatares";
import { diaCorto, invoke, num, type User, usar } from "./api";

type Sem = { monday: string; activeDays: number; minutes: number; km: number; strength: number; routeKm: number; weight: number | null; pressure: [number, number] | null; sitting: number | null; longest: number; foodDays: number; kcal: number | null };
type Resumen = { last: Sem; before: Sem; goals: { id: string; title: string; icon: string }[]; streak: number; best: string; improve: string };

/** Cambio respecto a la semana anterior: «+2», «−0,4 kg»… `bueno`: si subir es bueno. */
function Cambio({ a, b, bueno, dec = 0, u = "" }: { a: number | null; b: number | null; bueno: boolean; dec?: number; u?: string }) {
  if (a === null || b === null || (!a && !b)) return null;
  const d = Math.round((a - b) * 10 ** dec) / 10 ** dec;
  if (!d) return <small className="soft"> (igual)</small>;
  return <small className={d > 0 === bueno ? "mejor" : "peor"}> ({d > 0 ? "+" : "−"}{num(Math.abs(d), dec)}{u})</small>;
}

/** El resumen de los lunes: la semana pasada, al lado de la anterior. Hasta que se le da a «Entendido». */
export default function ResumenSemana({ user }: { user: User }) {
  const { data: r, pedir } = usar<Resumen | null>("get_weekly", { userId: user.id }, 600000);
  if (!r) return null;
  const { last: l, before: b } = r;
  const domingo = new Date(`${l.monday}T12:00`);
  domingo.setDate(domingo.getDate() + 6);
  const fila = (t: string, v: React.ReactNode) => <p><span>{t}</span><b>{v}</b></p>;
  return (
    <>
    <div className="bloque resumen-semana">
      <h2>Tu semana <small className="soft">del {diaCorto(l.monday)} al {diaCorto(`${domingo.getFullYear()}-${String(domingo.getMonth() + 1).padStart(2, "0")}-${String(domingo.getDate()).padStart(2, "0")}`)}</small></h2>
      <div className="cifras">
        {fila("Días con ejercicio", <>{l.activeDays} de 7<Cambio a={l.activeDays} b={b.activeDays} bueno /></>)}
        {fila("Minutos", <>{l.minutes}<Cambio a={l.minutes} b={b.minutes} bueno /></>)}
        {fila("Kilómetros", <>{num(l.km)}{l.routeKm > 0 && <small className="soft"> ({num(l.routeKm)} en la ruta)</small>}</>)}
        {fila("Días de tabla", <>{l.strength}<Cambio a={l.strength} b={b.strength} bueno /></>)}
        {l.weight !== null && fila("Peso medio", <>{num(l.weight, 2)} kg<Cambio a={l.weight} b={b.weight} bueno={false} dec={2} u=" kg" /></>)}
        {l.pressure && fila("Tensión media", `${l.pressure[0]}/${l.pressure[1]}`)}
        {l.sitting !== null && fila("Sentado al día", <>{num(l.sitting)} h<Cambio a={l.sitting} b={b.sitting} bueno={false} dec={1} u=" h" /></>)}
        {l.sitting !== null && fila("Rato más largo sentado", `${l.longest} min`)}
        {fila("Días apuntando la comida", <>{l.foodDays} de 7{l.kcal !== null && <small className="soft"> ({l.kcal} kcal de media)</small>}</>)}
      </div>
      {r.goals.length > 0 && <p className="logros-semana">{r.goals.map((g) => <span key={g.id} title={g.title}>{g.icon} {g.title}</span>)}</p>}
      <p><b>Lo mejor:</b> {r.best}</p>
      <p><b>Para esta semana:</b> {r.improve}</p>
      <button className="go b" onClick={() => invoke("weekly_seen", { userId: user.id, monday: l.monday }).then(pedir)}>Entendido</button>
    </div>
    <VuestraSemana user={user} />
    </>
  );
}

type Logro = { icon: string; title: string };
type Semana = {
  monday: string; groups: { id: string; name: string }[];
  me: { km: number; goals: Logro[]; icon: string; photo: string | null };
  people: { id: string; name: string; icon: string; photo: string | null; groups: string[]; km: number | null; goals: Logro[]; road: null | { to: string; closer: number; left: number; phase: string; met: boolean; back: boolean } }[];
};

/** «Vuestra semana»: el duelo, los km entre todos, los caminos y los logros de cada uno. Se cierra con «Tu semana». */
function VuestraSemana({ user }: { user: User }) {
  const { data: d } = usar<Semana>("get_week_together", { userId: user.id }, 600000);
  const [grupo, setGrupo] = useState(sessionStorage.getItem("grupo") ?? "");
  if (!d || !d.people.length) return null;
  const grupos = d.groups.filter((g) => d.people.some((p) => p.groups.includes(g.id)));
  const g = grupos.find((x) => x.id === grupo);
  const gente = g ? d.people.filter((p) => p.groups.includes(g.id)) : d.people;
  const todos = [{ id: "yo", name: "Tú", icon: d.me.photo || d.me.icon, km: d.me.km, goals: d.me.goals }, ...gente.map((p) => ({ ...p, icon: cara(p) }))];
  // Solo quien anduvo algo: con 0 km no se sube al podio.
  const duelo = todos.filter((x) => (x.km ?? 0) > 0.05).sort((a, b) => b.km! - a.km!);
  const puesto = duelo.findIndex((x) => x.id === "yo");
  const MEDALLAS = ["🥇", "🥈", "🥉"];
  const km = (n: number) => (n >= 100 ? `${Math.round(n).toLocaleString("es")} km` : `${num(n)} km`);
  const caminos = gente.filter((p) => p.road && (p.road.closer > 0.05 || p.road.met || p.road.back));
  const logros = todos.filter((x) => x.goals.length);
  return (
    <div className="bloque resumen-semana vuestra-semana">
      <h2>Vuestra semana</h2>
      {grupos.length > 1 && <div className="filtros" role="group" aria-label="Grupo">{[{ id: "", name: "Todos" }, ...grupos].map((x) => <button key={x.id} aria-pressed={(g?.id ?? "") === x.id} onClick={() => (sessionStorage.setItem("grupo", x.id), setGrupo(x.id))}>{x.name}</button>)}</div>}
      {duelo.length > 0 && <>
        <div className="podio">{duelo.slice(0, 3).map((x, i) => <p key={x.id}><span className="medalla" aria-hidden>{MEDALLAS[i]}</span><Cara icono={x.icon} /> <b>{x.name}</b> <span className="num">{km(x.km!)}</span></p>)}</div>
        {puesto > 2 && <p className="soft">Tú quedaste {puesto + 1}.º, con {km(d.me.km)}.</p>}
        {puesto < 0 && <p className="soft">Tú no anduviste la semana pasada.</p>}
      </>}
      <p><b>Entre todos:</b> {km(duelo.reduce((t, x) => t + (x.km ?? 0), 0))}</p>
      {caminos.length > 0 && <div className="caminos-semana">{caminos.map((p) => {
        const r = p.road!;
        return <p key={p.id}><Cara icono={cara(p)} /> {r.met ? <b>¡Te juntaste con {p.name}! Ahora, de vuelta a casa.</b> : r.back ? <b>{p.name} y tú volvisteis a casa: ida y vuelta.</b> : r.phase === "hecho" ? <>Con {p.name}, ida y vuelta hecha.</> : <>Con {p.name}, {km(r.closer)} más cerca: {r.phase === "vuelta" ? "de vuelta, os faltan" : "os faltan"} {km(r.left)}.</>}</p>;
      })}</div>}
      {logros.length > 0 && <div className="logros-de-todos">{logros.map((x) => <p key={x.id}><Cara icono={x.icon} /> <b>{x.name}:</b> {x.goals.slice(0, 6).map((l, i) => <span key={i} className="logro-chico" title={l.title}>{l.icon} {l.title}</span>)}{x.goals.length > 6 && <span className="soft">y {x.goals.length - 6} más</span>}</p>)}</div>}
    </div>
  );
}
