import { useState } from "react";
import { frase, invoke, num, type Oferta, type User } from "./api";

/** Rutas que ha creado otro de la familia: se añaden solo si se quiere. */
export default function Ofertas({ l, user, hecho }: { l: Oferta[]; user: User; hecho: () => void }) {
  const [mapas, setMapas] = useState(true);
  const [error, setError] = useState("");
  if (!l.length) return null;
  const haz = (cmd: string, args: Record<string, unknown>) => void invoke(cmd, { userId: user.id, ...args }).then(hecho, (x) => setError(frase(String(x))));
  return (
    <div className="bloque ofertas">
      {l.map((o) => (
        <div key={o.id}>
          <span className="icono" aria-hidden>{o.icon}</span>
          <p><b>{o.by} {o.update ? "ha cambiado" : "ha creado"} una ruta: {o.name}</b><span className="soft">{num(o.len)} km: {o.stops.length > 4 ? [...o.stops.slice(0, 2), ["…", 0] as [string, number], o.stops.at(-1)!].map((s) => s[0]).join(" → ") : o.stops.map((s) => s[0]).join(" → ")}</span></p>
          <button className="go" onClick={() => haz("route_accept", { id: o.id, maps: mapas })}>{o.update ? "Actualizar" : "Añadir"}</button>
          <button className="go b" onClick={() => haz("route_refuse", { id: o.id, rev: o.rev })}>No</button>
        </div>
      ))}
      <label className="marca"><input type="checkbox" checked={mapas} onChange={() => setMapas(!mapas)} />Bajar también sus mapas, para verlos sin internet</label>
      {error && <p className="error" role="alert">{error}</p>}
    </div>
  );
}
