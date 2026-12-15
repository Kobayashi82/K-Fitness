import { type CSSProperties, useState } from "react";
import { type Agenda, type Ayer, ahoraMin, COMO, type Como, comidaPasada, type Comido, diaDe, hora, type Hoy, invoke, isoDia, type Item, num, type Peso, type Plan, type Rato, type Semana, type Tension, type User, usar } from "./api";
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
const TITULO: Record<string, string> = { done: "Hecho", missed: "Sin hacer", ill: "No te encontrabas bien", rest: "Descanso", joker: "Lo pagó el comodín", fuera: "Aún no se llevaba la cuenta", curso: "Hoy, en curso" };
const COMODIN = (queda: boolean) => queda
  ? "Comodín de la semana: lo tienes. Si un día no haces lo que toca, salva la racha."
  : "Comodín de la semana: gastado. Vuelve el lunes.";
/** Rachas redondas a las que apuntar. */
const HITOS = [3, 7, 14, 21, 30, 45, 60, 90, 120, 180, 365];
const dias = (n: number) => `${n} ${n === 1 ? "día" : "días"}`;

/** Lo que falta hoy para que el día sume, y el siguiente objetivo. */
function racha(a: Agenda) {
  const quedan = a.slots.filter((r) => !r.done && !r.skip);
  const hoyHecho = a.slots.length > 0 && a.slots.every((r) => r.done);
  const que = [...new Set(quedan.map((r) => (r.id === "cinta" ? "caminar" : "la tabla")))].join(" y ");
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
  // Todo en minutos completos y a partir del mismo dato: así cambian a la vez y «47 min» + «Aviso en 3 min» suman el límite.
  const ahoraMins = Math.floor(h.seated / 60);
  const total = (Math.floor((h.total - h.seated) / 60) + ahoraMins) * 60;
  // Minutos hasta el siguiente aviso, contados igual que el número grande: 47 min + «Aviso en 3 min» = 50.
  const siguiente = h.nextIn === null ? null : Math.max(1, Math.floor((h.seated + h.nextIn) / 60) - ahoraMins);
  const largo = (h.longest > h.seated ? Math.floor(h.longest / 60) : ahoraMins) * 60;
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
        {ratos.map((r) => <Tarjeta key={r.id} r={r} ill={!!a?.ill} empezar={() => (void haz("go", r.id), r.how === "bike" ? (sessionStorage.setItem("abrir-actividad", "bici"), ver("entrenar")) : r.id === "cinta" ? p.caminar() : p.entrenar(r.left))} haz={(w) => haz(w, r.id)} />)}
        {plan && ratos.length === 0 && (
          <div className="b-rato descanso"><small>Hoy</small><strong>Descanso</strong><small>{proximo ? `${diaDe(proximo.date)}: ${proximo.title.toLowerCase()}.` : ""} Si te apetece, un paseo.</small><Figura id="andar" /></div>
        )}
        <button className="b-silla" onClick={() => void invoke("answer_alert", { stand: true }).then(pedir)} disabled={!h.present} style={{ "--p": `${parte * 100}%` } as CSSProperties}>
          <small>{h.out !== null ? "Fuera de la silla" : h.present ? "Sentado" : "Sentado hoy"}</small>
          <strong className="num">{h.present ? <>{ahoraMins}<i> min</i></> : duracion(total).replace(/\smin$/, "")}{!h.present && total < 3600 && <i> min</i>}</strong>
          <small className="aviso-silla">{h.out !== null ? (h.out > 5 ? `Si no vuelves en ${h.out < 60 ? `${h.out} s` : "2 min"}, cuenta como levantado` : "Apuntando que te has levantado") : !h.present ? "Ahora no estás sentado en el PC" : h.paused ? "Avisos en pausa. Pulsa si te levantas" : h.seated >= h.limit ? `Toca levantarse.${siguiente !== null ? ` Te vuelvo a avisar en ${siguiente} min.` : ""} Pulsa si te levantas` : `Aviso en ${siguiente ?? Math.round(h.limit / 60) - ahoraMins} min. Pulsa si te levantas`}</small>
          {h.present && <span className={`avance ${parte >= 1 ? "tarde" : ""}`} aria-hidden />}
          <small className="resumen-silla">{h.present ? `Hoy: ${duracion(total)} sentado · ` : ""}{h.stands} {h.stands === 1 ? "vez" : "veces"} en pie{largo > 0 && <><br />El rato más largo sentado, {duracion(largo)}</>}</small>
          <Figura id={!h.present || h.out !== null ? "vacio" : h.seated >= h.limit ? "silla" : "sentado"} />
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
              const titulo = TITULO[st];
              return <i key={d} className={`${d === a.today ? "eshoy" : ""} e-${st}`} title={titulo}>{diaDe(d)[0]}<b>{MARCA[st]}</b></i>;
            })}</span>
            <small>{racha(a).meta}</small>
            <b className={`comodin ${a.joker ? "" : "gastado"}`} role="img" aria-label={COMODIN(a.joker)} title={COMODIN(a.joker)}>★</b>
          </button>
        )}
        <BloquePeso pesos={pesos} ver={() => ver("pesarme")} />
        <BloqueTension t={t} ver={() => ver("tomarme")} />
      </div>
    </>
  );
}

