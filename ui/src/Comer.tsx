import { type FormEvent, useEffect, useRef, useState } from "react";
import { Buscar, Elegir } from "./Combo";
import { useAtras } from "./atras";
import { type Atajo, kcalAtajo, piezaDe, protAtajo } from "./Picoteo";
import {
  type Alimento, type Bocado, caduca, type Calculo, type Comida, comidaPasada, type Comido, diaDe, falta, frase, invoke, isoDia, num, type ProteinaDia, type Pronto, type Semana, type User, usar,
} from "./api";

const NOMBRES: Record<string, string> = { desayuno: "Desayuno", comida: "Comida", merienda: "Merienda", cena: "Cena", picoteo: "Picoteo" };
const ORDEN = ["desayuno", "comida", "merienda", "cena"];

/** «la cena de hoy», «la comida de mañana», «la comida del jueves». */
function cual(day: string, meal: string, today: string) {
  const manana = isoDia(new Date(new Date(`${today}T12:00`).getTime() + 86400000));
  const cuando = day === today ? "de hoy" : day === manana ? "de mañana" : `del ${diaDe(day).toLowerCase()}`;
  return `la ${NOMBRES[meal].toLowerCase()} ${cuando}`;
}

/** La receta abierta, con lo que se puede hacer con ella. */
function Receta({ user, c, todas, today, cambiado, cerrar, semana }: {
  user: User; c: Comida; todas: Comida[]; today: string; cambiado: () => void; cerrar: () => void; semana?: boolean;
}) {
  const [fallo, setFallo] = useState("");
  const [gusto, setGusto] = useState(false);
  const [doble, setDoble] = useState(false);
  // En el móvil la receta sale encima de la lista: si no se ve, se baja (o sube) hasta ella.
  const caja = useRef<HTMLElement>(null);
  useEffect(() => {
    const r = caja.current?.getBoundingClientRect();
    if (r && (r.top < 0 || r.top > innerHeight - 120)) caja.current!.scrollIntoView({ behavior: "smooth", block: "start" });
  }, [c.day, c.meal]);
  const paso = comidaPasada(c.day, c.meal, today);
  const hecho = (p: Promise<unknown>) => p.then(() => (setFallo(""), setGusto(false), setDoble(false), cambiado()), (e) => setFallo(frase(String(e))));
  const orden = (cmd: string, extra: Record<string, unknown> = {}) => hecho(invoke(cmd, { userId: user.id, day: c.day, meal: c.meal, ...extra }));
  const clave = `${c.day}|${c.meal}`;
  const sobras = todas.filter((m) => m.leftover_of === clave);
  const origen = c.leftover_of && todas.find((m) => `${m.day}|${m.meal}` === c.leftover_of);
  // Las sobras, a una comida o cena de después, como mucho dos días más tarde.
  const pos = (m: Comida) => `${m.day}${ORDEN.indexOf(m.meal)}`;
  const limite = isoDia(new Date(new Date(`${c.day}T12:00`).getTime() + 2 * 86400000));
  const destinos = ["comida", "cena"].includes(c.meal) && !c.done && !c.leftover_of && !paso
    ? todas.filter((m) => ["comida", "cena"].includes(m.meal) && pos(m) > pos(c) && m.day <= limite && !m.done && !m.leftover_of).slice(0, 3)
    : [];
  return (
    <aside className="receta" ref={caja}>
      <p className="soft">{NOMBRES[c.meal]}, {diaDe(c.day).toLowerCase()}</p>
      <h1>{c.name}</h1>
      <p>{c.minutes} minutos, {c.kcal} kcal, {c.protein} g de proteína</p>
      {c.missing && <p className={c.missing.length ? "falta" : "lo-hay"}>{falta(c.missing)}.</p>}
      {origen && <p className="ojo">Son las sobras de {cual(origen.day, origen.meal, today)}: no hay que cocinar ni comprar nada.</p>}
      {sobras.length > 0 && <p className="ojo">Haces el doble: sobra para {sobras.map((m) => cual(m.day, m.meal, today)).join(" y ")}.</p>}
      {!origen && <>
        <h2>{c.portions > 1 ? `Para ${c.portions} raciones` : "Para una persona"}</h2>
        <ul>{c.needs.map((n) => <li key={n}>{n}</li>)}</ul>
        <h2>Cómo se hace</h2>
        <ol>{c.steps.map((p) => <li key={p}>{p}</li>)}</ol>
      </>}
      <div className="fila">
        {!c.done && !paso && !origen && <button className="go" onClick={() => orden("menu_choose", { on: !c.chosen })}>{c.chosen ? "Quitar de la cesta" : "A la cesta"}</button>}
        {semana && <button className="go b" onClick={() => orden("menu_cook", { on: !c.done })}>{c.done ? "No la he hecho" : "Ya la he hecho"}</button>}
        {!c.done && <button className="go b" onClick={() => orden("menu_swap")}>Cambiar por otra</button>}
        {sobras.length > 0 && <button className="go b" onClick={() => orden("menu_leftovers")}>No hago el doble</button>}
        {destinos.length > 0 && sobras.length === 0 && <button className="go b" aria-expanded={doble} onClick={() => setDoble(!doble)}>Hacer el doble</button>}
        {!origen && <button className="go b" aria-expanded={gusto} onClick={() => setGusto(!gusto)}>No me gusta…</button>}
      </div>
      {doble && (
        <div className="opciones-receta">
          <p className="soft">Cocinas dos raciones y la otra es para:</p>
          {destinos.map((m) => <button key={m.day + m.meal} className="go b" onClick={() => orden("menu_leftovers", { toDay: m.day, toMeal: m.meal })}>{frase(cual(m.day, m.meal, today)).slice(0, -1)}</button>)}
        </div>
      )}
      {gusto && (
        <div className="opciones-receta">
          <p className="soft">No volverá a salir. Se cambia también donde ya estaba. Se deshace en Ajustes, Comida.</p>
          <button className="go b rojo" onClick={() => hecho(invoke("set_dislike", { userId: user.id, kind: "recipe", id: c.id, on: true }))}>Este plato</button>
          {c.items.map(([id, n]) => <button key={id} className="go b" onClick={() => hecho(invoke("set_dislike", { userId: user.id, kind: "ingredient", id, on: true }))}>{n}</button>)}
        </div>
      )}
      {fallo && <p className="error" role="alert">{fallo}</p>}
      <button className="enlace" onClick={cerrar}>Cerrar</button>
    </aside>
  );
}

