/** Cuentas del mapa: acercarse, moverse y qué cuadros del satélite, el topográfico o las calles hacen falta. */
type Punto = [number, number];
export type Caja = { x: number; y: number; w: number; h: number };
export type Cuadro = { id: string; x: number; y: number; width: number; height: number };

/** Sin salirse del dibujo. */
export const dentro = (c: Caja, W: number, H: number): Caja => ({ ...c, x: Math.max(0, Math.min(W - c.w, c.x)), y: Math.max(0, Math.min(H - c.h, c.y)) });

/** Agranda o encoge lo que se ve dejando quieto un punto. */
export const acerca = (c: Caja, f: number, [x, y]: Punto): Caja => ({ x: x - (x - c.x) * f, y: y - (y - c.y) * f, w: c.w * f, h: c.h * f });

/** Lo que ocupa una unidad del dibujo en la pantalla: cabe entero y va centrado, como hace el navegador. */
const escala = (w: number, h: number, c: { w: number; h: number }) => Math.min(w / c.w, h / c.h);

/** De la pantalla al dibujo. */
export function enPlano(r: { left: number; top: number; width: number; height: number }, v: Caja, x: number, y: number): Punto {
  const e = escala(r.width, r.height, v);
  return [v.x + v.w / 2 + (x - r.left - r.width / 2) / e, v.y + v.h / 2 + (y - r.top - r.height / 2) / e];
}

export const MIN = 7, MAX = 17;
const ECUADOR = 40075017;

/** Lo que mide de verdad un píxel de un cuadro, en metros. */
export const metrosPorPixel = (z: number, lat: number) => (ECUADOR * Math.cos((lat * Math.PI) / 180)) / 256 / 2 ** z;

/** El nivel de detalle en que los cuadros salen a su tamaño. `m`: metros de una unidad. */
export function nivel(w: number, [an, al]: Punto, h: number, m: number, lat: number, max = MAX) {
  const porPixel = m / escala(an, al, { w, h });
  return Math.max(MIN, Math.min(max, Math.round(Math.log2(metrosPorPixel(0, lat) / porPixel))));
}

const aCuadro = ([la, lo]: Punto, z: number): Punto => [((lo + 180) / 360) * 2 ** z, ((1 - Math.asinh(Math.tan((la * Math.PI) / 180)) / Math.PI) / 2) * 2 ** z];
const deCuadro = (x: number, y: number, z: number): Punto => [(Math.atan(Math.sinh(Math.PI * (1 - (2 * y) / 2 ** z))) * 180) / Math.PI, (x / 2 ** z) * 360 - 180];

/** Los cuadros que se ven, de menos a más detalle: donde falta uno fino, fuera de la franja de la ruta, queda el de debajo.
 *  `niveles`: cuáles; si no, el que toca y los cuatro anteriores. */
export function cuadros(v: Caja, [an, al]: Punto, p: { a: (q: Punto) => Punto; vuelve: (q: Punto) => Punto }, z: number, niveles = Array.from({ length: 5 }, (_, i) => z - 4 + i)): Cuadro[] {
  const e = escala(an, al, v);
  const [mx, my] = [an / e / 2, al / e / 2], [cx, cy] = [v.x + v.w / 2, v.y + v.h / 2];
  const [no, se] = [p.vuelve([cx - mx, cy - my]), p.vuelve([cx + mx, cy + my])];
  const junta = 0.4 / e; // se pisan un poco, para que no asome una raya entre dos
  const out: Cuadro[] = [];
  for (const n of niveles.filter((n) => n >= MIN && n <= z)) {
    const [[x0, y0], [x1, y1]] = [aCuadro(no, n), aCuadro(se, n)];
    for (let x = Math.floor(x0); x <= x1; x++)
      for (let y = Math.floor(y0); y <= y1; y++) {
        const [a, b] = [p.a(deCuadro(x, y, n)), p.a(deCuadro(x + 1, y + 1, n))];
        out.push({ id: `${n}/${x}/${y}`, x: a[0] - junta, y: a[1] - junta, width: b[0] - a[0] + 2 * junta, height: b[1] - a[1] + 2 * junta });
      }
  }
  return out;
}
