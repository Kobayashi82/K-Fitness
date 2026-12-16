import { useState } from "react";
import { diaDe, frase, invoke, isoDia, type Linea, type User, usar } from "./api";
import { NOMBRES } from "./platos";

/** Días que mira: hoy y los dos siguientes. */
const DIAS = 3;

/** «la cena de hoy», «la comida de mañana», «el desayuno del jueves». */
function cual(day: string, meal: string) {
  const hoy = isoDia(new Date());
  const manana = isoDia(new Date(Date.now() + 86400000));
  const cuando = day === hoy ? "hoy" : day === manana ? "mañana" : diaDe(day).toLowerCase();
  return `${NOMBRES[meal]} ${day === hoy || day === manana ? "de " : "del "}${cuando}`;
}

/**
 * En Hoy, al lado de lo que se come: la lista de la compra. Lo que falta en casa para las comidas de hoy y los dos días
 * siguientes, más lo que haya en la cesta, por pasillos. Se tacha al comprarlo, como en la tienda.
 * Solo acierta si «En casa» está al día.
 */
export default function HayQueComprar({ user, ver, cerrar }: { user: User; ver: () => void; cerrar: () => void }) {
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
        <button className="flecha-compra abierta" aria-expanded aria-label="Ocultar lo que hay que comprar" onClick={cerrar}>
          <svg viewBox="0 0 24 24" aria-hidden><path d="M9 5l7 7-7 7" /></svg>
        </button>
        <small>Hay que comprar <span>· para los dos próximos días</span></small>
        <button className="enlace dentro" onClick={ver}>Cesta</button>
      </div>
      <div className="lista-comprar">
        {pasillos.map((p) => (
          <div key={p}>
            <p className="titulo-comprar">{p}</p>
            {todas.filter((l) => l.aisle === p).map((l) => (
              <div key={l.id} className="fila-compra">
                <button className={`producto ${tachado[l.id] ? "si" : ""}`} role="checkbox" aria-checked={!!tachado[l.id]} onClick={() => marcar(l)}>
                  <i className="casilla" /><span>{l.name}</span><span className="cuanto">{l.amount}</span>
                </button>
                {l.uses && l.uses.length > 0 && (
                  <span className="para-que" tabIndex={0} aria-label={`Para: ${l.uses.map(([d, m, n]) => `${cual(d, m)}, ${n}`).join("; ")}`}>
                    <svg viewBox="0 0 24 24" aria-hidden><path d="M3 11.5h18a9 9 0 0 1-5.5 8.3h-7A9 9 0 0 1 3 11.5zM8 8c0-1.5 1.2-1.5 1.2-3M12 8c0-1.5 1.2-1.5 1.2-3M16 8c0-1.5 1.2-1.5 1.2-3" /></svg>
                    <span className="globo" aria-hidden><b>Para</b>{l.uses.map(([d, m, n]) => <span key={d + m}>{cual(d, m)}: {n}</span>)}</span>
                  </span>
                )}
              </div>
            ))}
          </div>
        ))}
        {todas.length === 0 && <p className="nada-comprar">No hace falta comprar nada: tienes todo en casa, según lo que hay apuntado en «En casa».</p>}
      </div>
      {fallo && <p className="error" role="alert">{fallo}</p>}
    </section>
  );
}
