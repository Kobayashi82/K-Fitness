import { type FormEvent, useEffect, useRef, useState } from "react";
import { useAtras } from "./atras";
import { ParaCual } from "./Aprovechar";
import Borrar from "./Borrar";
import { preguntarPor } from "./Coach";
import { Buscar } from "./Combo";
import { Accion, bocadoDe, Calculando, calcularTexto, Falta, NO_CALCULA, NOMBRES, TablaBocados } from "./platos";
import { useRecuerda } from "./recuerda";
import { type Alimento, type Bocado, type Borrador, type Comida, comidaPasada, type Comido, cualComida, frase, hoyIso, invoke, isoDia, logica, type MiReceta, type Receta, type Semana, type User, usar } from "./api";

const fuerte = (meal: string) => meal === "comida" || meal === "cena";
/** Sin mayúsculas ni tildes, para buscar. */
const plano = (s: string) => s.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "");
const y = (l: string[]) => (l.length > 1 ? `${l.slice(0, -1).join(", ")} y ${l.at(-1)}` : l[0] ?? "");

const COMIDAS = [["", "Todas"], ["desayuno", "Desayuno"], ["principal", "Comida y cena"], ["merienda", "Merienda"]] as const;
/** Hasta cuántas calorías es ligera, según la comida. */
const LIGERA: Record<string, number> = { desayuno: 300, merienda: 200, comida: 400, cena: 400 };
const MARCAS = [
  ["casa", "Con lo que hay en casa"], ["caduca", "Gastan lo que caduca"], ["rapidas", "Rápidas (15 min)"], ["proteina", "Mucha proteína"],
  ["ligeras", "Ligeras"], ["veg", "Sin carne ni pescado"], ["mias", "Las mías"], ["nogusta", "Ver las que no me gustan"],
] as const;
type Marca = (typeof MARCAS)[number][0];
const SIN_MARCAS: Record<Marca, boolean> = { casa: false, caduca: false, rapidas: false, proteina: false, ligeras: false, veg: false, mias: false, nogusta: false };
const ORDENES = [["nombre", "Nombre"], ["kcal", "Calorías"], ["proteina", "Proteína"], ["minutos", "Tiempo"], ["falta", "Falta"]] as const;
const ordena: Record<string, (a: Receta, b: Receta) => number> = {
  nombre: (a, b) => a.name.localeCompare(b.name, "es"),
  kcal: (a, b) => a.kcal - b.kcal,
  proteina: (a, b) => b.protein - a.protein,
  minutos: (a, b) => a.minutes - b.minutes,
  falta: (a, b) => a.missing.length - b.missing.length,
};

const pasa = (r: Receta, m: Record<Marca, boolean>) =>
  (!m.casa || r.missing.length === 0) && (!m.caduca || r.uses.length > 0) && (!m.rapidas || r.minutes <= 15)
  && (!m.proteina || r.protein * 4 >= r.kcal * 0.25) && (!m.ligeras || r.kcal <= (LIGERA[r.meal] ?? 400))
  && (!m.veg || r.tags.some((t) => t === "vegetarian" || t === "vegan")) && (!m.mias || r.mine) && (m.nogusta || !r.disliked);

