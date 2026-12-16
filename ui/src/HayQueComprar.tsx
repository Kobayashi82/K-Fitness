import { useState } from "react";
import { diaDe, frase, invoke, isoDia, type Linea, type User, usar } from "./api";
import { diasCompra, NOMBRES } from "./platos";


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
export default function HayQueComprar({ user, ver }: { user: User; ver: () => void }) {
  const { data: lista, pedir } = usar<Linea[]>("get_to_buy", { userId: user.id, days: diasCompra() }, 30000);
  // Lo tachado ahora: se queda tachado (y se puede destachar) hasta salir de la pantalla.
  const [tachado, setTachado] = useState<Record<string, Linea>>({});
  const [fallo, setFallo] = useState("");
  if (!lista) return null;
  const err = (e: unknown) => setFallo(frase(String(e)));
  /** Lo apuntado a mano en la cesta: al destacharlo se vuelve a apuntar. Lo que no es un alimento solo sale de la lista. */
  const mano = (l: Linea) => (l.id.startsWith("x:") ? { name: l.name, amount: l.amount } : { item: l.id, packs: l.packs, grams: l.grams, amount: l.amount });
  const marcar = (l: Linea) => {
    const libre = l.id.startsWith("x:");
    if (tachado[l.id]) {
      // Destachar: vuelve lo que había.
      const { [l.id]: _, ...resto } = tachado;
      setTachado(resto);
      const p = libre ? Promise.resolve() : invoke("set_have", { item: l.id, grams: l.have });
      return void p.then(() => (l.manual ? invoke("add_buy", mano(l)) : undefined)).then(() => (setFallo(""), pedir()), err);
    }
    setTachado({ ...tachado, [l.id]: l });
    void (libre ? invoke("drop_buy", { key: l.id }) : invoke("set_have", { item: l.id, grams: l.after })).then(() => (setFallo(""), pedir()), err);
  };
  const todas = [...lista.filter((l) => !l.skip && !tachado[l.id]), ...Object.values(tachado)];
  const pasillos = [...new Set(lista.map((l) => l.aisle)), ...Object.values(tachado).map((l) => l.aisle)].filter((x, i, a) => a.indexOf(x) === i);
  return (
    <section className="hay-que-comprar">
      <div className="cab-comprar">
        <small>Hay que comprar <span>· {({ 2: "para hoy y mañana", 3: "para los dos próximos días", 7: "para la semana" } as Record<number, string>)[diasCompra()]}</span></small>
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