/** Lo que quedó sin hacer ayer y qué ha pasado con la racha. Sale una vez: al cerrarlo no vuelve. */
function AvisoAyer({ y, cerrar }: { y: Ayer; cerrar: () => void }) {
  const que = y.what.map((w) => (w === "fuerza" ? "la tabla" : "caminar")).join(" y ") || "lo que tocaba";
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
      <strong>{cinta ? (empezado ? `Quedan ${quedan} min` : `${r.minutes} min ${COMO[(r.how || "walk") as Como].haciendo}`) : empezado ? `Quedan ${quedan} de ${r.items.length}` : `${r.names.length} ejercicios`}</strong>
      <small>{cinta
        ? (r.done ? `${r.walked} min hoy.` : empezado ? `Llevas ${r.walked} de ${r.minutes} min.` : r.how === "bike" ? "Apúntala al terminar. Cuenta también lo que camines." : "En la cinta, la app lleva la velocidad y la cuesta.")
        : `${nombres.slice(0, 3).join(", ")}${nombres.length > 3 ? ` y ${nombres.length - 3} más` : ""}.${empezado ? "" : ` Unos ${r.minutes} min.`}`}</small>
      {(empezado || (cinta && r.done)) && <span className="avance" style={{ "--p": `${Math.min(100, cinta ? (r.walked / r.minutes) * 100 : (hechos / r.items.length) * 100)}%` } as CSSProperties} />}
      {!r.done && (r.skip ? (
        <span className="fila"><button className="go b" onClick={() => haz("unskip")}>Al final, sí</button></span>
      ) : (
        <span className="fila">
          <button className="go" onClick={empezar}>{r.how === "bike" ? "Apuntar" : empezado ? "Seguir" : "Empezar"}</button>
          {!ill && <button className="go b rojo" onClick={() => haz("skip")} title="Gasta el comodín de la semana; sin él, rompe la racha">Hoy no</button>}
        </span>
      ))}
      <Figura id={cinta ? COMO[(r.how || "walk") as Como].figura : r.left[0]?.exercise ?? r.items[0]?.exercise ?? "sentadilla"} />
    </div>
  );
}

const DIA = 86400;
const mismoDia = (ts: number) => new Date(ts * 1000).toDateString() === new Date().toDateString();
/** «hoy», «ayer» o el día de la semana. */
const cuando = (ts: number) => {
  const d = Math.round((new Date().setHours(0, 0, 0, 0) - new Date(ts * 1000).setHours(0, 0, 0, 0)) / (DIA * 1000));
  return d === 0 ? "hoy" : d === 1 ? "ayer" : d < 7 ? diaDe(isoDia(new Date(ts * 1000))).toLowerCase() : `hace ${d} días`;
};

type Barra = { v: number; dia: string; titulo: string };
/** Barritas de las últimas medidas, con el día debajo. La escala empieza `margen` por debajo de la más baja, para que
 * una diferencia pequeña se vea pequeña. */