/** Comida → Recetas: todas, con filtros, para verlas, ponerlas en el menú y añadir las tuyas. */
export default function Recetas({ user, coach }: { user: User; coach: () => void }) {
  const { data: l, error, pedir } = usar<Receta[]>("get_recipes", { userId: user.id });
  // Las comidas en las que se puede poner: lo que queda de esta semana y, a partir del viernes, la que viene.
  const { data: s0, pedir: p0 } = usar<Semana>("get_menu", { userId: user.id, offset: 0 });
  const { data: s1, pedir: p1 } = usar<Semana>("get_menu", { userId: user.id, offset: [5, 6, 0].includes(logica().getDay()) ? 1 : 0 });
  const { data: comido } = usar<Comido[]>("get_eaten", { userId: user.id, day: hoyIso() });
  const { data: foods } = usar<Alimento[]>("get_foods");
  const [comida, setComida] = useRecuerda<string>("recetas-comida", "");
  const [marcas, setMarcas] = useRecuerda<Record<Marca, boolean>>("recetas-marcas", SIN_MARCAS, (v) => Object.keys(SIN_MARCAS).every((k) => k in v));
  const [orden, setOrden] = useRecuerda<string>("recetas-orden", "nombre", (v) => v in ordena);
  const [que, setQue] = useState("");
  const [abierta, abrir] = useState<string>();
  // Lo que se escribe: una nueva (`id` null) o una suya.
  const [edita, setEdita] = useState<{ id: string | null; antes?: MiReceta }>();
  const [fallo, setFallo] = useState("");
  useAtras(!!abierta || !!edita, () => (edita ? setEdita(undefined) : abrir(undefined)));
  const todo = () => (setFallo(""), pedir(), p0(), p1());
  const err = (e: unknown) => setFallo(frase(String(e)));
  if (edita) return <EditarReceta key={edita.id ?? "nueva"} edita={edita} foods={foods ?? []} cerrar={() => setEdita(undefined)} guardado={(id) => (setEdita(undefined), todo(), abrir(id))} />;
  if (!l) return error ? <p className="error">{frase(error)}</p> : null;
  const today = s0?.today ?? hoyIso();
  const hasta = isoDia(new Date(new Date(`${today}T12:00`).getTime() + 6 * 86400000));
  const semanas = [...(s0?.meals ?? []), ...(s1 && s1.monday !== s0?.monday ? s1.meals : [])];
  const libres = semanas.filter((m) => m.day <= hasta && !comidaPasada(m.day, m.meal, today) && !(m.day === today && comido?.some((x) => x.meal === m.meal))
    && !m.done && !m.skipped && !m.leftover_of && m.portions === 1);
  const q = plano(que.trim());
  const encontradas = l.filter((r) => !q || plano(r.name).includes(q) || r.foods.some((f) => plano(f).includes(q)));
  const lista = encontradas.filter((r) => (!comida || (comida === "principal" ? fuerte(r.meal) : r.meal === comida)) && pasa(r, marcas))
    .sort((a, b) => ordena[orden](a, b) || ordena.nombre(a, b));
  const r = l.find((x) => x.id === abierta);
  const nombreDe = (id: string) => foods?.find((f) => f.id === id)?.name ?? id;
  return (
    <>
      <div className="cab"><h1>Recetas</h1><button className="go b" onClick={() => (abrir(undefined), setEdita({ id: null }))}>Añadir receta</button></div>
      <p className="soft baja">Pulsa una para ver cómo se hace o ponerla en el menú. Las que añades tú también entran en el menú.</p>
      <input type="search" className="buscador" placeholder="Busca: garbanzos, tortilla, yogur…" aria-label="Buscar una receta o un alimento" enterKeyHint="search" value={que}
        onChange={(e) => setQue(e.target.value)} onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), e.currentTarget.blur())} />
      <div className="filtros" role="radiogroup" aria-label="Para qué comida">
        {COMIDAS.map(([k, t]) => <button type="button" key={k} role="radio" aria-checked={comida === k} aria-pressed={comida === k} onClick={() => setComida(k)}>{t}</button>)}
      </div>
      <div className="marcas">
        {MARCAS.map(([k, t]) => <label key={k} className="marca"><input type="checkbox" checked={marcas[k]} onChange={() => setMarcas({ ...marcas, [k]: !marcas[k] })} />{t}</label>)}
      </div>
      <div className="orden-recetas">
        <div className="filtros" role="radiogroup" aria-label="Orden">
          {ORDENES.map(([k, t]) => <button type="button" key={k} role="radio" aria-checked={orden === k} aria-pressed={orden === k} onClick={() => setOrden(k)}>{t}</button>)}
        </div>
        <span className="soft" role="status">{lista.length} {lista.length === 1 ? "receta" : "recetas"}</span>
      </div>
      {fallo && <p className="error" role="alert">{fallo}</p>}
      <div className={r ? "catalogo recetas con" : "catalogo recetas"}>
        {lista.length === 0 ? (
          <p className="nada">No hay ninguna{q && <> con «{que.trim()}»</>}{q && encontradas.length ? " entre las que has marcado." : "."}{" "}
            <button type="button" className="enlace dentro" onClick={() => (setComida(""), setMarcas(SIN_MARCAS), !encontradas.length && setQue(""))}>Ver todas</button></p>
        ) : (
          <div className="lista-platos">{lista.map((x) => (
            <button key={x.id} type="button" className={`opcion-plato ${x.disliked ? "no-gusta" : ""}`} aria-expanded={abierta === x.id} onClick={() => abrir(abierta === x.id ? undefined : x.id)}>
              <b>{x.name}</b>
              <small>{x.kcal} kcal · {x.protein} g prot. · {x.minutes} min</small>
              {x.uses.length > 0 && <small className="gasta">Gasta {y(x.uses.map((u) => nombreDe(u).toLowerCase()))}</small>}
              {x.missing.length ? <Falta l={x.missing} donde="abajo" /> : <small className="lo-hay">Lo tienes todo</small>}
              {(x.mine || x.next || x.disliked) && <small className="marca-receta">{[x.mine && "Tuya", x.disliked && "No te gusta", x.next && `En el menú: ${cualComida(x.next[0], x.next[1], today)}`].filter(Boolean).join(" · ")}</small>}
            </button>
          ))}</div>
        )}
        {r && <Ficha key={r.id} r={r} today={today} libres={libres} user={user} coach={coach} cambiado={todo} fallo={err} cerrar={() => abrir(undefined)}
          editar={() => void invoke<MiReceta>("get_my_recipe", { id: r.id }).then((antes) => (abrir(undefined), setEdita({ id: r.id, antes })), err)} />}
      </div>
    </>
  );
}

