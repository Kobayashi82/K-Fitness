import { type CSSProperties, type ReactNode, useState } from "react";
import { LineaNutri } from "./Comer";
import { type Apunte, guardarOtra, OtraCosa } from "./OtraCosa";
import { Accion, Ayuda, cifras, comer, plato } from "./platos";
import ResumenSemana from "./ResumenSemana";
import { type Agenda, type Alimento, type Carga, enTiempo, type Ayer, ahoraMin, frase, type Animado, COMO, type Como, comidaPasada, type Comida, type Cintura, type Comido, diaDe, hace, hora, type Hoy, type Lesiones, invoke, type Item, type Peso, type Plan, type ProteinaDia, type Rato, type Semana, type Tension, type User, usar, type Oferta, horaLogica, hoyIso, cuanto, llevado, llevas, parteCardio, quedaCardio } from "./api";
import HayQueComprar from "./HayQueComprar";
import Ofertas from "./Ofertas";
import { Avatar, cara } from "./Avatares";
import Cinta from "./Cinta";
import Figura from "./Figura";
import { Agujetas, ProponEstirar } from "./Estirar";
import { EnViaje } from "./Viaje";
import { DatosPeso, DatosTension } from "./DatosSalud";
import { verGente } from "./Gente";
import type { Vista } from "./Menu";
import { CARGA, Lesion } from "./Lesion";
import { estadoDe, MARCA, Primero, TITULO } from "./Plan";

type Props = { user: User; ver: (v: Vista) => void; entrenar: (i: Item[]) => void; caminar: () => void; asistente: () => void };

/** «45 min» o «2 h 10 min». */
const duracion = (seg: number) => {
  const m = Math.round(seg / 60);
  // Sin cortar entre el número y su unidad.
  return m < 60 ? `${m}\u00a0min` : `${Math.floor(m / 60)}\u00a0h${m % 60 ? ` ${m % 60}\u00a0min` : ""}`;
};

const COMIDAS: [string, string, number][] = [["desayuno", "Desayuno", 13], ["comida", "Comida", 17], ["merienda", "Merienda", 20], ["cena", "Cena", 24]];
const COMODIN = (queda: boolean, reserva = 0): [string, string] => {
  const comprados = (n: number) => (n === 1 ? "uno comprado" : `${n} comprados`);
  if (queda) return ["Comodín de la semana: lo tienes", `Si un día no haces lo que toca, salva la racha.${reserva > 0 ? ` Y tienes ${comprados(reserva)} de reserva.` : ""}`];
  if (reserva > 0) return [`Comodín: ${comprados(reserva)}`, "El de la semana está gastado (vuelve el lunes)."];
  return ["Comodín de la semana: gastado", "Vuelve el lunes. Se pueden comprar en la Tienda."];
};
const dias = (n: number) => `${n} ${n === 1 ? "día" : "días"}`;

/** Texto de ayuda del botón «No me encuentro bien hoy». */
const MALESTAR = (a: Agenda): [string, string] => a.ill
  ? ["Hoy no te encuentras bien", "Pulsa si ya estás mejor"]
  : ["No me encuentro bien hoy", a.ill_left > 0 ? `No rompe la racha (te ${a.ill_left === 1 ? "queda 1 día" : `quedan ${a.ill_left} días`})` : "Ya no te quedan días: contaría como no hecho"];

/** Lo que falta hoy para que el día sume. */
function racha(a: Agenda) {
  const quedan = a.slots.filter((r) => !r.done && !r.skip);
  const hoyHecho = a.slots.length > 0 && a.slots.every((r) => r.done);
  const que = [...new Set(quedan.map((r) => (r.id === "cinta" ? "caminar" : "la tabla")))].join(" y ");
  const hoy = a.away && !hoyHecho && a.slots.length > 0 ? "De viaje: ni suma ni rompe. Si lo haces, suma."
    : a.ill
    ? a.ill_left > 0 ? "Hoy no te encuentras bien: ni suma ni rompe." : "Hoy cuenta como día sin hacer: ya habías usado los 2 días de estas dos semanas."
    : a.slots.length === 0 ? "Hoy toca descanso: ni suma ni rompe."
    : hoyHecho ? "Hoy ya suma. ✓"
    : a.slots.some((r) => r.skip && !r.done) ? (a.joker ? "Hoy no lo haces: lo pagará el comodín." : "Hoy no lo haces: sin comodín, la racha se rompe.")
    : `Hoy: te falta ${que} para llegar a ${dias(a.streak + 1)}.`;
  return { hoy };
}

