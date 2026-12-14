import { useCallback, useEffect, useRef, useState } from "react";
import { diaDe, type EnCesta, invoke, type Linea } from "./api";

// La lista se guarda en el móvil: en la tienda puede no haber cobertura, o el PC estar apagado. Lo que se marque sin
// conexión se envía cuando vuelva.
const LISTA = "compra-lista";
const COLA = "compra-cola";
const FILTRO = "compra-filtro";
const COMIDAS: [string, string][] = [["desayuno", "Desayunos"], ["comida", "Comidas"], ["merienda", "Meriendas"], ["cena", "Cenas"]];
type Filtro = { days: string[]; meals: string[] };

function leer<T>(clave: string, si: T): T {
  try {
    return JSON.parse(localStorage.getItem(clave) ?? "") as T;
  } catch {
    return si;
  }
}

export default function Compra({ menu }: { menu: () => void }) {
  const [lista, setLista] = useState<Linea[] | null>(() => leer<Linea[] | null>(LISTA, null));
  const [cesta, setCesta] = useState<EnCesta[]>([]);
  const [filtro, setFiltroYa] = useState<Filtro>(() => leer<Filtro>(FILTRO, { days: [], meals: [] }));
  const actual = useRef(filtro);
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
      const f = actual.current;
      const [nueva, hay] = await Promise.all([invoke<Linea[]>("get_shopping", f), invoke<EnCesta[]>("get_basket")]);
      if (Object.keys(leer(COLA, {})).length === 0 && f === actual.current) guardar(nueva);
      setCesta(hay);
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

  const setFiltro = (f: Filtro) => {
    actual.current = f;
    setFiltroYa(f);
    localStorage.setItem(FILTRO, JSON.stringify(f));
    sincroniza();
  };
  const cambia = (k: keyof Filtro, v: string) => setFiltro({ ...filtro, [k]: filtro[k].includes(v) ? filtro[k].filter((x) => x !== v) : [...filtro[k], v] });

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
      <h1>La cesta</h1>
      {cesta.length > 0 && (
        <div className="bloque filtro-cesta">
          <div className="filtros">
            <button aria-pressed={!filtro.meals.length} onClick={() => setFiltro({ ...filtro, meals: [] })}>Todo</button>
            {COMIDAS.filter(([m]) => cesta.some((c) => c.meal === m)).map(([m, t]) => <button key={m} aria-pressed={filtro.meals.includes(m)} onClick={() => cambia("meals", m)}>{t}</button>)}
          </div>
          <div className="filtros">
            <button aria-pressed={!filtro.days.length} onClick={() => setFiltro({ ...filtro, days: [] })}>Todos los días</button>
            {[...new Set(cesta.map((c) => c.day))].map((d) => <button key={d} aria-pressed={filtro.days.includes(d)} onClick={() => cambia("days", d)}>{diaDe(d)} {+d.slice(8)}</button>)}
          </div>
          <p className="soft">Para: {cesta.filter((c) => (!filtro.days.length || filtro.days.includes(c.day)) && (!filtro.meals.length || filtro.meals.includes(c.meal))).map((c) => `${c.name.toLowerCase()} (${diaDe(c.day).toLowerCase()})`).join(", ") || "nada con este filtro"}.</p>
        </div>
      )}
      {lista.length === 0 ? (
        <>
          <p className="soft baja">{cesta.length ? "Con este filtro no hace falta nada." : "Marca en Comida las comidas que vas a hacer y aquí saldrá lo que necesitas."}</p>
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
