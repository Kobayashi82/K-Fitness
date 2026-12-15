import { type CSSProperties, useState } from "react";
import { type Agenda, type Ayer, ahoraMin, comidaPasada, type Comido, diaDe, hora, type Hoy, invoke, isoDia, type Item, num, type Peso, type Plan, type Rato, type Semana, type Tension, type User, usar } from "./api";
import Cinta from "./Cinta";
import Figura from "./Figura";
import type { Vista } from "./Menu";
import { Primero } from "./Plan";

type Props = { user: User; ver: (v: Vista) => void; entrenar: (i: Item[]) => void; caminar: () => void; asistente: () => void };

/** «45 min» o «2 h 10 min». */
const duracion = (seg: number) => {
  const m = Math.round(seg / 60);
  // Sin cortar entre el número y su unidad.
  return m < 60 ? `${m}\u00a0min` : `${Math.floor(m / 60)}\u00a0h${m % 60 ? ` ${m % 60}\u00a0min` : ""}`;
};

const COMIDAS: [string, string, number][] = [["desayuno", "Desayuno", 13], ["comida", "Comida", 17], ["merienda", "Merienda", 20], ["cena", "Cena", 24]];
const MARCA: Record<string, string> = { done: "✓", missed: "✕", ill: "✚", rest: "–", open: "", joker: "★", curso: "◐", fuera: "○" };
/** Rachas redondas a las que apuntar. */
const HITOS = [3, 7, 14, 21, 30, 45, 60, 90, 120, 180, 365];
const dias = (n: number) => `${n} ${n === 1 ? "día" : "días"}`;

/** Lo que falta hoy para que el día sume, y el siguiente objetivo. */
function racha(a: Agenda) {
  const quedan = a.slots.filter((r) => !r.done && !r.skip);
  const hoyHecho = a.slots.length > 0 && a.slots.every((r) => r.done);
  const que = [...new Set(quedan.map((r) => (r.id === "cinta" ? "la cinta" : "la fuerza")))].join(" y ");
  const hoy = a.ill
    ? a.ill_left > 0 ? "Hoy no te encuentras bien: ni suma ni rompe." : "Hoy cuenta como día sin hacer: ya habías usado los 2 días de estas dos semanas."
    : a.slots.length === 0 ? "Hoy toca descanso: ni suma ni rompe."
    : hoyHecho ? "Hoy ya suma. ✓"
    : a.slots.some((r) => r.skip && !r.done) ? (a.joker ? "Hoy no lo haces: lo pagará el comodín." : "Hoy no lo haces: sin comodín, la racha se rompe.")
    : `Hoy: te falta ${que} para llegar a ${dias(a.streak + 1)}.`;
  const hito = HITOS.find((h) => h > a.streak)!;
  const falta = (n: number) => `te ${n === 1 ? "falta 1 día" : `faltan ${n} días`}`;
  const meta = a.best > a.streak && a.best - a.streak <= hito - a.streak
    ? `Siguiente objetivo: tu mejor racha, ${dias(a.best)}; ${falta(a.best - a.streak)}.`
    : `Siguiente objetivo: ${dias(hito)} seguidos; ${falta(hito - a.streak)}.`;
  return { hoy, meta };
}

