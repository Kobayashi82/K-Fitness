import { type FormEvent, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { type Alimento, caduca, diaDe, type EnCasa, type EnCesta, frase, invoke, isoDia, type Linea, usar } from "./api";

// La lista se guarda en el móvil: en la tienda puede no haber cobertura, o el PC estar apagado. Lo que se marque sin
// conexión se envía cuando vuelva.
const LISTA = "compra-lista";
const COLA = "compra-cola";
const FILTRO = "compra-filtro";
const COMIDAS: [string, string][] = [["desayuno", "Desayunos"], ["comida", "Comidas"], ["merienda", "Meriendas"], ["cena", "Cenas"]];
type Filtro = { days: string[]; meals: string[] };

/** En pantallas anchas, las listas llevan su propia barra y ocupan lo que queda de ventana: lo de arriba (filtros,
 * pestañas) se queda siempre a la vista. En el móvil no: una lista que se desplaza dentro de otra confunde al dedo. */
function useAlto() {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ajusta = () => el.style.setProperty("--alto", `${Math.max(260, innerHeight - (el.getBoundingClientRect().top + scrollY) - 24)}px`);
    ajusta();
    const ro = new ResizeObserver(ajusta);
    ro.observe(document.body);
    addEventListener("resize", ajusta);
    return () => (ro.disconnect(), removeEventListener("resize", ajusta));
  });
  return ref;
}

function leer<T>(clave: string, si: T): T {
  try {
    return JSON.parse(localStorage.getItem(clave) ?? "") as T;
  } catch {
    return si;
  }
}

export default function Compra({ menu }: { menu: () => void }) {
  const [vista, setVista] = useState<"comprar" | "casa">("comprar");
  return (
    <>
      <div className="filtros" role="tablist">
        <button role="tab" aria-pressed={vista === "comprar"} onClick={() => setVista("comprar")}>La cesta</button>
        <button role="tab" aria-pressed={vista === "casa"} onClick={() => setVista("casa")}>En casa</button>
      </div>
      {vista === "comprar" ? <Comprar menu={menu} /> : <EnCasaVista />}
    </>
  );
}

function Comprar({ menu }: { menu: () => void }) {
  const [lista, setLista] = useState<Linea[] | null>(() => leer<Linea[] | null>(LISTA, null));
  const [cesta, setCesta] = useState<EnCesta[]>([]);
  const [filtro, setFiltroYa] = useState<Filtro>(() => leer<Filtro>(FILTRO, { days: [], meals: [] }));
  const actual = useRef(filtro);
  const [sin, setSin] = useState(false);
  const ocupado = useRef(false);
  const alto = useAlto();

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
      <div className="compra propia" ref={alto}>
        <div>
          {pasillos.map((p) => <section key={p}><h2>{p}</h2>{falta.filter((l) => l.aisle === p).map(linea)}</section>)}
        </div>
        {tengo.length > 0 && <div><section className="tengo"><h2>Ya lo tienes</h2>{tengo.map(linea)}</section></div>}
      </div>
    </>
  );
}

type Editar = { key: string; name: string; amount: string; packs: string; bought: string; expires: string };

