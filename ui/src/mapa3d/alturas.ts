import { type Centro, desempaqueta, entreMuestras, HONDO, LADO } from "./cuentas";

/** Un cuadro de alturas ya leído. Las texturas las pone el motor cuando le hacen falta. */
export type Alto = { v: Int16Array; min: number; max: number; tex?: WebGLTexture; cuestas?: WebGLTexture };

/** Nivel, columna y fila en un solo número. */
export const clave = (z: number, x: number, y: number) => (z * 262144 + x) * 262144 + y;

/** Las alturas de la ruta que han ido llegando: se quedan todas, que son pocas y pesan poco. `null`: ese cuadro no existe. */
export class Alturas {
  cuadros = new Map<number, Alto | null>();
  /** Sube con cada cuadro nuevo. */
  n = 0;
  private ultimo?: { z: number; x: number; y: number; a: Alto };

  constructor(private sitio: string, private c: Centro) {}

  async trae(z: number, x: number, y: number) {
    const r = await fetch(`${this.sitio}/alturas/${z}/${x}/${y}`);
    if (r.status === 204) return void this.cuadros.set(clave(z, x, y), null);
    if (!r.ok || !r.body) throw new Error(`alturas ${z}/${x}/${y}: ${r.status}`);
    const v = desempaqueta(new Uint8Array(await new Response(r.body.pipeThrough(new DecompressionStream("gzip"))).arrayBuffer()));
    let [min, max] = [v[0], v[0]];
    for (const h of v) {
      if (h < min) min = h;
      else if (h > max) max = h;
    }
    this.cuadros.set(clave(z, x, y), { v, min: min / 4, max: max / 4 });
    this.ultimo = undefined;
    this.n++;
  }

  /** La altura en un sitio, con lo mejor que haya. */
  en(px: number, py: number) {
    const mx = this.c.x + px / this.c.k, my = this.c.y - py / this.c.k;
    const u = this.ultimo;
    if (u && u.z === HONDO) {
      const s = 2 ** u.z, x = mx * s - u.x, y = my * s - u.y;
      if (x >= 0 && x < 1 && y >= 0 && y < 1) return entreMuestras(u.a.v, x, y);
    }
    for (let z = HONDO; z >= 7; z--) {
      const s = 2 ** z, x = Math.floor(mx * s), y = Math.floor(my * s);
      const a = this.cuadros.get(clave(z, x, y));
      if (!a) continue;
      this.ultimo = { z, x, y, a };
      return entreMuestras(a.v, mx * s - x, my * s - y);
    }
    return 0;
  }
}

/** Lo que sube y baja el suelo hacia el este y hacia el norte en cada muestra, para la luz. `m`: metros entre muestras. */
export function cuestas(v: Int16Array, m: number) {
  const out = new Float32Array(LADO * LADO * 2);
  for (let j = 0, k = 0; j < LADO; j++) {
    for (let i = 0; i < LADO; i++, k += 2) {
      const [a, b] = [Math.max(0, i - 1), Math.min(LADO - 1, i + 1)], [c, d] = [Math.max(0, j - 1), Math.min(LADO - 1, j + 1)];
      out[k] = (v[j * LADO + b] - v[j * LADO + a]) / 4 / m / (b - a);
      out[k + 1] = (v[c * LADO + i] - v[d * LADO + i]) / 4 / m / (d - c);
    }
  }
  return out;
}
