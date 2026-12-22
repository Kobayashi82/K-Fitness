import { useEffect, useRef, useState } from "react";
import { useAtras } from "./atras";
import { type Atajo, kcalAtajo, nutriAtajo } from "./Picoteo";
import { avisaMonedas, DibujoPremio } from "./premio";
import { Accion, AccionCompra, cifras, comer, enLista, Falta, NOMBRES, plato } from "./platos";
import { type Apunte, corregirOtra, CorregirOtra, guardarOtra, OtraCosa } from "./OtraCosa";
import { type Alimento, type Aprovecha, type Comida, cualComida, comidaPasada, type Comido, diaDe, type Monedero, type Nutri, falta, frase, haceDe, horaDe, invoke, isoDia, num, type ProteinaDia, type Semana, type User, usar, horaLogica, logica } from "./api";
import { useRecuerda } from "./recuerda";
import { Ajustar } from "./Ajustar";
import { Aprovechar, Opciones } from "./Aprovechar";

const ORDEN = ["desayuno", "comida", "merienda", "cena"];

/** La receta abierta, con lo que se puede hacer con ella. */
function Receta({ user, c, todas, today, cambiado, cerrar, semana, coach, ya = [] }: {
  coach: () => void; user: User; c: Comida; todas: Comida[]; today: string; cambiado: () => void; cerrar: () => void; semana?: boolean; ya?: Comido[];
}) {
  const [fallo, setFallo] = useState("");
  const [gusto, setGusto] = useState(false);
  const [doble, setDoble] = useState(false);
  const [cambiando, setCambiando] = useState(false);
  const [ajustando, setAjustando] = useState(false);
  const { data: foods } = usar<Alimento[]>("get_foods");
  useEffect(() => setAjustando(false), [c.day, c.meal, c.id]);
  // En el móvil la receta sale encima de la lista: si no se ve, se baja (o sube) hasta ella.
  const caja = useRef<HTMLElement>(null);
  useEffect(() => {
    const r = caja.current?.getBoundingClientRect();
    if (r && (r.top < 0 || r.top > innerHeight - 120)) caja.current!.scrollIntoView({ behavior: "smooth", block: "start" });
  }, [c.day, c.meal]);
  // Ya comida: no se compra ni se cambia. Si fue otra cosa sin pasar por «Otra cosa» (antes del 2026-12-16), se dice aquí.
  const comida = ya.length > 0;
  const otraYa = comida && !c.custom && !ya.some((x) => x.planned) ? ya : [];
  const paso = comidaPasada(c.day, c.meal, today) || comida;
  const hecho = (p: Promise<unknown>) => p.then(() => (setFallo(""), setGusto(false), setDoble(false), setCambiando(false), setAjustando(false), cambiado()), (e) => setFallo(frase(String(e))));
  const orden = (cmd: string, extra: Record<string, unknown> = {}) => hecho(invoke(cmd, { userId: user.id, day: c.day, meal: c.meal, ...extra }));
  const cambio = intercambiable(c, todas.filter((m) => m.day === c.day), ya);
  const clave = `${c.day}|${c.meal}`;
  const sobras = todas.filter((m) => m.leftover_of === clave);
  const origen = c.leftover_of?.split("|");
  // Las sobras, a una comida o cena de después, como mucho tres días más tarde.
  const pos = (m: Comida) => `${m.day}${ORDEN.indexOf(m.meal)}`;
  const limite = isoDia(new Date(new Date(`${c.day}T12:00`).getTime() + 3 * 86400000));
  const fuerte = ["comida", "cena"].includes(c.meal);
  const destinos = fuerte && !c.done && !c.custom && !c.leftover_of && !paso
    ? todas.filter((m) => ["comida", "cena"].includes(m.meal) && pos(m) > pos(c) && m.day <= limite && !m.done && !m.leftover_of && m.portions === 1).slice(0, 4)
    : [];
  // Lo que se come de verdad, si no es la receta: va arriba, y la receta queda plegada.
  const otra = c.custom ? [c.custom] : otraYa;
  const nombre = otra.length ? otra.map((x) => x.name).join(", ") : c.name;
  const preguntar = () => (sessionStorage.setItem("coach-comida", JSON.stringify({ day: c.day, meal: c.meal, name: nombre })), coach());
  const nutrientes = (n: Nutri) => (
    <p className="nutrientes">
      {([["protein", "proteína"], ["carbs", "hidratos"], ["fat", "grasa"], ["fiber", "fibra"]] as const).map(([k, t]) => n[k] !== null && <span key={k}><b>{Math.round(n[k])} g</b> {t}</span>)}
    </p>
  );
  const resumen = <><p>{!c.leftover_of && `${c.minutes} minutos. `}{c.kcal} kcal{c.portions > 1 ? " la ración" : ""}.</p>{nutrientes(c)}</>;
  const quitados = c.parts.filter((p) => p.grams === 0);
  // Lo que se les cambia a unas sobras.
  const sin = quitados.length ? `, sin ${y(quitados.map((p) => p.name.toLowerCase()), "ni")}` : "";
  const anade = c.adds.length ? ` Añádeles ${y(c.adds.map((a) => a.toLowerCase()))}.` : " No hay que cocinar ni comprar nada.";
  const preparar = (
    <>
      <h2>{c.portions > 1 ? `Para ${c.portions} raciones` : "Para una persona"}</h2>
      <ul>{c.needs.map((n, i) => <li key={n} className={c.changed.includes(i) ? "ajustado" : undefined}>{n}</li>)}{quitados.map((p) => <li key={p.id} className="quitado">{p.name}</li>)}</ul>
      <h2>Cómo se hace</h2>
      <ol>{c.steps.map((p) => <li key={p}>{p}</li>)}</ol>
    </>
  );
  return (
    <aside className="receta" ref={caja}>
      <Accion ico="cerrar" className="cerrar-receta" titulo="Cerrar" onClick={cerrar} sinAyuda />
      <p className="soft">{NOMBRES[c.meal]}, {diaDe(c.day).toLowerCase()}</p>
      <h1>{nombre}</h1>
      {otra.length ? <>
        {otra.map((x, i) => <div key={i}>{x.detail && <p className="soft">{x.detail}</p>}{x.kcal !== null && <p>{x.kcal} kcal.</p>}{nutrientes(x)}</div>)}
        <button className="go b" onClick={() => hecho(invoke("menu_restore", { userId: user.id, day: c.day, meal: c.meal }))} title="Quita la otra cosa (y lo apuntado de ella) y vuelve a la receta del menú">Volver a la receta del menú</button>
        <details className="la-del-menu"><summary>La del menú era: {c.name}</summary>{resumen}{!origen && preparar}</details>
      </> : resumen}
      {!c.custom && !comida && c.missing && <p className={c.missing.length ? "falta" : "lo-hay"}>{falta(c.missing)}.</p>}
      {origen && !otra.length && <p className="ojo">Son las sobras de {cualComida(origen[0], origen[1], today)}{sin}.{anade}</p>}
      {sobras.length > 0 && <p className="ojo">Haces el doble: sobra para {sobras.map((m) => cualComida(m.day, m.meal, today)).join(" y ")}.</p>}
      {c.free > 0 && <p className="ojo">{paso || c.done ? "Ha sobrado" : "Haces de más: queda"} {c.free === 1 ? "una ración" : `${c.free} raciones`}. {paso || c.done ? "Está" : "Estará"} en Comida → Hoy, en «Sobras», para ponerla cuando quieras.</p>}
      {!origen && !otra.length && preparar}
      <div className="fila acciones">
        <Accion ico="coach" titulo="Preguntar al coach" texto="Sobre esta comida" onClick={preguntar} />
        {c.custom && <Accion ico="lapiz" titulo="Corregirlo" texto="El nombre o lo que lleva" pulsado={ajustando} onClick={() => setAjustando(!ajustando)} />}
        {!otra.length && !c.skipped && <Accion ico="ajustar" titulo="Ajustar" texto={origen ? "Añadir o quitar algo a las sobras" : "Añadir, quitar o cambiar cantidades"} pulsado={ajustando} onClick={() => setAjustando(!ajustando)} />}
        {!c.done && !paso && (!origen || c.missing) && !c.custom && <AccionCompra m={c} today={today} cambiar={(cmd, on) => orden(cmd, { on })} />}
        {semana && <Accion ico="comido" pulsado={c.done} titulo={c.done ? "Ya la has hecho" : "Ya la he hecho"} texto={c.done ? "Toca para deshacerlo" : "Se descuenta lo gastado de «En casa»"} onClick={() => orden("menu_cook", { on: !c.done })} />}
        {cambio && !comidaPasada(c.day, "cena", today) && <Accion ico="intercambiar" titulo={`Cambiarla por la ${NOMBRES[cambio.meal].toLowerCase()}`} texto={`${plato(cambio).name} pasa aquí, y esto, a la ${NOMBRES[cambio.meal].toLowerCase()}`} onClick={() => hecho(invoke("menu_exchange", { userId: user.id, day: c.day }))} />}
        {!c.done && !comida && <Accion ico="cambiar" titulo="Cambiar por otra" texto="Elige otra receta para esta comida" pulsado={cambiando} onClick={() => setCambiando(!cambiando)} />}
        {c.portions > 1 && !c.done && !paso && <Accion ico="doble" pulsado titulo="Haces el doble" texto="Toca para no hacerlo" onClick={() => orden("menu_leftovers")} />}
        {fuerte && (paso || c.done) && !origen && !otraYa.length && !c.skipped && <AccionSobra c={c} pon={(on) => orden("menu_spare", { on })} />}
        {destinos.length > 0 && c.portions === 1 && <Accion ico="doble" pulsado={doble} titulo="Hacer el doble" texto="La otra ración, para otra comida o cena" onClick={() => setDoble(!doble)} />}
        {!origen && !otra.length && <Accion ico="nogusta" pulsado={gusto} titulo="No me gusta" texto="El plato o alguno de sus ingredientes" onClick={() => setGusto(!gusto)} />}
      </div>
      {ajustando && c.custom && <CorregirOtra key={`${clave}|otra`} user={user} c={c} id={ya.find((x) => !x.planned)?.id} foods={foods ?? []} hecho={() => (setAjustando(false), setFallo(""), cambiado())} cancelar={() => setAjustando(false)} />}
      {ajustando && !c.custom && <Ajustar key={`${clave}|${c.id}`} user={user} c={c} cerrar={() => setAjustando(false)}
        guardar={(tweak, always) => orden("menu_adjust", { tweak, always })} normal={() => hecho(invoke("recipe_plain", { userId: user.id, recipe: c.id }))} />}
      {doble && (
        <div className="opciones-receta">
          <p className="soft">Cocinas dos raciones y la otra es para:</p>
          {destinos.map((m) => <button key={m.day + m.meal} className="go b" onClick={() => orden("menu_leftovers", { toDay: m.day, toMeal: m.meal })}>{frase(cualComida(m.day, m.meal, today)).slice(0, -1)}</button>)}
          <button className="go b" onClick={() => orden("menu_spare", { on: true })}>Ya lo decidiré</button>
        </div>
      )}
      {cambiando && <Opciones user={user} c={c} pon={(recipe) => orden("menu_set", { recipe })} />}
      {gusto && (
        <div className="opciones-receta">
          <p className="soft">No volverá a salir. Se cambia también donde ya estaba. Se deshace en Ajustes, Comida.</p>
          <button className="go b rojo" onClick={() => hecho(invoke("set_dislike", { userId: user.id, kind: "recipe", id: c.id, on: true }))}>Este plato</button>
          {c.items.map(([id, n]) => <button key={id} className="go b" onClick={() => hecho(invoke("set_dislike", { userId: user.id, kind: "ingredient", id, on: true }))}>{n}</button>)}
        </div>
      )}
      {fallo && <p className="error" role="alert">{fallo}</p>}
    </aside>
  );
}