export default function Comer({ user, comprar }: { user: User; comprar: () => void }) {
  const [offset, setOffset] = useState(0);
  const { data: s, error, pedir } = usar<Semana>("get_menu", { userId: user.id, offset });
  const [abierta, abrir] = useState<string>();
  const [fallo, setFallo] = useState("");
  const [pasados, setPasados] = useState(false);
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
  const marcadas = s.meals.filter((m) => m.chosen && !m.done && !m.leftover_of && !comidaPasada(m.day, m.meal, s.today)).length;
  const c = s.meals.find((m) => m.day + m.meal === abierta);

  return (
    <>
      <div className="cab">
        <div>
          <h1>{offset ? "La semana que viene" : "Esta semana"}</h1>
          <p className="soft baja">Pulsa una comida para ver la receta. Marca las que vas a hacer y en la cesta saldrá lo que hay que comprar.</p>
        </div>
        <div className="fila">
          <button className="go b" onClick={() => (setOffset(offset ? 0 : 1), abrir(undefined))}>{offset ? "Esta semana" : "La que viene"}</button>
          <button className="go" onClick={comprar}>Cesta</button>
        </div>
      </div>
      {fallo && <p className="error" role="alert">{fallo}</p>}
      <div className={c ? "menu con" : "menu"}>
        <div className="calles">
          {dias.map((d, i) => {
            if (i < primero && !pasados) return null;
            const suyas = s.meals.filter((m) => m.day === d);
            const libres = suyas.filter((m) => !m.done && !m.leftover_of && !comidaPasada(m.day, m.meal, s.today));
            const todas = libres.length > 0 && libres.every((m) => m.chosen);
            const pasado = d < s.today;
            const kcal = suyas.reduce((a, m) => a + m.kcal, 0);
            return (
              <section key={d} className={`calle ${d === s.today ? "hoyd" : ""} ${pasado ? "pasado" : ""}`}>
                <div className="dia">
                  <b className="num">{i + 1}</b>
                  <div>
                    <h2>{diaDe(d)}</h2>
                    <p className="soft">{kcal.toLocaleString("es")} kcal</p>
                  </div>
                  {!pasado && libres.length > 0 && (
                    <button className="enlace" onClick={() => Promise.all(libres.filter((m) => m.chosen === todas).map((m) => orden("menu_choose", m, !todas)))}>
                      {todas ? "Quitar todo" : "Marcar todo"}
                    </button>
                  )}
                </div>
                {suyas.map((m) => {
                  const paso = comidaPasada(m.day, m.meal, s.today);
                  const nota = m.done ? " · Hecha" : m.skipped ? " · Saltada" : paso ? " · Ya pasó" : m.leftover_of ? " · Sobras" : m.portions > 1 ? " · El doble" : "";
                  return (
                    <div key={m.meal} className={`plato ${m.chosen && !paso ? "si" : ""} ${m.done ? "hecho" : ""} ${paso && !m.done ? "ya-paso" : ""} ${abierta === d + m.meal ? "ver" : ""}`}>
                      <button className="nombre" aria-expanded={abierta === d + m.meal} onClick={() => abrir(abierta === d + m.meal ? undefined : d + m.meal)}>
                        <span>{NOMBRES[m.meal]}{nota}</span>{m.name}
                        {m.missing && <em className={m.missing.length ? "falta" : "lo-hay"}>{m.missing.length ? `Falta${m.missing.length > 1 ? `n ${m.missing.length} cosas` : `: ${m.missing[0].toLowerCase()}`}` : "Lo tienes todo"}</em>}
                      </button>
                      {!paso && !m.done && !m.leftover_of && !m.skipped && (
                        <button className="casilla" role="checkbox" aria-checked={m.chosen} aria-label={`A la cesta: ${m.name}`} onClick={() => orden("menu_choose", m, !m.chosen)} />
                      )}
                    </div>
                  );
                })}
              </section>
            );
          })}
        </div>
        {c && <div ref={receta}><Receta user={user} c={c} todas={s.meals} today={s.today} cambiado={pedir} cerrar={() => abrir(undefined)} semana /></div>}
      </div>
      {primero > 0 && <button className="enlace" onClick={() => setPasados(!pasados)}>{pasados ? "Ocultar los días pasados" : "Ver los días pasados"}</button>}
      <p className="soft nota">
        {marcadas === 0 ? "Aún no hay nada en la cesta." : marcadas === 1 ? "Hay 1 comida en la cesta." : `Hay ${marcadas} comidas en la cesta.`} Tu
        referencia, según tu perfil y tu último peso, son unas {s.kcal.toLocaleString("es")} kcal y {s.protein} g de proteína al día. Es orientativa.
      </p>
    </>
  );
}

