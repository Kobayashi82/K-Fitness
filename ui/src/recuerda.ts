import { useState } from "react";

/**
 * Como `useState`, pero se recuerda en este aparato: el orden y los filtros que se eligen en cada pantalla.
 * `vale`: si lo guardado ya no sirve (una opción que se quitó), se empieza por `inicial`.
 */
export function useRecuerda<T>(clave: string, inicial: T, vale: (v: T) => boolean = () => true): [T, (v: T) => void] {
  const k = `ver-${clave}`;
  const [v, set] = useState<T>(() => {
    try {
      const x = JSON.parse(localStorage.getItem(k) ?? "null") as T | null;
      return x !== null && typeof x === typeof inicial && vale(x) ? x : inicial;
    } catch {
      return inicial;
    }
  });
  return [v, (x) => (set(x), localStorage.setItem(k, JSON.stringify(x)))];
}
