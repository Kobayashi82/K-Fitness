import { useEffect, useRef } from "react";

/**
 * El botón atrás del móvil cierra lo que esté abierto encima (una receta, una guía, una sesión) en vez de salir de la
 * página. `cerrar` devuelve `true` si aún queda algo abierto.
 */
export function useAtras(abierto: boolean, cerrar: () => boolean | void) {
  const fn = useRef(cerrar);
  fn.current = cerrar;
  useEffect(() => {
    if (!abierto) return;
    const marca = crypto.getRandomValues(new Uint32Array(1))[0];
    const pon = () => history.pushState({ capa: marca }, "");
    pon();
    const alVolver = () => {
      if (history.state?.capa !== marca && fn.current()) pon();
    };
    addEventListener("popstate", alVolver);
    return () => {
      removeEventListener("popstate", alVolver);
      // Se ha cerrado con un botón de la página: sobra su paso en el historial.
      if (history.state?.capa === marca) history.back();
    };
  }, [abierto]);
}