/** «Ha sobrado»: de una comida ya hecha queda una ración para otro día. */
function AccionSobra({ c, pon }: { c: Comida; pon: (on: boolean) => void }) {
  const hay = c.free > 0;
  return <Accion ico="sobras" pulsado={hay} titulo={hay ? "Ha sobrado una ración" : "Ha sobrado"} texto={hay ? "Toca si no ha sobrado" : "Guarda una ración en «Sobras» para otro día"} onClick={() => pon(!hay)} />;
}

/** Se puede cambiar por la otra (la comida por la cena): ninguna está comida y una no son las sobras de la otra. */
const intercambiable = (m: Comida, suyas: Comida[], comido: Comido[]) => {
  const otra = suyas.find((x) => x.meal === (m.meal === "comida" ? "cena" : m.meal === "cena" ? "comida" : ""));
  const libre = (x: Comida) => !x.done && !comido.some((e) => e.meal === x.meal);
  return otra && libre(m) && libre(otra) && ![m, otra].some((x) => x.leftover_of?.startsWith(m.day)) ? otra : undefined;
};

export default function Comer({ user, coach }: { user: User; coach: () => void }) {
  const [offset, setOffset] = useState(0);
  const { data: s, error, pedir } = usar<Semana>("get_menu", { userId: user.id, offset });
  const [abierta, abrir] = useState<string>();
  const [fallo, setFallo] = useState("");
  const [pasados, setPasados] = useRecuerda("semana-pasados", false);
  // Proponer otra vez la semana: se pregunta antes, porque no se puede deshacer.
  const [rehacer, setRehacer] = useState(false);
  useAtras(!!abierta, () => abrir(undefined));
  const receta = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (abierta) receta.current?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [abierta]);
  if (error) return <p className="error" role="alert">{error}</p>;
  if (!s) return null;

  const orden = (cmd: string, c: Comida, on?: boolean) =>
    invoke(cmd, { userId: user.id, day: c.day, meal: c.meal, on }).then(() => (setFallo(""), pedir()), (e) => setFallo(String(e)));
  const dias = [...new Set(s.meals.map((m) => m.day))];
  const primero = dias.filter((d) => d < s.today).length;
  const c = s.meals.find((m) => m.day + m.meal === abierta);

  return (
    <>
      <div className="cab">
        <div>
          <h1>{offset ? "La semana que viene" : "Esta semana"}</h1>
          <p className="soft baja">Pulsa una comida para ver la receta. Lo de los próximos días ya entra en la cesta; el carrito añade una comida que quede más lejos.</p>
        </div>
        <div className="fila">
          <Accion ico="refrescar" pulsado={rehacer} donde="izquierda" titulo="Proponer otros platos" texto="Cambia los que no has elegido tú" onClick={() => setRehacer(!rehacer)} />
          <button className="go b" onClick={() => (setOffset(offset ? 0 : 1), abrir(undefined), setRehacer(false))}>{offset ? "Esta semana" : "La que viene"}</button>
        </div>
      </div>
      {rehacer && (
        <div className="opciones-receta">
          <p className="soft">Se proponen otros platos {offset ? "para toda la semana" : "desde mañana"}, según lo que has comido estos días y lo que hay en casa. Se quedan los que has elegido, los de la cesta, los que no se compran, las sobras y lo que te saltas.</p>
          <button className="go b" onClick={() => void invoke("menu_remake", { userId: user.id, offset }).then(() => (setFallo(""), abrir(undefined), pedir()), (e) => setFallo(frase(String(e)))).then(() => setRehacer(false))}>Proponer otros</button>
        </div>
      )}
      {fallo && <p className="error" role="alert">{fallo}</p>}
      <div className={c ? "menu con" : "menu"}>
        <div className="calles">
          {dias.map((d, i) => {
            if (i < primero && !pasados) return null;
            const suyas = s.meals.filter((m) => m.day === d);
            const libres = suyas.filter((m) => !m.done && !m.leftover_of && !m.custom && !comidaPasada(m.day, m.meal, s.today));
            // Si el día entra solo en la lista, el botón es para no comprar nada de él; si no, para añadirlo todo.
            const dentro = enLista(d, s.today);
            const todas = libres.length > 0 && libres.every((m) => (dentro ? m.nobuy : m.chosen));
            const pasado = d < s.today;
            const kcal = suyas.reduce((a, m) => a + (plato(m).kcal ?? 0), 0);
            const prot = suyas.reduce((a, m) => a + (plato(m).protein ?? 0), 0);
            const fibra = suyas.reduce((a, m) => a + (plato(m).fiber ?? 0), 0);
            return (
              <section key={d} className={`calle ${d === s.today ? "hoyd" : ""} ${pasado ? "pasado" : ""}`}>
                <div className="dia">
                  <b className="num">{+d.slice(8)}</b>
                  <div>
                    <h2>{diaDe(d)}</h2>
                    <p className="soft cifras-dia">{kcal.toLocaleString("es")} kcal<br />{Math.round(prot)} g prot.<br />{Math.round(fibra)} g fibra</p>
                  </div>
                  {!pasado && libres.length > 0 && (
                    <span className="accion-dia">
                      <Accion ico={dentro ? "nocomprar" : "cesta"} pulsado={todas} donde="abajo"
                        titulo={dentro ? (todas ? "No se compra nada de este día" : "No comprar nada de este día") : todas ? "Todo el día en la cesta" : "Todo el día a la cesta"}
                        texto={dentro ? (todas ? "Toca para volver a comprar" : "Ya entra en la lista; tócalo si no lo vas a hacer") : todas ? "Toca para quitarlo" : "Su compra sale en la lista aunque quede lejos"}
                        onClick={() => void Promise.all(libres.filter((m) => (dentro ? m.nobuy : m.chosen) === todas).map((m) => orden(dentro ? "menu_nobuy" : "menu_choose", m, !todas)))} />
                    </span>
                  )}
                </div>
                {suyas.map((m) => {
                  const paso = comidaPasada(m.day, m.meal, s.today);
                  const nota = m.done ? " · Hecha" : m.skipped ? " · Saltada" : paso && !m.custom ? " · Ya pasó" : m.leftover_of ? " · Sobras" : m.custom ? " · Otra cosa" : m.portions > 1 ? " · El doble" : "";
                  return (
                    <div key={m.meal} className={`plato ${m.nobuy && !paso ? "no-compra" : ""} ${m.chosen && !paso ? "si" : ""} ${m.done || (paso && m.custom) ? "hecho" : ""} ${paso && !m.done && !m.custom ? "ya-paso" : ""} ${abierta === d + m.meal ? "ver" : ""}`}>
                      <button className="nombre" aria-expanded={abierta === d + m.meal} onClick={() => abrir(abierta === d + m.meal ? undefined : d + m.meal)}>
                        <span>{NOMBRES[m.meal]}{nota}</span><b className="que">{plato(m).name}</b>
                        {m.missing && !m.custom && !m.nobuy && <Falta l={m.missing} donde="abajo" />}
                      </button>
                      {!paso && !m.done && (!m.leftover_of || m.missing) && !m.skipped && !m.custom && (
                        <span className="accion-plato"><AccionCompra m={m} today={s.today} donde="arriba-dcha" cambiar={(cmd, on) => void orden(cmd, m, on)} /></span>
                      )}
                    </div>
                  );
                })}
              </section>
            );
          })}
        </div>
        {c && <div ref={receta}><Receta coach={coach} user={user} c={c} todas={s.meals} today={s.today} cambiado={pedir} cerrar={() => abrir(undefined)} semana /></div>}
      </div>
      {primero > 0 && <button className="enlace" onClick={() => setPasados(!pasados)}>{pasados ? "Ocultar los días pasados" : "Ver los días pasados"}</button>}
    </>
  );
}

