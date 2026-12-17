import { type FormEvent, useState } from "react";
import { type Alimento, type Calculo, frase, invoke, type Nutri, type Pieza, usar } from "./api";
import { Buscar } from "./Combo";
import Borrar from "./Borrar";
import { Accion, Calculando, NO_CALCULA, NO_ENTIENDE } from "./platos";

/** Un botón de «Picoteo y café». De la tabla (con sus gramos) o, si no está, con las calorías a mano o de la IA. */
export type Atajo = { name: string; food: string | null; grams: number; qty: string; kcal: number | null };

/** Envases con los que se compra, que no son lo que se come de una vez. */
const SOLO_COMPRA = ["bolsa", "paquete", "tarrina", "bote", "bandeja", "manojo", "cuña"];
/** Si de la tabla se come por piezas (un huevo, un yogur, una mandarina): cuál y lo que pesa. */
export const piezaDe = (f: Alimento): Pieza | null => (f.pack && f.pack[0] <= 200 && !SOLO_COMPRA.includes(f.pack[1]) ? { one: f.pack[1], many: f.pack[2], grams: f.pack[0] } : null);
const enMl = (id: string) => id.startsWith("leche");
/** Calorías de un botón. */
export const kcalAtajo = (a: Atajo, foods: Alimento[]) =>
  a.food ? Math.round(((foods.find((f) => f.id === a.food)?.kcal ?? 0) * a.grams) / 100) : Math.round(a.kcal ?? 0);
/** Todo lo que lleva un botón: lo de la tabla, o solo las calorías si van a mano. */
export const nutriAtajo = (a: Atajo, foods: Alimento[]): Nutri => {
  const f = a.food ? foods.find((x) => x.id === a.food) : undefined;
  const g = (v: number) => Math.round(v * a.grams) / 100;
  return f ? { kcal: kcalAtajo(a, foods), protein: g(f.protein), carbs: g(f.carbs), fat: g(f.fat), fiber: g(f.fiber) } : { kcal: kcalAtajo(a, foods), protein: null, carbs: null, fat: null, fiber: null };
};
const num = (t: string) => +t.replace(",", ".") || 0;

type Borrador = { tabla: boolean; busca: string; cuanto: string; name: string; qty: string; kcal: string };
const VACIO: Borrador = { tabla: true, busca: "", cuanto: "", name: "", qty: "", kcal: "" };

