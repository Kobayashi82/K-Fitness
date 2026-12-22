import { useEffect, useState } from "react";
import { type Alimento, type Bocado, type Comida, type Extra, invoke, type User, usar } from "./api";
import { Accion, Anadir, bocadoDe, bocadosDe, extrasDe, sumaBocados, TablaBocados } from "./platos";

/** Lo que cambia de la receta, para una ración: gramos de cada ingrediente (0, quitado), lo que no está en la tabla y el nombre que le pone él. */
export type Ajuste = { con: Record<string, number>; extra: Extra[]; name?: string };

type Props = { user: User; c: Comida; guardar: (a: Ajuste, siempre: boolean) => void; normal: () => void; cerrar: () => void };

/** «Ajustar»: añadir, quitar o cambiar cantidades de la receta de una comida, o de unas sobras. */
export function Ajustar(p: Props) {
  const { data: foods } = usar<Alimento[]>("get_foods");
  return foods ? <Formulario {...p} foods={foods} /> : null;
}

function Formulario({ user, c, guardar, normal, cerrar, foods }: Props & { foods: Alimento[] }) {
  const de = (id: string, grams: number) => {
    const f = foods.find((x) => x.id === id);
    return f ? [bocadoDe(f, grams)] : [];
  };
  const sobras = !!c.leftover_of;
  // Las especias y demás pizcas no se tocan: ni salen.
  const salen = c.parts.filter((p) => p.grams !== p.base || p.grams >= 3);
  const base = new Map(salen.map((p) => [p.id, p.base]));
  const [l, setL] = useState<Bocado[]>(() => [...salen.filter((p) => p.grams > 0).flatMap((p) => de(p.id, p.grams)), ...bocadosDe(foods, { extra: c.extra })]);
  const [siempre, setSiempre] = useState(false);
  const [calculando, setCalculando] = useState(false);
  const quitados = salen.filter((p) => p.base > 0 && !l.some((b) => b.food === p.id));
  const cambiado = (b: Bocado) => (b.food ? (base.get(b.food) ?? 0) !== b.grams : !c.base_extra.some((e) => e.name === b.name && e.grams === b.grams));
  const original = quitados.length === 0 && !l.some(cambiado) && c.base_extra.every((e) => l.some((b) => !b.food && b.name === e.name));
  const con: Record<string, number> = Object.fromEntries(quitados.map((p) => [p.id, 0]));
  for (const b of l) if (b.food && cambiado(b)) con[b.food] = b.grams;
  const ajuste = { con, extra: extrasDe(l) };
  // El nombre que le toca por lo que lleva, y el que escribe él, que manda.
  const [propuesto, setPropuesto] = useState<string>();
  const [suyo, setSuyo] = useState<string>();
  const pedido = l.length ? JSON.stringify(ajuste) : "";
  useEffect(() => {
    if (!pedido) return;
    let vale = true;
    invoke<string>("menu_name", { userId: user.id, day: c.day, meal: c.meal, tweak: JSON.parse(pedido) }).then((n) => {
      if (!vale) return;
      // Al abrir, si no se llama como le tocaría, es que el nombre se lo puso él.
      if (propuesto === undefined && n !== c.name) setSuyo((s) => s ?? c.name);
      setPropuesto(n);
    }, () => vale && setPropuesto((p) => p ?? c.name));
    return () => void (vale = false);
  }, [pedido]);
  return (
    <div className="ajustar">
      <Accion ico="cerrar" className="cerrar-form" titulo="Cerrar" sinAyuda onClick={cerrar} />
      <h2>{sobras ? "Ajustar las sobras" : "Ajustar la receta"}</h2>
      {sobras && <p className="soft">De «En casa» solo se gasta lo que añadas.</p>}
      {c.portions > 1 && <p className="soft">Cantidades para una ración.</p>}
      <Anadir l={l} foods={foods} pon={setL} ocupado={setCalculando} />
      <TablaBocados l={l} pon={setL} marca={cambiado} />
      {quitados.length > 0 && (
        <div className="quitados"><span className="soft">Quitado, toca para volver a ponerlo:</span>
          {quitados.map((p) => <button key={p.id} type="button" className="go b" onClick={() => setL(sumaBocados(foods, l, de(p.id, p.base)))}>{p.name}</button>)}
        </div>
      )}
      <div className="campos">
        <label className="nombre-comido">Nombre<input value={suyo ?? propuesto ?? c.name} maxLength={80} placeholder={propuesto} onChange={(e) => setSuyo(e.target.value)} onBlur={() => suyo?.trim() === "" && setSuyo(undefined)} /></label>
        <Accion ico="listo" principal className="enviar-otra" disabled={calculando || l.length === 0 || propuesto === undefined} titulo="Guardar" sinAyuda onClick={() => guardar({ ...ajuste, name: suyo?.trim() || undefined }, siempre)} />
      </div>
      {c.always && !sobras && <p className="soft">Esta receta te sale siempre con tus cambios. <button type="button" className="enlace" onClick={normal}>Que vuelva a salir como en el recetario</button></p>}
      {!sobras && <label className="marca"><input type="checkbox" checked={siempre} onChange={() => setSiempre(!siempre)} /><span>Hacerla siempre así<small className="soft">{siempre ? "Saldrá así cada vez que toque." : "Sin marcar, solo cambia esta comida."}</small></span></label>}
      {(!original || suyo !== undefined) && <div className="fila">
        <button type="button" className="enlace" onClick={() => (setSuyo(undefined), setL([...salen.flatMap((p) => (p.base > 0 ? de(p.id, p.base) : [])), ...bocadosDe(foods, { extra: c.base_extra })]))}>{sobras ? "Dejarlas como estaban" : "Dejarla como en la receta"}</button>
      </div>}
    </div>
  );
}
