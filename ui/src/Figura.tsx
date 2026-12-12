import { useEffect, useRef } from "react";
import { draw, EX } from "./figura-dibujo";

export default function Figura({ id, marcas }: { id: string; marcas?: boolean }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    let f = 0;
    const quieto = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const pinta = (n: number) => {
      if (ref.current) draw(ref.current, id, quieto ? 0 : (n / 1000 / EX[id as keyof typeof EX].s) % 1, false, marcas);
      f = requestAnimationFrame(pinta);
    };
    f = requestAnimationFrame(pinta);
    return () => cancelAnimationFrame(f);
  }, [id, marcas]);
  return <canvas ref={ref} aria-hidden />;
}