/** Ajustes → Comida: los botones de picoteo, para añadir, cambiar, quitar y ordenar. */
export default function Picoteo() {
  const { data: lista, pedir } = usar<Atajo[]>("get_snacks");
  const { data: foods } = usar<Alimento[]>("get_foods");
  const [editando, setEditando] = useState<number | "nuevo">();
  const [b, setB] = useState<Borrador>(VACIO);
  const [fallo, setFallo] = useState("");
  const [ia, setIa] = useState("");
  if (!lista || !foods) return null;
  const guardar = (l: Atajo[]) => invoke("set_snacks", { snacks: l }).then(() => (setFallo(""), pedir()), (e) => (setFallo(frase(String(e))), Promise.reject(e)));
  const mueve = (i: number, d: number) => {
    const l = [...lista];
    [l[i], l[i + d]] = [l[i + d], l[i]];
    void guardar(l);
  };
  const food = foods.find((f) => f.name.toLowerCase() === b.busca.trim().toLowerCase());
  const pieza = food && piezaDe(food);
  const unidad = food ? (pieza ? (num(b.cuanto) === 1 ? pieza.one : pieza.many) : enMl(food.id) ? "ml" : "g") : "";
  const abrir = (i: number | "nuevo") => {
    setFallo("");
    setIa("");
    setEditando(i);
    if (i === "nuevo") return setB(VACIO);
    const a = lista[i];
    const f = a.food ? foods.find((x) => x.id === a.food) : undefined;
    const p = f && piezaDe(f);
    setB({
      tabla: !!f, busca: f?.name ?? "", name: a.name, qty: a.qty, kcal: a.kcal === null ? "" : String(a.kcal),
      cuanto: f ? String(p ? Math.round((a.grams / p.grams) * 2) / 2 : a.grams).replace(".", ",") : "",
    });
  };
  const elegir = (nombre: string) => {
    const f = foods.find((x) => x.name.toLowerCase() === nombre.trim().toLowerCase());
    if (!f) return setB({ ...b, busca: nombre });
    const p = piezaDe(f);
    setB({ ...b, busca: f.name, cuanto: p ? "1" : enMl(f.id) ? "100" : "30", name: b.name || f.name });
  };
  const calcular = async () => {
    const texto = `${b.qty.trim()} ${b.name.trim()}`.trim();
    if (!texto) return setFallo("Escribe primero qué es y cuánto.");
    setFallo("");
    setIa("calculando");
    try {
      const id = await invoke<number>("food_guess", { text: texto });
      for (;;) {
        await new Promise((r) => setTimeout(r, 1200));
        const r = await invoke<Calculo>("food_guess_result", { id });
        if (r.state === "working") continue;
        else if (r.state === "error") return setIa(""), setFallo(NO_CALCULA);
        else {
          setIa("");
          if (!r.items.length) return setFallo(NO_ENTIENDE);
          return setB((x) => ({ ...x, kcal: String(Math.round(r.items.reduce((t, y) => t + (y.kcal100 * y.grams) / 100, 0))) }));
        }
      }
    } catch {
      setIa("");
      setFallo(NO_CALCULA);
    }
  };
  const aceptar = (e?: FormEvent) => {
    e?.preventDefault();
    let a: Atajo;
    if (b.tabla) {
      if (!food) return setFallo("Elige un alimento de la lista.");
      const c = num(b.cuanto);
      if (c <= 0) return setFallo("Pon cuánto.");
      a = { name: b.name.trim() || food.name, food: food.id, grams: Math.round(pieza ? c * pieza.grams : c), qty: `${b.cuanto.trim()} ${unidad}`, kcal: null };
    } else {
      if (!b.name.trim()) return setFallo("Pon qué es.");
      if (b.kcal.trim() === "") return setFallo("Faltan las calorías: ponlas o pídeselas a la IA.");
      a = { name: b.name.trim(), food: null, grams: 0, qty: b.qty.trim(), kcal: num(b.kcal) };
    }
    const l = editando === "nuevo" ? [...lista, a] : lista.map((x, i) => (i === editando ? a : x));
    void guardar(l).then(() => setEditando(undefined), () => {});
  };
  const listo = <Accion ico={editando === "nuevo" ? "mas" : "listo"} principal className="enviar-atajo" titulo={editando === "nuevo" ? "Añadir" : "Guardar"} sinAyuda onClick={() => aceptar()} />;
  /** Como «Algo fuera del menú»: en su sitio, con la X arriba a la derecha y el botón de guardar al final de los campos. */
  const formulario = (
    <form className="otra-cosa atajo-form" onSubmit={aceptar}>
      <Accion ico="cerrar" className="cerrar-form" titulo="Cerrar" sinAyuda onClick={() => setEditando(undefined)} />
      <h2>{editando === "nuevo" ? "Nuevo botón" : `Cambiar «${lista[editando as number]?.name ?? ""}»`}</h2>
      <span className="dos" role="radiogroup" aria-label="De dónde salen las calorías">
        <button type="button" role="radio" aria-checked={b.tabla} onClick={() => setB({ ...b, tabla: true })}>De la lista</button>
        <button type="button" role="radio" aria-checked={!b.tabla} onClick={() => setB({ ...b, tabla: false })}>Otra cosa</button>
      </span>
      {b.tabla ? (
        <div className="campos">
          <label className="ancho">Alimento<Buscar valor={b.busca} cambia={(v) => setB({ ...b, busca: v })} alElegir={elegir} opciones={[...foods].sort((x, y) => x.name.localeCompare(y.name)).map((f) => f.name)} placeholder="Busca en la lista" etiqueta="Alimento" /></label>
          {food && <label>Cuánto<span className="fila junto"><input className="mini" inputMode="decimal" value={b.cuanto} onChange={(e) => setB({ ...b, cuanto: e.target.value.replace(/[^\d.,]/g, "").slice(0, 5) })} /> {unidad}</span></label>}
          <label className="ancho">Nombre del botón<input maxLength={40} value={b.name} placeholder={food?.name ?? ""} onChange={(e) => setB({ ...b, name: e.target.value })} /></label>
          {food && <p className="soft kcal-atajo">{Math.round((food.kcal * (pieza ? num(b.cuanto) * pieza.grams : num(b.cuanto))) / 100)} kcal</p>}
          {listo}
        </div>
      ) : (
        <div className="campos">
          <label className="ancho">Qué es<input maxLength={40} value={b.name} placeholder="Galleta María" onChange={(e) => setB({ ...b, name: e.target.value })} /></label>
          <label>Cuánto<input maxLength={30} value={b.qty} placeholder="2 galletas" onChange={(e) => setB({ ...b, qty: e.target.value })} /></label>
          <label>Calorías<input className="mini" inputMode="numeric" value={b.kcal} onChange={(e) => setB({ ...b, kcal: e.target.value.replace(/\D/g, "").slice(0, 4) })} /></label>
          <Accion ico="calcular" titulo="Calcular las calorías" texto="Con lo que has puesto en qué es y cuánto" donde="arriba" disabled={!!ia} onClick={() => void calcular()} />
          {listo}
        </div>
      )}
      {ia && <Calculando />}
    </form>
  );
  return (
    <div className="ajustes picoteo-ajustes">
      <div>
        <div className="cab"><h2>Botones de picoteo y café</h2>{editando === undefined && <Accion ico="mas" titulo="Añadir un botón" sinAyuda disabled={lista.length >= 20} onClick={() => abrir("nuevo")} />}</div>
        <p className="soft">Salen en Comida → Hoy, para apuntar de un toque lo que se toma sin pensar. Los primeros, primero.</p>
        {lista.length === 0 && <p className="soft">No hay ninguno.</p>}
        {lista.map((a, i) => editando === i ? <div key={i} className="atajo-fila editando">{formulario}</div> : (
          <div key={i} className="atajo-fila">
            <p><b>{a.name}</b><small className="soft">{[a.qty, `${kcalAtajo(a, foods)} kcal`].filter(Boolean).join(" · ")}</small></p>
            <span className="iconos-de-fila">
              <Accion ico="subir" className="de-fila" titulo="Subir" donde="arriba" disabled={i === 0} onClick={() => mueve(i, -1)} />
              <Accion ico="bajar" className="de-fila" titulo="Bajar" donde="arriba" disabled={i === lista.length - 1} onClick={() => mueve(i, 1)} />
              <Accion ico="lapiz" className="de-fila" titulo="Cambiar" donde="arriba" onClick={() => abrir(i)} />
              <Borrar icono que={`el botón ${a.name}`} si={() => void guardar(lista.filter((_, j) => j !== i))} />
            </span>
          </div>
        ))}
        {editando === "nuevo" && <div className="atajo-fila editando">{formulario}</div>}
        {fallo && <p className="error" role="alert">{fallo}</p>}
      </div>
    </div>
  );
}
