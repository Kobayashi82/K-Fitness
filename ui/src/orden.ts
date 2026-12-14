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
