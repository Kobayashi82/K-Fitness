import { type FormEvent, useState } from "react";
import { type Agenda, ahoraMin, diaDe, frase, hora, invoke, type Item, type Plan, type Rato, type Tarea } from "./api";
import Figura from "./Figura";

const detalle = (t: Tarea) => (t.item ? `${t.item.sets} × ${t.item.amount}${t.reps ? "" : " s"}` : `${t.minutes} min`);
const tipo = (t: Tarea) => (t.cardio ? "c" : "f");

/** Sin saber cómo está la persona, no se propone nada. */
export function Primero({ empezar }: { empezar: () => void }) {
  return (
    <section className="toca primero">
      <Figura id="boxeo" />
      <div>
        <h2>Primero, vamos a ver cómo estás</h2>
        <p>Unas preguntas y unas pruebas cortas, para que el plan no sea ni demasiado fácil ni demasiado duro. Se tarda unos 10 minutos.</p>
        <div className="fila"><button className="go" onClick={empezar}>Empezar</button></div>
      </div>
    </section>
  );
}

/** Lo que toca hoy: cada rato por separado, con su hora y su botón. En la fuerza, uno suelto también se puede hacer. */
export function Hoy({ user, plan, agenda, empezar, caminar, cambiado }: { user: number; plan: Plan; agenda: Agenda | null | undefined; empezar: (i: Item[]) => void; caminar: () => void; cambiado: () => void }) {
  const d = plan.days.find((x) => x.date === plan.today);
  if (!d)
    return <section className="toca"><h2>Empiezas el {diaDe(plan.days[0].date).toLowerCase()}</h2><p className="soft">Hoy, descanso. Si te apetece, un paseo tranquilo.</p></section>;
  if (!d.tasks.length) return <section className="toca"><h2>Hoy, descanso</h2><p className="soft">El cuerpo también mejora descansando. Si te apetece, un paseo tranquilo.</p></section>;
  const ratos = agenda?.slots ?? [];
  return (
    <>
      {ratos.map((r) => <RatoPlan key={r.id} user={user} r={r} tareas={d.tasks} empezar={empezar} caminar={caminar} cambiado={cambiado} />)}
    </>
  );
}

function RatoPlan({ user, r, tareas, empezar, caminar, cambiado }: { user: number; r: Rato; tareas: Tarea[]; empezar: (i: Item[]) => void; caminar: () => void; cambiado: () => void }) {
  const cinta = r.id === "cinta";
  const suyas = cinta ? tareas.filter((t) => !t.item) : tareas.filter((t) => t.item && r.items.some((i) => i.exercise === t.kind));
  const [at, setAt] = useState<string>();
  const [msg, setMsg] = useState("");
  const cambia = (e: FormEvent) => {
    e.preventDefault();
    const [h, m] = at!.split(":").map(Number);
    invoke("agenda_do", { userId: user, what: "later", id: r.id, at: h * 60 + m }).then(() => (setAt(undefined), setMsg(""), cambiado()), (x) => setMsg(frase(String(x))));
  };
  return (
    <section className={`toca rato-plan ${cinta ? "es-cinta" : "es-fuerza"}`}>
      <div className="cab">
        <div>
          <h2>{r.name}{r.done ? ", hecho" : r.skip ? ", hoy no" : ""}</h2>
          <p className="soft">
            {r.done ? "Muy bien." : `A las ${hora(r.at)}. ${cinta ? `${r.minutes} minutos.` : `Unos ${r.minutes} minutos, alternando los ejercicios: primero los de pie, luego los de suelo.`}`}{" "}
            {!r.done && (at === undefined ? <button className="enlace dentro" onClick={() => setAt(hora(Math.max(r.at, ahoraMin() + 15)))}>Otra hora</button> : null)}
          </p>
          {at !== undefined && <form className="fila" onSubmit={cambia}><input type="time" aria-label="Nueva hora" value={at} onChange={(e) => setAt(e.target.value)} /><button className="go b">Cambiar</button><button type="button" className="enlace dentro" onClick={() => setAt(undefined)}>Cancelar</button></form>}
          {msg && <p className="error">{msg}</p>}
        </div>
        {!r.done && (cinta ? <button className="go" onClick={caminar}>Empezar la cinta</button> : r.left.length > 0 && <button className="go" onClick={() => empezar(r.left)}>{r.left.length < r.items.length ? "Seguir" : "Empezar la sesión"}</button>)}
      </div>
      <div className="fichas">
        {suyas.map((t) => (
          <button key={t.kind} className={t.done ? "lista" : ""} onClick={() => (t.item ? empezar([t.item]) : caminar())} title={t.item ? "Hacer solo este" : undefined}>
            <Figura id={t.item ? t.kind : "cinta"} /><b>{t.name}</b><span className="soft">{t.done ? "Hecho" : detalle(t)}</span>
          </button>
        ))}
      </div>
      {!cinta && <p className="soft nota">Pulsa un ejercicio para hacer solo ese.</p>}
    </section>
  );
}

/** La semana: una calle por día. Pintado, lo hecho; con borde, lo pendiente. */
export function Semana({ plan, asistente }: { plan: Plan; asistente: () => void }) {
  return (
    <>
      <h2 className="sep">Semana {plan.number}{plan.easy ? " (más suave, para recuperar)" : ""}</h2>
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