const HORAS: Record<string, [number, number]> = { desayuno: [5, 12], comida: [12, 17], merienda: [17, 20], cena: [20, 29] };
const ahoraToca = () => Object.entries(HORAS).find(([, [a, b]]) => new Date().getHours() >= a && new Date().getHours() < b)?.[0] ?? "cena";
const horaDe = (ts: number) => new Date(ts * 1000).toLocaleTimeString("es", { hour: "2-digit", minute: "2-digit" });

/** Lo que se picotea o se toma sin pensar: un toque y queda apuntado. [nombre, ingrediente, gramos] */

/** Hoy o mañana: las cuatro comidas del menú, la receta al pulsar y, hoy, «He comido» con la hora. */
export function ComerDia({ user, cual: c1, comprar }: { user: User; cual: 0 | 1; comprar: () => void }) {
  const fecha = new Date(Date.now() + c1 * 86400000);
  const dia = isoDia(fecha);
  const ayer = isoDia(new Date(Date.now() - 86400000));
  // Mañana puede ser ya la semana que viene.
  const lunes = (d: Date) => { const x = new Date(d.getFullYear(), d.getMonth(), d.getDate()); x.setDate(x.getDate() - ((x.getDay() + 6) % 7)); return +x; };
  const offset = lunes(fecha) > lunes(new Date()) ? 1 : 0;
  const { data: s, pedir } = usar<Semana>("get_menu", { userId: user.id, offset });
  const { data: comido, pedir: pedirC } = usar<Comido[]>("get_eaten", { userId: user.id, day: dia }, 30000);
  const { data: deAyer } = usar<Comido[]>("get_eaten", { userId: user.id, day: ayer });
  const { data: foods } = usar<Alimento[]>("get_foods");
  const { data: atajos } = usar<Atajo[]>("get_snacks");
  const { data: pronto, pedir: pedirP } = usar<Pronto[]>("get_use_soon", { userId: user.id }, 60000);
  // Desde Hoy, al tocar una comida: viene con su receta abierta.
  const [abierta, abrir] = useState<string | undefined>(() => {
    const meal = sessionStorage.getItem("abrir-comida") ?? undefined;
    sessionStorage.removeItem("abrir-comida");
    return meal;
  });
  // «Otra cosa» desde Hoy: viene con el formulario abierto para esa comida.
  const [otro, setOtro] = useState<{ meal: string; name: string; kcal: string; hace: string } | undefined>(() => {
    const meal = sessionStorage.getItem("otra-comida");
    sessionStorage.removeItem("otra-comida");
    return meal ? { meal, name: "", kcal: "", hace: "0" } : undefined;
  });
  const [fallo, setFallo] = useState("");
  useAtras(!!abierta || !!otro, () => (abrir(undefined), setOtro(undefined)));
  if (!s || !comido) return null;
  const hoy = c1 === 0;
  const del = s.meals.filter((m) => m.day === dia);
  const err = (e: unknown) => setFallo(frase(String(e)));
  const todo = () => (setFallo(""), pedir(), pedirC(), pedirP());
  const he = (c: Comida) => invoke("eat", { userId: user.id, meal: c.meal, name: c.name, kcal: c.kcal, planned: true, minutesAgo: 0 })
    .then(() => (c.done ? null : invoke("menu_cook", { userId: user.id, day: c.day, meal: c.meal, on: true })))
    .then(todo, err);
  const saltar = (m: Comida, on: boolean) => invoke("menu_skip", { userId: user.id, day: m.day, meal: m.meal, on }).then(todo, err);
  const apunta = (meal: string, name: string, kcal: number | null, hace = 0, protein: number | null = null) =>
    invoke("eat", { userId: user.id, meal, name, kcal, protein, planned: false, minutesAgo: hace }).then(() => (setOtro(undefined), todo()), err);
  const total = comido.reduce((t, x) => t + (x.kcal ?? 0), 0);
  const c = del.find((m) => m.meal === abierta);
  const enCesta = s.meals.filter((m) => m.chosen && !m.done && !m.leftover_of && !comidaPasada(m.day, m.meal, s.today)).length;
  const picoteo = comido.filter((x) => x.meal === "picoteo");
  // Donde poner una receta para gastar algo: la primera comida de ese tipo, hoy o mañana, que aún esté libre.
  const hueco = (meal: string) => s.meals.find((m) => m.meal === meal && !m.done && !m.leftover_of && !comidaPasada(m.day, m.meal, s.today) && m.day <= isoDia(new Date(Date.now() + 86400000)));
  const sobrasAyer = (deAyer ?? []).filter((x) => (x.meal === "comida" || x.meal === "cena") && x.kcal);
  return (
    <>
      <div className="cab">
        <div><h1>{hoy ? "Hoy comes" : `Mañana, ${diaDe(dia).toLowerCase()}`}</h1>
          <p className="soft baja">{hoy ? `${comido.length ? `Llevas ${total.toLocaleString("es")} kcal apuntadas` : "Aún no has apuntado nada"}. Tu referencia son unas ${s.kcal.toLocaleString("es")} kcal.` : "Pulsa una comida para ver la receta o cambiarla."}</p></div>
        <div className="fila"><button className="go" onClick={comprar}>{enCesta ? `Cesta (${enCesta})` : "Cesta"}</button></div>
      </div>
      {fallo && <p className="error" role="alert">{fallo}</p>}
      {pronto && pronto.length > 0 && (
        <div className="bloque gastar">
          <h2>Gasta antes</h2>
          {pronto.map((p) => (
            <div key={p.item}>
              <p><b>{p.name}</b>: {caduca(p.left)}.</p>
              <span className="fila">{p.recipes.map(([id, n, meal]) => {
                const h = hueco(meal);
                return h && h.id !== id
                  ? <button key={id} className="go b" onClick={() => invoke("menu_set", { userId: user.id, day: h.day, meal, recipe: id }).then(todo, err)} title={`Ponerla en ${cual(h.day, meal, s.today)}`}>{n}, {cual(h.day, meal, s.today)}</button>
                  : null;
              })}</span>
            </div>
          ))}
        </div>
      )}
      <div className={c ? "menu con" : "menu"}>
        <div className="comidas-dia">
          {del.map((m) => {
            const ya = comido.filter((x) => x.meal === m.meal);
            const paso = comidaPasada(m.day, m.meal, s.today);
            const origen = m.leftover_of && s.meals.find((x) => `${x.day}|${x.meal}` === m.leftover_of);
            return (
              <section key={m.meal} className={`bloque comida-dia ${ya.length ? "comida-hecha" : ""} ${m.skipped && !ya.length ? "comida-saltada" : ""} ${paso && !ya.length && !m.skipped ? "comida-pasada" : ""} ${m.chosen && !m.done && !paso && !m.leftover_of ? "en-cesta" : ""} ${hoy && m.meal === ahoraToca() && !ya.length && !paso ? "toca-ya" : ""}`}>
                <div className="cabeza">
                  <button className="nombre" aria-expanded={abierta === m.meal} onClick={() => abrir(abierta === m.meal ? undefined : m.meal)}>
                    <small>{NOMBRES[m.meal]}{ya.length ? " · Comida" : m.skipped ? " · Te la saltas" : paso ? " · Ya pasó" : origen ? ` · Sobras de ${cual(origen.day, origen.meal, s.today)}` : m.portions > 1 ? " · Haces el doble" : ""}</small>
                    <b>{m.name}</b><span className="soft">{m.minutes} min, {m.kcal} kcal</span>
                    {m.missing && <span className={m.missing.length ? "falta" : "lo-hay"}>{falta(m.missing)}</span>}
                  </button>
                  {!paso && !m.done && !m.leftover_of && !m.skipped && <button className="casilla" role="checkbox" aria-checked={m.chosen} aria-label={`A la cesta: ${m.name}`} title="A la cesta" onClick={() => invoke("menu_choose", { userId: user.id, day: m.day, meal: m.meal, on: !m.chosen }).then(pedir, err)} />}
                </div>
                {ya.map((x) => <p key={x.id} className="soft comido">Comido a las {horaDe(x.ts)}{x.planned ? "" : `: ${x.name}${x.kcal ? `, ${x.kcal} kcal` : ""}`} <button className="enlace dentro" onClick={() => invoke("uneat", { userId: user.id, id: x.id }).then(pedirC, err)}>Quitar</button></p>)}
                {!ya.length && !m.done && (m.skipped
                  ? <span className="fila"><button className="go b" onClick={() => saltar(m, false)}>Deshacer</button></span>
                  : <span className="fila">
                    {hoy && <button className="go" onClick={() => he(m)}>He comido esto</button>}
                    {hoy && <button className="go b" onClick={() => setOtro({ meal: m.meal, name: "", kcal: "", hace: "0" })}>Otra cosa</button>}
                    {!paso && <button className="go b" onClick={() => saltar(m, true)} title="Ni se compra ni se cocina">Me la salto</button>}
                  </span>)}
              </section>
            );
          })}
        </div>
        {c && <Receta user={user} c={c} todas={s.meals} today={s.today} cambiado={todo} cerrar={() => abrir(undefined)} />}
      </div>
      {hoy && <Proteina user={user} cambio={comido.length} />}
      {hoy && (
        <div className="bloque picoteo">
          <h2>Picoteo y café</h2>
          <p className="soft">Lo que se toma sin pensar también cuenta. Un toque y queda apuntado.</p>
          <span className="fila">{(atajos ?? []).map((x, i) => {
            const k = kcalAtajo(x, foods ?? []);
            return <button key={i} className="go b" onClick={() => apunta("picoteo", x.qty ? `${x.name} (${x.qty})` : x.name, k, 0, protAtajo(x, foods ?? []))}>{x.name} <small>{k} kcal</small></button>;
          })}</span>
          {atajos?.length === 0 && <p className="soft">No tienes botones: se ponen en Ajustes → Comida.</p>}
          {picoteo.map((x) => <p key={x.id} className="soft comido">{horaDe(x.ts)}: {x.name}{x.kcal ? `, ${x.kcal} kcal` : ""} <button className="enlace dentro" onClick={() => invoke("uneat", { userId: user.id, id: x.id }).then(pedirC, err)}>Quitar</button></p>)}
        </div>
      )}
      {hoy && (otro ? (
        <OtraCosa otro={otro} setOtro={setOtro} apunta={apunta} sobras={sobrasAyer} foods={foods ?? []} />
      ) : <button className="enlace" onClick={() => setOtro({ meal: ahoraToca(), name: "", kcal: "", hace: "0" })}>He comido algo que no está en el menú</button>)}
      {hoy && <p className="soft nota">Lo que comas, y cuándo, sirve para proponer la hora de los ejercicios: la tabla, mejor un par de horas después de comer.</p>}
    </>
  );
}