/** Lo que hay en casa, primero lo que caduca antes. Se apunta solo al marcar algo como comprado; y a mano, lo que sea. */
function EnCasaVista() {
  const { data: l, error, pedir } = usar<EnCasa[]>("get_stock");
  const { data: foods } = usar<Alimento[]>("get_foods");
  const [ed, setEd] = useState<Editar>();
  const [fallo, setFallo] = useState("");
  const alto = useAlto();
  if (error && !l) return <p className="error">{frase(error)}</p>;
  if (!l || !foods) return null;
  const hoy = isoDia(new Date());
  const delLibro = (n: string) => foods.find((f) => f.pack && f.name.toLowerCase() === n.trim().toLowerCase());
  const abrir = (x?: EnCasa) => setEd(x
    ? { key: x.key, name: x.name, amount: x.amount, packs: x.grams && x.pack ? String(Math.round((x.grams / x.pack[0]) * 10) / 10).replace(".", ",") : "", bought: x.bought ?? "", expires: x.expires ?? "" }
    : { key: "", name: "", amount: "", packs: "1", bought: hoy, expires: "" });
  const guardar = (e: FormEvent) => {
    e.preventDefault();
    if (!ed) return;
    const f = ed.key.startsWith("i:") ? foods.find((x) => `i:${x.id}` === ed.key) : ed.key ? undefined : delLibro(ed.name);
    const fechas = { bought: ed.bought || null, expires: ed.expires || null };
    const p = f?.pack
      ? invoke("set_stock", { key: `i:${f.id}`, grams: Math.round(+ed.packs.replace(",", ".") * f.pack[0]), ...fechas })
      : invoke("set_stock", { key: ed.key || "x:", name: ed.name, amount: ed.amount, ...fechas });
    p.then(() => (setEd(undefined), setFallo(""), pedir()), (x) => setFallo(frase(String(x))));
  };
  const quitar = (key: string) => invoke("drop_stock", { key }).then(() => (setEd(undefined), pedir()), (x) => setFallo(frase(String(x))));
  const f = ed && (ed.key.startsWith("i:") ? foods.find((x) => `i:${x.id}` === ed.key) : ed.key ? undefined : delLibro(ed.name));
  return (
    <>
      <h1>En casa</h1>
      <p className="soft baja">Lo que marcas en la cesta como comprado se apunta aquí, con la fecha de hoy y la caducidad de siempre. Lo demás, añádelo tú. Lo que caduca pronto sale en Comida, Hoy, con recetas para gastarlo.</p>
      {fallo && <p className="error" role="alert">{fallo}</p>}
      {ed ? (
        <form className="bloque" onSubmit={guardar}>
          <h2>{ed.key ? ed.name : "Añadir"}</h2>
          <div className="campos">
            {!ed.key && <label className="ancho">Qué<input required autoFocus list="en-casa" maxLength={80} value={ed.name} onChange={(e) => setEd({ ...ed, name: e.target.value })} /><datalist id="en-casa">{foods.filter((x) => x.pack).map((x) => <option key={x.id} value={x.name} />)}</datalist></label>}
            {f?.pack
              ? <label>Cuántos ({f.pack[2]})<input inputMode="decimal" required value={ed.packs} onChange={(e) => setEd({ ...ed, packs: e.target.value })} /></label>
              : <label>Cantidad<input maxLength={40} placeholder="1 paquete" value={ed.amount} onChange={(e) => setEd({ ...ed, amount: e.target.value })} /></label>}
            <label>Comprado<input type="date" value={ed.bought} onChange={(e) => setEd({ ...ed, bought: e.target.value })} /></label>
            <label>Caduca<input type="date" value={ed.expires} onChange={(e) => setEd({ ...ed, expires: e.target.value })} /></label>
          </div>
          <div className="fila">
            <button className="go">Guardar</button>
            {ed.key && <button type="button" className="go b rojo" onClick={() => quitar(ed.key)}>Ya no queda</button>}
            <button type="button" className="enlace dentro" onClick={() => setEd(undefined)}>Cancelar</button>
          </div>
        </form>
      ) : <div className="fila"><button className="go" onClick={() => abrir()}>Añadir algo</button></div>}
      <div className="compra propia" ref={alto}>
        <div>
        <section className="en-casa">
          {l.length === 0 && <p className="soft">No hay nada apuntado.</p>}
          {l.map((x) => (
            <button key={x.key} className={`producto ${x.left !== null && x.left <= 1 ? "urge" : x.left !== null && x.left <= 3 ? "pronto" : ""}`} onClick={() => abrir(x)}>
              <i className="punto" /><span>{x.name}<small className="soft"> {x.amount}</small></span><span className="soft">{x.left !== null ? caduca(x.left) : x.bought ? `desde ${diaDe(x.bought).toLowerCase()}` : ""}</span>
            </button>
          ))}
        </section>
        </div>
      </div>
    </>
  );
}
