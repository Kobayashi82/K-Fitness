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
  );
}