type Otro = { meal: string; name: string; kcal: string; hace: string };

/** «1,5» → 1.5. */
const numero = (t: string) => +t.replace(",", ".") || 0;
/** Lo que se ha comido de una cosa, para apuntarlo: «2 huevos» o «120 g». */
const cantidad = (b: Bocado) => (b.unit && b.cuantas !== undefined ? `${b.cuantas} ${numero(b.cuantas) === 1 ? b.unit.one : b.unit.many}` : `${b.grams} g`);

/** Gramos de una ración al elegir un alimento de la lista: una pieza si se cuenta por piezas; si no, 100 g. */
function racion(f: Alimento) {
  if (f.id === "aceite") return 10;
  if (f.id === "leche" || f.id === "leche_entera") return 200;
  return f.pack && f.pack[0] <= 200 ? f.pack[0] : 100;
}

/** Apuntar algo que no estaba en el menú: escrito (con el cálculo del modelo del PC), eligiendo de la lista o las sobras de ayer. */
function OtraCosa({ otro, setOtro, apunta, sobras, foods }: {
  otro: Otro; setOtro: (o: Otro | undefined) => void; apunta: (meal: string, name: string, kcal: number | null, hace: number, protein?: number | null) => Promise<unknown>; sobras: Comido[]; foods: Alimento[];
}) {
  const [calc, setCalc] = useState<Calculo>();
  const [bocados, setBocados] = useState<Bocado[]>([]);
  const [busca, setBusca] = useState("");
  const [aviso, setAviso] = useState("");
  const vivo = useRef(true);
  useEffect(() => () => void (vivo.current = false), []);
  const suma = (b: Bocado[]) => Math.round(b.reduce((t, x) => t + (x.kcal100 * x.grams) / 100, 0));
  const calcular = async () => {
    setCalc({ state: "working", step: "Preparando" });
    try {
      const id = await invoke<number>("food_guess", { text: otro.name });
      for (;;) {
        await new Promise((r) => setTimeout(r, 1200));
        if (!vivo.current) return;
        const r = await invoke<Calculo>("food_guess_result", { id });
        setCalc(r);
        if (r.state === "done") {
          // Lo que ya se había elegido de la lista se queda. Lo que va por piezas sale en piezas.
          const nuevos = r.items.map((x) => (x.unit ? { ...x, cuantas: String(Math.round((x.grams / x.unit.grams) * 2) / 2 || 1).replace(".", ","), grams: x.grams } : x));
          const b = [...bocados.filter((x) => x.food && !r.items.some((y) => y.food === x.food)), ...nuevos];
          setBocados(b);
          setOtro({ ...otro, kcal: String(suma(b)) });
        }
        if (r.state !== "working") return;
      }
    } catch (e) {
      setCalc({ state: "error", error: String(e) });
    }
  };
  const pon = (b: Bocado[]) => (setBocados(b), setOtro({ ...otro, kcal: b.length ? String(suma(b)) : "" }));
  const cambia = (i: number, g: string) => pon(bocados.map((x, j) => (j === i ? { ...x, grams: Math.max(0, +g.replace(/\D/g, "")) } : x)));
  const cambiaPiezas = (i: number, t: string) => {
    const c = t.replace(/[^\d.,]/g, "").slice(0, 5);
    pon(bocados.map((x, j) => (j === i && x.unit ? { ...x, cuantas: c, grams: Math.round(numero(c) * x.unit.grams) } : x)));
  };
  /** Pasa de piezas a gramos o al revés, con lo mismo comido. */
  const otraMedida = (i: number) => pon(bocados.map((x, j) => (j !== i || !x.unit ? x : x.cuantas !== undefined
    ? { ...x, cuantas: undefined }
    : { ...x, cuantas: String(Math.round((x.grams / x.unit.grams) * 2) / 2 || 1).replace(".", ","), grams: Math.round((Math.round((x.grams / x.unit.grams) * 2) / 2 || 1) * x.unit.grams) })));
  const elegir = (nombre: string) => {
    const f = foods.find((x) => x.name.toLowerCase() === nombre.trim().toLowerCase());
    if (!f) return setAviso("Elige uno de la lista.");
    setAviso("");
    setBusca("");
    const unit = piezaDe(f);
    pon([...bocados, { name: f.name.toLowerCase(), food: f.id, grams: unit ? unit.grams : racion(f), kcal100: f.kcal, protein100: f.protein, unit, cuantas: unit ? "1" : undefined }]);
  };
  const guardar = (e: FormEvent) => {
    e.preventDefault();
    const name = otro.name.trim() || bocados.map((b) => `${b.name} (${cantidad(b)})`).join(", ");
    if (!name) return setAviso("Escribe qué has comido o elígelo de la lista.");
    // La proteína, si se ha calculado o elegido de la lista.
    const protein = bocados.length ? bocados.reduce((t, x) => t + (x.protein100 * x.grams) / 100, 0) : null;
    void apunta(otro.meal, name.slice(0, 200), otro.kcal ? Math.round(+otro.kcal.replace(",", ".")) : null, +otro.hace, protein);
  };
  return (
    <form className="bloque otra-cosa" onSubmit={guardar}>
      <h2>Has comido otra cosa</h2>
      {sobras.length > 0 && (
        <div className="fila sobras-ayer"><span className="soft">Sobras de ayer:</span>{sobras.map((x) => (
          <button type="button" key={x.id} className="go b" onClick={() => (setOtro({ ...otro, name: `Sobras: ${x.name}`, kcal: String(x.kcal) }), setBocados([]), setCalc(undefined))}>{x.name}</button>
        ))}</div>
      )}
      <div className="campos">
        <label>Qué comida<Elegir etiqueta="Qué comida" valor={otro.meal} cambia={(v) => setOtro({ ...otro, meal: v })} opciones={Object.keys(NOMBRES).map((k) => ({ valor: k, texto: NOMBRES[k] }))} /></label>
        <label className="ancho">Qué has comido, escrito<textarea autoFocus maxLength={300} rows={2} placeholder="2 huevos fritos y calabacín rebozado" value={otro.name} onChange={(e) => (setOtro({ ...otro, name: e.target.value }), setCalc(undefined))} /></label>
      </div>
      <div className="fila">
        <button type="button" className="go b" disabled={!otro.name.trim() || calc?.state === "working"} onClick={calcular}>Calcular las calorías</button>
        {calc?.state === "working" && <span className="soft">{calc.step}… El modelo del PC tarda unos segundos.</span>}
        {calc?.state === "error" && <span className="error">{frase(calc.error)}</span>}
      </div>
      {calc?.state === "done" && calc.items.length === 0 && <p className="soft">No ha sacado ningún alimento: escríbelo de otra forma, elígelo de la lista o pon las calorías a mano.</p>}
      <div className="fila elegir">
        <Buscar className="ancho" valor={busca} cambia={setBusca} alElegir={(v) => elegir(v)} placeholder="O elige de la lista" etiqueta="Alimento de la lista" opciones={[...foods].sort((a, b) => a.name.localeCompare(b.name)).map((f) => f.name)} />
        <button type="button" className="go b" onClick={() => elegir(busca)}>Añadir</button>
      </div>
      {aviso && <p className="error" role="alert">{aviso}</p>}
      {bocados.length > 0 && (
        <div className="bocados">
          {bocados.map((b, i) => (
            <label key={i}>
              <span>{b.name}{b.food ? "" : " *"}</span>
              {b.unit && b.cuantas !== undefined
                ? <span className="cuantas"><input className="mini" inputMode="decimal" value={b.cuantas} onChange={(e) => cambiaPiezas(i, e.target.value)} aria-label={`Cuántos: ${b.unit.many}`} />
                  <button type="button" className="enlace dentro" title={`Ponerlo en gramos (ahora ${b.grams} g)`} onClick={() => otraMedida(i)}>{numero(b.cuantas) === 1 ? b.unit.one : b.unit.many}</button></span>
                : <span className="cuantas"><input className="mini" inputMode="numeric" value={b.grams || ""} onChange={(e) => cambia(i, e.target.value)} aria-label={`Gramos de ${b.name}`} />
                  {b.unit ? <button type="button" className="enlace dentro" title={`Ponerlo en ${b.unit.many}`} onClick={() => otraMedida(i)}>g</button> : "g"}</span>}
              <b className="num">{Math.round((b.kcal100 * b.grams) / 100)} kcal</b>
              <button type="button" className="enlace dentro" aria-label={`Quitar ${b.name}`} onClick={() => pon(bocados.filter((_, j) => j !== i))}>×</button>
            </label>
          ))}
          <p className="soft">Corrige las cantidades si no cuadran. Lo que va por piezas se puede poner en gramos tocando la unidad, y al revés. {bocados.some((b) => !b.food) && "* No está en la tabla: las calorías son las que calcula el modelo."}</p>
        </div>
      )}
      <div className="campos">
        <label>Calorías<input inputMode="numeric" value={otro.kcal} onChange={(e) => setOtro({ ...otro, kcal: e.target.value })} /></label>
        <label>Cuándo<Elegir etiqueta="Cuándo" valor={otro.hace} cambia={(v) => setOtro({ ...otro, hace: v })} opciones={[["0", "Ahora"], ["30", "Hace media hora"], ["60", "Hace una hora"], ["120", "Hace dos horas"], ["240", "Hace cuatro horas"]].map(([valor, texto]) => ({ valor, texto }))} /></label>
      </div>
      <div className="fila"><button className="go">Apuntar</button><button type="button" className="enlace dentro" onClick={() => setOtro(undefined)}>Cancelar</button></div>
    </form>
  );
}

