import { type FormEvent, useEffect, useRef, useState } from "react";
import { useAtras } from "./atras";
import { type Comida, comidaPasada, type Comido, diaDe, frase, invoke, type Semana, type User, usar } from "./api";

const NOMBRES: Record<string, string> = { desayuno: "Desayuno", comida: "Comida", merienda: "Merienda", cena: "Cena" };

export default function Comer({ user, comprar }: { user: User; comprar: () => void }) {
  const [offset, setOffset] = useState(0);
  const { data: s, error, pedir } = usar<Semana>("get_menu", { userId: user.id, offset });
  const [abierta, abrir] = useState<string>();
  const [fallo, setFallo] = useState("");
  const [pasados, setPasados] = useState(false);
  useAtras(!!abierta, () => abrir(undefined));
  const receta = useRef<HTMLElement>(null);
  useEffect(() => {
    if (abierta) receta.current?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [abierta]);
  if (error) return <p className="error" role="alert">{error}</p>;
  if (!s) return null;

  const orden = (cmd: string, c: Comida, on?: boolean) =>
    invoke(cmd, { userId: user.id, day: c.day, meal: c.meal, on }).then(() => (setFallo(""), pedir()), (e) => setFallo(String(e)));
  const dias = [...new Set(s.meals.map((m) => m.day))];
  const primero = dias.filter((d) => d < s.today).length;
  const marcadas = s.meals.filter((m) => m.chosen && !m.done && !comidaPasada(m.day, m.meal, s.today)).length;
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
            const libres = suyas.filter((m) => !m.done && !comidaPasada(m.day, m.meal, s.today));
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
                  return (
                  <div key={m.meal} className={`plato ${m.chosen && !paso ? "si" : ""} ${m.done ? "hecho" : ""} ${paso && !m.done ? "ya-paso" : ""} ${abierta === d + m.meal ? "ver" : ""}`}>
                    <button className="nombre" aria-expanded={abierta === d + m.meal} onClick={() => abrir(abierta === d + m.meal ? undefined : d + m.meal)}>
                      <span>{NOMBRES[m.meal]}{m.done ? " · Hecha" : paso ? " · Ya pasó" : ""}</span>{m.name}
                    </button>
                    {!paso && !m.done && (
                      <button className="casilla" role="checkbox" aria-checked={m.chosen} aria-label={`A la cesta: ${m.name}`} onClick={() => orden("menu_choose", m, !m.chosen)} />
                    )}
                  </div>
                  );
                })}
              </section>
            );
          })}
        </div>
        {c && (
          <aside className="receta" ref={receta}>
            <p className="soft">{NOMBRES[c.meal]}, {diaDe(c.day).toLowerCase()}</p>
            <h1>{c.name}</h1>
            <p>{c.minutes} minutos, {c.kcal} kcal, {c.protein} g de proteína</p>
            <h2>Para una persona</h2>
            <ul>{c.needs.map((n) => <li key={n}>{n}</li>)}</ul>
            <h2>Cómo se hace</h2>
            <ol>{c.steps.map((p) => <li key={p}>{p}</li>)}</ol>
            <div className="fila">
              {!c.done && !comidaPasada(c.day, c.meal, s.today) && <button className="go" onClick={() => orden("menu_choose", c, !c.chosen)}>{c.chosen ? "Quitar de la cesta" : "A la cesta"}</button>}
              <button className="go b" onClick={() => orden("menu_cook", c, !c.done)}>{c.done ? "No la he hecho" : "Ya la he hecho"}</button>
              {!c.done && <button className="go b" onClick={() => orden("menu_swap", c)}>Cambiar por otra</button>}
            </div>
            <button className="enlace" onClick={() => abrir(undefined)}>Cerrar</button>
          </aside>
        )}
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