/** Primero lo que se hace: cada rato de ejercicio y el tiempo sentado. Después, la comida y la semana; lo de medirse, abajo. */
export default function Inicio(p: Props) {
  const { user, ver } = p;
  const { data: plan, pedir: pedirPlan } = usar<Plan | null>("get_plan", { userId: user.id }, 30000);
  const { data: a, pedir: pedirA } = usar<Agenda | null>("get_agenda", { userId: user.id }, 30000);
  const { data: h, pedir } = usar<Hoy>("get_today", undefined, 1000);
  const { data: t } = usar<Tension>("get_pressure", { userId: user.id }, 30000);
  const { data: quemado } = usar<Quemado>("get_burned", { userId: user.id }, 5000);
  const { data: pesos } = usar<Peso[]>("get_weights", { userId: user.id }, 30000);
  const { data: c } = usar<Cintura>("get_waist", { userId: user.id }, 60000);
  const { data: menu, pedir: pedirM } = usar<Semana>("get_menu", { userId: user.id, offset: 0 }, 60000);
  const { data: comido, pedir: pedirC } = usar<Comido[]>("get_eaten", { userId: user.id, day: hoyIso() }, 60000);
  const { data: lesiones } = usar<Lesiones>("get_injuries", { userId: user.id }, 60000);
  // «Me he hecho daño» o «Tengo agujetas», abierto para decir qué.
  const [dice, setDice] = useState<"dano" | "agujetas">();
  if (!h || !t || !pesos || !menu || plan === undefined || a === undefined) return null;
  const parte = h.limit ? Math.min(1, h.seated / h.limit) : 0;
  // Todo en minutos completos y a partir del mismo dato: así cambian a la vez y «47 min» + «Aviso en 3 min» suman el límite.
  const ahoraMins = Math.floor(h.seated / 60);
  const total = (Math.floor((h.total - h.seated) / 60) + ahoraMins) * 60;
  // Minutos hasta el siguiente aviso, contados igual que el número grande: 47 min + «Aviso en 3 min» = 50.
  const siguiente = h.nextIn === null ? null : Math.max(1, Math.floor((h.seated + h.nextIn) / 60) - ahoraMins);
  const largo = (h.longest > h.seated ? Math.floor(h.longest / 60) : ahoraMins) * 60;
  const di = (que: "dano" | "agujetas") => (setDice(dice === que ? undefined : que), scrollTo({ top: 0, behavior: "smooth" }));
  const proximo = plan?.days.find((d) => d.date > plan.today && d.tasks.length);
  const haz = (what: string, id = "") => invoke("agenda_do", { userId: user.id, what, id }).then(pedirA);
  const ratos = a?.slots ?? [];
  return (
    <>
      <EnViaje cambiado={pedirA} />
      {a?.yesterday && <AvisoAyer y={a.yesterday} cerrar={() => haz("seen", a.yesterday!.day)} />}
      <ProponEstirar user={user} />
      {plan && <Lesion user={user} carga={a?.load} abierto={dice === "dano"} cerrar={() => setDice(undefined)} cambiado={() => (pedirA(), pedirPlan())} />}
      {plan && <Agujetas user={user} abierto={dice === "agujetas"} cerrar={() => setDice(undefined)} cambiado={() => (pedirA(), pedirPlan())} />}
      <ResumenSemana user={user} />
      <Animos user={user} ver={ver} />
      <Cinta user={user} abrir={p.caminar} />
      {!plan && <Primero empezar={p.asistente} />}
      <div className="mosaico hoy">
        {ratos.map((r) => <Tarjeta key={r.id} r={r} carga={r.id === "cinta" && !lesiones?.now.some((x) => CARGA[x.part]) ? a?.load : null} ill={!!a?.ill} away={!!a?.away} empezar={() => (void haz("go", r.id), r.how === "bike" ? (sessionStorage.setItem("abrir-actividad", "bici"), ver("entrenar")) : r.id === "cinta" ? p.caminar() : p.entrenar(r.left))} haz={(w) => haz(w, r.id)} />)}
        {plan && ratos.length === 0 && (
          <div className="b-rato descanso"><small>Hoy</small><strong>Descanso</strong><small>{proximo ? `${diaDe(proximo.date)}: ${proximo.title.toLowerCase()}.` : ""} {lesiones?.now.length ? "Deja que se recupere." : "Si te apetece, un paseo."}</small><Figura id="andar" /></div>
        )}
        <button className="b-silla" onClick={() => void invoke(h.promised ? "cancel_stand" : "answer_alert", h.promised ? {} : { stand: true }).then(pedir)} disabled={!h.present} style={{ "--p": `${parte * 100}%` } as CSSProperties}>
          <small>{h.out !== null ? "Fuera de la silla" : h.present ? "Sentado" : "Sentado hoy"}</small>
          <strong className="num">{h.present ? <>{ahoraMins}<i> min</i></> : duracion(total).replace(/\smin$/, "")}{!h.present && total < 3600 && <i> min</i>}</strong>
          <small className="aviso-silla">{h.out !== null ? (h.out > 5 ? `Si no vuelves en ${h.out < 60 ? `${h.out} s` : "2 min"}, cuenta como levantado` : "Apuntando que te has levantado") : h.promised ? "Esperando a que te levantes" : !h.present ? "Ahora no estás en el PC" : h.paused ? "Avisos en pausa" : h.stayed ? "Dijiste que te levantabas" : h.seated >= h.limit ? <>Toca levantarse{siguiente !== null && <><br /><span className="otro-aviso">otro aviso en {siguiente} min</span></>}</> : `Aviso en ${siguiente ?? Math.round(h.limit / 60) - ahoraMins} min`}</small>
          {h.present && <span className={`avance ${parte >= 1 ? "tarde" : ""}`} aria-hidden />}
          <span className="cifras-silla">
            {h.present && <span><b className="num">{duracion(total)}</b><small>hoy</small></span>}
            <span><b className="num">{h.stands}</b><small>{h.stands === 1 ? "vez en pie" : "veces en pie"}</small></span>
            {largo > 0 && <span><b className="num">{duracion(largo)}</b><small>el más largo</small></span>}
          </span>
          <Figura id={!h.present || h.out !== null ? "vacio" : h.seated >= h.limit ? "silla" : "sentado"} />
        </button>
      </div>
      <div className="mosaico abajo-hoy">
        {a && (
          <div className="b-semana" role="button" tabIndex={0} onClick={() => ver("entrenar")} onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && ver("entrenar")}>
            <small>Racha</small>
            <strong className="num">{a.streak}<em> {a.streak === 1 ? "día" : "días"}</em></strong>
            <small className="hoy-racha">{racha(a).hoy}</small>
            <span>{a.week.map(([d, st0]) => {
              const st = estadoDe(d, st0, a.today);
              const titulo = TITULO[st];
              return <i key={d} className={`${d === a.today ? "eshoy" : ""} e-${st}`} title={titulo}>{diaDe(d)[0]}<b>{MARCA[st]}</b></i>;
            })}</span>
            {quemado && <Quemadas q={quemado} />}
            <span className="iconos-racha">
              <button className="malestar con-ayuda" aria-label="Tengo agujetas. Hoy, más suave donde las tengas" onClick={(e) => (e.stopPropagation(), di("agujetas"))}>
                <svg viewBox="0 0 24 24" aria-hidden><path d="M13.5 3L6 13.5h5L10 21l7.500-10.500h-5z" /></svg>
                <Ayuda titulo="Tengo agujetas" texto="Hoy, más suave donde las tengas" donde="abajo-dcha" />
              </button>
              <button className="malestar con-ayuda" aria-label="Me he hecho daño. Adapta el plan hasta que estés bien" onClick={(e) => (e.stopPropagation(), di("dano"))}>
                <svg viewBox="0 0 24 24" aria-hidden><g transform="rotate(-45 12 12)"><rect x="2.5" y="8" width="19" height="8" rx="4" /><path d="M8.5 8v8M15.500 8v8M11 11v.01M13 11v.01M11 13.200v.01M13 13.200v.01" /></g></svg>
                <Ayuda titulo="Me he hecho daño" texto="Adapta el plan hasta que estés bien" donde="abajo-dcha" />
              </button>
              {!a.away && (a.ill || ratos.some((r) => !r.done)) && (
                <button className="malestar con-ayuda" aria-pressed={a.ill} aria-label={MALESTAR(a).join(". ")} onClick={(e) => (e.stopPropagation(), void haz(a.ill ? "well" : "ill"))}>
                  <svg viewBox="0 0 24 24" aria-hidden><path d="M10 14.3V5a2 2 0 0 1 4 0v9.3a4 4 0 1 1-4 0zM12 17.5v-6.5" /></svg>
                  <Ayuda titulo={MALESTAR(a)[0]} texto={MALESTAR(a)[1]} donde="abajo-dcha" />
                </button>
              )}
              {/* Dorada mientras quede alguno: si el de la semana está gastado, la ocupa uno comprado y el «+N» baja uno. */}
              <b className={`comodin con-ayuda ${a.joker || a.reserve > 0 ? "" : "gastado"}`} role="img" tabIndex={0} aria-label={COMODIN(a.joker, a.reserve).join(". ")}>★{a.reserve - (a.joker ? 0 : 1) > 0 && <small className="reserva">+{a.reserve - (a.joker ? 0 : 1)}</small>}<Ayuda titulo={COMODIN(a.joker, a.reserve)[0]} texto={COMODIN(a.joker, a.reserve)[1]} donde="abajo-dcha" /></b>
            </span>
          </div>
        )}
        <BloquePeso user={user} pesos={pesos} c={c} ver={() => ver("peso")} />
        <BloqueTension t={t} ver={() => ver("tension")} />
        <BloqueComida user={user} menu={menu} comido={comido ?? []} ver={ver} cambiado={() => (pedirM(), pedirC())} />
      </div>
    </>
  );
}

