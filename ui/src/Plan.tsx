import { type CSSProperties, type FormEvent, useState } from "react";
import { Accion } from "./platos";
import { Apuntar } from "./Actividades";
import { type Agenda, ahoraMin, COMO, type Como, diaDe, frase, hora, invoke, type Item, type Plan, type Rato, type Tarea, type User, cuanto, llevas, parteCardio } from "./api";
import { Elegir, Hora } from "./Combo";
import Figura from "./Figura";

const detalle = (t: Tarea) => (t.item ? `${t.item.sets} × ${t.item.amount}${t.reps ? "" : " s"}` : cuanto(t));

/** Cómo quedó cada día (hecho, comodín, malo, de viaje…): igual en la racha de Hoy y en la semana de Mi plan. */
export const MARCA: Record<string, string> = { done: "✓", missed: "✕", ill: "✚", rest: "–", open: "", joker: "★", away: "✈", curso: "◐", fuera: "○" };
export const TITULO: Record<string, string> = { done: "Hecho", missed: "Sin hacer", ill: "No te encontrabas bien", rest: "Descanso", joker: "Lo pagó el comodín", away: "De viaje", fuera: "Aún no se llevaba la cuenta", curso: "Hoy, en curso" };
/** Hoy, sin acabar: en curso. Antes de empezar a llevar la cuenta: no contaba. */
export const estadoDe = (d: string, st: string, hoy: string) => (st === "open" ? (d === hoy ? "curso" : d < hoy ? "fuera" : "open") : st);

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
  const parte = cinta ? parteCardio(r) : hechos / Math.max(1, r.items.length);
  const empezado = !r.done && parte > 0;
  return (
    <section className={`b-plan ${cinta ? "es-cinta" : "es-fuerza"} ${r.done ? "hecho" : ""} ${r.skip ? "saltado" : ""}`}>
      <div className="b-plan-cab">
        <div>
          <small>{r.name} · {r.done ? "Hecho" : r.skip ? "Hoy no" : `A las ${hora(r.at)}`}</small>
          <strong>{cinta ? `${cuanto(r)} ${COMO[como].haciendo}` : `${suyas.length} ejercicios, unos ${r.minutes} min`}</strong>
          <small>{r.done ? "Muy bien: hoy ya está." : cinta
            ? `${empezado ? `${llevas(r)}. ` : ""}${bici ? "Apúntala al terminar." : "En la cinta, la app lleva la velocidad y la cuesta."} Cuenta todo lo que camines, corras o hagas en bici, también mezclado y en ratos.`
            : (empezado ? `Llevas ${hechos} de ${r.items.length}. ` : "") + "Primero los de pie, luego los de suelo. Pulsa uno para hacer solo ese."}</small>
          {(empezado || r.done) && <span className="avance" style={{ "--p": `${parte * 100}%` } as CSSProperties} />}
          {at !== undefined ? (
            <form className="fila otra-hora" onSubmit={cambia}><Hora etiqueta="Nueva hora" valor={at} cambia={setAt} />
              <button className="accion principal" aria-label="Cambiar la hora"><svg viewBox="0 0 24 24" aria-hidden><path d="M5 12.5l4.5 4.5L19 7.5" /></svg></button>
              <Accion ico="cerrar" titulo="Cancelar" sinAyuda onClick={() => setAt(undefined)} /></form>
          ) : !r.done && (
            <span className="fila">
              {cinta ? (bici ? (apunta ? <Accion ico="cerrar" titulo="Cerrar" sinAyuda onClick={() => setApunta(false)} /> : <button className="go" onClick={() => setApunta(true)}>Apuntar la bici</button>) : <button className="go" onClick={caminar}>{empezado ? "Seguir en la cinta" : "Empezar en la cinta"}</button>) : r.left.length > 0 && <button className="go" onClick={() => empezar(r.left)}>{empezado ? "Seguir" : "Empezar la tabla"}</button>}
              <Accion ico="luego" titulo="Otra hora" texto={`Ahora, a las ${hora(r.at)}`} onClick={() => setAt(hora(Math.max(r.at, ahoraMin() + 15)))} />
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

const LETRA = ["L", "M", "X", "J", "V", "S", "D"];

/** La semana: una tira de 7 días con un punto de fuerza y otro de cardio (rellenos, hechos); al tocar un día, lo que toca. */
export function Semana({ plan, agenda, asistente }: { plan: Plan; agenda?: Agenda | null; asistente: () => void }) {
  const [visto, ver] = useState(plan.days.some((d) => d.date === plan.today) ? plan.today : plan.days[0].date);
  const conAlgo = plan.days.filter((d) => d.tasks.length > 0);
  const hechos = conAlgo.filter((d) => d.tasks.every((t) => t.done)).length;
  const d = plan.days.find((x) => x.date === visto) ?? plan.days[0];
  const fuerza = d.tasks.filter((t) => t.item);
  const cardio = d.tasks.find((t) => !t.item);
  // Lo de un día que ya pasó y se quedó sin terminar, en rojo. Malo o de viaje no contaba.
  const pasado = (dia: string) => dia < plan.today && !["ill", "away"].includes(agenda?.week.find(([x]) => x === dia)?.[1] ?? "");
  const falto = (t: Tarea, dia = d.date) => !t.done && pasado(dia);
  const estado = (dia: string) => {
    const st = agenda?.week.find(([x]) => x === dia)?.[1];
    return st ? estadoDe(dia, st, plan.today) : "open";
  };
  const punto = (l: Tarea[], c: string, dia: string) => l.length > 0 && <i className={`punto-plan ${c} ${l.every((t) => t.done) ? "lleno" : l.some((t) => falto(t, dia)) ? "falto" : ""}`} />;
  return (
    <section className="bloque semana-plan">
      <div className="cab"><h2>Semana {plan.number}</h2><span className="soft">{hechos} de {conAlgo.length} días hechos</span></div>
      <span className="avance-semana" role="progressbar" aria-label="Días hechos" aria-valuemin={0} aria-valuemax={conAlgo.length} aria-valuenow={hechos}><i style={{ width: `${(hechos / Math.max(1, conAlgo.length)) * 100}%` }} /></span>
      {plan.easy && <p className="soft">Esta semana, más suave, para recuperar.</p>}
      {plan.retest && <p className="ojo franja">Han pasado 4 semanas. <button className="enlace dentro" onClick={asistente}>Repite las pruebas</button> para ver cuánto has mejorado y ajustar el plan.</p>}
      <div className="tira-dias" role="group" aria-label="Días de la semana">
        {plan.days.map((x) => {
          const dia = new Date(`${x.date}T12:00`);
          const st = estado(x.date);
          const listo = x.tasks.length > 0 && x.tasks.every((t) => t.done);
          return (
            <button key={x.date} aria-pressed={x.date === visto} aria-label={`${diaDe(x.date)}${TITULO[st] ? `, ${TITULO[st].toLowerCase()}` : listo ? ", hecho" : ""}`} title={TITULO[st]} onClick={() => ver(x.date)}
              className={`dia-plan ${x.date === plan.today ? "es-hoy" : ""} ${listo ? "listo" : ""} ${x.tasks.length ? "" : "libre"}`}>
              {MARCA[st] && st !== "rest" && <i className={`marca-dia e-${st}`} aria-hidden>{MARCA[st]}</i>}
              <small>{LETRA[(dia.getDay() + 6) % 7]}</small><b className="num">{dia.getDate()}</b>
              <span className="puntos-dia">{punto(x.tasks.filter((t) => t.item), "f", x.date)}{punto(x.tasks.filter((t) => !t.item), "c", x.date)}</span>
            </button>
          );
        })}
      </div>
      <div className="dia-visto">
        <h3>{d.date === plan.today ? "Hoy" : diaDe(d.date)}{["joker", "ill", "away"].includes(estado(d.date)) ? <span className="soft"> · {TITULO[estado(d.date)]}</span> : d.tasks.length > 0 && d.tasks.every((t) => t.done) && <span className="soft"> · hecho ✓</span>}</h3>
        {d.tasks.length === 0 ? <p className="soft">{d.date < plan.fitness.date ? "Antes de empezar el plan." : "Descanso. Si te apetece, un paseo tranquilo."}</p> : (
          <div className="ejercicios-dia">
            {cardio && <div className={`es-c ${cardio.done ? "lista" : falto(cardio) ? "falto" : ""}`}><Figura key={visto} id={COMO[cardio.kind as Como].figura} /><b>{cardio.name}</b><span>{cardio.done ? "Hecho ✓" : falto(cardio) ? `Sin terminar · ${cuanto(cardio)}` : cuanto(cardio)}</span></div>}
            {fuerza.map((t) => <div key={`${visto}${t.kind}`} className={`es-f ${t.done ? "lista" : falto(t) ? "falto" : ""}`}><Figura id={t.kind} /><b>{t.name}</b><span>{t.done ? "Hecho ✓" : falto(t) ? `Sin terminar · ${detalle(t)}` : detalle(t)}</span></div>)}
          </div>
        )}
      </div>
      <p className="leyenda"><span><i className="punto-plan f lleno" /> Fuerza</span><span><i className="punto-plan c lleno" /> Cardio</span><span><i className="punto-plan c" /> Sin rellenar, pendiente</span>{plan.days.some((x) => x.tasks.some((t) => falto(t, x.date))) && <span><i className="punto-plan falto" /> Sin terminar</span>}</p>
      <p className="soft nota">Sube poco a poco, y solo cuando cumples la semana.{plan.fitness.gentle && " Ahora es muy suave a propósito: cuando lo consultes con tu médico, repite las preguntas."}{" "}
        {!plan.retest && <button className="enlace dentro" onClick={asistente}>Repetir las preguntas y las pruebas</button>}</p>
    </section>
  );
}
