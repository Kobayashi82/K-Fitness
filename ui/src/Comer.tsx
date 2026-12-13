import { useEffect, useRef, useState } from "react";
import { useAtras } from "./atras";
import { type Comida, diaDe, invoke, type Semana, type User, usar } from "./api";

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
  const marcadas = s.meals.filter((m) => m.chosen && !m.done).length;
  const c = s.meals.find((m) => m.day + m.meal === abierta);

  return (
    <>
      <div className="cab">
        <div>
          <h1>{offset ? "La semana que viene" : "Esta semana"}</h1>
          <p className="soft baja">Pulsa una comida para ver la receta. Marca las que vas a hacer y tendrás la compra.</p>
        </div>
        <div className="fila">
          <button className="go b" onClick={() => (setOffset(offset ? 0 : 1), abrir(undefined))}>{offset ? "Esta semana" : "La que viene"}</button>
          <button className="go" onClick={comprar}>Ver la compra</button>
        </div>
      </div>
      {fallo && <p className="error" role="alert">{fallo}</p>}
      <div className={c ? "menu con" : "menu"}>
        <div className="calles">
          {dias.map((d, i) => {
            if (i < primero && !pasados) return null;
            const suyas = s.meals.filter((m) => m.day === d);
            const libres = suyas.filter((m) => !m.done);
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
                {suyas.map((m) => (
                  <div key={m.meal} className={`plato ${m.chosen ? "si" : ""} ${m.done ? "hecho" : ""} ${abierta === d + m.meal ? "ver" : ""}`}>
                    <button className="nombre" aria-expanded={abierta === d + m.meal} onClick={() => abrir(abierta === d + m.meal ? undefined : d + m.meal)}>
                      <span>{NOMBRES[m.meal]}</span>{m.name}
                    </button>
                    {!pasado && !m.done && (
                      <button className="casilla" role="checkbox" aria-checked={m.chosen} aria-label={`Voy a hacer: ${m.name}`} onClick={() => orden("menu_choose", m, !m.chosen)} />
                    )}
                  </div>
                ))}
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
              {!c.done && <button className="go" onClick={() => orden("menu_choose", c, !c.chosen)}>{c.chosen ? "Ya no la quiero" : "La voy a hacer"}</button>}
              <button className="go b" onClick={() => orden("menu_cook", c, !c.done)}>{c.done ? "No la he hecho" : "Ya la he hecho"}</button>
              {!c.done && <button className="go b" onClick={() => orden("menu_swap", c)}>Cambiar por otra</button>}
            </div>
            <button className="enlace" onClick={() => abrir(undefined)}>Cerrar</button>
          </aside>
        )}
      </div>
      {primero > 0 && <button className="enlace" onClick={() => setPasados(!pasados)}>{pasados ? "Ocultar los días pasados" : "Ver los días pasados"}</button>}
      <p className="soft nota">
        {marcadas === 0 ? "Aún no has marcado ninguna." : marcadas === 1 ? "Hay 1 comida marcada." : `Hay ${marcadas} comidas marcadas.`} Tu
        referencia, según tu perfil y tu último peso, son unas {s.kcal.toLocaleString("es")} kcal y {s.protein} g de proteína al día. Es orientativa.
      </p>
    </>
  );
}
