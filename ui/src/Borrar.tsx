import { useEffect, useState } from "react";

/** Borra en dos toques, para no hacerlo sin querer. Con `icono`, una papelera en vez de la palabra. */
export default function Borrar({ que, si, icono }: { que: string; si: () => void; icono?: boolean }) {
  const [seguro, setSeguro] = useState(false);
  useEffect(() => {
    if (!seguro) return;
    const t = setTimeout(() => setSeguro(false), 4000);
    return () => clearTimeout(t);
  }, [seguro]);
  if (icono && !seguro) return (
    <button className="icono-fila" aria-label={`Borrar ${que}`} title="Borrar" onClick={() => setSeguro(true)}>
      <svg viewBox="0 0 24 24" aria-hidden><path d="M4.5 7h15M9.500 7V4.500h5V7M6.500 7l.8 12.500h9.400L17.500 7M10.300 10.500v5.500M13.700 10.500v5.500" /></svg>
    </button>
  );
  return <button className={`enlace dentro ${seguro ? "seguro" : ""}`} aria-label={seguro ? `Sí, borrar ${que}` : `Borrar ${que}`} onClick={() => (seguro ? si() : setSeguro(true))}>{seguro ? "¿Seguro?" : "Borrar"}</button>;
}