/** Primero lo que se hace: cada rato de ejercicio y el tiempo sentado. Después, la comida y la semana; lo de medirse, abajo. */
export default function Inicio(p: Props) {
  const { user, ver } = p;
  const { data: plan } = usar<Plan | null>("get_plan", { userId: user.id }, 30000);
  const { data: a, pedir: pedirA } = usar<Agenda | null>("get_agenda", { userId: user.id }, 30000);
  const { data: h, pedir } = usar<Hoy>("get_today", undefined, 5000);
  const { data: t } = usar<Tension>("get_pressure", { userId: user.id }, 30000);
  const { data: pesos } = usar<Peso[]>("get_weights", { userId: user.id }, 30000);
  const { data: menu } = usar<Semana>("get_menu", { userId: user.id, offset: 0 }, 60000);
  const { data: comido } = usar<Comido[]>("get_eaten", { userId: user.id, day: isoDia(new Date()) }, 60000);
  const [visto, setVisto] = useState(() => localStorage.getItem("ayer-visto") ?? "");
  if (!h || !t || !pesos || !menu || plan === undefined || a === undefined) return null;
  const parte = h.limit ? Math.min(1, h.seated / h.limit) : 0;
  const ultimo = pesos.at(-1);
  const pesado = !!ultimo && new Date(ultimo.timestamp * 1000).toDateString() === new Date().toDateString();
  // Las comidas de hoy que quedan: se van quitando al hacerlas o apuntarlas.
  const quedan = COMIDAS.map(([id, nombre]) => ({ c: menu.meals.find((m) => m.day === menu.today && m.meal === id), nombre }))
    .filter((x) => x.c && !x.c.done && !x.c.skipped && !comido?.some((e) => e.meal === x.c!.meal));
  const proximo = plan?.days.find((d) => d.date > plan.today && d.tasks.length);
  const haz = (what: string, id = "") => invoke("agenda_do", { userId: user.id, what, id }).then(pedirA);
  const ratos = a?.slots ?? [];
  return (
    <>
      {a?.yesterday && visto !== a.yesterday.day && <AvisoAyer y={a.yesterday} cerrar={() => (localStorage.setItem("ayer-visto", a.yesterday!.day), setVisto(a.yesterday!.day))} />}
      <Cinta user={user} abrir={p.caminar} />
      {!plan && <Primero empezar={p.asistente} />}
      <div className="mosaico hoy">
        {ratos.map((r) => <Tarjeta key={r.id} r={r} ill={!!a?.ill} empezar={() => (void haz("go", r.id), r.id === "cinta" ? p.caminar() : p.entrenar(r.left))} haz={(w) => haz(w, r.id)} />)}
        {plan && ratos.length === 0 && (
          <div className="b-rato descanso"><small>Hoy</small><strong>Descanso</strong><small>{proximo ? `${diaDe(proximo.date)}: ${proximo.title.toLowerCase()}.` : ""} Si te apetece, un paseo.</small><Figura id="andar" /></div>
        )}
        <button className="b-silla" onClick={() => void invoke("answer_alert", { stand: true }).then(pedir)} disabled={!h.present} style={{ "--p": `${parte * 100}%` } as CSSProperties}>
          <small>{h.present ? "Sentado" : "Sentado hoy"}</small>
          <strong className="num">{h.present ? <>{Math.round(h.seated / 60)}<i> min</i></> : duracion(h.total).replace(/\smin$/, "")}{!h.present && h.total < 3600 && <i> min</i>}</strong>
          <small className="aviso-silla">{!h.present ? "Ahora no estás en el PC" : h.paused ? "Avisos en pausa. Pulsa si te levantas" : h.seated >= h.limit ? "Toca levantarse. Pulsa si te levantas" : `Aviso en ${Math.ceil((h.limit - h.seated) / 60)} min. Pulsa si te levantas`}</small>
          {h.present && <span className={`avance ${parte >= 1 ? "tarde" : ""}`} aria-hidden />}
          <small className="resumen-silla">{h.present ? `Hoy: ${duracion(h.total)} sentado · ` : ""}{h.stands} {h.stands === 1 ? "vez" : "veces"} en pie{h.longest > 0 && <><br />El rato más largo sentado, {duracion(h.longest)}</>}</small>
          <Figura id={!h.present ? "vacio" : h.seated >= h.limit ? "silla" : "sentado"} />
        </button>
      </div>
      {a && ratos.some((r) => !r.done) && <p className="soft enfermo">{a.ill
        ? <>{a.ill_left > 0 ? "Hoy no te encuentras bien: no cuenta para la racha." : "Hoy no te encuentras bien. Como ya habías usado los 2 días de estas dos semanas, cuenta como día sin hacer."} <button className="enlace dentro" onClick={() => haz("well")}>Ya estoy mejor</button></>
        : <><button className="enlace dentro" onClick={() => haz("ill")}>No me encuentro bien hoy</button> {a.ill_left > 0 ? `(te ${a.ill_left === 1 ? "queda 1 día" : `quedan ${a.ill_left} días`} de 2 en 14 días sin que cuente en contra)` : "(ya has usado los 2 días de estas dos semanas: contaría como día sin hacer)"}</>}</p>}

      <div className="mosaico abajo-hoy">
        {quedan.length > 0 && (
          <button className="b-comida lista-comidas" onClick={() => ver("comer")}>
            <small>Hoy comes</small>
            {quedan.map(({ c, nombre }) => {
              const paso = comidaPasada(c!.day, c!.meal, menu.today);
              return <span key={c!.meal} className={paso ? "paso" : ""}><small>{nombre}{paso ? " · ya pasó" : ""}</small><b>{c!.name}</b><small>{c!.kcal} kcal</small></span>;
            })}
          </button>
        )}
        {a && (
          <button className="b-semana" onClick={() => ver("entrenar")}>
            <small>Racha</small>
            <strong className="num">{a.streak}<em> {a.streak === 1 ? "día" : "días"}</em></strong>
            <small className="hoy-racha">{racha(a).hoy}</small>
            <span>{a.week.map(([d, st0]) => {
              // Hoy, sin acabar: en curso. Antes de empezar a llevar la cuenta: no contaba.
              const st = st0 === "open" ? (d === a.today ? "curso" : d < a.today ? "fuera" : "open") : st0;
              const titulo = { joker: "Lo pagó el comodín", fuera: "Aún no se llevaba la cuenta", curso: "Hoy, en curso" }[st as string];
              return <i key={d} className={`${d === a.today ? "eshoy" : ""} e-${st}`} title={titulo}>{diaDe(d)[0]}<b>{MARCA[st]}</b></i>;
            })}</span>
            <small>{racha(a).meta} {a.joker ? "Te queda el comodín de la semana." : "Comodín gastado esta semana."}</small>
            <small className="leyenda-racha">✓ hecho · ◐ en curso · ★ comodín · ✕ sin hacer · ✚ no te encontrabas bien · – descanso · ○ aún no contaba</small>
          </button>
        )}
        <button className="b-peso chico" onClick={() => ver("pesarme")}><small>Peso</small><strong className="num">{ultimo ? num(ultimo.weight) : "–"}<i> kg</i></strong><small>{pesado ? "De hoy" : "Hoy sin pesar"}</small></button>
        <button className="b-tension chico" onClick={() => ver("tomarme")}><small>Tensión</small><strong className="num">{t.mean ? t.mean.join("/") : "–"}</strong><small>{t.due > 0 ? "Pendiente" : "Media"}</small></button>
      </div>
    </>
  );
}

