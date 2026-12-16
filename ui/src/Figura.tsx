import { useEffect, useRef } from "react";
import { anima, Muneco, type Pedido } from "./figura/pinta";

/**
 * El muñeco, haciendo `id` (figura/movimientos.ts). `t`: en qué momento va, si lo lleva otro. `vel` (km/h) y `cuesta` (%):
 * los de la cinta; con `vel` a 0, espera de pie. `grande`: el de la sesión.
 */
export default function Figura(p: Pedido) {
  const ref = useRef<HTMLCanvasElement>(null);
  const m = useRef<Muneco>(undefined);
  if (m.current) m.current.op = p;
  const op = useRef(p);
  op.current = p;
  useEffect(() => {
    const c = ref.current!;
    const x = (m.current = new Muneco(c, op.current));
    let para: (() => void) | undefined;
    // Solo se mueve lo que se ve.
    const ojo = new IntersectionObserver((e) => {
      para?.();
      para = e.at(-1)!.isIntersecting ? anima(x) : undefined;
    }, { rootMargin: "60px" });
    ojo.observe(c);
    return () => {
      ojo.disconnect();
      para?.();
    };
  }, []);
  return <canvas ref={ref} aria-hidden />;
}