type Quemado = { kcal: number; goal: number | null };

/** Las calorías quemadas hoy con el ejercicio. Con meta (lo que se quema haciendo lo que toca), una barra; lo que pasa de ella, en otro color. */
function Quemadas({ q }: { q: Quemado }) {
  const { kcal, goal } = q;
  const n = (x: number) => x.toLocaleString("es");
  const de = Math.max(goal ?? 0, kcal, 1);
  const pasa = goal ? kcal - goal : 0;
  const nota = !goal ? "" : pasa > 0 ? `${n(pasa)} de más` : pasa === 0 ? "Conseguido" : `Faltan ${n(-pasa)}`;
  return (
    <div className="quemadas">
      <small><span>Quemadas hoy <b className="num">{n(kcal)}</b>{goal ? ` de ${n(goal)}` : ""} kcal</span><span>{nota}</span></small>
      {goal && (
        <div role="img" aria-label={`${n(kcal)} de ${n(goal)} kcal. ${nota}`}>
          <i style={{ width: `${(Math.min(kcal, goal) / de) * 100}%` }} />
          {pasa > 0 && <i className="demas" style={{ width: `${(pasa / de) * 100}%` }} />}
        </div>
      )}
    </div>
  );
}

/** Quién me ha animado hoy, hasta que se lo devuelva o lo cierre. */
function Animos({ user, ver }: { user: User; ver: (v: Vista) => void }) {
  const { data, pedir } = usar<{ cheered: Animado[]; offers?: Oferta[] }>("get_share", { userId: user.id }, 10000);
  const l = data?.cheered.filter((a) => a.show) ?? [];
  const ofertas = <Ofertas l={data?.offers ?? []} user={user} hecho={pedir} />;
  if (!l.length) return ofertas;
  return (<>{ofertas}
    <div className="bloque animos">
      <Accion ico="cerrar" className="cerrar-receta" titulo="Cerrar" sinAyuda onClick={() => void invoke("cheer_seen").then(pedir)} />
      {l.map((a) => (
        <div key={a.id}>
          <Avatar icono={cara(a)} color="var(--cardio)" />
          <p><b><button className="enlace dentro" onClick={() => verGente(a.id, ver)}>{a.name}</button> te ha animado 👏</b> <span className="soft">{hace(a.at)}</span></p>
          <button className="go" onClick={() => invoke("cheer", { to: a.id }).then(pedir)}>Devolvérselo</button>
        </div>
      ))}
    </div></>
  );
}

