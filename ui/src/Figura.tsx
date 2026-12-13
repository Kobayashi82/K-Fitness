import { useEffect, useRef } from "react";
import { draw, EX } from "./figura-dibujo";

export default function Figura({ id, marcas, t, grande }: { id: string; marcas?: boolean; t?: () => number; grande?: boolean }) {
  const ref = useRef<HTMLCanvasElement>(null);
  // `t`: en qué momento del movimiento va, si lo lleva otro.
  const paso = useRef(t);
  paso.current = t;
  useEffect(() => {
    let f = 0;
    let ultimo = 0;
    const c = ref.current!;
    const quieto = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const pinta = (n: number) => {
      f = requestAnimationFrame(pinta);
      if (n - ultimo < (c.clientHeight < 200 ? 32 : 0)) return;
      ultimo = n;
      const x = paso.current ? paso.current() : quieto ? 0 : n / 1000 / EX[id as keyof typeof EX].s;
      draw(c, id, x % 1, false, marcas);
    };
    const ojo = new IntersectionObserver((e) => {
      cancelAnimationFrame(f);
      if (e.at(-1)!.isIntersecting) f = requestAnimationFrame(pinta);
    }, { rootMargin: "60px" });
    ojo.observe(c);
    return () => (ojo.disconnect(), cancelAnimationFrame(f));
  }, [id, marcas]);
  return <canvas ref={ref} id={grande ? "big" : undefined} aria-hidden />;
}
