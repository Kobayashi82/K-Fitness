import { diaDe, type Item, type Plan, type Tarea } from "./api";
import Figura from "./Figura";

const detalle = (t: Tarea) => (t.item ? `${t.item.sets} × ${t.item.amount}${t.reps ? "" : " s"}` : `${t.minutes} min`);
const tipo = (t: Tarea) => (t.item && !["marcha", "escalador", "boxeo"].includes(t.kind) ? "f" : "c");

/** Sin saber cómo está la persona, no se propone nada. */
export function Primero({ empezar }: { empezar: () => void }) {
  return (
    <section className="toca primero">
      <Figura id="sentarse" />
      <div>
        <h2>Primero, vamos a ver cómo estás</h2>
        <p>Unas preguntas y unas pruebas cortas, para que el plan no sea ni demasiado fácil ni demasiado duro. Se tarda unos 10 minutos.</p>
        <div className="fila"><button className="go" onClick={empezar}>Empezar</button></div>
      </div>
    </section>
  );
}

/** Lo que toca hoy, con un botón para empezar los ejercicios que queden. */
export function Hoy({ plan, empezar, caminar }: { plan: Plan; empezar: (i: Item[]) => void; caminar: () => void }) {
  const d = plan.days.find((x) => x.date === plan.today);
  if (!d)
    return <section className="toca"><h2>Empiezas el {diaDe(plan.days[0].date).toLowerCase()}</h2><p className="soft">Hoy, descanso. Si te apetece, un paseo tranquilo.</p></section>;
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
              <Figura id={t.item ? t.kind : "cinta"} /><b>{t.name}</b><span className="soft">{t.done ? "Hecho" : detalle(t)}</span>
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

/** La semana: una calle por día. Pintado, lo hecho; con borde, lo pendiente. */
export function Semana({ plan, asistente }: { plan: Plan; asistente: () => void }) {
  return (
    <>
      <h2 className="sep">Tu plan, semana {plan.number}{plan.easy ? " (más suave, para recuperar)" : ""}</h2>
      <p className="soft nota">Sube poco a poco, y solo cuando cumples la semana. Caminar se puede repartir en ratos.{plan.fitness.gentle && " Ahora es muy suave a propósito: cuando lo consultes con tu médico, repite las preguntas."}</p>
      {plan.retest ? <p className="ojo">Han pasado 4 semanas. <button className="enlace dentro" onClick={asistente}>Repite las pruebas</button> para ver cuánto has mejorado y ajustar el plan.</p> : <button className="enlace" onClick={asistente}>Repetir las preguntas y las pruebas</button>}
      <p className="leyenda"><i className="tramo f" /> Fuerza <i className="tramo c" /> Cardio <i className="tramo pend" /> Sin pintar, pendiente</p>
      <div className="calles plan">
        {plan.days.map((d, i) => (
          <div key={d.date} className={`calle ${d.date === plan.today ? "hoyd" : ""}`}>
            <b className="num">{i + 1}</b><h2>{diaDe(d.date)}</h2>
            <div className="tramos">
              {d.tasks.length === 0 && <span className="soft">{d.date < plan.fitness.date ? "Antes de empezar" : "Descanso"}</span>}
              {d.tasks.map((t) => <span key={t.kind} className={`tramo ${tipo(t)} ${t.done ? "" : "pend"}`}>{t.name}, {detalle(t)}</span>)}
            </div>
          </div>
        ))}
      </div>
    </>
  );
}