const HORAS: Record<string, [number, number]> = { desayuno: [5, 12], comida: [12, 17], merienda: [17, 20], cena: [20, 29] };
const ahoraToca = () => Object.entries(HORAS).find(([, [a, b]]) => horaLogica() >= a && horaLogica() < b)?.[0] ?? "cena";

/** Las calorías del día en una barra: lo que llevas, lo que traerá lo que queda del menú y lo que falta hasta la referencia. */
function BarraDia({ llevas, meta, fix, queda, p }: { llevas: number; meta: number; /** Lo que se ha corregido la referencia por cómo va el peso. */ fix: number; queda: number; p?: ProteinaDia }) {
  const escala = Math.max(meta, llevas + queda, 1);
  const pc = (k: number) => `${(k / escala) * 100}%`;
  const falta = Math.max(0, meta - llevas);
  return (
    <div className="barra-dia">
      <p><b className="num">{llevas.toLocaleString("es")}</b> de {meta.toLocaleString("es")} kcal <span className="soft">· {llevas > meta ? `te pasas en ${(llevas - meta).toLocaleString("es")}` : `te faltan ${falta.toLocaleString("es")}`}{queda > 0 ? `; con lo que queda del menú, ${(llevas + queda).toLocaleString("es")}` : ""}</span></p>
      <span className="barra-kcal-dia" role="img" aria-label={`Llevas ${llevas} de ${meta} kcal`}>
        <i className="llevas" style={{ width: pc(llevas) }} /><i className="queda" style={{ width: pc(queda) }} />
      </span>
      <LineaNutri p={p} />
      {fix !== 0 && <small className="linea-nutri">{fix > 0 ? `La referencia ha subido ${fix} kcal: estás bajando de peso demasiado deprisa.` : `La referencia ha bajado ${-fix} kcal: tu peso lleva tres semanas parado.`}</small>}
    </div>
  );
}

