import { useState } from "react";
import { diaCorto, invoke, usar, type Viaje as DatosViaje } from "./api";
import { Fecha } from "./Combo";

type Datos = { today: string; trip: DatosViaje | null; void: DatosViaje | null };

/** «Estoy de viaje»: el despertador calla y la racha se congela. Se puede dejar puesto antes de salir. */
export default function Viaje() {
  const { data, pedir } = usar<Datos>("get_trip", undefined, 10000);
  const [msg, setMsg] = useState("");
  if (!data) return null;
  const { today, trip } = data;
  const manda = (cmd: string, args: Record<string, unknown> = {}) => invoke(cmd, args).then(() => (setMsg(""), pedir()), (e) => setMsg(String(e)));
  const pon = (from: string, until: string | null) => manda("set_trip", { from, until });
  const fuera = !!trip && trip.from <= today;
  const ano = +today.slice(0, 4);
  return (
    <div className="viaje">
      <div>
        <h2>Estoy de viaje</h2>
        <p className="soft">{!trip
          ? "El despertador no suena ni enciende el PC, y la racha se congela. Si usas el PC por control remoto, sigues de viaje."
          : `${fuera ? "" : `Sales el ${diaCorto(trip.from)}. `}Desde el día siguiente al de salida no suena el despertador, y usar el ratón, el teclado, la cinta o la báscula termina el viaje. Para que cuente, tiene que haber un día entero fuera. Si haces ejercicio, suma.`}</p>
        {!trip && data.void && <p className="soft">El del {diaCorto(data.void.from)} no ha contado: usaste el PC, la cinta o la báscula antes de pasar un día entero fuera.</p>}
        {msg && <p className="error" role="alert">{msg}</p>}
      </div>
      <div className="viaje-datos">
        {trip && <>
          {trip.from >= today
            ? <label>Salida<Fecha etiqueta="Día de salida" desde={ano} hasta={ano + 1} valor={trip.from} cambia={(x) => pon(x, trip.until)} /></label> : null}
          <label>Vuelta<Fecha etiqueta="Día de vuelta" vacia desde={ano} hasta={ano + 1} valor={trip.until ?? ""} cambia={(x) => pon(trip.from, x || null)} /></label>
        </>}
        <button className="go b" role="switch" aria-checked={!!trip} aria-label="Estoy de viaje" onClick={() => (trip ? manda("stop_trip") : pon(today, null))}>{trip ? (fuera ? "Ya he vuelto" : "Quitar") : "Activar"}</button>
      </div>
    </div>
  );
}
