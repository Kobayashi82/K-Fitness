import { Avatar } from "./Avatares";
import { type Amigo, num } from "./api";

export type Mio = { weekSteps: number; lastWeekSteps: number; famKm: number };

/** El camino de la familia, el mismo que en Weight Tracker: cambiarlo aquí es cambiarlo allí. */
const CAMINO: [string, number][] = [["Londres", 0], ["Dover", 125], ["Calais", 165], ["París", 455], ["Orléans", 585], ["Burdeos", 1045], ["Bayona", 1230], ["San Sebastián", 1285], ["Burgos", 1525], ["Madrid", 1765], ["Córdoba", 2165], ["Granada", 2365], ["Lanjarón", 2415]];
const LARGO = CAMINO.at(-1)![1];

/** El duelo de la semana y el camino entre todos. */
export default function Juntos({ yo, juntados, icono, gente, colores }: { yo: Mio; juntados: [string, number] | null; icono: string; gente: Amigo[]; colores: string[] }) {
  const todos = [{ id: "yo", nombre: "Tú", icono, color: "var(--cardio)", deLanjaron: true, ...yo }, ...gente.map((f, i) => ({ id: f.id, nombre: f.name, icono: f.icon, color: colores[i % colores.length], weekSteps: f.weekSteps, lastWeekSteps: f.lastWeekSteps, famKm: f.famKm, deLanjaron: f.fromLanjaron }))];
  const semana = todos.filter((x) => x.weekSteps !== null).sort((a, b) => b.weekSteps! - a.weekSteps!);
  const pasada = todos.filter((x) => x.lastWeekSteps !== null).sort((a, b) => b.lastWeekSteps! - a.lastWeekSteps!);
  const gano = pasada.length > 1 && pasada[0].lastWeekSteps! > pasada[1].lastWeekSteps! ? pasada[0] : null;
  const quedan = 7 - ((new Date().getDay() + 6) % 7);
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
        <p className="soft">Quién da más pasos de lunes a domingo. {quedan === 1 ? "Último día." : `Quedan ${quedan} días.`}</p>
        {semana.map((x) => (
          <div key={x.id} className="duelo"><b>{x.icono} {x.nombre}</b><span className="num">{x.weekSteps!.toLocaleString("es")}</span>
            <i style={{ width: `${(x.weekSteps! / Math.max(1, semana[0].weekSteps!)) * 100}%`, background: x.color }} /></div>
        ))}
        {gano && <p className="soft">La semana pasada {gano.id === "yo" ? "ganaste tú" : `ganó ${gano.nombre}`}, con {gano.lastWeekSteps!.toLocaleString("es")} pasos.</p>}
      </section>
      <section>
        <h2>Entre Londres y Lanjarón</h2>
        <p className="soft">{juntados ? `¡Os habéis juntado cerca de ${cerca(juntados[1])}! Fue el ${new Date(`${juntados[0]}T12:00`).toLocaleDateString("es", { day: "numeric", month: "long", year: "numeric" })}.` : `Cada uno sale de una punta. Os faltan ${falta.toLocaleString("es", { maximumFractionDigits: 1 })} km para juntaros.`}</p>
        <div className="londres" role="img" aria-label={`Desde Londres, ${num(suma(norte))} km; desde Lanjarón, ${num(suma(sur))} km`}>
          <i style={{ left: 0, width: pos(kmNorte), background: norte[0]?.color }} /><i style={{ left: "auto", right: 0, width: pos(LARGO - kmSur), background: "var(--cardio)" }} />
          {CAMINO.map(([n, k]) => <u key={n} title={n} className={k <= kmNorte || k >= kmSur ? "si" : ""} style={{ left: pos(k) }} />)}
          <span style={{ left: pos(kmNorte), marginLeft: juntados ? -18 : 0 }}>{norte.map((x) => <Avatar key={x.id} icono={x.icono} color={x.color} />)}</span>
          <span style={{ left: pos(kmSur), marginLeft: juntados ? 18 : 0 }}>{sur.map((x) => <Avatar key={x.id} icono={x.icono} color={x.color} />)}</span>
        </div>
        <div className="lados">{[["Londres", norte], ["Lanjarón", sur]].map(([n, l]) => <div key={n as string}><p className="soft">Desde {n as string}</p>{(l as typeof todos).map((x) => <p key={x.id}><b style={{ color: x.color }}>{x.nombre}</b> {num(x.famKm)} km</p>)}</div>)}</div>
      </section>
    </div>
  );
}
