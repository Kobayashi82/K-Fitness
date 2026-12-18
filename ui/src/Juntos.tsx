import { Avatar, Cara, cara } from "./Avatares";
import { type Amigo, num, logica } from "./api";

export type Mio = { weekKm: number; lastWeekKm: number; famKm: number };

/** El camino de la familia, el mismo que en Weight Tracker: cambiarlo aquí es cambiarlo allí. */
const CAMINO: [string, number][] = [["Londres", 0], ["Dover", 125], ["Calais", 165], ["París", 455], ["Orléans", 585], ["Burdeos", 1045], ["Bayona", 1230], ["San Sebastián", 1285], ["Burgos", 1525], ["Madrid", 1765], ["Córdoba", 2165], ["Granada", 2365], ["Lanjarón", 2415]];
const LARGO = CAMINO.at(-1)![1];

/** El duelo de la semana y el camino entre todos. */
export default function Juntos({ yo, juntados, icono, gente, colores }: { yo: Mio; juntados: [string, number] | null; icono: string; gente: Amigo[]; colores: string[] }) {
  const todos = [{ id: "yo", nombre: "Tú", icono, color: "var(--cardio)", deLanjaron: true, ...yo }, ...gente.map((f, i) => ({ id: f.id, nombre: f.name, icono: cara(f), color: colores[i % colores.length], weekKm: f.weekKm, lastWeekKm: f.lastWeekKm, famKm: f.famKm, deLanjaron: f.fromLanjaron }))];
  const semana = todos.filter((x) => x.weekKm !== null).sort((a, b) => b.weekKm! - a.weekKm!);
  const pasada = todos.filter((x) => x.lastWeekKm !== null).sort((a, b) => b.lastWeekKm! - a.lastWeekKm!);
  const gano = pasada.length > 1 && pasada[0].lastWeekKm! > pasada[1].lastWeekKm! ? pasada[0] : null;
  const quedan = 7 - ((logica().getDay() + 6) % 7);
  // Cada lado sale de una punta, y se acaba donde se encuentran. El kilómetro 0 es Londres.
  const norte = todos.filter((x) => !x.deLanjaron);
  const sur = todos.filter((x) => x.deLanjaron);
  const suma = (l: typeof todos) => l.reduce((t, x) => t + x.famKm, 0);
  const falta = Math.max(0, LARGO - suma(norte) - suma(sur));
  const kmNorte = juntados ? juntados[1] : Math.min(LARGO, suma(norte));
  const kmSur = juntados ? juntados[1] : Math.max(kmNorte, LARGO - suma(sur));
  const cerca = (km: number) => CAMINO.reduce((a, b) => (Math.abs(b[1] - km) < Math.abs(a[1] - km) ? b : a))[0];
  const pos = (km: number) => `${(km / LARGO) * 100}%`;
  return (
    <div className="listas juntos">
      <section>
        <h2>Duelo de la semana</h2>
        <p className="soft">Quién anda más kilómetros de lunes a domingo. {quedan === 1 ? "Último día." : `Quedan ${quedan} días.`}</p>
        {semana.map((x, i) => (
          <div key={x.id} className={`duelo ${i === 0 && x.weekKm! > 0 ? "primero" : ""}`}><span className="puesto num">{i + 1}</span><b><Cara icono={x.icono} /> {x.nombre}</b><span className="num">{num(x.weekKm!)} km</span>
            <i style={{ width: `${Math.max(1, (x.weekKm! / Math.max(0.01, semana[0].weekKm!)) * 100)}%`, background: x.color }} /></div>
        ))}
        {gano && <p className="soft">La semana pasada {gano.id === "yo" ? "ganaste tú" : `ganó ${gano.nombre}`}, con {num(gano.lastWeekKm!)} km.</p>}
      </section>
      <section>
        <h2>Entre Londres y Lanjarón</h2>
        <p className="soft">{juntados ? `¡Os habéis juntado cerca de ${cerca(juntados[1])}! Fue el ${new Date(`${juntados[0]}T12:00`).toLocaleDateString("es", { day: "numeric", month: "long", year: "numeric" })}.` : `Os faltan ${falta.toLocaleString("es", { maximumFractionDigits: 1 })} km para juntaros.`}</p>
        <div className="londres" role="img" aria-label={`Desde Londres, ${num(suma(norte))} km; desde Lanjarón, ${num(suma(sur))} km`}>
          <i style={{ left: 0, width: pos(kmNorte), background: norte[0]?.color }} /><i style={{ left: "auto", right: 0, width: pos(LARGO - kmSur), background: "var(--cardio)" }} />
          {CAMINO.map(([n, k]) => <u key={n} title={n} className={k <= kmNorte || k >= kmSur ? "si" : ""} style={{ left: pos(k) }} />)}
          {/* Cada grupo de caras se desplaza según dónde esté, para no salirse de la barra por los extremos. */}
          <span style={{ left: pos(kmNorte), translate: `${-(kmNorte / LARGO) * 100}% -50%`, marginLeft: juntados ? -18 : 0 }}>{norte.map((x) => <Avatar key={x.id} icono={x.icono} color={x.color} />)}</span>
          <span style={{ left: pos(kmSur), translate: `${-(kmSur / LARGO) * 100}% -50%`, marginLeft: juntados ? 18 : 0 }}>{sur.map((x) => <Avatar key={x.id} icono={x.icono} color={x.color} />)}</span>
        </div>
        {/* En una línea (dos como mucho), para no pasar de la altura del duelo aunque haya mucha gente. */}
        <p className="lados-linea">{([["Londres", norte], ["Lanjarón", sur]] as const).filter(([, l]) => l.length).map(([n, l], i) => (
          <span key={n}>{i > 0 && " · "}<span className="soft">Desde {n}:</span> {l.map((x, j) => <span key={x.id}>{j > 0 && ", "}<b style={{ color: x.color }}>{x.nombre}</b> {num(x.famKm)} km</span>)}</span>
        ))}</p>
      </section>
    </div>
  );
}
