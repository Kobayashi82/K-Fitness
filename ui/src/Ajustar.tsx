import { useEffect, useRef, useState } from "react";
import { type Alimento, type Bocado, type Comida, type Extra, type User, usar } from "./api";
import { Buscar } from "./Combo";
import { Accion, bocadoDe, Calculando, calcularTexto, NO_ENTIENDE, TablaBocados } from "./platos";

/** Lo que cambia de la receta, para una ración: gramos de cada ingrediente (0, quitado) y lo que no está en la tabla. */
export type Ajuste = { con: Record<string, number>; extra: Extra[] };

type Props = { user: User; c: Comida; guardar: (a: Ajuste, siempre: boolean) => void; normal: () => void; cerrar: () => void };

/** «Ajustar»: añadir, quitar o cambiar cantidades de la receta de una comida. */
export function Ajustar(p: Props) {
  const { data: foods } = usar<Alimento[]>("get_foods");
  return foods ? <Formulario {...p} foods={foods} /> : null;
}

function Formulario({ c, guardar, normal, cerrar, foods }: Props & { foods: Alimento[] }) {
  const de = (id: string, grams: number) => {
    const f = foods.find((x) => x.id === id);
    return f ? [bocadoDe(f, grams)] : [];
  };
  // Las especias y demás pizcas no se tocan: ni salen.
  const salen = c.parts.filter((p) => p.grams !== p.base || p.grams >= 3);
  const base = new Map(salen.map((p) => [p.id, p.base]));
  const [l, setL] = useState<Bocado[]>(() => [...salen.filter((p) => p.grams > 0).flatMap((p) => de(p.id, p.grams)), ...c.extra.map((e) => ({ ...e, food: null }))]);
  const [busca, setBusca] = useState("");
  const [siempre, setSiempre] = useState(false);
  const [calculando, setCalculando] = useState(false);
  const [aviso, setAviso] = useState("");
  const vivo = useRef(true);
  useEffect(() => {
    vivo.current = true;
    return () => void (vivo.current = false);
  }, []);

  /** Añade alimentos; de los que ya están, se suma la cantidad. */
  const suma = (nuevos: Bocado[]) => setL((antes) => nuevos.reduce((t, n) => {
    const i = n.food ? t.findIndex((x) => x.food === n.food) : -1;
    const f = foods.find((x) => x.id === n.food);
    return i < 0 || !f ? [...t, n] : t.map((x, j) => (j === i ? bocadoDe(f, x.grams + n.grams) : x));
  }, antes));
  const anade = async (texto: string) => {
    const t = texto.trim();
    if (!t || calculando) return;
    setAviso("");
    const f = foods.find((x) => x.name.toLowerCase() === t.toLowerCase());
    if (f) return setBusca(""), suma([bocadoDe(f)]);
    // No está en la lista («huevo duro», «un puñado de maíz»): lo entiende la IA.
    setCalculando(true);
    const r = await calcularTexto(t, () => vivo.current);
    if (!r) return;
    setCalculando(false);
    if (r.state === "done" && r.items.length) return setBusca(""), suma(r.items);
    setAviso(r.state === "error" ? "No se ha podido calcular ahora. Elige algo de la lista o prueba otra vez en un momento." : NO_ENTIENDE);
  };
  const quitados = salen.filter((p) => p.base > 0 && !l.some((b) => b.food === p.id));
  const cambiado = (b: Bocado) => !b.food || (base.get(b.food) ?? 0) !== b.grams;
  const original = quitados.length === 0 && !l.some(cambiado);
  const enviar = () => {
    const con: Record<string, number> = Object.fromEntries(quitados.map((p) => [p.id, 0]));
    for (const b of l) if (b.food && cambiado(b)) con[b.food] = b.grams;
    const extra = l.filter((b) => !b.food).map(({ name, grams, kcal100, protein100, carbs100, fat100, fiber100 }) => ({ name, grams, kcal100, protein100, carbs100, fat100, fiber100 }));
    guardar({ con, extra }, siempre);
  };
  return (
    <div className="ajustar">
      <h2>Ajustar la receta</h2>
      {c.portions > 1 && <p className="soft">Cantidades para una ración.</p>}
      <div className="anadir">
        <Buscar valor={busca} cambia={setBusca} alElegir={(v) => void anade(v)} placeholder="Añadir algo" etiqueta="Qué le añades" maxLength={200} opciones={foods.map((f) => f.name).sort((a, b) => a.localeCompare(b))} />
        <Accion ico="mas" titulo="Añadir" texto="De la lista o, si no está, lo calcula la IA" donde="arriba-dcha" disabled={!busca.trim() || calculando} onClick={() => void anade(busca)} />
      </div>
      {calculando && <Calculando />}
      {aviso && <p className="error" role="alert">{aviso}</p>}
      <TablaBocados l={l} pon={setL} marca={cambiado} />
      {quitados.length > 0 && (
        <div className="quitados"><span className="soft">Quitado, toca para volver a ponerlo:</span>
          {quitados.map((p) => <button key={p.id} type="button" className="go b" onClick={() => suma(de(p.id, p.base))}>{p.name}</button>)}
        </div>
      )}
      {c.always && <p className="soft">Esta receta te sale siempre con tus cambios. <button type="button" className="enlace" onClick={normal}>Que vuelva a salir como en el recetario</button></p>}
      <label className="marca"><input type="checkbox" checked={siempre} onChange={() => setSiempre(!siempre)} /><span>Hacerla siempre así<small className="soft">{siempre ? "Saldrá así cada vez que toque." : "Sin marcar, solo cambia esta comida."}</small></span></label>
      <div className="fila">
        <button type="button" className="go" disabled={calculando || l.length === 0} onClick={enviar}>Guardar</button>
        <button type="button" className="enlace" onClick={cerrar}>Cancelar</button>
        {!original && <button type="button" className="enlace" onClick={() => setL(salen.flatMap((p) => (p.base > 0 ? de(p.id, p.base) : [])))}>Dejarla como en la receta</button>}
      </div>
    </div>
  );
}
