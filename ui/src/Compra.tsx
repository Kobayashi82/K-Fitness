import { type FormEvent, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Buscar } from "./Combo";
import { Accion, Ayuda } from "./platos";
import { numero } from "./numeros";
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

/** La cesta. Sin conexión con el PC no se sabe el perfil: la lista guardada sirve igual. */
export default function Compra({ user, menu }: { user?: User; menu: () => void }) {
  return <Comprar user={user} menu={menu} />;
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
  const [editando, setEditandoYa] = useState<string>();
  const [enGramos, setEnGramos] = useState(false);
  const [gramos, setGramos] = useState("");
  const setEditando = (id?: string) => {
    setEditandoYa(id);
    const l = lista?.find((x) => x.id === id);
    setEnGramos(!!l?.grams);
    setGramos(l ? String(Math.round(l.packs * l.unit)) : "");
  };
  const [falloL, setFalloL] = useState("");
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
  /** Ya lo tengo en casa: se apunta en «En casa» y sale de la lista. */
  const yaLoTengo = (l: Linea) => {
    encola(l.id, l.after);
    setEditando(undefined);
    guardar(lista.filter((x) => x.id !== l.id));
    sincroniza();
  };
  /** Otra cantidad, quitarlo de la lista (sin decir que lo tengo) o volver a lo que pide el menú. Necesita al PC. */
  const cambia = (l: Linea, x: { packs?: number | null; clear?: boolean; grams?: boolean }) =>
    invoke("set_buy", { item: l.id, packs: x.packs ?? null, grams: !!x.grams, clear: !!x.clear }).then(() => (setFalloL(""), sincroniza()), (e) => setFalloL(frase(String(e))));
  const falta = lista.filter((l) => !l.skip && !tachados.some((x) => x.id === l.id));
  const quitados = lista.filter((l) => l.skip);
  const todas = [...falta, ...tachados];
  const orden = [...new Set(todas.map((l) => l.aisle))];
  const linea = (l: Linea) => {
    const si = tachados.some((x) => x.id === l.id);
    return (
      <div key={l.id} className={`fila-compra ${editando === l.id ? "editando" : ""}`}>
        <button className={`producto ${si ? "si" : ""}`} role="checkbox" aria-checked={si} onClick={() => marcar(l)}>
          <i className="casilla" /><span>{l.name}</span>{si && <span className="soft">{l.amount}</span>}
        </button>
        {editando === l.id ? (
          <span className="editar-compra">
            {l.unit > 0 && (enGramos ? (
              <form className="paso-compra" onSubmit={(e) => {
                e.preventDefault();
                const g = numero(gramos);
                if (!g) return setFalloL("Pon cuántos gramos.");
                void cambia(l, { packs: g / l.unit, grams: true });
              }}>
                <input inputMode="decimal" aria-label="Gramos" value={gramos} onChange={(e) => setGramos(e.target.value)} /><small>g</small>
                <button aria-label="Poner esos gramos"><svg viewBox="0 0 24 24" aria-hidden><path d="M5 12.5l4.5 4.5L19 7.5" /></svg></button>
              </form>
            ) : (
              <span className="paso-compra">
                <button aria-label="Uno menos" disabled={l.packs <= 1} onClick={() => void cambia(l, { packs: Math.max(1, Math.ceil(l.packs) - 1) })}><svg viewBox="0 0 24 24" aria-hidden><path d="M6 12h12" /></svg></button>
                <b>{l.amount}</b>
                <button aria-label="Uno más" onClick={() => void cambia(l, { packs: Math.floor(l.packs) + 1 })}><svg viewBox="0 0 24 24" aria-hidden><path d="M6 12h12M12 6v12" /></svg></button>
              </span>
            ))}
            {l.unit > 0 && <button className="unidad-compra" onClick={() => (setEnGramos(!enGramos), setGramos(String(Math.round(l.packs * l.unit))))}>{enGramos ? "piezas" : "gramos"}</button>}
            <span className="acciones-casa">
              <Accion ico="casa" titulo="Ya lo tengo" texto="Se apunta en «En casa» y sale de la lista" donde="arriba-dcha" onClick={() => yaLoTengo(l)} />
              <Accion ico="papelera" titulo="Quitar de la lista" texto="Esta vez no se compra (sin decir que lo tienes)" donde="arriba-dcha" onClick={() => void cambia(l, { packs: null }).then(() => setEditando(undefined))} />
              {l.fixed && <Accion ico="volver" titulo="Lo que pide el menú" texto="Deshace el cambio de cantidad" donde="arriba-dcha" onClick={() => void cambia(l, { clear: true })} />}
              <Accion ico="cerrar" titulo="Cerrar" donde="arriba-dcha" onClick={() => setEditando(undefined)} />
            </span>
          </span>
        ) : <>
          {!si && <button className={`cantidad-compra ${l.fixed ? "cambiada" : ""}`} onClick={() => setEditando(l.id)}>{l.amount || "Editar"}</button>}
          {l.uses && l.uses.length > 0 && (
            <span className="para-que" tabIndex={0} aria-label={`Para: ${l.uses.map(([d, m, n]) => `${cual(d, m)}, ${n}`).join("; ")}`}>
              <svg viewBox="0 0 24 24" aria-hidden><path d="M3 11.5h18a9 9 0 0 1-5.5 8.3h-7A9 9 0 0 1 3 11.5zM8 8c0-1.5 1.2-1.5 1.2-3M12 8c0-1.5 1.2-1.5 1.2-3M16 8c0-1.5 1.2-1.5 1.2-3" /></svg>
              <span className="globo" aria-hidden><b>Para</b>{l.uses.map(([d, m, n]) => <span key={d + m}>{cual(d, m)}: {n}</span>)}</span>
            </span>
          )}
        </>}
        {editando === l.id && falloL && <p className="error fallo-compra" role="alert">{falloL}</p>}
      </div>
    );
  };
  return (
    <>
      <h1>Cesta</h1>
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
          {quitados.length > 0 && (
            <section className="quitados"><h2>Quitado de la lista</h2>
              {quitados.map((l) => (
                <div key={l.id} className="fila-compra quitado"><span className="producto"><i /><span>{l.name}</span><small className="soft">esta semana no</small></span>
                  <span className="acciones-casa"><Accion ico="volver" titulo="Volver a ponerlo" texto="Vuelve a la lista" donde="arriba-dcha" onClick={() => void cambia(l, { clear: true })} /></span></div>
              ))}
            </section>
          )}
          {tachados.length > 0 && <button className="enlace" onClick={() => setTachado([])}>Quitar lo tachado de la lista</button>}
          {falta.length === 0 && <div className="fila"><button className="go b" onClick={menu}>Ver el menú</button></div>}
        </div>
      </div>
    </>
  );
}

