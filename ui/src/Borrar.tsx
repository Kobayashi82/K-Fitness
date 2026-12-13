import { useEffect, useState } from "react";

/** Borra en dos toques, para no hacerlo sin querer. */
export default function Borrar({ que, si }: { que: string; si: () => void }) {
  const [seguro, setSeguro] = useState(false);
  useEffect(() => {
    if (!seguro) return;
    const t = setTimeout(() => setSeguro(false), 4000);
    return () => clearTimeout(t);
  }, [seguro]);
  return <button className={`enlace dentro ${seguro ? "seguro" : ""}`} aria-label={seguro ? `Sí, borrar ${que}` : `Borrar ${que}`} onClick={() => (seguro ? si() : setSeguro(true))}>{seguro ? "¿Seguro?" : "Borrar"}</button>;
}
