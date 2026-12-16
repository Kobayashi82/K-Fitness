/**
 * Las casillas de números solo dejan escribir números: `inputMode="numeric"` cifras, y `"decimal"` también coma y punto.
 * Se corta al escribir o pegar, antes de que llegue a la casilla, así que vale para todas sin tocar cada formulario.
 */
export function soloNumeros() {
  addEventListener("beforeinput", (e) => {
    const t = e.target;
    if (!(t instanceof HTMLInputElement) || !e.data) return;
    const modo = t.inputMode;
    const vale = modo === "numeric" ? /^\d*$/ : modo === "decimal" ? /^[\d.,]*$/ : null;
    if (vale && !vale.test(e.data)) e.preventDefault();
  }, true);
}

/** «1,5» → 1.5; vacío o no número → `null`. */
export function numero(t: string): number | null {
  const s = t.trim().replace(",", ".");
  if (!s || !/^\d*\.?\d*$/.test(s)) return null;
  const n = +s;
  return Number.isFinite(n) ? n : null;
}
