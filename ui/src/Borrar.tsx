import { useEffect, useState } from "react";
import { Accion } from "./platos";

/** Borra en dos toques, para no hacerlo sin querer. Con `icono`, la papelera redonda (como en Comida) en vez de la palabra. */
export default function Borrar({ que, si, icono }: { que: string; si: () => void; icono?: boolean }) {
  const [seguro, setSeguro] = useState(false);
  useEffect(() => {
    if (!seguro) return;
    const t = setTimeout(() => setSeguro(false), 4000);
    return () => clearTimeout(t);
  }, [seguro]);
  if (icono && !seguro) return <Accion ico="papelera" className="borrar-fila" titulo="Borrar" donde="arriba-dcha" onClick={() => setSeguro(true)} />;
  return <button className={`enlace dentro ${seguro ? "seguro" : ""}`} aria-label={seguro ? `Sí, borrar ${que}` : `Borrar ${que}`} onClick={() => (seguro ? si() : setSeguro(true))}>{seguro ? "¿Seguro?" : "Borrar"}</button>;
}