function Barras({ b, margen }: { b: Barra[]; margen: number }) {
  if (b.length < 3) return null;
  const lo = Math.min(...b.map((x) => x.v)) - margen, hi = Math.max(...b.map((x) => x.v));
  return (
    <span className="barritas">
      {b.map((x, i) => <span key={i} title={x.titulo}><i style={{ "--h": (x.v - lo) / (hi - lo) } as CSSProperties} /><small>{x.dia}</small></span>)}
    </span>
  );
}
const letra = (ts: number) => String(new Date(ts * 1000).getDate());
const fecha = (ts: number) => { const d = new Date(ts * 1000); return `${diaDe(isoDia(d)).toLowerCase()} ${d.getDate()}`; };

/** Último peso, cómo va respecto a hace una semana y las últimas pesadas (la última de cada día). */
function BloquePeso({ pesos, ver }: { pesos: Peso[]; ver: () => void }) {
  const ultimo = pesos.at(-1);
  const porDia = [...new Map(pesos.map((p) => [isoDia(new Date(p.timestamp * 1000)), p])).values()].slice(-10);
  // Hace una semana; si aún no hay tanto, la primera pesada de otro día.
  const semana = ultimo && [...pesos].reverse().find((p) => p.timestamp <= ultimo.timestamp - 6 * DIA);
  const antes = semana ?? (porDia.length > 1 ? porDia[0] : undefined);
  const dif = ultimo && antes ? Math.round((ultimo.weight - antes.weight) * 10) / 10 : null;
  const grasa = ultimo?.composition?.fat;
  return (
    <button className="b-peso chico" onClick={ver}>
      <small>Peso</small>
      <strong className="num">{ultimo ? num(ultimo.weight) : "–"}<i> kg</i></strong>
      <small>{!ultimo ? "Aún no te has pesado" : mismoDia(ultimo.timestamp) ? "De hoy" : `Hoy sin pesar (último, ${cuando(ultimo.timestamp)})`}</small>
      {dif !== null && <small>{dif === 0 ? (semana ? "Igual que hace una semana" : "Sin cambios") : `${dif > 0 ? "+" : "−"}${num(Math.abs(dif))} kg ${semana ? "en una semana" : `desde ${cuando(antes!.timestamp) === "ayer" ? "ayer" : `el ${cuando(antes!.timestamp)}`}`}`}</small>}
      {!!grasa && <small>Grasa {num(Math.round(grasa * 10) / 10)} %</small>}
      <Barras margen={2} b={porDia.map((p) => ({ v: p.weight, dia: letra(p.timestamp), titulo: `${fecha(p.timestamp)}: ${num(p.weight)} kg` }))} />
    </button>
  );
}

const NIVEL = { normal: "Normal", borderline: "Un poco alta", high: "Alta: consúltalo" };

/** Media de la semana, la última toma y lo que toca. */
function BloqueTension({ t, ver }: { t: Tension; ver: () => void }) {
  const u = t.readings.at(-1);
  const ult = t.readings.slice(-10);
  return (
    <button className="b-tension chico" onClick={ver}>
      <small>Tensión{t.mean ? " · media" : ""}</small>
      <strong className="num">{t.mean ? t.mean.join("/") : "–"}</strong>
      {t.level && <small className={`nivel-${t.level}`}>{NIVEL[t.level]}</small>}
      <small>{u ? `Última: ${u.systolic}/${u.diastolic}${u.pulse ? `, pulso ${u.pulse}` : ""} (${cuando(u.ts)})` : "Aún no te la has tomado"}</small>
      <small>{t.due > 0 ? `Ahora toca: ${t.due === 1 ? "1 toma" : `${t.due} tomas`}` : "Ahora no toca"}</small>
      <Barras margen={20} b={ult.map((r) => ({ v: r.systolic, dia: letra(r.ts), titulo: `${fecha(r.ts)}, ${hora(new Date(r.ts * 1000).getHours() * 60 + new Date(r.ts * 1000).getMinutes())}: ${r.systolic}/${r.diastolic}` }))} />
    </button>
  );
}