/** «Proteína 40 de 89 g · Fibra 12 de 25 g», para debajo de las calorías. */
export function LineaNutri({ p }: { p?: ProteinaDia }) {
  if (!p) return null;
  return <small className="linea-nutri">Proteína <b>{num(p.eaten, 0)}</b> de {p.target} g · Fibra <b>{num(p.fiber, 0)}</b> de {p.fiberTarget} g</small>;
}

/** Hoy o mañana: las cuatro comidas del menú, la receta al pulsar y, hoy, «He comido» con la hora. */
export function ComerDia({ user, cual: c1, coach }: { user: User; cual: 0 | 1; coach: () => void }) {
  const fecha = logica(Date.now() + c1 * 86400000);
  const dia = isoDia(fecha);
  // Mañana puede ser ya la semana que viene.
  const lunes = (d: Date) => { const x = new Date(d.getFullYear(), d.getMonth(), d.getDate()); x.setDate(x.getDate() - ((x.getDay() + 6) % 7)); return +x; };
  const offset = lunes(fecha) > lunes(logica()) ? 1 : 0;
  const { data: s, pedir } = usar<Semana>("get_menu", { userId: user.id, offset });
  const { data: otra, pedir: pedirO } = usar<Semana>("get_menu", { userId: user.id, offset: [5, 6, 0].includes(fecha.getDay()) ? 1 : offset });
  const { data: comido, pedir: pedirC } = usar<Comido[]>("get_eaten", { userId: user.id, day: dia }, 30000);
  const { data: foods } = usar<Alimento[]>("get_foods");
  const { data: atajos } = usar<Atajo[]>("get_snacks");
  const { data: monedero, pedir: pedirM } = usar<Monedero>("get_wallet", { userId: user.id });
  const { data: pronto, pedir: pedirP } = usar<Aprovecha>("get_use_soon", { userId: user.id }, 60000);
  const { data: prot, pedir: pedirN } = usar<ProteinaDia>("get_day_protein", { userId: user.id }, 60000);
  // Desde Hoy, al tocar una comida: viene con su receta abierta.
  const [abierta, abrir] = useState<string | undefined>(() => {
    const meal = sessionStorage.getItem("abrir-comida") ?? undefined;
    sessionStorage.removeItem("abrir-comida");
    return meal;
  });
  // La comida que se está cambiando por otra cosa (en su tarjeta), o «extra»: algo más que no está en el menú.
  const [otro, setOtro] = useState<string>();
  // Lo que se está corrigiendo: «m:cena» (la otra cosa de una comida) o «x:12» (algo de fuera del menú).
  const [corrige, setCorrige] = useState<string>();
  const [fallo, setFallo] = useState("");
  useAtras(!!abierta || !!otro || !!corrige, () => (abrir(undefined), setOtro(undefined), setCorrige(undefined)));
  if (!s || !comido) return null;
  const hoy = c1 === 0;
  const del = s.meals.filter((m) => m.day === dia);
  const err = (e: unknown) => setFallo(frase(String(e)));
  const todo = () => (setFallo(""), pedir(), pedirO(), pedirC(), pedirP(), pedirN(), pedirM());
  const saltar = (m: Comida, on: boolean) => invoke("menu_skip", { userId: user.id, day: m.day, meal: m.meal, on }).then(todo, err);
  /** «Al final no lo he comido»: quita lo apuntado y, si era la receta, la vuelve a dejar sin hacer. */
  const descomer = (m: Comida, ya: Comido[]) => Promise.all(ya.map((x) => invoke("uneat", { userId: user.id, id: x.id })))
    .then(() => (m.done ? invoke("menu_cook", { userId: user.id, day: m.day, meal: m.meal, on: false }) : null)).then(todo, err);
  const volver = (m: Comida) => invoke("menu_restore", { userId: user.id, day: m.day, meal: m.meal }).then(todo, err);
  const apunta = (a: Apunte, en?: Comida) => guardarOtra(user, a, en).then(() => (setOtro(undefined), todo()));
  /** Corrige lo apuntado (`id`) y, si era otra cosa en lugar de la receta, también la de esa comida. */
  const corregir = (a: Apunte, id?: number, m?: Comida) => corregirOtra(user, a, id, m).then(() => (setCorrige(undefined), todo()));
  const total = comido.reduce((t, x) => t + (x.kcal ?? 0), 0);
  const c = del.find((m) => m.meal === abierta);
  const picoteo = comido.filter((x) => x.meal === "picoteo");
  const extras = comido.filter((x) => x.meal === "extra");
  // Las que quedan por comer, también las de la semana que viene si ya está cerca.
  const semanas = [...s.meals, ...(otra && otra.meals[0]?.day !== s.meals[0]?.day ? otra.meals : [])];
  const quedan = semanas.filter((m) => !comidaPasada(m.day, m.meal, s.today) && !(m.day === dia && comido.some((x) => x.meal === m.meal)));
  return (
    <>
      <div className="cab">
        <div><h1>{hoy ? "Hoy comes" : `Mañana, ${diaDe(dia).toLowerCase()}`}</h1>
          {hoy
            ? <BarraDia llevas={total} meta={s.kcal} fix={s.fix} queda={del.filter((m) => !comido.some((x) => x.meal === m.meal) && !m.done && !m.skipped && !comidaPasada(m.day, m.meal, s.today)).reduce((t, m) => t + (plato(m).kcal ?? 0), 0)} p={prot} />
            : <p className="soft baja">Pulsa una comida para ver la receta o cambiarla.</p>}</div>
      </div>
      {fallo && <p className="error" role="alert">{fallo}</p>}
      <div className={c ? "menu con" : "menu"}>
        <div className="comidas-dia">
          {del.map((m) => {
            const ya = comido.filter((x) => x.meal === m.meal);
            const paso = comidaPasada(m.day, m.meal, s.today);
            const origen = m.leftover_of?.split("|");
            // Lo comido en su lugar sin «Otra cosa» (de antes del 2026-12-16) también cuenta como otra cosa.
            const otraYa = !m.custom && ya.length > 0 && !ya.some((x) => x.planned);
            const p = otraYa ? { ...plato(m), name: ya.map((x) => x.name).join(", "), kcal: ya.reduce((t, x) => t + (x.kcal ?? 0), 0), protein: null, fiber: null, otra: true } : plato(m);
            const cambiando = otro === m.meal;
            const cambio = intercambiable(m, del, comido);
            // Se corrige la otra cosa puesta en su lugar, o lo único apuntado en su lugar.
            const suyo = ya.filter((x) => !x.planned);
            const antes = m.custom ? m.custom : otraYa && suyo.length === 1 ? suyo[0] : undefined;
            const corrigiendo = !!antes && corrige === `m:${m.meal}`;
            return (
              <section key={m.meal} className={`bloque comida-dia ${ya.length ? "comida-hecha" : ""} ${m.skipped && !ya.length ? "comida-saltada" : ""} ${paso && !ya.length && !m.skipped ? "comida-pasada" : ""} ${m.chosen && !m.done && !paso && !m.leftover_of && !m.custom ? "en-cesta" : ""} ${hoy && m.meal === ahoraToca() && !ya.length && !paso ? "toca-ya" : ""} ${cambiando || corrigiendo ? "cambiando" : ""}`}>
                <div className="cabeza">
                  <button className="nombre" aria-expanded={abierta === m.meal} onClick={() => abrir(abierta === m.meal ? undefined : m.meal)}>
                    <small>{NOMBRES[m.meal]}{ya.length ? (p.otra ? " · ✓ Otra cosa" : " · ✓ Comido") : m.skipped ? " · Te la saltas" : paso ? " · Ya pasó" : origen ? ` · Sobras de ${cualComida(origen[0], origen[1], s.today)}` : m.custom ? " · Otra cosa" : m.portions > 1 ? " · Haces el doble" : ""}</small>
                    <b>{p.name}</b>
                    {p.otra && !origen && <span className="soft">En vez de {m.name.toLowerCase()}</span>}
                    <span className="soft">{[!p.otra && !origen && `${m.minutes} min`, cifras(p, true)].filter(Boolean).join(" · ")}</span>
                    {m.missing && !m.custom && !m.nobuy && !ya.length && !m.done && <Falta l={m.missing} donde="abajo" />}
                  </button>
                </div>
                {ya.map((x) => <p key={x.id} className="soft comido">Comido a las {horaDe(x.ts)}{x.planned || otraYa || (m.custom && x.name === m.custom.name) ? "" : `: ${x.name}${x.kcal ? `, ${x.kcal} kcal` : ""}`}</p>)}
                {corrigiendo ? (
                  <OtraCosa user={user} en={m} pasada={paso} foods={foods ?? []} antes={antes} guardar={(a) => corregir(a, suyo[0]?.id, m.custom ? m : undefined)} cancelar={() => setCorrige(undefined)} />
                ) : cambiando ? (
                  <OtraCosa user={user} en={m} pasada={paso} foods={foods ?? []} guardar={(a) => apunta(a, m)} hecho={() => (setOtro(undefined), todo())} cancelar={() => setOtro(undefined)} />
                ) : (
                  <span className="fila acciones">
                    {!m.skipped && hoy && (ya.length > 0 || m.done
                      ? <Accion ico="comido" pulsado titulo="Comido" texto="Toca si al final no lo has comido" onClick={() => void descomer(m, ya)} />
                      : <Accion ico="comido" titulo="He comido esto" texto={paso ? `Se apunta a la hora ${m.meal === "desayuno" ? "del desayuno" : `de la ${m.meal}`}` : p.otra ? p.name : undefined} onClick={() => void comer(user, m, paso ? haceDe(m.meal) : 0).then(todo, err)} />)}
                    {!ya.length && !m.done && !m.skipped && (hoy || !paso) && <Accion ico="otra" titulo="Comes algo distinto" texto={p.otra ? "Cambiarla por otra cosa" : undefined} onClick={() => setOtro(m.meal)} />}
                    {!cambio ? null : <Accion ico="intercambiar" titulo={`Cambiarla por la ${NOMBRES[cambio.meal].toLowerCase()}`} texto={`${plato(cambio).name} pasa aquí, y esto, a la ${NOMBRES[cambio.meal].toLowerCase()}`} onClick={() => void invoke("menu_exchange", { userId: user.id, day: m.day }).then(todo, err)} />}
                    {!ya.length && !m.done && !paso && <Accion ico="saltar" pulsado={m.skipped} titulo={m.skipped ? "Ya no me la salto" : "Me la salto"} texto={m.skipped ? undefined : "Ni se compra ni se cocina"} onClick={() => void saltar(m, !m.skipped)} />}
                    {!paso && !m.done && (!m.leftover_of || m.missing) && !m.skipped && !m.custom && !ya.length && <AccionCompra m={m} today={s.today} cambiar={(cmd, on) => void invoke(cmd, { userId: user.id, day: m.day, meal: m.meal, on }).then(todo, err)} />}
                    {["comida", "cena"].includes(m.meal) && (ya.length > 0 || m.done) && !otraYa && !origen && <AccionSobra c={m} pon={(on) => void invoke("menu_spare", { userId: user.id, day: m.day, meal: m.meal, on }).then(todo, err)} />}
                    {antes && <Accion ico="lapiz" titulo="Corregirlo" texto="El nombre o lo que lleva" onClick={() => (setOtro(undefined), setCorrige(`m:${m.meal}`))} />}
                    {(m.custom || otraYa) && <Accion ico="volver" titulo="Volver a la receta" texto={m.name} onClick={() => void volver(m)} />}
                  </span>
                )}
              </section>
            );
          })}
        </div>
        {c && <Receta coach={coach} user={user} c={c} todas={semanas} today={s.today} cambiado={todo} cerrar={() => abrir(undefined)} ya={hoy ? comido.filter((x) => x.meal === c.meal) : []} />}
      </div>
      {hoy && pronto && <Aprovechar a={pronto} comidas={quedan} today={s.today}
        poner={(m, recipe) => void invoke("menu_set", { userId: user.id, day: m.day, meal: m.meal, recipe }).then(todo, err)}
        sobra={(x, m) => void invoke("leftover_use", { userId: user.id, key: x.key, day: m.day, meal: m.meal }).then(todo, err)}
        tirar={(x) => void invoke("leftover_drop", { userId: user.id, key: x.key }).then(todo, err)}
        acabar={(item) => void invoke("drop_stock", { key: `i:${item}` }).then(todo, err)} />}
      {hoy && otro !== "extra" && !corrige?.startsWith("x:") && (
        <div className="fuera-menu">
          <button className="go b" onClick={() => setOtro("extra")}>Algo fuera del menú</button>
          {extras.length > 0 && (
            <div className="extras">{extras.map((x) => (
              <div key={x.id} className="extra">
                <small>{horaDe(x.ts)}</small>
                <b>{x.name}</b>
                {x.detail && <small className="detalle-extra">{x.detail}</small>}
                <span>{[x.kcal !== null && `${x.kcal} kcal`, x.protein !== null && `${Math.round(x.protein)} g prot.`, x.fiber !== null && `${Math.round(x.fiber)} g fibra`].filter(Boolean).join(" · ")}</span>
                {x.carbs !== null && x.fat !== null && <small>Hidratos {Math.round(x.carbs)} g · grasa {Math.round(x.fat)} g</small>}
                <Accion ico="lapiz" className="mini corregir-extra" titulo="Corregirlo" sinAyuda onClick={() => (setOtro(undefined), setCorrige(`x:${x.id}`))} />
                <Accion ico="cerrar" className="mini quitar-extra" titulo="Quitar" texto="No lo has comido" donde="arriba-dcha" onClick={() => void invoke("uneat", { userId: user.id, id: x.id }).then(todo, err)} />
              </div>
            ))}</div>
          )}
        </div>
      )}
      {hoy && corrige?.startsWith("x:") && (() => {
        const x = extras.find((e) => `x:${e.id}` === corrige);
        return x && <OtraCosa user={user} className="bloque" meal="extra" foods={foods ?? []} antes={x} guardar={(a) => corregir(a, x.id)} cancelar={() => setCorrige(undefined)} />;
      })()}
      {hoy && otro === "extra" && (
        <OtraCosa user={user} className="bloque" meal="extra" foods={foods ?? []} guardar={(a) => apunta(a)} cancelar={() => setOtro(undefined)} />
      )}
      {hoy && <Proteina p={prot} />}
      {hoy && (
        <div className="bloque picoteo">
          <div className="cab-picoteo">
            <h2>Picoteo {picoteo.length > 0 && <small className="soft">· hoy {picoteo.reduce((t, x) => t + (x.kcal ?? 0), 0)} kcal</small>}</h2>
          </div>
          <div className="atajos">{(monedero?.held ?? []).filter((v) => !v.reserved).map((v) => (
            <button key={`v${v.id}`} className="atajo vale-atajo" title="Gastar el vale y apuntarlo" onClick={() => void invoke("reward_eat", { userId: user.id, id: v.id }).then(() => (avisaMonedas(), pedirM(), todo()), err)}>
              <DibujoPremio p={v.item} /><b>{v.item.name}</b><small>Vale · {v.item.kcal} kcal</small>
            </button>
          ))}{(atajos ?? []).map((x, i) => {
            const k = kcalAtajo(x, foods ?? []);
            return (
              <button key={i} className="atajo" onClick={() => void guardarOtra(user, { meal: "picoteo", name: x.qty ? `${x.name} (${x.qty})` : x.name, n: nutriAtajo(x, foods ?? []), hace: 0 }).then(todo, err)}>
                <svg viewBox="0 0 24 24" aria-hidden><path d="M12 6v12M6 12h12" /></svg><b>{x.name}</b><small>{[x.qty, `${k} kcal`].filter(Boolean).join(" · ")}</small>
              </button>
            );
          })}</div>
          {atajos?.length === 0 && <p className="soft">No tienes botones: se ponen en Ajustes → Comida.</p>}
          {picoteo.length > 0 && (
            <div className="picoteo-hoy">{picoteo.map((x) => (
              <span key={x.id} className="chip">{horaDe(x.ts)} · {x.name}{x.kcal ? ` · ${x.kcal} kcal` : ""}
                <Accion ico="cerrar" className="mini" titulo="Quitar" texto="No lo has tomado" onClick={() => void invoke("uneat", { userId: user.id, id: x.id }).then(todo, err)} />
              </span>
            ))}</div>
          )}
        </div>
      )}
      {hoy && <p className="soft nota ancha">Lo que comas, y cuándo, sirve para proponer la hora de los ejercicios: la tabla, mejor un par de horas después de comer.</p>}
    </>
  );
}

