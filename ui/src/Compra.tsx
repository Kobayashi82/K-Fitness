import { useCallback, useEffect, useRef, useState } from "react";
import { invoke, type Linea } from "./api";

// La lista se guarda en el móvil: en la tienda puede no haber cobertura, o el PC estar apagado. Lo que se marque sin
// conexión se envía cuando vuelva.
const LISTA = "compra-lista";
const COLA = "compra-cola";

function leer<T>(clave: string, si: T): T {
  try {
    return JSON.parse(localStorage.getItem(clave) ?? "") as T;
  } catch {
    return si;
  }
}

export default function Compra({ menu }: { menu: () => void }) {
  const [lista, setLista] = useState<Linea[] | null>(() => leer<Linea[] | null>(LISTA, null));
  const [sin, setSin] = useState(false);
  const ocupado = useRef(false);

  const guardar = (l: Linea[]) => (setLista(l), localStorage.setItem(LISTA, JSON.stringify(l)));

  const sincroniza = useCallback(async () => {
    if (ocupado.current) return;
    ocupado.current = true;
    try {
      for (;;) {
        const cola = leer<Record<string, number>>(COLA, {});
        const item = Object.keys(cola)[0];
        if (!item) break;
        await invoke("set_have", { item, grams: cola[item] });
        // Puede haber cambiado mientras se enviaba.
        const ahora = leer<Record<string, number>>(COLA, {});
        if (ahora[item] === cola[item]) delete ahora[item];
        localStorage.setItem(COLA, JSON.stringify(ahora));
      }
      const nueva = await invoke<Linea[]>("get_shopping");
      if (Object.keys(leer(COLA, {})).length === 0) guardar(nueva);
      setSin(false);
    } catch {
      setSin(true);
    } finally {
      ocupado.current = false;
    }
  }, []);

  useEffect(() => {
    sincroniza();
    const t = setInterval(sincroniza, 8000);
    addEventListener("online", sincroniza);
    return () => (clearInterval(t), removeEventListener("online", sincroniza));
  }, [sincroniza]);

  if (!lista) return sin ? <p className="error">No hay conexión con el PC y aún no hay ninguna lista guardada aquí.</p> : null;

  const marcar = (l: Linea) => {
    const have = l.missing ? l.after : 0;
    localStorage.setItem(COLA, JSON.stringify({ ...leer(COLA, {}), [l.id]: have }));
    // Al desmarcar se vuelve a pedir el dato al PC, que calcula cuánto falta.
    guardar(lista.map((x) => (x.id === l.id ? { ...x, have, missing: !l.missing } : x)));
    sincroniza();
  };
  const falta = lista.filter((l) => l.missing);
  const tengo = lista.filter((l) => !l.missing);
  const pasillos = [...new Set(falta.map((l) => l.aisle))];
  const linea = (l: Linea) => (
    <button key={l.id} className={`producto ${l.missing ? "" : "si"}`} role="checkbox" aria-checked={!l.missing} onClick={() => marcar(l)}>
      <i className="casilla" /><span>{l.name}</span><span className="soft">{l.amount}</span>
    </button>
  );

  return (
    <>
      <h1>La compra</h1>
      {lista.length === 0 ? (
        <>
          <p className="soft baja">Marca en el menú las comidas que vas a hacer y aquí saldrá lo que necesitas.</p>
          <div className="fila"><button className="go" onClick={menu}>Ir al menú</button></div>
        </>
      ) : (
        <p className="soft baja">
          {falta.length ? "Marca lo que ya tienes en casa y lo que vayas echando al carro." : "Lo tienes todo."}
          {sin && " Sin conexión con el PC: lo que marques se guardará aquí y se enviará después."}
        </p>
      )}
      <div className="compra">
        <div>
          {pasillos.map((p) => <section key={p}><h2>{p}</h2>{falta.filter((l) => l.aisle === p).map(linea)}</section>)}
        </div>
        {tengo.length > 0 && <section className="tengo"><h2>Ya lo tienes</h2>{tengo.map(linea)}</section>}
      </div>
    </>
  );
}
