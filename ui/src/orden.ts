/** Una serie de una sesión: qué ejercicio de la lista y cuál de sus series. */
export type Turno = { i: number; serie: number };

/**
 * En qué orden se hacen las series. Con `alternar`, por vueltas: una serie de cada ejercicio y otra vuelta, primero los de
 * pie y luego los de suelo, para no subir y bajar del suelo cada vez. Sin él, todas las de un ejercicio seguidas.
 */
export function ordenar(items: { sets: number }[], suelo: (i: number) => boolean, alternar: boolean): Turno[] {
  if (!alternar) return items.flatMap((x, i) => Array.from({ length: x.sets }, (_, serie) => ({ i, serie })));
  const out: Turno[] = [];
  for (const abajo of [false, true]) {
    const grupo = items.map((x, i) => ({ x, i })).filter(({ i }) => suelo(i) === abajo);
    const vueltas = Math.max(0, ...grupo.map(({ x }) => x.sets));
    for (let serie = 0; serie < vueltas; serie++) for (const { x, i } of grupo) if (serie < x.sets) out.push({ i, serie });
  }
  return out;
}

/**
 * El orden de una sesión para el botón «Ordenar»: primero los de pie y luego los de suelo, y sin dos seguidos de la misma
 * zona si se puede, para que descanse mientras se hace otra. La misma regla que `train::order` (core/src/train.rs).
 */
export function ordenSesion<T>(items: T[], suelo: (x: T) => boolean, zona: (x: T) => string): T[] {
  const out: T[] = [];
  let antes: string | undefined;
  for (const abajo of [false, true]) {
    const quedan = items.filter((x) => suelo(x) === abajo);
    while (quedan.length) {
      const cuantos = (z: string) => quedan.filter((x) => zona(x) === z).length;
      let k = -1;
      quedan.forEach((x, j) => {
        if (zona(x) !== antes && (k < 0 || cuantos(zona(x)) > cuantos(zona(quedan[k])))) k = j;
      });
      const [x] = quedan.splice(Math.max(0, k), 1);
      antes = zona(x);
      out.push(x);
    }
  }
  return out;
}