/** Cerrar el día: la proteína que llevas, la que traerá lo que queda y, por la tarde, con qué completarla. */
function Proteina({ p }: { p?: ProteinaDia }) {
  const [ideas, setIdeas] = useState(false);
  if (!p) return null;
  const pc = (g: number, de: number) => `${Math.min(100, (g / Math.max(de, 1)) * 100)}%`;
  const fibraFalta = Math.max(0, p.fiberTarget - p.fiber - p.fiberPending);
  return (
    <div className="bloque proteina compacta">
      <div>
        <p><b>Proteína</b> <span className="num">{num(p.eaten, 0)} de {p.target} g</span></p>
        <span className="barra-prot" role="img" aria-label={`${num(p.eaten, 0)} de ${p.target} g`}><i style={{ width: pc(p.eaten, p.target) }} /><i className="viene" style={{ width: pc(p.pending, p.target) }} /></span>
        <p className="soft">{p.pending > 0 ? `Con ${y(p.pendingMeals.map((m) => (m === "desayuno" ? "el desayuno" : `la ${m}`)))} llegas a unos ${num(p.eaten + p.pending, 0)} g${p.left <= 5 ? ": suficiente." : `; faltarían unos ${num(p.left, 0)}.`}` : p.left <= 5 ? "Ya llegas." : `Faltan unos ${num(p.left, 0)} g.`}
          {p.left > 5 && p.ideas.length > 0 && <> <button className="enlace dentro" aria-expanded={ideas} onClick={() => setIdeas(!ideas)}>{ideas ? "Ocultar ideas" : "Ideas sin cocinar"}</button></>}</p>
        {ideas && <div className="ideas-prot">{p.ideas.map((i) => <p key={i.text}>{i.text}: <b>{num(i.protein, 0)} g</b> <span className="soft">({i.kcal} kcal{i.home ? ", lo tienes en casa" : ""})</span></p>)}</div>}
        {p.unknown > 0 && <p className="soft">{p.unknown === 1 ? "Hay 1 cosa apuntada" : `Hay ${p.unknown} cosas apuntadas`} sin proteína conocida.</p>}
      </div>
      <div>
        <p><b>Fibra</b> <span className="num">{num(p.fiber, 0)} de {p.fiberTarget} g</span></p>
        <span className="barra-prot fibra" role="img" aria-label={`${num(p.fiber, 0)} de ${p.fiberTarget} g de fibra`}><i style={{ width: pc(p.fiber, p.fiberTarget) }} /><i className="viene" style={{ width: pc(p.fiberPending, p.fiberTarget) }} /></span>
        <p className="soft">{p.fiberPending > 0 && `Con lo que queda llegas a unos ${num(p.fiber + p.fiberPending, 0)} g${fibraFalta <= 2 ? ": suficiente." : "."} `}{fibraFalta <= 2 ? (p.fiberPending > 0 ? "" : "Ya llegas.") : "La suben la fruta, la verdura, las legumbres y el pan integral."}</p>
      </div>
    </div>
  );
}

const y = (l: string[], une = "y") => (l.length > 1 ? `${l.slice(0, -1).join(", ")} ${une} ${l.at(-1)}` : l[0] ?? "");
