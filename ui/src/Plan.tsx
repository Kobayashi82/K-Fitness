import { type CSSProperties, type FormEvent, useState } from "react";
import { Accion } from "./platos";
import { Apuntar } from "./Actividades";
import { type Agenda, ahoraMin, COMO, type Como, diaDe, frase, hora, invoke, type Item, type Plan, type Rato, type Tarea, type User } from "./api";
import { Elegir } from "./Combo";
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
export function Hoy({ user, plan, agenda, empezar, caminar, cambiado }: { user: User; plan: Plan; agenda: Agenda | null | undefined; empezar: (i: Item[]) => void; caminar: () => void; cambiado: () => void }) {
  const d = plan.days.find((x) => x.date === plan.today);
  if (!d)
    return <section className="b-plan descanso"><div className="b-plan-cab"><div><small>Hoy</small><strong>Empiezas el {diaDe(plan.days[0].date).toLowerCase()}</strong><small>Hoy, descanso. Si te apetece, un paseo tranquilo.</small></div><Figura id="andar" /></div></section>;
  if (!d.tasks.length) return <section className="b-plan descanso"><div className="b-plan-cab"><div><small>Hoy</small><strong>Descanso</strong><small>El cuerpo también mejora descansando. Si te apetece, un paseo tranquilo o un rato de bici suave.</small></div><Figura id="andar" /></div></section>;
  const ratos = agenda?.slots ?? [];
  return (
    <>
      {ratos.map((r) => <RatoPlan key={r.id} user={user} r={r} tareas={d.tasks} empezar={empezar} caminar={caminar} cambiado={cambiado} />)}
    </>
  );
}

function RatoPlan({ user, r, tareas, empezar, caminar, cambiado }: { user: User; r: Rato; tareas: Tarea[]; empezar: (i: Item[]) => void; caminar: () => void; cambiado: () => void }) {
  const cinta = r.id === "cinta";
  const suyas = cinta ? tareas.filter((t) => !t.item) : tareas.filter((t) => t.item && r.items.some((i) => i.exercise === t.kind));
  const [at, setAt] = useState<string>();
  const [msg, setMsg] = useState("");
  const [apunta, setApunta] = useState(false);
  const como = (r.how || "walk") as Como;
  const bici = cinta && como === "bike";
  const cambia = (e: FormEvent) => {
    e.preventDefault();
    const [h, m] = at!.split(":").map(Number);
    invoke("agenda_do", { userId: user.id, what: "later", id: r.id, at: h * 60 + m }).then(() => (setAt(undefined), setMsg(""), cambiado()), (x) => setMsg(frase(String(x))));
  };
  const hechos = r.items.length - r.left.length;
  const parte = cinta ? Math.min(1, r.walked / Math.max(1, r.minutes)) : hechos / Math.max(1, r.items.length);
  const empezado = !r.done && parte > 0;
  return (
    <section className={`b-plan ${cinta ? "es-cinta" : "es-fuerza"} ${r.done ? "hecho" : ""} ${r.skip ? "saltado" : ""}`}>
      <div className="b-plan-cab">
        <div>
          <small>{r.name} · {r.done ? "Hecho" : r.skip ? "Hoy no" : `A las ${hora(r.at)}`}</small>
          <strong>{cinta ? `${r.minutes} min ${COMO[como].haciendo}` : `${suyas.length} ejercicios, unos ${r.minutes} min`}</strong>
          <small>{r.done ? "Muy bien: hoy ya está." : cinta
            ? `${empezado ? `Llevas ${r.walked} de ${r.minutes} min. ` : ""}${bici ? "Apúntala al terminar." : "En la cinta, la app lleva la velocidad y la cuesta."} Cuenta todo lo que camines, corras o hagas en bici, también mezclado y en ratos.`
            : (empezado ? `Llevas ${hechos} de ${r.items.length}. ` : "") + "Primero los de pie, luego los de suelo. Pulsa uno para hacer solo ese."}</small>
          {(empezado || r.done) && <span className="avance" style={{ "--p": `${parte * 100}%` } as CSSProperties} />}
          {at !== undefined ? (
            <form className="fila" onSubmit={cambia}><input type="time" aria-label="Nueva hora" value={at} onChange={(e) => setAt(e.target.value)} /><button className="go">Cambiar</button><button type="button" className="go b" onClick={() => setAt(undefined)}>Cancelar</button></form>
          ) : !r.done && (
            <span className="fila">
              {cinta ? (bici ? (apunta ? <Accion ico="cerrar" titulo="Cerrar" sinAyuda onClick={() => setApunta(false)} /> : <button className="go" onClick={() => setApunta(true)}>Apuntar la bici</button>) : <button className="go" onClick={caminar}>{empezado ? "Seguir en la cinta" : "Empezar en la cinta"}</button>) : r.left.length > 0 && <button className="go" onClick={() => empezar(r.left)}>{empezado ? "Seguir" : "Empezar la tabla"}</button>}
              <button className="go b" onClick={() => setAt(hora(Math.max(r.at, ahoraMin() + 15)))}>Otra hora</button>
              {cinta && <Elegir className="chico" etiqueta="Cambiar por" valor={como} cambia={(h) => invoke("agenda_do", { userId: user.id, what: "how", id: "cinta", how: h }).then(cambiado)}
                opciones={[{ valor: "walk", texto: "Hoy, caminar" }, { valor: "run", texto: "Hoy, correr" }, { valor: "bike", texto: "Hoy, bici" }]} />}
            </span>
          )}
          {bici && apunta && <Apuntar user={user} kind="bike" hecho={() => (setApunta(false), cambiado())} />}
          {msg && <p className="error">{msg}</p>}
        </div>
        {cinta && <Figura key={como} id={COMO[como].figura} />}
      </div>
      {!cinta && (
        <div className="b-plan-ejercicios">
          {suyas.map((t) => (
            <button key={t.kind} className={t.done ? "lista" : ""} onClick={() => empezar([t.item!])} title="Hacer solo este">
              <Figura id={t.kind} /><b>{t.name}</b><span>{t.done ? "Hecho ✓" : detalle(t)}</span>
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
              {d.tasks.length > 0 && <span className="resumen-dia">{[d.tasks.find((t) => !t.item) && `Caminar ${d.tasks.find((t) => !t.item)!.minutes} min`, d.tasks.some((t) => t.item) && `tabla de ${d.tasks.filter((t) => t.item).length} ejercicios`].filter(Boolean).join(" y ")}{d.tasks.every((t) => t.done) ? " ✓" : ""}</span>}
            </div>
          </div>
        ))}
      </div>
    </>
  );
}