/** Una receta abierta: lo que lleva, cómo se hace y lo que se puede hacer con ella. */
function Ficha({ r, today, libres, user, coach, cambiado, fallo, cerrar, editar }: {
  r: Receta; today: string; libres: Comida[]; user: User; coach: () => void; cambiado: () => void; fallo: (e: unknown) => void; cerrar: () => void; editar: () => void;
}) {
  const [poniendo, setPoniendo] = useState(false);
  const [gusto, setGusto] = useState(false);
  const caja = useRef<HTMLElement>(null);
  // En el móvil sale encima de la lista: si no se ve, se va hasta ella.
  useEffect(() => {
    const b = caja.current?.getBoundingClientRect();
    if (b && (b.top < 0 || b.top > innerHeight - 120)) caja.current!.scrollIntoView({ behavior: "smooth", block: "start" });
  }, []);
  const hecho = (p: Promise<unknown>) => p.then(() => (setPoniendo(false), setGusto(false), cambiado()), fallo);
  const donde = libres.filter((m) => m.id !== r.id && (m.meal === r.meal || (fuerte(m.meal) && fuerte(r.meal))));
  return (
    <aside className="receta" ref={caja}>
      <Accion ico="cerrar" className="cerrar-receta" titulo="Cerrar" onClick={cerrar} sinAyuda />
      <p className="soft">{fuerte(r.meal) ? "Comida o cena" : NOMBRES[r.meal]}{r.mine && " · Tuya"}</p>
      <h1>{r.name}</h1>
      <p>{r.minutes} minutos. {r.kcal} kcal.</p>
      <p className="nutrientes">{([[r.protein, "proteína"], [r.carbs, "hidratos"], [r.fat, "grasa"], [r.fiber, "fibra"]] as const).map(([g, t]) => <span key={t}><b>{g} g</b> {t}</span>)}</p>
      <p className={r.missing.length ? "falta" : "lo-hay"}>{r.missing.length ? `Falta en casa: ${y(r.missing.map((x) => x.toLowerCase()))}.` : "Lo tienes todo en casa."}</p>
      {r.next && <p className="ojo">Está puesta en {cualComida(r.next[0], r.next[1], today)}.</p>}
      {r.disliked && <p className="soft">No te gusta el plato o algo que lleva: no sale en el menú. Se cambia en Ajustes → Comida.</p>}
      <h2>Para una persona</h2>
      <ul>{r.needs.map((n) => <li key={n}>{n}</li>)}</ul>
      <h2>Cómo se hace</h2>
      <ol>{r.steps.map((p, i) => <li key={i}>{p}</li>)}</ol>
      <div className="fila acciones">
        <Accion ico="coach" titulo="Preguntar al coach" texto="Sobre esta receta" onClick={() => preguntarPor({ recipe: r.id, name: r.name }, coach)} />
        <Accion ico="cambiar" pulsado={poniendo} titulo="Ponerla en el menú" texto="En lugar de lo que había en una comida" onClick={() => (setGusto(false), setPoniendo(!poniendo))} />
        {r.mine && <Accion ico="lapiz" titulo="Corregirla" texto="Lo que lleva, los pasos o el nombre" onClick={editar} />}
        {!r.disliked && <Accion ico="nogusta" pulsado={gusto} titulo="No me gusta" texto="No volverá a salir en el menú" onClick={() => (setPoniendo(false), setGusto(!gusto))} />}
        {r.mine && <Borrar que="la receta" si={() => hecho(invoke("drop_recipe", { id: r.id }).then(cerrar))} />}
      </div>
      {poniendo && <ParaCual l={donde} today={today} pon={(m) => hecho(invoke("menu_set", { userId: user.id, day: m.day, meal: m.meal, recipe: r.id }))} />}
      {gusto && (
        <div className="opciones-receta">
          <p className="soft">No volverá a salir. Se cambia también donde ya estaba. Se deshace en Ajustes, Comida.</p>
          <button className="go b rojo" onClick={() => hecho(invoke("set_dislike", { userId: user.id, kind: "recipe", id: r.id, on: true }))}>No me gusta este plato</button>
        </div>
      )}
    </aside>
  );
}

