import { type FormEvent, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Buscar } from "./Combo";
import { Ayuda } from "./platos";
import { type Alimento, caduca, diaDe, type EnCasa, frase, invoke, isoDia, type Linea, type User, usar } from "./api";

// La lista se guarda en el móvil: en la tienda puede no haber cobertura, o el PC estar apagado. Lo que se marque sin
// conexión se envía cuando vuelva.
const LISTA = "compra-lista";
const COLA = "compra-cola";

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

/** Sin conexión con el PC no se sabe el perfil: la lista guardada sirve igual. */
export default function Compra({ user, menu }: { user?: User; menu: () => void }) {
  const [vista, setVista] = useState<"comprar" | "casa">("comprar");
  return (
    <>
      <div className="filtros" role="tablist">
        <button role="tab" aria-pressed={vista === "comprar"} onClick={() => setVista("comprar")}>La cesta</button>
        <button role="tab" aria-pressed={vista === "casa"} onClick={() => setVista("casa")}>En casa</button>
      </div>
      {vista === "comprar" ? <Comprar user={user} menu={menu} /> : <EnCasaVista />}
    </>
  );
}

/** Cuántos días mira la lista: hoy y los siguientes. */
const DIAS: [number, string][] = [[2, "Hoy y mañana"], [3, "3 días"], [7, "La semana"]];
const DIAS_K = "compra-dias";
/** Lo tachado en la tienda: se queda a la vista, tachado, hasta que se limpia (o al día siguiente). */
const TACHADO = "compra-tachado";

/** «Cena de hoy», «Comida del jueves». */
function cual(day: string, meal: string) {
  const hoy = isoDia(new Date());
  const manana = isoDia(new Date(Date.now() + 86400000));
  const nombre = { desayuno: "Desayuno", comida: "Comida", merienda: "Merienda", cena: "Cena" }[meal] ?? meal;
  return day === hoy ? `${nombre} de hoy` : day === manana ? `${nombre} de mañana` : `${nombre} del ${diaDe(day).toLowerCase()}`;
}

/**
 * La lista de la compra: lo que falta en casa para las comidas de los próximos días (y las que estén en la cesta, aunque
 * queden más lejos), por pasillos. Se guarda en el móvil: en la tienda puede no haber cobertura, o el PC estar apagado.
 * Lo que se tache sin conexión se envía cuando vuelva.
 */