/** `enG`: la cantidad se escribe en gramos en vez de en envases o piezas. */
type Editar = { key: string; name: string; amount: string; packs: string; bought: string; expires: string; enG?: boolean };

/** «16 dic». */
const fechaCorta = (d: string | null) => (d ? new Date(`${d}T12:00`).toLocaleDateString("es", { day: "numeric", month: "short" }).replace(".", "") : "");

/** Lo que hay en casa, por pasillos o por caducidad. Se apunta solo al tachar algo en la cesta; lo demás, a mano. Se edita en su fila. */
export function EnCasaVista() {
  const { data: l, error, pedir } = usar<EnCasa[]>("get_stock");
  const { data: foods } = usar<Alimento[]>("get_foods");
  const [ed, setEd] = useState<Editar>();
  const [orden, setOrden] = useState<"pasillo" | "caduca">(() => (localStorage.getItem("casa-orden") === "caduca" ? "caduca" : "pasillo"));
  const ordena = (o: "pasillo" | "caduca") => (setOrden(o), localStorage.setItem("casa-orden", o));
  const [fallo, setFallo] = useState("");
  const alto = useAlto();
  if (error && !l) return <p className="error">{frase(error)}</p>;
  if (!l || !foods) return null;
  const hoy = isoDia(new Date());
  // Por pasillos (como la cesta), en orden alfabético; o todo junto, primero lo que caduca antes.
  const pasillo = (x: EnCasa) => (x.key.startsWith("i:") ? foods.find((f) => `i:${f.id}` === x.key)?.aisle : undefined) ?? "Otras cosas";
  const grupos: [string, EnCasa[]][] = orden === "caduca"
    ? [["", [...l].sort((a, b) => (a.left ?? 9999) - (b.left ?? 9999) || a.name.localeCompare(b.name))]]
    : [...new Set(l.map(pasillo))].sort((a, b) => (a === "Otras cosas" ? 1 : b === "Otras cosas" ? -1 : a.localeCompare(b)))
      .map((g) => [g, l.filter((x) => pasillo(x) === g).sort((a, b) => a.name.localeCompare(b.name))] as [string, EnCasa[]]);
  const delLibro = (n: string) => foods.find((f) => f.pack && f.name.toLowerCase() === n.trim().toLowerCase());
  const abrir = (x?: EnCasa) => (setFallo(""), setEd(x
    ? { key: x.key, name: x.name, amount: x.amount, packs: x.grams && x.pack ? String(Math.round((x.grams / x.pack[0]) * 10) / 10).replace(".", ",") : "", bought: x.bought ?? "", expires: x.expires ?? "" }
    : { key: "", name: "", amount: "", packs: "1", bought: hoy, expires: "" }));
  const guardar = (e: FormEvent) => {
    e.preventDefault();
    if (!ed) return;
    if (ed.packs && !numero(ed.packs) && (ed.key.startsWith("i:") || delLibro(ed.name))) return setFallo("Pon cuánto hay (un número mayor que 0), o «Ya no queda».");
    const f = ed.key.startsWith("i:") ? foods.find((x) => `i:${x.id}` === ed.key) : ed.key ? undefined : delLibro(ed.name);
    const fechas = { bought: ed.bought || null, expires: ed.expires || null };
    const p = f?.pack
      ? invoke("set_stock", { key: `i:${f.id}`, grams: Math.round((numero(ed.packs) ?? 0) * (ed.enG ? 1 : f.pack[0])), ...fechas })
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
  /** La fila abierta para editar (o para añadir algo nuevo, arriba): cada dato en su columna. */
  const editor = (
    ed && (
      <form className="fila-casa editando" onSubmit={guardar}>
        <i className="punto" />
        {ed.key ? <span className="que">{ed.name}</span> : <Buscar required autoFocus maxLength={80} etiqueta="Qué" placeholder="Qué" valor={ed.name} cambia={(v) => setEd({ ...ed, name: v })} opciones={foods.filter((x) => x.pack).map((x) => x.name)} />}
        {f?.pack
          ? <span className="con-unidad"><input inputMode="decimal" required aria-label={ed.enG ? "Gramos" : `Cuántos (${f.pack[2]})`} value={ed.packs} onChange={(e) => setEd({ ...ed, packs: e.target.value })} />
            <button type="button" className="unidad" aria-label={ed.enG ? `Ponerlo en ${f.pack[2]}` : "Ponerlo en gramos"} onClick={() => {
              const n = +ed.packs.replace(",", ".") || 0;
              const v = ed.enG ? Math.round((n / f.pack![0]) * 10) / 10 : Math.round(n * f.pack![0]);
              setEd({ ...ed, enG: !ed.enG, packs: String(v).replace(".", ",") });
            }}>{ed.enG ? "g" : f.pack[2]}</button></span>
          : <input maxLength={40} aria-label="Cantidad" placeholder="1 paquete" value={ed.amount} onChange={(e) => setEd({ ...ed, amount: e.target.value })} />}
        <input type="date" aria-label="Comprado" value={ed.bought} onChange={(e) => setEd({ ...ed, bought: e.target.value })} />
        <input type="date" aria-label="Caduca" value={ed.expires} onChange={(e) => setEd({ ...ed, expires: e.target.value })} />
        <span className="acciones-casa">
          <button className="accion con-ayuda principal" aria-label="Guardar"><svg viewBox="0 0 24 24" aria-hidden><path d="M5 12.5l4.5 4.5L19 7.5" /></svg><Ayuda titulo="Guardar" donde="arriba-dcha" /></button>
          {ed.key && <Accion ico="papelera" titulo="Ya no queda" texto="Sale de la lista" donde="arriba-dcha" onClick={() => void quitar(ed.key)} />}
          <Accion ico="cerrar" titulo="Cancelar" donde="arriba-dcha" onClick={() => setEd(undefined)} />
        </span>
        {fallo && <p className="error" role="alert">{fallo}</p>}
      </form>
    )
  );
  return (
    <>
      <h1>En casa</h1>
      <p className="soft baja">Lo que tienes en casa. Lo que tachas en la cesta se apunta solo; lo demás, con + o en su fila. Saber lo que hay sirve para que la cesta pida solo lo que falta.</p>
      {fallo && !ed && <p className="error" role="alert">{fallo}</p>}
      <div className="barra-casa">
        <div className="filtros orden-casa" role="radiogroup" aria-label="Orden">
          <button role="radio" aria-checked={orden === "pasillo"} aria-pressed={orden === "pasillo"} onClick={() => ordena("pasillo")}>Por pasillos</button>
          <button role="radio" aria-checked={orden === "caduca"} aria-pressed={orden === "caduca"} onClick={() => ordena("caduca")}>Por caducidad</button>
        </div>
        <button className="accion anadir" aria-label="Añadir algo" onClick={() => abrir()}><svg viewBox="0 0 24 24" aria-hidden><path d="M6 12h12M12 6v12" /></svg></button>
      </div>
      <div className="compra propia casa" ref={alto}>
        <div>
          {ed && !ed.key && <section className="en-casa">{editor}</section>}
          {l.length === 0 && <section className="en-casa"><p className="soft">No hay nada apuntado.</p></section>}
          {grupos.map(([g, xs]) => (
            <section key={g} className="en-casa">
              {g && <h2>{g}</h2>}
              <div className="cab-casa" aria-hidden><span /><span /><span>Cantidad</span><span>Comprado</span><span>Caduca</span><span /></div>
              {xs.map((x) => ed?.key === x.key ? <div key={x.key} className="contiene-editor">{editor}</div> : (
                <div key={x.key} className={`fila-casa ${x.left !== null && x.left <= 1 ? "urge" : x.left !== null && x.left <= 3 ? "pronto" : ""}`}>
                  <button className="producto" onClick={() => abrir(x)} aria-label={`Editar ${x.name}`}>
                    <i className="punto" /><span>{x.name}</span><span className="cuanto-casa">{x.amount}</span>
                    <span className="fecha-casa">{fechaCorta(x.bought)}</span>
                    <span className="fecha-casa">{fechaCorta(x.expires)}</span>
                    <span className="cuando-caduca">{x.left !== null ? caduca(x.left) : ""}</span>
                  </button>
                  {x.pack && x.grams !== null ? (
                    <span className="mas-menos">
                      <button aria-label={`1 ${x.pack[1]} menos`} onClick={() => mueve(x, -1)}><svg viewBox="0 0 24 24" aria-hidden><path d="M6 12h12" /></svg></button>
                      <button aria-label={`1 ${x.pack[1]} más`} onClick={() => mueve(x, 1)}><svg viewBox="0 0 24 24" aria-hidden><path d="M6 12h12M12 6v12" /></svg></button>
                    </span>
                  ) : <span className="mas-menos" />}
                </div>
              ))}
            </section>
          ))}
        </div>
      </div>
    </>
  );
}
