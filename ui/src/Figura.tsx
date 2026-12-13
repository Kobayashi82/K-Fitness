import { useEffect, useRef } from "react";
import { draw, EX } from "./figura-dibujo";

export default function Figura({ id, marcas, t, grande }: { id: string; marcas?: boolean; t?: () => number; grande?: boolean }) {
  const ref = useRef<HTMLCanvasElement>(null);
  // `t`: en qué momento del movimiento va, si lo lleva otro.
  const paso = useRef(t);
  paso.current = t;
  useEffect(() => {
    let f = 0;
    const quieto = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const pinta = (n: number) => {
      if (ref.current) {
        const x = paso.current ? paso.current() : quieto ? 0 : n / 1000 / EX[id as keyof typeof EX].s;
        draw(ref.current, id, x % 1, false, marcas);
      }
      f = requestAnimationFrame(pinta);
    };
    f = requestAnimationFrame(pinta);
    return () => cancelAnimationFrame(f);
  }, [id, marcas]);
  return <canvas ref={ref} id={grande ? "big" : undefined} aria-hidden />;
}