function Comprar({ user, menu }: { user?: User; menu: () => void }) {
  const [lista, setLista] = useState<Linea[] | null>(() => leer<Linea[] | null>(LISTA, null));
  const [dias, setDiasYa] = useState<number>(() => leer<number>(DIAS_K, 3));
  const actual = useRef(dias);
  const [tachado, setTachadoYa] = useState<{ dia: string; l: Linea[] }>(() => leer(TACHADO, { dia: isoDia(new Date()), l: [] as Linea[] }));
  const [sin, setSin] = useState(false);
  const ocupado = useRef(false);
  const alto = useAlto();
  const hoy = isoDia(new Date());
  const tachados = tachado.dia === hoy ? tachado.l : [];
  const setTachado = (l: Linea[]) => {
    const v = { dia: hoy, l };
    setTachadoYa(v);
    localStorage.setItem(TACHADO, JSON.stringify(v));
  };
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
      const d = actual.current;
      const nueva = await invoke<Linea[]>("get_to_buy", { userId: user?.id ?? 1, days: d });
      if (Object.keys(leer(COLA, {})).length === 0 && d === actual.current) guardar(nueva);
      setSin(false);
    } catch {
      setSin(true);
    } finally {
      ocupado.current = false;
    }
  }, [user?.id]);

  useEffect(() => {
    sincroniza();
    const t = setInterval(sincroniza, 8000);
    addEventListener("online", sincroniza);
    return () => (clearInterval(t), removeEventListener("online", sincroniza));
  }, [sincroniza]);

  if (!lista) return sin ? <p className="error">No hay conexión con el PC y aún no hay ninguna lista guardada aquí.</p> : null;

  const setDias = (d: number) => {
    actual.current = d;
    setDiasYa(d);
    localStorage.setItem(DIAS_K, JSON.stringify(d));
    sincroniza();
  };
  const encola = (id: string, grams: number) => localStorage.setItem(COLA, JSON.stringify({ ...leer(COLA, {}), [id]: grams }));
  const marcar = (l: Linea) => {
    if (tachados.some((x) => x.id === l.id)) {
      // Destachar: vuelve lo que había y vuelve a la lista.
      encola(l.id, l.have);
      setTachado(tachados.filter((x) => x.id !== l.id));
      guardar([...lista.filter((x) => x.id !== l.id), l]);
    } else {
      encola(l.id, l.after);
      setTachado([...tachados, l]);
      guardar(lista.filter((x) => x.id !== l.id));
    }
    sincroniza();
  };
  const falta = lista.filter((l) => !tachados.some((x) => x.id === l.id));
  const todas = [...falta, ...tachados];
  const orden = [...new Set(todas.map((l) => l.aisle))];
  const linea = (l: Linea) => {
    const si = tachados.some((x) => x.id === l.id);
    return (
      <div key={l.id} className="fila-compra">
        <button className={`producto ${si ? "si" : ""}`} role="checkbox" aria-checked={si} onClick={() => marcar(l)}>
          <i className="casilla" /><span>{l.name}</span><span className="soft">{l.amount}</span>
        </button>
        {l.uses && l.uses.length > 0 && (
          <span className="para-que" tabIndex={0} aria-label={`Para: ${l.uses.map(([d, m, n]) => `${cual(d, m)}, ${n}`).join("; ")}`}>
            <svg viewBox="0 0 24 24" aria-hidden><path d="M3 11.5h18a9 9 0 0 1-5.5 8.3h-7A9 9 0 0 1 3 11.5zM8 8c0-1.5 1.2-1.5 1.2-3M12 8c0-1.5 1.2-1.5 1.2-3M16 8c0-1.5 1.2-1.5 1.2-3" /></svg>
            <span className="globo" aria-hidden><b>Para</b>{l.uses.map(([d, m, n]) => <span key={d + m}>{cual(d, m)}: {n}</span>)}</span>
          </span>
        )}
      </div>
    );
  };
  return (
    <>
      <h1>La cesta</h1>
      <div className="filtros dias-compra" role="radiogroup" aria-label="Para cuántos días">
        {DIAS.map(([d, t]) => <button key={d} role="radio" aria-checked={dias === d} aria-pressed={dias === d} onClick={() => setDias(d)}>{t}</button>)}
      </div>
      <p className="soft baja">
        {falta.length ? "Lo que falta en casa para esas comidas, y lo de las que tengas en la cesta. Tacha lo que eches al carro." : tachados.length ? "Ya lo tienes todo." : "No hace falta comprar nada: según «En casa», lo tienes todo."}
        {sin && " Sin conexión con el PC: lo que taches se guardará aquí y se enviará después."}
      </p>
      <div className="compra propia" ref={alto}>
        <div>
          {orden.map((p) => <section key={p}><h2>{p}</h2>{todas.filter((l) => l.aisle === p).map(linea)}</section>)}
          {tachados.length > 0 && <button className="enlace" onClick={() => setTachado([])}>Quitar lo tachado de la lista</button>}
          {falta.length === 0 && <div className="fila"><button className="go b" onClick={menu}>Ver el menú</button></div>}
        </div>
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
  /** Uno más o uno menos del envase o la pieza con que se compra; si no queda nada, sale de la lista. */
  const mueve = (x: EnCasa, n: number) => {
    const g = Math.max(0, (x.grams ?? 0) + n * x.pack![0]);
    const p = g <= 0 ? invoke("drop_stock", { key: x.key }) : invoke("set_stock", { key: x.key, grams: g, bought: x.bought, expires: x.expires });
    p.then(() => (setFallo(""), pedir()), (e) => setFallo(frase(String(e))));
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
            {!ed.key && <label className="ancho">Qué<Buscar required autoFocus maxLength={80} etiqueta="Qué" valor={ed.name} cambia={(v) => setEd({ ...ed, name: v })} opciones={foods.filter((x) => x.pack).map((x) => x.name)} /></label>}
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
            <div key={x.key} className="fila-casa">
              <button className={`producto ${x.left !== null && x.left <= 1 ? "urge" : x.left !== null && x.left <= 3 ? "pronto" : ""}`} onClick={() => abrir(x)}>
                <i className="punto" /><span>{x.name}<small className="soft"> {x.amount}</small></span><span className="soft cuando-caduca">{x.left !== null ? caduca(x.left) : x.bought ? `desde ${diaDe(x.bought).toLowerCase()}` : ""}</span>
              </button>
              {x.pack && x.grams !== null && (
                <span className="mas-menos">
                  <button className="con-ayuda" aria-label={`Uno menos: ${x.pack[1]}`} onClick={() => mueve(x, -1)}>−<Ayuda titulo="Gastado" texto={`1 ${x.pack[1]} menos`} donde="abajo-dcha" /></button>
                  <button className="con-ayuda" aria-label={`Uno más: ${x.pack[1]}`} onClick={() => mueve(x, 1)}>+<Ayuda titulo="Comprado" texto={`1 ${x.pack[1]} más`} donde="abajo-dcha" /></button>
                </span>
              )}
            </div>
          ))}
        </section>
        </div>
      </div>
    </>
  );
}
