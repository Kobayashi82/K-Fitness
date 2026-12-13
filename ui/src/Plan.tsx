import { diaDe, type Item, type Plan, type Tarea } from "./api";
import Figura from "./Figura";

export const detalle = (t: Tarea, reps: boolean) => (t.item ? `${t.item.sets} × ${t.item.amount}${reps ? "" : " s"}` : `${t.minutes} min`);
const esReps = (t: Tarea) => !["plancha", "marcha", "pared", "escalador"].includes(t.kind);
const tipo = (t: Tarea) => (t.item && t.kind !== "marcha" && t.kind !== "escalador" ? "f" : "c");

/** Lo que toca hoy, con un botón para empezar los ejercicios que queden. */
export function Hoy({ plan, empezar, caminar }: { plan: Plan; empezar: (i: Item[]) => void; caminar: () => void }) {
  const d = plan.days.find((x) => x.date === plan.today);
  if (!d) return null;
  const faltan = d.tasks.filter((t) => t.item && !t.done).map((t) => t.item!);
  const hechas = d.tasks.filter((t) => t.done).length;
  return (
    <section className="toca">
      <div className="cab">
        <div>
          <h2>{d.tasks.length === 0 ? "Hoy, descanso" : `Hoy toca: ${d.title.toLowerCase()}`}</h2>
          <p className="soft">{d.tasks.length === 0 ? "El cuerpo también mejora descansando. Si te apetece, un paseo tranquilo." : hechas === d.tasks.length ? "Ya lo has hecho todo. Muy bien." : `${hechas} de ${d.tasks.length} hechos`}</p>
        </div>
        {faltan.length > 0 && <button className="go" onClick={() => empezar(faltan)}>{hechas ? "Seguir con los ejercicios" : "Empezar los ejercicios"}</button>}
      </div>
      {d.tasks.length > 0 && (
        <div className="fichas">
          {d.tasks.map((t) => (
            <button key={t.kind} className={t.done ? "lista" : ""} onClick={() => (t.item ? empezar([t.item]) : caminar())}>
              <Figura id={t.item ? t.kind : "cinta"} /><b>{t.name}</b><span className="soft">{t.done ? "Hecho" : detalle(t, esReps(t))}</span>
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

/** La semana: una calle por día. Pintado, lo hecho; con borde, lo pendiente. */
export function Semana({ plan }: { plan: Plan }) {
  return (
    <>
      <h2 className="sep">Tu plan, semana {plan.number}{plan.easy ? " (más suave, para recuperar)" : ""}</h2>
      <p className="soft nota">Sube poco a poco, y solo cuando cumples la semana. Caminar se puede repartir en ratos.</p>
      <div className="calles plan">
        {plan.days.map((d, i) => (
          <div key={d.date} className={`calle ${d.date === plan.today ? "hoyd" : ""}`}>
            <b className="num">{i + 1}</b><h2>{diaDe(d.date)}</h2>
            <div className="tramos">
              {d.tasks.length === 0 && <span className="soft">Descanso</span>}
              {d.tasks.map((t) => <span key={t.kind} className={`tramo ${tipo(t)} ${t.done ? "" : "pend"}`}>{t.name}, {detalle(t, esReps(t))}</span>)}
            </div>
          </div>
        ))}
      </div>
    </>
  );
}
