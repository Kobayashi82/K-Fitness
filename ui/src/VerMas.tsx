import { type ReactNode, useState } from "react";

/** Las listas que crecen con el tiempo (pesadas, tomas, medidas): las últimas `primero` y un «Ver más» que añade de 20 en 20. */
export function useVerMas<T>(lista: T[], primero = 8): [T[], ReactNode] {
  const [n, setN] = useState(primero);
  const quedan = lista.length - n;
  return [lista.slice(0, n), quedan > 0 ? <button className="enlace ver-mas" onClick={() => setN(n + 20)}>Ver {Math.min(20, quedan)} más{quedan > 20 ? ` (quedan ${quedan})` : ""}</button> : null];
}