/** Lo que quedó sin hacer ayer y qué ha pasado con la racha. Sale una vez: al cerrarlo no vuelve. */
function AvisoAyer({ y, cerrar }: { y: Ayer; cerrar: () => void }) {
  const que = y.what.map((w) => (w === "fuerza" ? "la tabla" : "caminar")).join(" y ") || "lo que tocaba";
  const efecto = y.effect === "joker" || y.effect === "reserve"
    ? `Lo ha pagado ${y.effect === "joker" ? "el comodín de la semana" : "un comodín de los comprados"}: la racha sigue en ${y.streak} ${y.streak === 1 ? "día" : "días"}.`
    : y.effect === "broken" ? `Se ha roto la racha de ${y.streak} ${y.streak === 1 ? "día" : "días"}. Hoy empieza otra.` : "No había racha que perder: hoy puedes empezar una.";
  return (
    <div className={`bloque aviso-ayer ${y.effect}`}>
      <p><b>Ayer quedó sin hacer {que}.</b> {efecto}</p>
      <button className="go b" onClick={cerrar}>Entendido</button>
    </div>
  );
}

function Tarjeta({ r, carga, ill, away, empezar, haz }: { r: Rato; carga?: Carga | null; ill: boolean; away: boolean; empezar: () => void; haz: (what: string) => void }) {
  const falta = r.at - ahoraMin();
  const cinta = r.id === "cinta";
  // Lo empezado se sigue: queda lo que falta, no el rato entero.
  const hechos = r.items.length - r.left.length;
  const empezado = !r.done && (cinta ? llevado(r) > 0 : hechos > 0);
  const quedan = cinta ? quedaCardio(r) : r.left.length;
  const cuando = r.done ? "Hecho" : r.skip ? "Hoy no" : empezado ? "A medias" : away ? "Opcional" : falta > 0 ? `A las ${hora(r.at)}` : falta > -60 ? "Ahora" : `Tocaba a las ${hora(r.at)}`;
  const nombres = (empezado ? r.left.map((i) => r.names[r.items.findIndex((x) => x.exercise === i.exercise)] ?? "") : r.names).filter(Boolean);
  return (
    <div className={`b-rato ${cinta ? "es-cinta" : "es-fuerza"} ${r.done ? "hecho" : ""} ${r.skip ? "saltado" : ""}`}>
      <small>{r.name} · {cuando}</small>
      <strong>{cinta ? (empezado ? `Quedan ${cuanto(r, quedan)}` : `${cuanto(r)} ${COMO[(r.how || "walk") as Como].haciendo}`) : empezado ? `Quedan ${quedan} de ${r.items.length}` : `${r.names.length} ejercicios`}</strong>
      <small>{cinta
        ? (r.done ? `${cuanto(r, llevado(r))} hoy.` : empezado ? `${llevas(r)}.` : r.how === "bike" ? "Apúntala al terminar. Cuenta también lo que camines." : "En la cinta, la app lleva la velocidad y la cuesta.")
        : `${nombres.slice(0, 3).join(", ")}${nombres.length > 3 ? ` y ${nombres.length - 3} más` : ""}.${empezado ? "" : ` Unos ${r.minutes} min.`}`}</small>
      {carga && <small>{carga.today ? "En dos días llevas" : "En los dos últimos días anduviste"} {enTiempo(carga.minutes * 60)} y el plan pedía {enTiempo(carga.planned * 60)}: {carga.today && r.done ? "mañana" : "hoy"}, con lo que toca basta.</small>}
      {(empezado || (cinta && r.done)) && <span className="avance" style={{ "--p": `${Math.min(100, cinta ? parteCardio(r) * 100 : (hechos / r.items.length) * 100)}%` } as CSSProperties} />}
      {!r.done && (r.skip ? (
        <span className="fila acciones"><Accion ico="volver" titulo="Al final, sí" texto="Vuelve a contar para hoy" onClick={() => haz("unskip")} /></span>
      ) : (
        <span className="fila acciones">
          <Accion ico="empezar" principal titulo={r.how === "bike" ? "Apuntarla" : empezado ? "Seguir" : "Empezar"} texto={r.how === "bike" ? "Al terminar la bici" : undefined} onClick={empezar} />
          {!ill && !away && <Accion ico="no" titulo="Hoy no" texto="Gasta el comodín; sin él, se rompe la racha" onClick={() => haz("skip")} />}
        </span>
      ))}
      <Figura id={cinta ? COMO[(r.how || "walk") as Como].figura : r.left[0]?.exercise ?? r.items[0]?.exercise ?? "sentadilla"} />
    </div>
  );
}

