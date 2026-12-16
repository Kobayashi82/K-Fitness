/**
 * Los tooltips, con el estilo del tema. Vale cualquier `title`: mientras se enseña se quita, para que no salga además el
 * del sistema, y luego se devuelve. En lo dibujado (SVG), `data-consejo`.
 */
const ESPERA = 350;

export function consejos() {
  let caja: HTMLDivElement | undefined, de: Element | undefined, texto = "", reloj = 0;
  const esconde = () => {
    clearTimeout(reloj);
    caja?.remove();
    caja = undefined;
  };
  const quita = () => {
    esconde();
    // Si mientras tanto la pantalla le ha puesto otro, vale el nuevo.
    if (de && texto && !de.hasAttribute("title") && !de.hasAttribute("data-consejo")) de.setAttribute("title", texto);
    de = undefined;
  };
  const pon = () => {
    if (!de?.isConnected) return quita();
    caja = document.createElement("div");
    caja.className = "consejo";
    caja.setAttribute("role", "tooltip");
    caja.textContent = texto;
    document.body.append(caja);
    const r = de.getBoundingClientRect(), { offsetWidth: w, offsetHeight: h } = caja;
    const arriba = r.top - h - 8;
    caja.style.left = `${Math.max(8, Math.min(document.documentElement.clientWidth - w - 8, r.left + r.width / 2 - w / 2))}px`;
    caja.style.top = `${arriba < 8 ? r.bottom + 8 : arriba}px`;
  };
  const mira = (e: Event, espera: number) => {
    const el = (e.target as Element).closest?.("[title],[data-consejo]") ?? undefined;
    if (de && (el === de || (!el && de.contains(e.target as Node)))) return;
    const seguido = !!caja; // de uno a otro, sin esperar
    quita();
    if (!el) return;
    texto = el.getAttribute("title") ?? el.getAttribute("data-consejo") ?? "";
    if (!texto) return;
    de = el;
    el.removeAttribute("title");
    reloj = window.setTimeout(pon, seguido ? 0 : espera);
  };
  addEventListener("pointerover", (e) => e.pointerType === "mouse" && mira(e, ESPERA));
  // Con el teclado, también.
  addEventListener("focusin", (e) => (e.target as Element).matches?.(":focus-visible") && mira(e, 0));
  addEventListener("focusout", quita);
  document.documentElement.addEventListener("pointerleave", quita);
  addEventListener("blur", quita);
  // Al pulsar o mover la página se esconde, sin devolver el `title` hasta salir: saldría el del sistema.
  for (const t of ["pointerdown", "keydown", "scroll"]) addEventListener(t, esconde, { capture: true, passive: true });
}
