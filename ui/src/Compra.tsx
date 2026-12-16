import { type FormEvent, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Buscar } from "./Combo";
import { Accion, Ayuda } from "./platos";
import { numero } from "./numeros";
import { type Alimento, caduca, diaDe, type EnCasa, frase, invoke, isoDia, type Linea, type User, usar } from "./api";

// La lista se guarda en el móvil: en la tienda puede no haber cobertura, o el PC estar apagado. Lo que se marque sin
// conexión se envía cuando vuelva.
const LISTA = "compra-lista";
const COLA = "compra-cola";
/** Lo apuntado a mano que se quita (`null`) o se vuelve a poner al tachar o destachar sin conexión. */
const COLA_X = "compra-cola-mano";
type Mano = { item?: string; name?: string; packs?: number; grams?: boolean; amount?: string } | null;
/** Lo que hay que mandar al PC para volver a apuntar a mano una línea. */
const mano = (l: Linea): Mano => (l.id.startsWith("x:") ? { name: l.name, amount: l.amount } : { item: l.id, packs: l.packs, grams: l.grams, amount: l.amount });
const COMIDAS = ["desayuno", "comida", "merienda", "cena"];
/** Lo que se está apuntando con +: qué, cuánto (envases o gramos, o escrito si no es un alimento con envase). */
type Nueva = { name: string; packs: string; enG: boolean; amount: string };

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
    setTexto(l?.amount ?? "");
    setGramos(l ? String(Math.round(l.packs * l.unit)) : "");
  };
  const [falloL, setFalloL] = useState("");
  const [texto, setTexto] = useState("");
  const [orden, setOrdenYa] = useState<"pasillo" | "comida">(() => (localStorage.getItem("compra-orden") === "comida" ? "comida" : "pasillo"));
  const ordena = (o: "pasillo" | "comida") => (setOrdenYa(o), localStorage.setItem("compra-orden", o));
  const [nueva, setNueva] = useState<Nueva>();
  const [falloN, setFalloN] = useState("");
  const { data: foods } = usar<Alimento[]>("get_foods");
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
      for (;;) {
        const cola = leer<Record<string, Mano>>(COLA_X, {});
        const key = Object.keys(cola)[0];
        if (!key) break;
        const v = cola[key];
        await (v ? invoke("add_buy", v) : invoke("drop_buy", { key }));
        const ahora = leer<Record<string, Mano>>(COLA_X, {});
        if (JSON.stringify(ahora[key]) === JSON.stringify(v)) delete ahora[key];
        localStorage.setItem(COLA_X, JSON.stringify(ahora));
      }
      const d = actual.current;
      const otra = await invoke<Linea[]>("get_to_buy", { userId: user?.id ?? 1, days: d });
      if (Object.keys(leer(COLA, {})).length === 0 && Object.keys(leer(COLA_X, {})).length === 0 && d === actual.current) guardar(otra);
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
  const encolaX = (id: string, v: Mano) => localStorage.setItem(COLA_X, JSON.stringify({ ...leer(COLA_X, {}), [id]: v }));
  /** Lo que no es un alimento no se apunta en «En casa»: al comprarlo, solo sale de la lista. */
  const libre = (l: Linea) => l.id.startsWith("x:");
  const marcar = (l: Linea) => {
    if (tachados.some((x) => x.id === l.id)) {
      // Destachar: vuelve lo que había y vuelve a la lista (y lo apuntado a mano, apuntado otra vez).
      if (!libre(l)) encola(l.id, l.have);
      if (l.manual) encolaX(l.id, mano(l));
      setTachado(tachados.filter((x) => x.id !== l.id));
      guardar([...lista.filter((x) => x.id !== l.id), l]);
    } else {
      if (libre(l)) encolaX(l.id, null);
      else encola(l.id, l.after);
      setTachado([...tachados, l]);
      guardar(lista.filter((x) => x.id !== l.id));
    }
    sincroniza();
  };
  /** Ya lo tengo en casa: se apunta en «En casa» y sale de la lista. */
  const yaLoTengo = (l: Linea) => {
    if (libre(l)) encolaX(l.id, null);
    else encola(l.id, l.after);
    setEditando(undefined);
    guardar(lista.filter((x) => x.id !== l.id));
    sincroniza();
  };
  /** Otra cantidad, quitarlo de la lista (sin decir que lo tengo) o volver a lo que pide el menú. Necesita al PC. */
  const cambia = (l: Linea, x: { packs?: number | null; clear?: boolean; grams?: boolean; amount?: string }) =>
    (l.manual
      // Lo apuntado a mano: otra cantidad, o quitarlo del todo (no hay «lo que pide el menú» al que volver).
      ? x.packs === null ? invoke("drop_buy", { key: l.id }) : invoke("add_buy", { ...mano(l), packs: x.packs ?? l.packs, grams: !!x.grams, amount: x.amount ?? l.amount })
      : invoke("set_buy", { item: l.id, packs: x.packs ?? null, grams: !!x.grams, clear: !!x.clear }))
      .then(() => (setFalloL(""), sincroniza()), (e) => setFalloL(frase(String(e))));
  /** El alimento que se está apuntando con +, si lo escrito es uno de la lista. */
  const elegido = nueva && foods?.find((f) => f.name.toLowerCase() === nueva.name.trim().toLowerCase());
  const apuntar = (e: FormEvent) => {
    e.preventDefault();
    if (!nueva) return;
    const f = elegido;
    let v: Mano;
    if (f?.pack) {
      const n = numero(nueva.packs);
      if (!n) return setFalloN(nueva.enG ? "Pon cuántos gramos." : `Pon cuántos (${f.pack[2]}).`);
      v = { item: f.id, packs: nueva.enG ? n / f.pack[0] : n, grams: nueva.enG };
    } else v = f ? { item: f.id, amount: nueva.amount } : { name: nueva.name, amount: nueva.amount };
    invoke("add_buy", v).then(() => (setNueva(undefined), setFalloN(""), sincroniza()), (x) => setFalloN(frase(String(x))));
  };
  const falta = lista.filter((l) => !l.skip && !tachados.some((x) => x.id === l.id));
  const quitados = lista.filter((l) => l.skip);
  const todas = [...falta, ...tachados];
  /** Por comida: cada cosa va con la primera comida que la pide (en su ayuda se ven todas); lo apuntado a mano, aparte. */
  const deComida = (l: Linea) => (l.uses && l.uses.length ? `${l.uses[0][0]}|${l.uses[0][1]}` : l.manual ? "~mano" : "~otras");
  const clave = orden === "comida" ? deComida : (l: Linea) => l.aisle;
  const grupos = [...new Set(todas.map(clave))];
  if (orden === "comida") grupos.sort((a, b) => {
    const [da, ma] = a.split("|"), [db, mb] = b.split("|");
    return da.localeCompare(db) || COMIDAS.indexOf(ma) - COMIDAS.indexOf(mb);
  });
  const titulo = (g: string) => {
    if (orden === "pasillo") return <h2>{g}</h2>;
    if (g === "~mano") return <h2>Apuntado a mano</h2>;
    if (g === "~otras") return <h2>Otras cosas</h2>;
    const [d, m] = g.split("|");
    const recetas = [...new Set(todas.flatMap((l) => (l.uses ?? []).filter(([d2, m2]) => d2 === d && m2 === m).map(([, , n]) => n)))];
    return <h2>{cual(d, m)} <small className="soft">{recetas.join(", ")}</small></h2>;
  };
  /** En piezas, aunque se pusiera en gramos: «150 g» de patatas son 1 patata (lo que se ve y desde donde cuentan − y +). */
  const piezas = (l: Linea) => (l.grams ? Math.max(1, Math.round(l.packs)) : l.packs);
  const enPiezas = (l: Linea) => {
    if (!l.grams) return l.amount;
    const n = piezas(l);
    const e = foods?.find((f) => f.id === l.id)?.pack;
    return e ? `${n} ${n === 1 ? e[1] : e[2]}` : String(n);
  };
  const linea = (l: Linea) => {
    const si = tachados.some((x) => x.id === l.id);
    return (
      <div key={l.id} className={`fila-compra ${editando === l.id ? "editando" : ""}`}>
        <button className={`producto ${si ? "si" : ""}`} role="checkbox" aria-checked={si} onClick={() => marcar(l)}>
          <i className="casilla" /><span>{l.name}{l.manual && <svg className="a-mano" viewBox="0 0 24 24" aria-label="Apuntado a mano"><path d="M4 20h4L19 9l-4-4L4 16v4zM13.5 6.5l4 4" /></svg>}</span>{si && <span className="soft">{l.amount}</span>}
        </button>
        {editando === l.id ? (
          <span className="editar-compra">
            {l.unit > 0 && (enGramos ? (
              // Los gramos se guardan solos: con Intro o al salir de la casilla (si no valen, vuelve lo que había).
              <form className="paso-compra" onSubmit={(e) => {
                e.preventDefault();
                const g = numero(gramos);
                if (!g) return setFalloL("Pon cuántos gramos.");
                if (!(l.grams && Math.round(l.packs * l.unit) === Math.round(g))) void cambia(l, { packs: g / l.unit, grams: true });
              }}>
                <input inputMode="decimal" aria-label="Gramos" value={gramos} onChange={(e) => setGramos(e.target.value)} onBlur={() => {
                  const g = numero(gramos);
                  if (!g) return setGramos(String(Math.round(l.packs * l.unit)));
                  if (!(l.grams && Math.round(l.packs * l.unit) === Math.round(g))) void cambia(l, { packs: g / l.unit, grams: true });
                }} /><small>g</small>
              </form>
            ) : (
              <span className="paso-compra">
                <button aria-label="Uno menos" disabled={piezas(l) <= 1} onClick={() => void cambia(l, { packs: piezas(l) - 1 })}><svg viewBox="0 0 24 24" aria-hidden><path d="M6 12h12" /></svg></button>
                <b>{enPiezas(l)}</b>
                <button aria-label="Uno más" onClick={() => void cambia(l, { packs: piezas(l) + 1 })}><svg viewBox="0 0 24 24" aria-hidden><path d="M6 12h12M12 6v12" /></svg></button>
              </span>
            ))}
            {l.manual && l.unit === 0 && (
              <form className="paso-compra" onSubmit={(e) => (e.preventDefault(), void cambia(l, { amount: texto }))}>
                <input maxLength={40} aria-label="Cantidad" placeholder="Cantidad" value={texto} onChange={(e) => setTexto(e.target.value)} />
                <button aria-label="Poner esa cantidad"><svg viewBox="0 0 24 24" aria-hidden><path d="M5 12.5l4.5 4.5L19 7.5" /></svg></button>
              </form>
            )}
            {l.unit > 0 && <button className="unidad-compra" onClick={() => (setEnGramos(!enGramos), setGramos(String(Math.round(l.packs * l.unit))))}>{enGramos ? "piezas" : "gramos"}</button>}
            <span className="acciones-casa">
              <Accion ico="casa" titulo="Ya lo tengo" texto={libre(l) ? "Sale de la lista" : "Pasa a En casa"} donde="arriba-dcha" onClick={() => yaLoTengo(l)} />
              <Accion ico="papelera" titulo="Quitar de la lista" texto={l.manual ? undefined : "Esta vez no"} donde="arriba-dcha" onClick={() => void cambia(l, { packs: null }).then(() => setEditando(undefined))} />
              {l.fixed && <Accion ico="volver" titulo="Lo que pide el menú" donde="arriba-dcha" onClick={() => void cambia(l, { clear: true })} />}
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
        {falta.length ? "Lo que falta en casa para esas comidas, lo de las que tengas en la cesta y lo que apuntes con +. Tacha lo que eches al carro." : tachados.length ? "Ya lo tienes todo." : "No hace falta comprar nada: según «En casa», lo tienes todo."}
        {sin && " Sin conexión con el PC: lo que taches se guardará aquí y se enviará después."}
      </p>
      <div className="barra-casa cesta">
        <div className="filtros orden-casa" role="radiogroup" aria-label="Orden">
          <button role="radio" aria-checked={orden === "pasillo"} aria-pressed={orden === "pasillo"} onClick={() => ordena("pasillo")}>Por pasillos</button>
          <button role="radio" aria-checked={orden === "comida"} aria-pressed={orden === "comida"} onClick={() => ordena("comida")}>Por comida</button>
        </div>
        <button className="accion anadir" aria-label="Apuntar algo" onClick={() => (setFalloN(""), setNueva({ name: "", packs: "1", enG: false, amount: "" }))}><svg viewBox="0 0 24 24" aria-hidden><path d="M6 12h12M12 6v12" /></svg></button>
      </div>
      <div className="compra propia" ref={alto}>
        <div>
          {nueva && (
            <section>
              <form className="fila-compra editando nueva" onSubmit={apuntar}>
                <Buscar required autoFocus maxLength={80} etiqueta="Qué" placeholder="Qué hay que comprar" valor={nueva.name} cambia={(v) => setNueva({ ...nueva, name: v })} opciones={(foods ?? []).map((f) => f.name)} />
                <span className="editar-compra">
                  {elegido?.pack
                    ? <span className="con-unidad"><input inputMode="decimal" aria-label={nueva.enG ? "Gramos" : `Cuántos (${elegido.pack[2]})`} value={nueva.packs} onChange={(e) => setNueva({ ...nueva, packs: e.target.value })} />
                      <button type="button" className="unidad" aria-label={nueva.enG ? `Ponerlo en ${elegido.pack[2]}` : "Ponerlo en gramos"} onClick={() => {
                        const n = numero(nueva.packs) ?? 0;
                        const v = nueva.enG ? Math.round((n / elegido.pack![0]) * 10) / 10 : Math.round(n * elegido.pack![0]);
                        setNueva({ ...nueva, enG: !nueva.enG, packs: String(v).replace(".", ",") });
                      }}>{nueva.enG ? "g" : elegido.pack[2]}</button></span>
                    : <input maxLength={40} aria-label="Cantidad" placeholder="Cantidad" value={nueva.amount} onChange={(e) => setNueva({ ...nueva, amount: e.target.value })} />}
                  <span className="acciones-casa">
                    <button className="accion con-ayuda principal" aria-label="Añadir"><svg viewBox="0 0 24 24" aria-hidden><path d="M5 12.5l4.5 4.5L19 7.5" /></svg><Ayuda titulo="Añadir" donde="arriba-dcha" /></button>
                    <Accion ico="cerrar" titulo="Cerrar" donde="arriba-dcha" onClick={() => setNueva(undefined)} />
                  </span>
                </span>
                {falloN && <p className="error fallo-compra" role="alert">{falloN}</p>}
              </form>
            </section>
          )}
          {grupos.map((g) => <section key={g}>{titulo(g)}{todas.filter((l) => clave(l) === g).map(linea)}</section>)}
          {quitados.length > 0 && (
            <section className="quitados"><h2>Quitado de la lista</h2>
              {quitados.map((l) => (
                <div key={l.id} className="fila-compra quitado"><span className="producto"><i /><span>{l.name}</span><small className="soft">esta semana no</small></span>
                  <span className="acciones-casa"><Accion ico="volver" titulo="Volver a ponerlo" donde="arriba-dcha" onClick={() => void cambia(l, { clear: true })} /></span></div>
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
    ? { key: x.key, name: x.name, amount: x.amount, bought: x.bought ?? "", expires: x.expires ?? "", enG: x.in_grams,
      // Como se puso: en gramos, o en envases o piezas.
      packs: x.grams && x.pack ? String(x.in_grams ? Math.round(x.grams) : Math.round((x.grams / x.pack[0]) * 10) / 10).replace(".", ",") : "" }
    : { key: "", name: "", amount: "", packs: "1", bought: hoy, expires: "" }));
  const guardar = (e?: FormEvent) => {
    e?.preventDefault();
    if (!ed) return;
    // Algo nuevo sin escribir qué es: la fila se queda abierta, sin quejarse.
    if (!e && !ed.key && !ed.name.trim()) return;
    if (ed.packs && !numero(ed.packs) && (ed.key.startsWith("i:") || delLibro(ed.name))) return setFallo("Pon cuánto hay (un número mayor que 0), o «Ya no queda».");
    const f = ed.key.startsWith("i:") ? foods.find((x) => `i:${x.id}` === ed.key) : ed.key ? undefined : delLibro(ed.name);
    const fechas = { bought: ed.bought || null, expires: ed.expires || null };
    const p = f?.pack
      ? invoke("set_stock", { key: `i:${f.id}`, grams: Math.round((numero(ed.packs) ?? 0) * (ed.enG ? 1 : f.pack[0])), inGrams: !!ed.enG, ...fechas })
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
      // Se guarda sola al salir de la fila (o con Intro); la × cierra sin guardar.
      <form className="fila-casa editando" onSubmit={guardar} onBlur={(e) => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) guardar(); }}>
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
          <button hidden aria-hidden tabIndex={-1} />
          {ed.key && <Accion ico="papelera" titulo="Ya no queda" texto="Sale de la lista" donde="arriba-dcha" onClick={() => void quitar(ed.key)} />}
          <Accion ico="cerrar" titulo="Cerrar" donde="arriba-dcha" onClick={() => setEd(undefined)} />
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
