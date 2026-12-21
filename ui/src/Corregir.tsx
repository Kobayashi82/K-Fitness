import { type FormEvent, type ReactNode, useState } from "react";
import { frase } from "./api";
import { Accion } from "./platos";

/** Una casilla al corregir: `vacio`, si se puede dejar en blanco (el pulso); `grupo`, las que van juntas en una línea (una toma). */
export type Campo = { etiqueta: string; unidad: string; valor: number | null; vacio?: boolean; grupo?: string };

const texto = (v: number | null) => (v === null ? "" : String(v).replace(".", ","));

/**
 * Una fila de medidas que se puede corregir (su petición, 2026-12-21: la cintura estaba mal y no le dejaba). El lápiz abre las
 * casillas en la misma fila; Intro o ✓ guarda, la X deja lo que había. `fila`: lo de siempre, con el lápiz al final.
 */
export function FilaCorregible({ campos, guardar, fila, que }: { campos: Campo[]; guardar: (v: (number | null)[]) => Promise<unknown>; fila: (lapiz: ReactNode) => ReactNode; que: string }) {
  const [vals, setVals] = useState<string[]>();
  const [msg, setMsg] = useState("");
  const cierra = () => (setVals(undefined), setMsg(""));
  const guarda = (e?: FormEvent) => {
    e?.preventDefault();
    if (!vals) return;
    const n = vals.map((v) => (v.trim() === "" ? null : Number(v.trim().replace(",", "."))));
    if (n.some((x, i) => (x === null ? !campos[i].vacio : !Number.isFinite(x)))) return setMsg("Revisa los números.");
    if (n.every((x, i) => x === campos[i].valor)) return cierra();
    void guardar(n).then(cierra, (x) => setMsg(frase(String(x))));
  };
  if (!vals) return <>{fila(<Accion ico="lapiz" titulo="Corregir" texto={`Cambiar ${que}`} donde="izquierda" className="de-fila" onClick={() => setVals(campos.map((c) => texto(c.valor)))} />)}</>;
  return (
    <form className="linea corrigiendo" onSubmit={guarda} onKeyDown={(e) => e.key === "Escape" && cierra()}>
      <span className="soft">{que[0].toUpperCase() + que.slice(1)}</span>
      <span className="editar-compra">
        {[...new Set(campos.map((c) => c.grupo ?? ""))].map((g) => (
          <span key={g} className="grupo-corregir">
            {g && <small className="soft">{g}</small>}
            {campos.map((c, i) => (c.grupo ?? "") === g && (
              <span key={c.etiqueta} className="paso-compra">
                <input autoFocus={i === 0} inputMode="decimal" aria-label={c.etiqueta} placeholder={c.vacio ? "—" : undefined} value={vals[i]} onChange={(e) => setVals(vals.map((v, j) => (j === i ? e.target.value : v)))} />
                <small>{c.unidad}</small>
              </span>
            ))}
          </span>
        ))}
        <button type="submit" hidden />
        <span className="iconos-de-fila">
          <Accion ico="listo" titulo="Guardar" sinAyuda className="de-fila" onClick={() => guarda()} />
          <Accion ico="cerrar" titulo="Dejarlo como estaba" sinAyuda className="de-fila" onClick={cierra} />
        </span>
      </span>
      {msg && <p className="error">{msg}</p>}
    </form>
  );
}
