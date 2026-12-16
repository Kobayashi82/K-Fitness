/**
 * Las ayudas que salen al pasar el ratón nunca se salen de la ventana: al mostrarse se miden y, si se cortan por un lado,
 * se mueven hacia dentro (y, si no caben arriba, se ponen debajo).
 */
const MARGEN = 8;

function coloca(el: Element) {
  const b = el.querySelector<HTMLElement>(":scope > .ayuda, :scope > .globo");
  if (!b) return;
  b.style.translate = "";
  b.classList.remove("girada");
  requestAnimationFrame(() => {
    let r = b.getBoundingClientRect();
    if (!r.width) return;
    if (r.top < MARGEN) {
      b.classList.add("girada");
      r = b.getBoundingClientRect();
    }
    let dx = 0;
    if (r.right > innerWidth - MARGEN) dx = innerWidth - MARGEN - r.right;
    if (r.left + dx < MARGEN) dx = MARGEN - r.left;
    let dy = 0;
    if (r.bottom > innerHeight - MARGEN) dy = innerHeight - MARGEN - r.bottom;
    if (dx || dy) b.style.translate = `${Math.round(dx)}px ${Math.round(dy)}px`;
  });
}

export function vigilarAyudas() {
  const mira = (e: Event) => {
    const t = (e.target as Element | null)?.closest?.(".con-ayuda, .para-que, .otra");
    if (t) coloca(t);
  };
  addEventListener("mouseover", mira, { passive: true });
  addEventListener("focusin", mira);
}
