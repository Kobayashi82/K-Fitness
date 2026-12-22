import { type Agenda, COMO, type Como, cuanto, mediaPorDias, num, type Peso, type Plan, type Semana, type Tension, type User, usar, logica, type Comido, horaLogica, hoyIso } from "./api";
import Figura from "./Figura";
import { plato } from "./platos";

const DIA = 86400;

/** Cuánto ha cambiado la media de la última semana con datos respecto a la anterior. */
export function tendencia(pesos: Peso[]) {
  const fin = pesos.at(-1)?.timestamp;
  if (!fin) return null;
  const media = (de: number, a: number) => mediaPorDias(pesos.filter((p) => p.timestamp > fin - de * DIA && p.timestamp <= fin - a * DIA).map((p) => ({ ts: p.timestamp, v: p.weight })));
  const [ahora, antes] = [media(7, 0), media(14, 7)];
  return ahora !== null && antes !== null ? ahora - antes : null;
}

export default function Dia({ user, medir, comer, entrenar }: { user: User; medir: () => void; comer: () => void; entrenar: () => void }) {
  const { data: t } = usar<Tension>("get_pressure", { userId: user.id });
  const { data: s } = usar<Semana>("get_menu", { userId: user.id, offset: 0 });
  const { data: plan } = usar<Plan | null>("get_plan", { userId: user.id });
  const { data: a } = usar<Agenda | null>("get_agenda", { userId: user.id });
  const { data: pesos } = usar<Peso[]>("get_weights", { userId: user.id });
  const { data: comido } = usar<Comido[]>("get_eaten", { userId: user.id, day: hoyIso() });
  if (!t || !s || !pesos || !comido || plan === undefined || a === undefined) return null;
  const toca = plan?.days.find((x) => x.date === plan.today);
  const cardio = toca?.tasks.find((x) => !x.item);
  const d = logica();
  const manana = horaLogica() < 14;
  const hoy = s.meals.filter((m) => m.day === s.today && !m.skipped);
  const ten = tendencia(pesos);
  const pesado = pesos.some((p) => logica(p.timestamp * 1000).toDateString() === d.toDateString());
  // El peso solo vale por la mañana, en ayunas.
  const pesa = manana && !pesado;
  return (
    <div className="buenos">
      <div>
        <p className="soft">{d.toLocaleDateString("es", { weekday: "long", day: "numeric", month: "long" })}</p>
        <h1>{manana ? "Buenos días" : horaLogica() < 21 ? "Buenas tardes" : "Buenas noches"}, {user.name}</h1>
        <section>
          <h2>{t.due > 0 && pesa ? "Primero, la tensión y el peso" : t.due > 0 ? "Ahora toca la tensión" : pesa ? "Primero, el peso" : pesado ? "Ya te has medido" : "El peso, mañana"}</h2>
          <p className="soft">{t.due > 0 || pesa ? (manana ? "Después de ir al baño y antes de desayunar." : "Sentado y tranquilo, sin prisa.") : pesado ? "Por hoy no hay más que medir." : "Al levantarte, después de ir al baño y antes de desayunar."}</p>
          {(t.due > 0 || pesa) && <button className="go" onClick={medir}>{t.due > 0 && pesa ? "Tensión y peso" : pesa ? "Pesarme" : "Tomármela"}</button>}
        </section>
        <section>
          <h2>{!plan ? "Tu plan de ejercicio" : toca?.tasks.length ? `${a?.away ? "De viaje. Si te apetece" : "Hoy toca"}: ${toca.title.toLowerCase()}` : "Hoy, descanso"}</h2>
          {toca?.tasks.map((x) => <p key={x.kind} className="linea"><span>{x.name}</span><span className="soft">{x.done ? "Hecho" : x.item ? `${x.item.sets} series` : cuanto(x)}</span></p>)}
          <button className="enlace" onClick={entrenar}>{plan ? "Ver el plan" : "Prepararlo"}</button>
        </section>
        <section>
          <h2>Hoy comes</h2>
          {hoy.map((m) => {
            const ya = comido.filter((x) => x.meal === m.meal);
            const otra = ya.length > 0 && !ya.some((x) => x.planned);
            return <p key={m.meal} className="linea"><span>{otra ? ya.map((x) => x.name).join(", ") : plato(m).name}</span><span className="soft">{ya.length || m.done ? "Comido" : m.leftover_of ? "Sobras" : m.custom ? "" : `${m.minutes} min`}</span></p>;
          })}
          <button className="enlace" onClick={comer}>Ver el menú</button>
        </section>
        <section>
          <h2>Tu peso</h2>
          <p>{ten === null ? "Con un par de semanas de pesadas te diré hacia dónde va." : Math.abs(ten) < 0.1 ? "Igual que la semana anterior." : `${num(Math.abs(ten))} kg ${ten < 0 ? "menos" : "más"} que la semana anterior, de media.`}</p>
        </section>
      </div>
      <div className="escena"><Figura id={COMO[(cardio?.kind ?? "walk") as Como].figura} /></div>
    </div>
  );
}