/** Hoy o mañana: las cuatro comidas del menú, la receta al pulsar y, hoy, «He comido» con la hora. */
export function ComerDia({ user, cual, comprar }: { user: User; cual: 0 | 1; comprar: () => void }) {
  const fecha = new Date(Date.now() + cual * 86400000);
  const dia = `${fecha.getFullYear()}-${String(fecha.getMonth() + 1).padStart(2, "0")}-${String(fecha.getDate()).padStart(2, "0")}`;
  // Mañana puede ser ya la semana que viene.
  const lunes = (d: Date) => { const x = new Date(d.getFullYear(), d.getMonth(), d.getDate()); x.setDate(x.getDate() - ((x.getDay() + 6) % 7)); return +x; };
  const offset = lunes(fecha) > lunes(new Date()) ? 1 : 0;
  const { data: s, pedir } = usar<Semana>("get_menu", { userId: user.id, offset });
  const { data: comido, pedir: pedirC } = usar<Comido[]>("get_eaten", { userId: user.id, day: dia }, 30000);
  const [abierta, abrir] = useState<string>();
  const [otro, setOtro] = useState<{ meal: string; name: string; kcal: string; hace: string }>();
  const [fallo, setFallo] = useState("");
  useAtras(!!abierta || !!otro, () => (abrir(undefined), setOtro(undefined)));
  if (!s || !comido) return null;
  const hoy = cual === 0;
  const del = s.meals.filter((m) => m.day === dia);
  const err = (e: unknown) => setFallo(frase(String(e)));
  const he = (c: Comida) => invoke("eat", { userId: user.id, meal: c.meal, name: c.name, kcal: c.kcal, planned: true, minutesAgo: 0 })
    .then(() => (c.done ? null : invoke("menu_cook", { userId: user.id, day: c.day, meal: c.meal, on: true })))
    .then(() => (setFallo(""), pedir(), pedirC()), err);
  const guardaOtro = (e: FormEvent) => {
    e.preventDefault();
    invoke("eat", { userId: user.id, meal: otro!.meal, name: otro!.name, kcal: otro!.kcal ? Math.round(+otro!.kcal.replace(",", ".")) : null, planned: false, minutesAgo: +otro!.hace })
      .then(() => (setOtro(undefined), setFallo(""), pedirC()), err);
  };
  const total = comido.reduce((t, x) => t + (x.kcal ?? 0), 0);
  const c = del.find((m) => m.meal === abierta);
  const cesta = (m: Comida) => invoke("menu_choose", { userId: user.id, day: m.day, meal: m.meal, on: !m.chosen }).then(pedir, err);
  const enCesta = s.meals.filter((m) => m.chosen && !m.done && !comidaPasada(m.day, m.meal, s.today)).length;
  return (
    <>
      <div className="cab">
        <div><h1>{hoy ? "Hoy comes" : `Mañana, ${diaDe(dia).toLowerCase()}`}</h1>
          <p className="soft baja">{hoy ? `${comido.length ? `Llevas ${total.toLocaleString("es")} kcal apuntadas` : "Aún no has apuntado nada"}. Tu referencia son unas ${s.kcal.toLocaleString("es")} kcal.` : "Pulsa una comida para ver la receta o cambiarla."}</p></div>
        <div className="fila"><button className="go" onClick={comprar}>{enCesta ? `Cesta (${enCesta})` : "Cesta"}</button></div>
      </div>
      {fallo && <p className="error" role="alert">{fallo}</p>}
      <div className={c ? "menu con" : "menu"}>
        <div className="comidas-dia">
          {del.map((m) => {
            const ya = comido.filter((x) => x.meal === m.meal);
            const paso = comidaPasada(m.day, m.meal, s.today);
            return (
              <section key={m.meal} className={`bloque comida-dia ${ya.length ? "comida-hecha" : ""} ${paso && !ya.length ? "comida-pasada" : ""} ${m.chosen && !m.done && !paso ? "en-cesta" : ""} ${hoy && m.meal === ahoraToca() && !ya.length && !paso ? "toca-ya" : ""}`}>
                <div className="cabeza">
                  <button className="nombre" aria-expanded={abierta === m.meal} onClick={() => abrir(abierta === m.meal ? undefined : m.meal)}>
                    <small>{NOMBRES[m.meal]}{ya.length ? " · Comida" : paso ? " · Ya pasó" : ""}</small><b>{m.name}</b><span className="soft">{m.minutes} min, {m.kcal} kcal</span>
                  </button>
                  {!paso && !m.done && <button className="casilla" role="checkbox" aria-checked={m.chosen} aria-label={`A la cesta: ${m.name}`} title="A la cesta" onClick={() => cesta(m)} />}
                </div>
                {ya.map((x) => <p key={x.id} className="soft comido">Comido a las {new Date(x.ts * 1000).toLocaleTimeString("es", { hour: "2-digit", minute: "2-digit" })}{x.planned ? "" : `: ${x.name}${x.kcal ? `, ${x.kcal} kcal` : ""}`} <button className="enlace dentro" onClick={() => invoke("uneat", { userId: user.id, id: x.id }).then(pedirC, err)}>Quitar</button></p>)}
                {hoy && !ya.length && <span className="fila"><button className="go" onClick={() => he(m)}>He comido esto</button><button className="go b" onClick={() => setOtro({ meal: m.meal, name: "", kcal: "", hace: "0" })}>Otra cosa</button></span>}
              </section>
            );
          })}
        </div>
        {c && (
          <aside className="receta">
            <p className="soft">{NOMBRES[c.meal]}</p>
            <h1>{c.name}</h1>
            <p>{c.minutes} minutos, {c.kcal} kcal, {c.protein} g de proteína</p>
            <h2>Para una persona</h2>
            <ul>{c.needs.map((n) => <li key={n}>{n}</li>)}</ul>
            <h2>Cómo se hace</h2>
            <ol>{c.steps.map((p) => <li key={p}>{p}</li>)}</ol>
            <div className="fila">
              {!c.done && !comidaPasada(c.day, c.meal, s.today) && <button className="go b" onClick={() => cesta(c)}>{c.chosen ? "Quitar de la cesta" : "A la cesta"}</button>}
              {!c.done && <button className="go b" onClick={() => invoke("menu_swap", { userId: user.id, day: c.day, meal: c.meal }).then(pedir, err)}>Cambiar por otra</button>}
            </div>
            <button className="enlace" onClick={() => abrir(undefined)}>Cerrar</button>
          </aside>
        )}
      </div>
      {hoy && (otro ? (
        <form className="bloque" onSubmit={guardaOtro}>
          <h2>Has comido otra cosa</h2>
          <div className="campos">
            <label>Qué comida<select value={otro.meal} onChange={(e) => setOtro({ ...otro, meal: e.target.value })}>{Object.keys(NOMBRES).map((k) => <option key={k} value={k}>{NOMBRES[k]}</option>)}</select></label>
            <label>Qué<input required autoFocus maxLength={200} value={otro.name} onChange={(e) => setOtro({ ...otro, name: e.target.value })} /></label>
            <label>Calorías, si las sabes<input inputMode="numeric" value={otro.kcal} onChange={(e) => setOtro({ ...otro, kcal: e.target.value })} /></label>
            <label>Cuándo<select value={otro.hace} onChange={(e) => setOtro({ ...otro, hace: e.target.value })}>{[["0", "Ahora"], ["30", "Hace media hora"], ["60", "Hace una hora"], ["120", "Hace dos horas"], ["240", "Hace cuatro horas"]].map(([v, t]) => <option key={v} value={v}>{t}</option>)}</select></label>
          </div>
          <div className="fila"><button className="go">Apuntar</button><button type="button" className="enlace dentro" onClick={() => setOtro(undefined)}>Cancelar</button></div>
        </form>
      ) : <button className="enlace" onClick={() => setOtro({ meal: ahoraToca(), name: "", kcal: "", hace: "0" })}>He comido algo que no está en el menú</button>)}
      {hoy && <p className="soft nota">Lo que comas, y cuándo, sirve para proponer la hora de los ejercicios: la fuerza, mejor un par de horas después de comer.</p>}
    </>
  );
}