function BloquePeso({ user, pesos, c, ver }: { user: User; pesos: Peso[]; c?: Cintura; ver: () => void }) {
  return <button className="b-peso chico" onClick={ver}><DatosPeso user={user} pesos={pesos} c={c} /></button>;
}

/** Un dibujo sencillo para cada comida. */
const ICONO: Record<string, ReactNode> = {
  // Una taza humeante.
  desayuno: <path d="M4 10h12v4.5a5 5 0 0 1-5 5H9a5 5 0 0 1-5-5V10zM16 11.5h1.5a2.5 2.5 0 0 1 0 5H15.5M7.5 3.5c-.8 1 .8 2 0 3.2M11.5 3.5c-.8 1 .8 2 0 3.2M3 21.5h14" />,
  // El mismo que la sección Comida del menú.
  comida: <path d="M3 11.5h18a9 9 0 0 1-5.5 8.300h-7A9 9 0 0 1 3 11.5zM8 8c0-1.5 1.200-1.5 1.200-3M12 8c0-1.5 1.200-1.5 1.200-3M16 8c0-1.5 1.200-1.5 1.200-3" />,
  // Una manzana.
  merienda: <path d="M12 8c-1.5-1.3-5.5-1.8-6.8 2-1.200 3.600.8 9 3.800 9.500 1.200.2 2-.6 3-.6s1.800.8 3 .6c3-.5 5-5.900 3.800-9.500C17.500 6.200 13.500 6.700 12 8zM12 8c0-2 .8-3.400 2.500-4.300M12 6.500c-1.200-1.800-3-2-4-1.700" />,
  // Un cuenco y la luna.
  cena: <path d="M3 12.5h18a9 9 0 0 1-5.500 7.500h-7A9 9 0 0 1 3 12.5zM17.500 3.200a3.600 3.600 0 1 0 3.300 5.200 3 3 0 0 1-3.300-5.200z" />,
};
const PICOTEO = "picoteo";