/** Lo que quedó sin hacer ayer y qué ha pasado con la racha. Sale una vez: al cerrarlo no vuelve. */
function AvisoAyer({ y, cerrar }: { y: Ayer; cerrar: () => void }) {
  const que = y.what.map((w) => (w === "fuerza" ? "la fuerza" : "la cinta")).join(" y ") || "lo que tocaba";
  const efecto = y.effect === "joker"
    ? `Lo ha pagado el comodín de la semana: la racha sigue en ${y.streak} ${y.streak === 1 ? "día" : "días"}.`
    : y.effect === "broken" ? `Se ha roto la racha de ${y.streak} ${y.streak === 1 ? "día" : "días"}. Hoy empieza otra.` : "No había racha que perder: hoy puedes empezar una.";
  return (
    <div className={`bloque aviso-ayer ${y.effect}`}>
      <p><b>Ayer quedó sin hacer {que}.</b> {efecto}</p>
      <button className="go b" onClick={cerrar}>Entendido</button>
    </div>
  );
}

function Tarjeta({ r, ill, empezar, haz }: { r: Rato; ill: boolean; empezar: () => void; haz: (what: string) => void }) {
  const falta = r.at - ahoraMin();
  const cinta = r.id === "cinta";
  // Lo empezado se sigue: queda lo que falta, no el rato entero.
  const hechos = r.items.length - r.left.length;
  const empezado = !r.done && (cinta ? r.walked > 0 : hechos > 0);
  const quedan = cinta ? Math.max(0, r.minutes - r.walked) : r.left.length;
  const cuando = r.done ? "Hecho" : r.skip ? "Hoy no" : empezado ? "A medias" : falta > 0 ? `A las ${hora(r.at)}` : falta > -60 ? "Ahora" : `Tocaba a las ${hora(r.at)}`;
  const nombres = (empezado ? r.left.map((i) => r.names[r.items.findIndex((x) => x.exercise === i.exercise)] ?? "") : r.names).filter(Boolean);
  return (
    <div className={`b-rato ${cinta ? "es-cinta" : "es-fuerza"} ${r.done ? "hecho" : ""} ${r.skip ? "saltado" : ""}`}>
      <small>{r.name} · {cuando}</small>
      <strong>{cinta ? (empezado ? `Quedan ${quedan} min` : `${r.minutes} min de cinta`) : empezado ? `Quedan ${quedan} de ${r.items.length}` : `${r.names.length} ejercicios`}</strong>
      <small>{cinta
        ? (r.done ? `${r.walked} min andados hoy.` : empezado ? `Llevas ${r.walked} de ${r.minutes} min andados.` : "La app lleva la velocidad y la cuesta.")
        : `${nombres.slice(0, 3).join(", ")}${nombres.length > 3 ? ` y ${nombres.length - 3} más` : ""}.${empezado ? "" : ` Unos ${r.minutes} min.`}`}</small>
      {(empezado || (cinta && r.done)) && <span className="avance" style={{ "--p": `${Math.min(100, cinta ? (r.walked / r.minutes) * 100 : (hechos / r.items.length) * 100)}%` } as CSSProperties} />}
      {!r.done && (r.skip ? (
        <span className="fila"><button className="go b" onClick={() => haz("unskip")}>Al final, sí</button></span>
      ) : (
        <span className="fila">
          <button className="go" onClick={empezar}>{empezado ? "Seguir" : "Empezar"}</button>
          {!ill && <button className="go b rojo" onClick={() => haz("skip")} title="Gasta el comodín de la semana; sin él, rompe la racha">Hoy no</button>}
        </span>
      ))}
      <Figura id={cinta ? "cinta" : r.left[0]?.exercise ?? r.items[0]?.exercise ?? "sentadilla"} />
    </div>
  );
}
