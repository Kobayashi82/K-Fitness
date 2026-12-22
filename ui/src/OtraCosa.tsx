import { type FormEvent, useEffect, useRef, useState } from "react";
import { Ajustar } from "./Ajustar";
import { sobraVale } from "./Aprovechar";
import { Elegir } from "./Combo";
import { type Alimento, type Aprovecha, type Bocado, type Calculo, type Comida, cualComida, type DeCasa, frase, haceDe, hoyIso, invoke, type Monedero, type Nutri, type Premio, premioDe, type Sobra, type User, usar, type Vale } from "./api";
import { Accion, Anadir, bocadosDe, Calculando, calcularTexto, cantidad, extrasDe, NO_CALCULA, NO_ENTIENDE, plato, TablaBocados, total } from "./platos";
import { avisaMonedas, DibujoPremio, Moneda } from "./premio";

const CUANDO = [["0", "Ahora"], ["30", "Hace media hora"], ["60", "Hace una hora"], ["120", "Hace dos horas"], ["240", "Hace cuatro horas"]].map(([valor, texto]) => ({ valor, texto }));

const EN: Record<string, string> = { desayuno: "En el desayuno", comida: "En la comida", merienda: "En la merienda", cena: "En la cena" };
/** Cuándo se ha comido: a la hora de esa comida (lo primero) o hace un rato. Fuera del menú, las comidas que ya han pasado. */
const cuandos = (meal?: string) => [...(meal ? [meal] : Object.keys(EN).filter((m) => haceDe(m) > 0)).map((m) => ({ valor: m, texto: EN[m] })), ...CUANDO];

/** Lo que se apunta: para qué comida, qué, lo que lleva y, si ya se ha comido, hace cuántos minutos (`null`: aún no). `leftover`: es una ración de esas sobras. */
export type Apunte = { meal: string; name: string; n: Nutri; hace: number | null; rewards?: Cobro[]; detail?: string; leftover?: string } & DeCasa;
/** Un premio de la tienda en lo apuntado: con su vale (`voucher`) o pagado con puntos. */
export type Cobro = { item: string; voucher: number | null };

/** Lo que ya está apuntado, para corregirlo. */
export type Corregir = { name: string; kcal: number | null; protein: number | null; carbs: number | null; fat: number | null; fiber: number | null; detail?: string | null } & DeCasa;

const mayuscula = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);
/** «Huevos (2 huevos), patatas (200 g)». */
const enTexto = (l: Bocado[]) => mayuscula(l.map((b) => `${b.name} (${cantidad(b)})`).join(", "));

/** La lista de lo que lleva algo guardado, si cuadra con sus calorías: lo de antes del 2026-12-22 no guardaba lo que no está en la tabla. */
function listaDe(foods: Alimento[], x: DeCasa & { kcal: number | null }) {
  const l = bocadosDe(foods, x);
  return x.kcal !== null && Math.abs(total(l, "kcal100") - x.kcal) <= Math.max(5, x.kcal * 0.02) ? l : [];
}

/** Lo apuntado, como lo guarda el programa. */
const comida = (a: Apunte) => ({ name: a.name, kcal: a.n.kcal, protein: a.n.protein, carbs: a.n.carbs, fat: a.n.fat, fiber: a.n.fiber, detail: a.detail ?? null, items: a.items, extra: a.extra, away: a.away });

/** Guarda lo apuntado en «Otra cosa»: en lugar de esa comida del menú (comido ya o por comer) o como algo más. */
export function guardarOtra(user: User, a: Apunte, en?: Comida) {
  return en
    ? invoke("menu_other", { userId: user.id, day: en.day, meal: en.meal, custom: comida(a), minutesAgo: a.hace, rewards: a.rewards })
    : invoke("eat", { userId: user.id, meal: a.meal, ...comida(a), leftover: a.leftover ?? null, planned: false, minutesAgo: a.hace ?? 0, rewards: a.rewards });
}

/** Corrige lo apuntado (`id`) y, si era otra cosa en lugar de la receta, también la de esa comida. */
export const corregirOtra = (user: User, a: Apunte, id?: number, en?: Comida) =>
  invoke("fix_eaten", { userId: user.id, food: comida(a), id: id ?? null, day: en?.day ?? null, meal: en?.meal ?? null });