/** Cerrar el día: la proteína que llevas, la que traerá lo que queda y, por la tarde, con qué completarla. */
function Proteina({ user, cambio }: { user: User; cambio: number }) {
  const { data: p, pedir } = usar<ProteinaDia>("get_day_protein", { userId: user.id }, 60000);
  useEffect(() => void pedir(), [cambio]);
  if (!p) return null;
  const tarde = new Date().getHours() >= 17;
  const pc = (g: number) => `${Math.min(100, (g / Math.max(p.target, 1)) * 100)}%`;
  return (
    <div className="bloque proteina">
      <h2>Proteína de hoy</h2>
      <p><b>{num(p.eaten, 0)} de {p.target} g.</b> {p.pending > 0 && `Con ${y(p.pendingMeals)} sumarás unos ${num(p.pending, 0)} g más. `}
        {p.left <= 5 ? "Con eso llegas." : `${p.pending > 0 ? "Aun así te faltarían" : "Te faltan"} unos ${num(p.left, 0)} g.`}
        {p.unknown > 0 && <span className="soft"> {p.unknown === 1 ? "Hay 1 cosa apuntada" : `Hay ${p.unknown} cosas apuntadas`} sin proteína conocida.</span>}</p>
      <span className="barra-prot" role="img" aria-label={`${num(p.eaten, 0)} de ${p.target} g`}><i style={{ width: pc(p.eaten) }} /><i className="viene" style={{ width: pc(p.pending) }} /></span>
      {tarde && p.left > 5 && p.ideas.length > 0 && <>
        <p className="soft">Para completarla, sin cocinar:</p>
        <div className="ideas-prot">{p.ideas.map((i) => <p key={i.text}>{i.text}: <b>{num(i.protein, 0)} g</b> <span className="soft">({i.kcal} kcal{i.home ? ", lo tienes en casa" : ""})</span></p>)}</div>
      </>}
    </div>
  );
}

const y = (l: string[]) => (l.length > 1 ? `${l.slice(0, -1).join(", ")} y ${l.at(-1)}` : l[0] ?? "");
