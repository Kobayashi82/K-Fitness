import { useState } from "react";
import { type Comida, diaDe, frase, invoke, isoDia, type Linea, type User, usar } from "./api";
import { NOMBRES } from "./platos";

/** Días que mira: hoy y los dos siguientes. */
const DIAS = 3;

const cuando = (day: string) => {
  const hoy = isoDia(new Date());
  const manana = isoDia(new Date(Date.now() + 86400000));
  return day === hoy ? "hoy" : day === manana ? "mañana" : `el ${diaDe(day).toLowerCase()}`;
};

/**
 * En Hoy, al lado de lo que se come: lo de la cesta que aún falta (se tacha al comprarlo, como en la tienda) y, debajo,
 * las comidas de los próximos días a las que les falta algo en casa y no están en la cesta, para añadirlas.
 * Solo acierta si «En casa» está al día.
 */
export default function HayQueComprar({ user, ver }: { user: User; ver: () => void }) {
  const { data: lista, pedir: pedirL } = usar<Linea[]>("get_shopping", { days: [], meals: [] }, 30000);
  const { data: proximas, pedir: pedirP } = usar<Comida[]>("get_upcoming", { userId: user.id, days: DIAS }, 60000);
  // Lo tachado ahora: se ve tachado (y se puede destachar) hasta salir de la pantalla.
  const [tachado, setTachado] = useState<Record<string, number>>({});
  const [fallo, setFallo] = useState("");
  if (!lista || !proximas) return null;
  const todo = () => (setFallo(""), pedirL(), pedirP());
  const err = (e: unknown) => setFallo(frase(String(e)));
  const marcar = (l: Linea) => {
    const antes = tachado[l.id];
    if (antes !== undefined) {
      // Destachar: vuelve lo que había.
      const { [l.id]: _, ...resto } = tachado;
      setTachado(resto);
      return void invoke("set_have", { item: l.id, grams: antes }).then(todo, err);
    }
    setTachado({ ...tachado, [l.id]: l.have });
    void invoke("set_have", { item: l.id, grams: l.after }).then(todo, err);
  };
  const faltan = lista.filter((l) => l.missing || tachado[l.id] !== undefined);
  const sinCesta = proximas.filter((m) => !m.chosen && m.missing && m.missing.length > 0);
  const cesta = (m: Comida) => void invoke("menu_choose", { userId: user.id, day: m.day, meal: m.meal, on: true }).then(todo, err);
  return (
    <section className="hay-que-comprar">
      <div className="cab-comprar">
        <small>Hay que comprar</small>
        <button className="enlace dentro" onClick={ver}>Ir a la cesta</button>
      </div>
      <div className="lista-comprar">
        {faltan.length > 0 && <>
          <p className="titulo-comprar">En la cesta</p>
          {faltan.map((l) => (
            <button key={l.id} className={`producto ${tachado[l.id] !== undefined ? "si" : ""}`} role="checkbox" aria-checked={tachado[l.id] !== undefined} onClick={() => marcar(l)} title={tachado[l.id] !== undefined ? "Comprado. Toca para deshacerlo" : "Toca al comprarlo"}>
              <i className="casilla" /><span>{l.name}</span><span className="cuanto">{l.amount}</span>
            </button>
          ))}
        </>}
        {sinCesta.length > 0 && <>
          <p className="titulo-comprar">Te falta para los próximos días</p>
          {sinCesta.map((m) => (
            <div key={m.day + m.meal} className="falta-para">
              <p><b>{NOMBRES[m.meal]} {cuando(m.day)}</b>: {m.name.toLowerCase()}.<br /><span>Falta: {m.missing!.map((x) => x.toLowerCase()).join(", ")}.</span></p>
              <button className="go b" onClick={() => cesta(m)} title="Añadir esta comida a la cesta">A la cesta</button>
            </div>
          ))}
        </>}
        {faltan.length === 0 && sinCesta.length === 0 && (
          <p className="nada-comprar">Para hoy y los dos próximos días tienes todo en casa, según lo que hay apuntado en «En casa».</p>
        )}
      </div>
      {fallo && <p className="error" role="alert">{fallo}</p>}
    </section>
  );
}