/** Corregir la otra cosa de una comida, con lo que lleva. `id`: lo apuntado de ella, si ya está comida. */
export function CorregirOtra({ user, c, id, foods, hecho, cancelar, className }: { user: User; c: Comida; id?: number; foods: Alimento[]; hecho: () => void; cancelar: () => void; className?: string }) {
  return <OtraCosa user={user} en={c} foods={foods} antes={c.custom!} className={className} guardar={(a) => corregirOtra(user, a, id, c).then(hecho)} cancelar={cancelar} />;
}

/** Las sobras que ha marcado, de hoy o de los tres días de antes: solo las que pueden ir en esa comida (`en`) o, fuera del menú, todas. */
function Sobras({ user, en, elegida, toca }: { user: User; en?: Comida; elegida?: Sobra; toca: (s: Sobra) => void }) {
  const { data } = usar<Aprovecha>("get_use_soon", { userId: user.id });
  const l = (data?.leftovers ?? []).filter((s) => !en || (en.portions === 1 && sobraVale(s, en)));
  if (!l.length) return null;
  return (
    <div className="fila sobras-hay"><span className="soft">Sobras:</span>{l.map((s) => {
      const [day, meal] = s.key.split("|");
      return <button type="button" key={s.key} className="go b" aria-pressed={en ? undefined : elegida?.key === s.key} onClick={() => toca(s)}>{s.name}<small>De {cualComida(day, meal, hoyIso())}</small></button>;
    })}</div>
  );
}

/**
 * Escribir o elegir lo que se come (con el cálculo del modelo del PC o la tabla) y lo que lleva.
 * `en`: en lugar de esa comida del menú (se elige si ya se ha comido o aún no). Sin él, algo más (se elige la comida).
 */
type Props = {
  user: User; en?: Comida; pasada?: boolean; meal?: string; foods: Alimento[]; guardar: (a: Apunte) => Promise<unknown>; cancelar: () => void; className?: string; antes?: Corregir;
  /** Ya se ha cambiado la comida desde aquí sin apuntar otra cosa: el mismo plato con algún cambio, o unas sobras. */
  hecho?: () => void;
};

/** El formulario necesita la tabla de alimentos desde el principio. */
export function OtraCosa(p: Props) {
  return p.foods.length ? <Formulario {...p} /> : null;
}

