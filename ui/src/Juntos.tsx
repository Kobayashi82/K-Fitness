import { Cara, cara } from "./Avatares";
import { Caminos } from "./Caminos";
import { type Amigo, type Camino, num, logica } from "./api";

export type Mio = { weekKm: number; lastWeekKm: number; famKm: number };

/** El duelo de la semana y mis caminos con cada uno. */
export default function Juntos({ yo, icono, gente, colores, caminos, ajustes, ver }: { yo: Mio; icono: string; gente: Amigo[]; colores: string[]; caminos: Camino[]; ajustes: () => void; ver: (id: string) => void }) {
  const todos = [{ id: "yo", nombre: "Tú", icono, color: "var(--cardio)", deLanjaron: true, ...yo }, ...gente.map((f, i) => ({ id: f.id, nombre: f.name, icono: cara(f), color: colores[i % colores.length], weekKm: f.weekKm, lastWeekKm: f.lastWeekKm, famKm: f.famKm, deLanjaron: f.fromLanjaron }))];
  const semana = todos.filter((x) => x.weekKm !== null).sort((a, b) => b.weekKm! - a.weekKm!);
  const pasada = todos.filter((x) => x.lastWeekKm !== null).sort((a, b) => b.lastWeekKm! - a.lastWeekKm!);
  const gano = pasada.length > 1 && pasada[0].lastWeekKm! > pasada[1].lastWeekKm! ? pasada[0] : null;
  const quedan = 7 - ((logica().getDay() + 6) % 7);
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
      <Caminos lista={caminos} gente={gente} colores={colores} icono={icono} ajustes={ajustes} ver={ver} />
    </div>
  );
}