const PARA = [["desayuno", "Desayuno"], ["comida", "Comida"], ["merienda", "Merienda"], ["cena", "Cena"]] as const;

/** Escribir una receta nueva, o corregir una tuya: a mano, o contándola y que la IA la rellene. */
function EditarReceta({ edita: { id, antes }, foods, cerrar, guardado }: { edita: { id: string | null; antes?: MiReceta }; foods: Alimento[]; cerrar: () => void; guardado: (id: string) => void }) {
  const [cuenta, setCuenta] = useState("");
  const [name, setName] = useState(antes?.name ?? "");
  const [meal, setMeal] = useState(antes?.meal ?? "comida");
  const [minutos, setMinutos] = useState(antes ? String(antes.minutes) : "");
  const [bocados, setBocados] = useState<Bocado[]>(() => antes ? [
    ...Object.entries(antes.con).flatMap(([f, g]) => { const x = foods.find((a) => a.id === f); return x ? [bocadoDe(x, g)] : []; }),
    ...antes.extra.map((e): Bocado => ({ ...e, food: null, unit: null })),
  ] : []);
  const [pasos, setPasos] = useState(antes?.steps.join("\n") ?? "");
  const [ia, setIa] = useState<Borrador>();
  const [anade, setAnade] = useState<"working" | "error">();
  const [busca, setBusca] = useState("");
  const [aviso, setAviso] = useState("");
  const [enviando, setEnviando] = useState(false);
  const vivo = useRef(true);
  useEffect(() => () => void (vivo.current = false), []);
  // Si se abre antes de tener la tabla, lo de la tabla se pone al llegar.
  useEffect(() => {
    if (antes && foods.length && !bocados.some((b) => b.food)) setBocados((b) => [...Object.entries(antes.con).flatMap(([f, g]) => { const x = foods.find((a) => a.id === f); return x ? [bocadoDe(x, g)] : []; }), ...b]);
  }, [foods.length]);
  const rellenar = async () => {
    setIa({ state: "working", step: "Preparando" });
    try {
      const n = await invoke<number>("recipe_draft", { text: cuenta });
      for (;;) {
        await new Promise((r) => setTimeout(r, 1500));
        if (!vivo.current) return;
        const r = await invoke<Borrador>("recipe_draft_result", { id: n });
        if (r.state === "working") { setIa(r); continue; }
        setIa(r);
        if (r.state === "done") {
          const d = r.recipe;
          setName(d.name);
          setMeal(d.meal);
          setMinutos(String(d.minutes));
          setBocados(d.items.map((x) => (x.unit ? { ...x, cuantas: String(Math.round((x.grams / x.unit.grams) * 2) / 2 || 1).replace(".", ",") } : x)));
          setPasos(d.steps.join("\n"));
        }
        return;
      }
    } catch (e) {
      if (vivo.current) setIa({ state: "error", error: String(e) });
    }
  };
  /** Lo escrito en «Añadir»: de la tabla si está; si no, lo calcula la IA. */
  const anadir = async () => {
    const t = busca.trim();
    if (!t) return;
    const f = foods.find((x) => x.name.toLowerCase() === t.toLowerCase());
    if (f) return (setBocados([...bocados, bocadoDe(f)]), setBusca(""));
    setAnade("working");
    const r = await calcularTexto(t, () => vivo.current);
    if (!r) return;
    if (r.state !== "done" || !r.items.length) return setAnade("error");
    setAnade(undefined);
    setBusca("");
    setBocados((b) => [...b, ...r.items.map((x) => ({ ...x, reward: null }))]);
  };
  const enviar = (e?: FormEvent) => {
    e?.preventDefault();
    if (enviando) return;
    const con: Record<string, number> = {};
    for (const b of bocados.filter((x) => x.food && x.grams > 0)) con[b.food!] = (con[b.food!] ?? 0) + b.grams;
    const extra = bocados.filter((x) => !x.food && x.grams > 0).map(({ name, grams, kcal100, protein100, carbs100, fat100, fiber100 }) => ({ name, grams, kcal100, protein100, carbs100, fat100, fiber100 }));
    const recipe: MiReceta = { name: name.trim(), meal, minutes: Math.round(+minutos.replace(",", ".")) || 0, con, extra, steps: pasos.split("\n").map((p) => p.trim()).filter(Boolean) };
    if (!recipe.name) return setAviso("Ponle un nombre.");
    if (!recipe.minutes) return setAviso("Di cuántos minutos se tarda.");
    if (!bocados.length) return setAviso("Añade lo que lleva.");
    if (!recipe.steps.length) return setAviso("Escribe cómo se hace.");
    setEnviando(true);
    invoke<string>("save_recipe", { id, recipe }).then(guardado, (e) => setAviso(frase(String(e)))).finally(() => vivo.current && setEnviando(false));
  };
  return (
    <form className="bloque otra-cosa editar-receta" onSubmit={enviar}>
      <Accion ico="cerrar" className="cerrar-form" titulo="Cerrar" onClick={cerrar} sinAyuda />
      <h2>{id ? "Corregir la receta" : "Añadir una receta"}</h2>
      <label className="que-comido">Cuéntala y la IA la rellena
        <span className="escribir-comida">
          <textarea maxLength={600} rows={3} placeholder="Tortilla de calabacín con queso fresco para cenar, con dos huevos" value={cuenta} onChange={(e) => setCuenta(e.target.value)} />
          <Accion ico="calcular" titulo="Rellenar con la IA" texto="Nombre, lo que lleva con sus cantidades y cómo se hace. Luego lo repasas" donde="arriba-dcha" disabled={!cuenta.trim() || ia?.state === "working"} onClick={() => void rellenar()} />
        </span>
      </label>
      {ia?.state === "working" && <p className="calculando"><i className="girando" aria-hidden />{ia.step}… Puede tardar un minuto.</p>}
      {ia?.state === "error" && <p className="error">No se ha podido rellenar ahora. Prueba otra vez en un momento, o escríbela a mano.</p>}
      {ia?.state === "done" && <p className="soft">Repásala: puedes cambiar cualquier cosa antes de guardarla.</p>}
      <label className="nombre-comido">Nombre<input maxLength={80} value={name} onChange={(e) => setName(e.target.value)} placeholder="Tortilla de calabacín" /></label>
      <div className="campos-receta">
        <div className="filtros" role="radiogroup" aria-label="Para qué comida">
          {PARA.map(([k, t]) => <button type="button" key={k} role="radio" aria-checked={meal === k} aria-pressed={meal === k} onClick={() => setMeal(k)}>{t}</button>)}
        </div>
        <label>Minutos<input className="mini" inputMode="numeric" value={minutos} onChange={(e) => setMinutos(e.target.value.replace(/\D/g, "").slice(0, 3))} /></label>
      </div>
      <p className="soft">{fuerte(meal) ? "Las de comida valen también para la cena, y al revés." : `Solo para la ${meal === "desayuno" ? "hora del desayuno" : "merienda"}.`} Las cantidades, para una persona.</p>
      <h3>Lo que lleva</h3>
      {bocados.length > 0 && <TablaBocados l={bocados} pon={setBocados} />}
      <div className="fila elegir">
        <Buscar className="ancho" valor={busca} cambia={(v) => (setBusca(v), setAnade(undefined))} alElegir={(v) => { const f = foods.find((x) => x.name === v); if (f) { setBocados([...bocados, bocadoDe(f)]); setBusca(""); } }}
          placeholder="Elige de la lista o escribe otra cosa" etiqueta="Alimento" opciones={[...foods].sort((a, b) => a.name.localeCompare(b.name)).map((f) => f.name)} />
        <Accion ico="mas" titulo="Añadir" texto="Si no está en la lista, la IA calcula lo que lleva" disabled={!busca.trim() || anade === "working"} onClick={() => void anadir()} />
      </div>
      {anade === "working" && <Calculando />}
      {anade === "error" && <p className="error">{NO_CALCULA}</p>}
      <label className="pasos-receta">Cómo se hace<small className="soft">Un paso en cada línea.</small>
        <textarea rows={6} maxLength={6000} value={pasos} onChange={(e) => setPasos(e.target.value)} placeholder={"Pica el calabacín y pásalo por la sartén 5 minutos.\nBate los huevos, échalos y cuájala por los dos lados."} />
      </label>
      <div className="campos">
        <Accion ico="listo" principal className="enviar-otra" disabled={enviando} titulo={id ? "Guardar los cambios" : "Guardar la receta"} sinAyuda onClick={() => enviar()} />
      </div>
      {aviso && <p className="error" role="alert">{aviso}</p>}
    </form>
  );
}
