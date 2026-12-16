import { useState } from "react";
import { frase, invoke, type Linea, type User, usar } from "./api";

/** Días que mira: hoy y los dos siguientes. */
const DIAS = 3;

/**
 * En Hoy, al lado de lo que se come: la lista de la compra. Lo que falta en casa para las comidas de hoy y los dos días
 * siguientes, más lo que haya en la cesta, por pasillos. Se tacha al comprarlo, como en la tienda.
 * Solo acierta si «En casa» está al día.
 */
export default function HayQueComprar({ user, ver }: { user: User; ver: () => void }) {
  const { data: lista, pedir } = usar<Linea[]>("get_to_buy", { userId: user.id, days: DIAS }, 30000);
  // Lo tachado ahora: se queda tachado (y se puede destachar) hasta salir de la pantalla.
  const [tachado, setTachado] = useState<Record<string, Linea>>({});
  const [fallo, setFallo] = useState("");
  if (!lista) return null;
  const err = (e: unknown) => setFallo(frase(String(e)));
  const marcar = (l: Linea) => {
    if (tachado[l.id]) {
      // Destachar: vuelve lo que había.
      const { [l.id]: _, ...resto } = tachado;
      setTachado(resto);
      return void invoke("set_have", { item: l.id, grams: l.have }).then(() => (setFallo(""), pedir()), err);
    }
    setTachado({ ...tachado, [l.id]: l });
    void invoke("set_have", { item: l.id, grams: l.after }).then(() => (setFallo(""), pedir()), err);
  };
  const todas = [...lista.filter((l) => !tachado[l.id]), ...Object.values(tachado)];
  const pasillos = [...new Set(lista.map((l) => l.aisle)), ...Object.values(tachado).map((l) => l.aisle)].filter((x, i, a) => a.indexOf(x) === i);
  return (
    <section className="hay-que-comprar">
      <div className="cab-comprar">
        <small>Hay que comprar <span>· para hoy y los dos próximos días</span></small>
        <button className="enlace dentro" onClick={ver}>Cesta y «En casa»</button>
      </div>
      <div className="lista-comprar">
        {pasillos.map((p) => (
          <div key={p}>
            <p className="titulo-comprar">{p}</p>
            {todas.filter((l) => l.aisle === p).map((l) => (
              <button key={l.id} className={`producto ${tachado[l.id] ? "si" : ""}`} role="checkbox" aria-checked={!!tachado[l.id]} onClick={() => marcar(l)} title={tachado[l.id] ? "Comprado. Toca para deshacerlo" : "Toca al comprarlo"}>
                <i className="casilla" /><span>{l.name}</span><span className="cuanto">{l.amount}</span>
              </button>
            ))}
          </div>
        ))}
        {todas.length === 0 && <p className="nada-comprar">No hace falta comprar nada: tienes todo en casa, según lo que hay apuntado en «En casa».</p>}
      </div>
      {fallo && <p className="error" role="alert">{fallo}</p>}
    </section>
  );
}
