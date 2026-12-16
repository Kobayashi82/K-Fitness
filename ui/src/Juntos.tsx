import { type Amigo, num } from "./api";

export type Mio = { weekSteps: number; lastWeekSteps: number; famKm: number };

/** El camino de la familia, el mismo que en Weight Tracker: cambiarlo aquí es cambiarlo allí. */
const CAMINO: [string, number][] = [["Londres", 0], ["Dover", 125], ["Calais", 165], ["París", 455], ["Orléans", 585], ["Burdeos", 1045], ["Bayona", 1230], ["San Sebastián", 1285], ["Burgos", 1525], ["Madrid", 1765], ["Córdoba", 2165], ["Granada", 2365], ["Lanjarón", 2415]];
const LARGO = CAMINO.at(-1)![1];

/** El duelo de la semana y el camino entre todos. */
export default function Juntos({ yo, icono, gente, colores }: { yo: Mio; icono: string; gente: Amigo[]; colores: string[] }) {
  const todos = [{ id: "yo", nombre: "Tú", icono, color: "var(--cardio)", ...yo }, ...gente.map((f, i) => ({ id: f.id, nombre: f.name, icono: f.icon, color: colores[i % colores.length], weekSteps: f.weekSteps, lastWeekSteps: f.lastWeekSteps, famKm: f.famKm }))];
  const semana = todos.filter((x) => x.weekSteps !== null).sort((a, b) => b.weekSteps! - a.weekSteps!);
  const pasada = todos.filter((x) => x.lastWeekSteps !== null).sort((a, b) => b.lastWeekSteps! - a.lastWeekSteps!);
  const gano = pasada.length > 1 && pasada[0].lastWeekSteps! > pasada[1].lastWeekSteps! ? pasada[0] : null;
  const quedan = 7 - ((new Date().getDay() + 6) % 7);
  const total = todos.reduce((t, x) => t + x.famKm, 0);
  const km = total % LARGO;
  const sig = CAMINO.find(([, k]) => k > km)!;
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
        <h2>De Londres a Lanjarón</h2>
        <p className="soft">Entre todos, {num(km)} de {LARGO.toLocaleString("es")} km. Faltan {num(sig[1] - km)} para {sig[0]}.{total >= LARGO && ` Ya lo habéis hecho ${Math.floor(total / LARGO)} ${total < 2 * LARGO ? "vez" : "veces"}.`}</p>
        <div className="londres" aria-hidden="true"><i style={{ width: `${(km / LARGO) * 100}%` }} />{CAMINO.map(([n, k]) => <u key={n} title={n} className={k <= km ? "si" : ""} style={{ left: `${(k / LARGO) * 100}%` }} />)}</div>
        <p>{todos.map((x) => <span key={x.id} className="pone"><b style={{ color: x.color }}>{x.icono} {x.nombre}</b> {num(x.famKm)} km</span>)}</p>
      </section>
    </div>
  );
}