function Formulario({ user, en, pasada, meal: meal0 = "comida", foods, guardar, cancelar, hecho, className = "", antes }: Props) {
  const { data: catalogo } = usar<{ item: Premio; price: number }[]>("get_rewards");
  const { data: monedero } = usar<Monedero>("get_wallet", { userId: user.id });
  // Lo elegido para cada premio: gastar su vale, pagarlo o nada.
  const [cobro, setCobro] = useState<Record<string, "vale" | "pagar" | "no">>({});
  // Los vales que se han añadido tocando su dibujo.
  const [vales, setVales] = useState<number[]>([]);
  const libres = antes ? [] : (monedero?.held ?? []).filter((v) => !v.reserved && !vales.includes(v.id));
  // Fuera del menú, siempre como picoteo: para cambiar una comida está «Comes algo distinto» en su tarjeta.
  const meal = en?.meal ?? meal0;
  // «name»: lo que se escribe de lo comido (lo que lee la IA); «titulo»: el nombre corto que se enseña, si se pone o lo propone la IA.
  const [name, setName] = useState(antes?.detail ?? antes?.name ?? "");
  const [titulo, setTitulo] = useState(antes?.detail ? antes.name : "");
  const [kcal, setKcal] = useState(antes?.kcal != null ? String(antes.kcal) : "");
  // Con «en», por defecto aún no comido (si su hora no ha pasado); elegir «Ya lo he comido» pide cuándo.
  const [hace, setHace] = useState<string | null>(en && !antes ? (pasada ? en.meal : null) : "0");
  const [calc, setCalc] = useState<Calculo>();
  const [bocados, setBocados] = useState<Bocado[]>(() => (antes ? listaDe(foods, antes) : []));
  // El mismo plato, cambiándole algo.
  const [cambiarle, setCambiarle] = useState(false);
  // Fuera del menú, una ración de estas sobras.
  const [racion, setRacion] = useState<Sobra>();
  // Si ha tocado él el texto; si no, sigue a la lista.
  const [escrito, setEscrito] = useState(false);
  const [aviso, setAviso] = useState("");
  // Comido fuera o de otro: no gasta lo de casa.
  const [fuera, setFuera] = useState(!!antes?.away);
  // De dónde sale lo que lleva si no hay lista: unas sobras elegidas o lo que ya estaba apuntado.
  const [sobra, setSobra] = useState<Corregir | undefined>(antes);
  const [enviando, setEnviando] = useState(false);
  // Se está calculando algo que se añade.
  const [esperando, setEsperando] = useState(false);
  const vivo = useRef(true);
  useEffect(() => () => void (vivo.current = false), []);
  const pon = (b: Bocado[]) => (setBocados(b), setSobra(undefined), setKcal(b.length ? String(Math.round(total(b, "kcal100"))) : ""));
  /** La lista, cambiada a mano. De algo que ya tenía nombre, se queda el nombre, y el texto pasa a decir lo que lleva ahora. */
  const cambia = (b: Bocado[]) => {
    const suyo = antes?.name ?? racion?.name;
    if (suyo && !escrito && b.length) {
      setTitulo((t) => t.trim() || suyo);
      setName(enTexto(b).slice(0, 300));
    }
    pon(b);
  };
  const calcular = async () => {
    setCalc({ state: "working", step: "Preparando" });
    const r = await calcularTexto(name, () => vivo.current);
    if (!r) return;
    setCalc(r);
    if (r.state !== "done") return;
    // Lo que ya se había elegido de la lista se queda, salvo lo que venía de antes.
    pon(antes || racion ? r.items : [...bocados.filter((x) => x.food && !r.items.some((y) => y.food === x.food)), ...r.items]);
    if (r.title) setTitulo((t) => t.trim() || r.title!);
  };
  /** Unas sobras: a esta comida del menú o, fuera de él, al formulario, con lo que llevan. */
  const tocaSobras = (s: Sobra) => {
    if (en) return void invoke("leftover_use", { userId: user.id, key: s.key, day: en.day, meal: en.meal }).then(hecho, (e) => setAviso(frase(String(e))));
    setRacion(s);
    setName(s.name);
    setTitulo("");
    setEscrito(false);
    setCalc(undefined);
    setBocados(listaDe(foods, s));
    setKcal(s.kcal != null ? String(s.kcal) : "");
    setSobra(s);
  };
  // Lo que lleva: de lo calculado o elegido; de unas sobras, lo que se apuntó entonces; si no, solo las calorías escritas.
  const gramos = (k: "protein100" | "carbs100" | "fat100" | "fiber100", s: number | null | undefined) =>
    bocados.length ? Math.round(total(bocados, k) * 10) / 10 : sobra ? s ?? null : null;
  const n: Nutri = {
    kcal: kcal ? Math.round(+kcal.replace(",", ".")) : null,
    protein: gramos("protein100", sobra?.protein), carbs: gramos("carbs100", sobra?.carbs), fat: gramos("fat100", sobra?.fat), fiber: gramos("fiber100", sobra?.fiber),
  };
  // Lo que gasta de «En casa»: los alimentos de la tabla. Si solo se corrige el nombre, los de antes.
  const deCasa = bocados.length ? bocados.flatMap((b): [string, number][] => (b.food ? [[b.food, b.grams]] : [])) : sobra?.items ?? [];
  const deFuera = bocados.length ? extrasDe(bocados) : sobra?.extra ?? [];
  // Los premios de lo apuntado: lo que diga el cálculo o, escrito a mano, por sus palabras.
  const premios: Premio[] = [];
  if (!antes) for (const id of bocados.length ? bocados.map((b) => b.reward) : [premioDe(name, catalogo ?? [])?.id]) {
    const p = catalogo?.find((c) => c.item.id === id)?.item;
    if (p && !premios.includes(p)) premios.push(p);
  }
  const comido = hace !== null;
  const pendiente = comido && premios.some((p) => !cobro[p.id]);
  /** Tocar el dibujo de un vale: lo añade como un alimento más, con su ración, y lo paga con ese vale. */
  const usarVale = (v: Vale) => {
    const r = v.item;
    setVales([...vales, v.id]);
    setCobro({ ...cobro, [r.id]: "vale" });
    pon([...bocados, { name: r.name.toLowerCase(), food: null, grams: 100, kcal100: r.kcal, protein100: r.protein, carbs100: r.carbs, fat100: r.fat, fiber100: r.fiber, unit: { one: "ración", many: "raciones", grams: 100 }, cuantas: "1", reward: r.id }]);
  };
  const enviar = (e?: FormEvent) => {
    e?.preventDefault();
    if (enviando || esperando) return;
    if (pendiente) return setAviso("Di si gastas un vale o pagas los premios.");
    const texto = name.trim() ? mayuscula(name.trim()) : enTexto(bocados);
    if (!texto) return setAviso("Escribe qué has comido.");
    setEnviando(true);
    const usados = new Set<number>();
    // Un vale de cada premio: primero los añadidos con su dibujo, luego cualquiera libre.
    const valeDe = (p: Premio) => {
      const v = monedero?.held.find((x) => x.item.id === p.id && vales.includes(x.id) && !usados.has(x.id)) ?? monedero?.held.find((x) => x.item.id === p.id && !x.reserved && !usados.has(x.id));
      if (v) usados.add(v.id);
      return v;
    };
    // Sin comer aún, solo cuentan los vales: se guardan para esa comida.
    const rewards: Cobro[] = premios.flatMap((p) => {
      if (cobro[p.id] === "no" || (!comido && cobro[p.id] !== "vale")) return [];
      const v = cobro[p.id] === "vale" ? valeDe(p) : undefined;
      return comido || v ? [{ item: p.id, voucher: v?.id ?? null }] : [];
    });
    const corto = titulo.trim();
    guardar({ meal, items: deCasa, extra: deFuera, away: fuera, leftover: racion?.key, name: (corto || texto).slice(0, 200), detail: corto && corto !== texto ? texto.slice(0, 300) : undefined, n, hace: hace === null ? null : hace in EN ? haceDe(hace) : +hace, rewards }).then(() => rewards.length && avisaMonedas()).catch((e) => setAviso(frase(String(e)))).finally(() => vivo.current && setEnviando(false));
  };
  // Sin nada calculado, añadir de la lista solo si el cálculo no ha podido (la IA entiende cualquier cosa escrita).
  const conLista = calc?.state === "error" || (calc?.state === "done" && calc.items.length === 0);
  if (en && cambiarle) {
    return en.custom
      ? <CorregirOtra user={user} c={en} foods={foods} className={className} hecho={() => hecho?.()} cancelar={() => setCambiarle(false)} />
      : (
        <div className={`otra-cosa ${className}`}>
          <Ajustar user={user} c={en} cerrar={() => setCambiarle(false)}
            guardar={(tweak, always) => void invoke("menu_adjust", { userId: user.id, day: en.day, meal: en.meal, tweak, always }).then(hecho, (e) => setAviso(frase(String(e))))}
            normal={() => void invoke("recipe_plain", { userId: user.id, recipe: en.id }).then(hecho, (e) => setAviso(frase(String(e))))} />
          {aviso && <p className="error" role="alert">{aviso}</p>}
        </div>
      );
  }
  return (
    <form className={`otra-cosa ${className}`} onSubmit={enviar}>
      <Accion ico="cerrar" className="cerrar-form" titulo="Cerrar" onClick={cancelar} sinAyuda />
      <h2>{antes ? "Corregir lo apuntado" : en ? `En vez de ${plato(en).name.toLowerCase()}` : "Algo fuera del menú"}</h2>
      {en && hecho && !antes && (
        <button type="button" className="go b cambiarle" onClick={() => setCambiarle(true)}>El mismo plato, cambiándole algo<small>Añadir, quitar o cambiar cantidades</small></button>
      )}
      {!antes && (!en || hecho) && <Sobras user={user} en={en} elegida={racion} toca={tocaSobras} />}
      {libres.length > 0 && (
        <div className="vales-otra"><span className="soft">Tus vales:</span>
          {libres.map((v) => <button key={v.id} type="button" className="vale-chip" title={`Añadir ${v.item.name.toLowerCase()} (${v.item.portion}) con su vale`} onClick={() => usarVale(v)}><DibujoPremio p={v.item} /><span>{v.item.name}<small>{v.item.kcal} kcal</small></span></button>)}
        </div>
      )}
      <label className="que-comido">{antes ? "Qué lleva" : en && hace === null ? "Qué vas a comer" : "Qué has comido"}
        <span className="escribir-comida">
          <textarea autoFocus maxLength={300} rows={2} placeholder="2 huevos fritos y calabacín rebozado" value={name} onChange={(e) => (setName(e.target.value), setEscrito(true), setCalc(undefined))} />
          <Accion ico="calcular" titulo="Calcular lo que lleva" texto="Lo separa en alimentos con sus calorías, proteína y fibra" donde="arriba-dcha" disabled={!name.trim() || calc?.state === "working"} onClick={() => void calcular()} />
        </span>
      </label>
      <label className="nombre-comido">Nombre<input maxLength={80} value={titulo} placeholder="La IA lo propone al calcular" onChange={(e) => setTitulo(e.target.value)} /></label>
      {calc?.state === "working" && <Calculando />}
      {calc?.state === "error" && <p className="error">{NO_CALCULA}</p>}
      {calc?.state === "done" && calc.items.length === 0 && <p className="soft">{NO_ENTIENDE}</p>}
      {(bocados.length > 0 || conLista) && <Anadir l={bocados} foods={foods} pon={cambia} ocupado={setEsperando} />}
      {bocados.length > 0 && (
        <TablaBocados l={bocados} pon={cambia} alQuitar={(b, quedan) => {
          if (b.reward && !quedan.some((x) => x.reward === b.reward)) setVales(vales.filter((id) => monedero?.held.find((x) => x.id === id)?.item.id !== b.reward));
        }} />
      )}
      {!comido && premios.some((p) => cobro[p.id] === "vale") && <p className="soft">El vale se guarda para esta comida y se gasta cuando la apuntes como comida.</p>}
      {comido && premios.map((p) => {
        const vale = monedero?.held.some((x) => x.item.id === p.id && (!x.reserved || vales.includes(x.id)));
        const precio = catalogo?.find((c) => c.item.id === p.id)?.price ?? 0;
        return (
          <div key={p.id} className="premio-comido">
            <DibujoPremio p={p} />
            <span><b>{p.name}</b> es un premio de la tienda.<small className="soft">{vale ? "Tienes un vale." : `Tienes ${(monedero?.points ?? 0).toLocaleString("es")} puntos.`}</small></span>
            <div className="dos" role="radiogroup" aria-label={`${p.name}: cómo lo pagas`}>
              {vale && <Accion ico="ticket" radio pulsado={cobro[p.id] === "vale"} titulo="Usar el vale" donde="arriba" onClick={() => setCobro({ ...cobro, [p.id]: "vale" })} />}
              <button type="button" className="pagar" role="radio" aria-checked={cobro[p.id] === "pagar"} title={`Pagar ${precio} puntos`} onClick={() => setCobro({ ...cobro, [p.id]: "pagar" })}><Moneda />{precio}</button>
              <Accion ico="cerrar" radio pulsado={cobro[p.id] === "no"} titulo="No lo pago" texto="Se apunta sin gastar vale ni puntos" donde="arriba" onClick={() => setCobro({ ...cobro, [p.id]: "no" })} />
            </div>
          </div>
        );
      })}
      <label className="marca no-gastar"><input type="checkbox" checked={fuera} onChange={() => setFuera(!fuera)} />
        <span>No gastar lo de casa<small className="soft">{fuera ? "Comes fuera o en casa de otro." : racion ? "Son sobras: solo se descuenta lo que les añadas." : deCasa.length ? "Se descuenta de «En casa» lo que tengas apuntado." : "Para descontarlo de «En casa», calcula antes lo que lleva."}</small></span></label>
      <div className="campos">
        {bocados.length === 0 && <label>Calorías<input inputMode="numeric" value={kcal} onChange={(e) => setKcal(e.target.value)} placeholder="Si las sabes" /></label>}
        {en && !pasada && !antes && (
          <Accion ico="comido" className="ya-o-no" pulsado={hace !== null} titulo={hace === null ? "Aún no lo has comido" : "Ya lo has comido"} texto={hace === null ? "Tócalo si ya te lo has comido" : "Tócalo si aún no"} onClick={() => setHace(hace === null ? "0" : null)} />
        )}
        {hace !== null && !antes && <label>Cuándo<Elegir etiqueta="Cuándo" valor={hace} cambia={setHace} opciones={cuandos(en?.meal)} /></label>}
        {antes
          ? <Accion ico="listo" principal className="enviar-otra" disabled={enviando || esperando} titulo="Guardar" sinAyuda onClick={() => enviar()} />
          : <Accion ico={en ? "otra" : "mas"} principal className="enviar-otra" disabled={enviando || esperando} titulo={en ? (hace === null ? "Cambiarla" : "Cambiarla y apuntarla") : "Añadir"} texto={en ? undefined : "Lo apunta en lo que has comido"} onClick={() => enviar()} />}
      </div>
      {aviso && <p className="error" role="alert">{aviso}</p>}
    </form>
  );
}