/** El nombre entero de una comida sale en un globo solo si en su tarjeta no cabe. */
const cabe = ({ currentTarget: e }: { currentTarget: HTMLElement }) => {
  const b = e.querySelector("b")!;
  e.toggleAttribute("data-cortado", b.scrollHeight > b.clientHeight + 1);
};

/** La comida que toca, grande y con sus botones; las demás, en pequeño con cómo van; y las calorías del día. */
function BloqueComida({ user, menu, comido, ver, cambiado }: { user: User; menu: Semana; comido: Comido[]; ver: (v: Vista) => void; cambiado: () => void }) {
  // La comida que se está cambiando por otra cosa, aquí mismo.
  const [cambia, setCambia] = useState<string>();
  // «Hay que comprar», abierto o no: se recuerda en cada aparato.
  const [compra, setCompra] = useState(() => localStorage.getItem("ver-compra") === "1");
  const verCompra = (on: boolean) => (setCompra(on), localStorage.setItem("ver-compra", on ? "1" : "0"));
  // Lo último que se ha cambiado o saltado, para poder deshacerlo aquí mismo.
  const [hecho, setHecho] = useState<{ texto: string; deshacer: () => void }>();
  const [fallo, setFallo] = useState("");
  const { data: foods } = usar<Alimento[]>("get_foods");
  // Las comidas, las calorías y, debajo, la proteína y la fibra del día.
  const { data: prot, pedir: pedirP } = usar<ProteinaDia>("get_day_protein", { userId: user.id, n: comido.length }, 120000);
  const hoy = COMIDAS.map(([id, nombre, hasta]) => {
    const c = menu.meals.find((m) => m.day === menu.today && m.meal === id);
    const apuntado = comido.filter((e) => e.meal === id);
    const estado = apuntado.length || c?.done ? "hecha" : c?.skipped ? "saltada" : c && comidaPasada(c.day, c.meal, menu.today) ? "paso" : "queda";
    const kcal = apuntado.length ? apuntado.reduce((t, e) => t + (e.kcal ?? 0), 0) : c ? plato(c).kcal ?? 0 : 0;
    return { id, nombre, hasta, c, apuntado, estado, kcal };
  }).filter((x) => x.c || x.apuntado.length);
  const toca = hoy.find((x) => x.estado === "queda");
  const llevas = comido.reduce((t, e) => t + (e.kcal ?? 0), 0);
  const pendiente = hoy.filter((x) => x.estado === "queda").reduce((t, x) => t + x.kcal, 0);
  // Picoteo y lo de fuera del menú, juntos en la barra.
  const picoteo = comido.filter((e) => e.meal === PICOTEO || e.meal === "extra").reduce((t, e) => t + (e.kcal ?? 0), 0);
  const escala = Math.max(menu.kcal, llevas + pendiente, 1);
  const pct = (k: number) => `${(k / escala) * 100}%`;
  const listo = () => (setFallo(""), cambiado(), pedirP());
  const err = (e: unknown) => setFallo(frase(String(e)));
  const he = (c: Comida) => void comer(user, c).then(() => (setHecho(undefined), listo()), err);
  const volver = (meal: string) => void invoke("menu_restore", { userId: user.id, day: menu.today, meal }).then(() => (setHecho(undefined), listo()), err);
  const saltar = (c: Comida, on = true) => void invoke("menu_skip", { userId: user.id, day: c.day, meal: c.meal, on }).then(() => {
    setHecho(on ? { texto: `Te saltas ${c.meal === "comida" ? "la comida" : `la ${c.meal}`}.`, deshacer: () => saltar(c, false) } : undefined);
    listo();
  }, err);
  const otra = (c: Comida, a: Apunte) => guardarOtra(user, a, c).then(() => {
    setCambia(undefined);
    // Sin aviso: la tarjeta ya dice «✓ Otra cosa», y se deshace desde la receta.
    setHecho(undefined);
    listo();
  });
  const receta = (meal: string) => (sessionStorage.setItem("abrir-comida", meal), ver("comer"));
  // Por la tarde, si falta proteína aun con lo que queda, se dice (y en Comida están las ideas).
  const tarde = horaLogica() >= 17;
  const falta = tarde && prot && prot.left > 5 ? Math.round(prot.left) : 0;
  // La fibra, solo si también falta (aun con lo que queda por comer).
  const faltaFibra = tarde && prot ? Math.round(Math.max(0, prot.fiberTarget - prot.fiber - prot.fiberPending)) : 0;
  const otraCosa = (x: (typeof hoy)[number]) => !!x.c?.custom || x.apuntado.some((e) => !e.planned);
  const que = (x: (typeof hoy)[number]) => x.estado === "hecha"
    ? otraCosa(x) ? "✓ Otra cosa" : "✓ Comido"
    : x.estado === "saltada" ? "Te la saltas" : x.estado === "paso" ? "Ya pasó" : x === toca ? "Ahora" : x.c?.custom ? "Después · otra cosa" : "Después";
  const platoDe = (x: (typeof hoy)[number]) => x.apuntado.length && otraCosa(x) ? x.apuntado.map((e) => e.name).join(", ") : x.c ? plato(x.c).name : x.apuntado.map((e) => e.name).join(", ");
  const p = toca?.c && plato(toca.c);
  return (
    <div className={`b-comida bloque-comida ${compra ? "con-compra" : ""}`}>
      <div className="col-comer">
      <div className="kcal-dia">
        <small>Hoy comes</small>
        <small className="num"><b>{llevas.toLocaleString("es")}</b> de {menu.kcal.toLocaleString("es")} kcal{pendiente > 0 && ` · con lo que queda, ${(llevas + pendiente).toLocaleString("es")}`}</small>
        <span className="barra-kcal" role="img" aria-label={`Llevas ${llevas} de ${menu.kcal} kcal`}>
          {hoy.filter((x) => x.estado === "hecha").map((x) => <i key={x.id} className={`k-${x.id}`} style={{ width: pct(x.kcal) }} title={`${x.nombre}: ${x.kcal} kcal`} />)}
          {picoteo > 0 && <i className="k-picoteo" style={{ width: pct(picoteo) }} title={`Picoteo: ${picoteo} kcal`} />}
          {hoy.filter((x) => x.estado === "queda").map((x) => <i key={x.id} className="k-queda" style={{ width: pct(x.kcal) }} title={`${x.nombre}, aún no: ${x.kcal} kcal`} />)}
        </span>
        <LineaNutri p={prot} />
      </div>
      {hecho && (
        <p className="recien">{hecho.texto} <button className="enlace dentro" onClick={hecho.deshacer}>Deshacer</button></p>
      )}
      {toca && p && cambia === toca.id ? (
        <OtraCosa user={user} className="en-panel" en={toca.c} foods={foods ?? []} guardar={(a) => otra(toca.c!, a)} hecho={() => (setCambia(undefined), setHecho(undefined), listo())} cancelar={() => setCambia(undefined)} />
      ) : toca && p ? (
        <div className="toca">
          <svg viewBox="0 0 24 24" aria-hidden>{ICONO[toca.id]}</svg>
          <div>
            <small>{toca.nombre} · hasta las {toca.hasta === 24 ? "12 de la noche" : `${toca.hasta}:00`}{p.otra ? " · otra cosa" : ""}</small>
            <button className="plato" onClick={() => receta(toca.id)}>{p.name}</button>
            {p.otra && <small>En vez de {toca.c!.name.toLowerCase()}</small>}
            <small>{[cifras(p), !p.otra && !toca.c!.leftover_of && toca.c!.minutes ? `${toca.c!.minutes} min` : ""].filter(Boolean).join(" · ")}</small>
            <span className="fila acciones">
              <Accion ico="comido" principal titulo="He comido esto" texto={p.otra ? p.name : undefined} onClick={() => he(toca.c!)} />
              <Accion ico="otra" titulo="Comes algo distinto" texto={p.otra ? "Cambiarla por otra cosa" : undefined} onClick={() => setCambia(toca.id)} />
              <Accion ico="saltar" titulo="Me la salto" texto="Ni se compra ni se cocina" onClick={() => saltar(toca.c!)} />
              {p.otra && <Accion ico="volver" titulo="Volver a la receta" texto={toca.c!.name} onClick={() => volver(toca.id)} />}
            </span>
          </div>
        </div>
      ) : (
        <div className="toca hecho">
          <svg viewBox="0 0 24 24" aria-hidden>{ICONO.cena}</svg>
          <div><strong>{hoy.every((x) => x.estado !== "queda") && hoy.some((x) => x.estado === "hecha") ? "Hoy ya está todo" : "Hoy no queda nada por comer"}</strong>
            <button className="enlace dentro" onClick={() => ver("comer")}>Ver mañana y la semana</button></div>
        </div>
      )}
      {fallo && <p className="error" role="alert">{fallo}</p>}
      <div className="otras">
        {hoy.filter((x) => x !== toca).map((x) => (
          <button key={x.id} className={`otra e-${x.estado}`} onClick={() => (x.c ? receta(x.id) : ver("comer"))} onPointerEnter={cabe} onFocus={cabe} aria-label={`${x.nombre}: ${platoDe(x)}`}>
            <svg viewBox="0 0 24 24" aria-hidden>{ICONO[x.id]}</svg>
            <small>{x.nombre}</small>
            <b>{platoDe(x)}</b>
            <span className="globo" aria-hidden>{platoDe(x)}</span>
            <small>{que(x)}{(x.estado === "hecha" || x.estado === "queda") && x.kcal ? ` · ${x.kcal} kcal` : ""}</small>
          </button>
        ))}
      </div>
      {(falta > 0 || faltaFibra > 2) && (
        <button className="enlace dentro falta-prot" onClick={() => ver("comer")}>
          Te faltan unos {[falta > 0 && `${falta} g de proteína`, faltaFibra > 2 && `${faltaFibra} g de fibra`].filter(Boolean).join(" y ")}: ver con qué {falta > 0 && faltaFibra > 2 ? "completarlas" : "completarla"}
        </button>
      )}
        <button className={`flecha-compra ${compra ? "abierta" : ""}`} aria-expanded={compra} aria-label={compra ? "Ocultar lo que hay que comprar" : "Ver lo que hay que comprar"} onClick={() => verCompra(!compra)}>
          <svg viewBox="0 0 24 24" aria-hidden><path d="M9 5l7 7-7 7" /></svg><span>Hay que comprar</span>
        </button>
      </div>
      {compra && <HayQueComprar user={user} ver={() => ver("compra")} />}
    </div>
  );
}

function BloqueTension({ t, ver }: { t: Tension; ver: () => void }) {
  return <button className="b-tension chico" onClick={ver}><DatosTension t={t} /></button>;
}
