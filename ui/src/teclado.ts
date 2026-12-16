/**
 * En el móvil, que el teclado no tape lo que se escribe. Mientras se escribe, la página deja sitio debajo (así puede
 * subir aunque el campo esté al final), lo lleva al centro y esconde la barra de secciones. Hace falta sobre todo dentro
 * de KobaNet, en un marco, donde el navegador no lo sube solo.
 */
const ESCRIBE = "textarea, [contenteditable], input:not([type=checkbox],[type=radio],[type=range],[type=file],[type=button],[type=submit],[type=date],[type=time],[type=color])";

export function teclado() {
  if (!matchMedia("(pointer: coarse)").matches) return;
  const raiz = document.documentElement;
  let el: HTMLElement | null = null;
  const sube = () => el?.isConnected && el.scrollIntoView({ block: "center", behavior: "smooth" });
  addEventListener("focusin", (e) => {
    const t = e.target as HTMLElement;
    if (!t.matches?.(ESCRIBE)) return;
    el = t;
    raiz.classList.add("tecleando");
    // Cuando el teclado ya ha salido.
    setTimeout(sube, 350);
    setTimeout(sube, 800);
  });
  addEventListener("focusout", () =>
    setTimeout(() => {
      if (document.activeElement?.matches?.(ESCRIBE)) return;
      el = null;
      raiz.classList.remove("tecleando");
    }, 150),
  );
  visualViewport?.addEventListener("resize", () => el && sube());
}
