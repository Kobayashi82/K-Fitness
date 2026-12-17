import { useEffect } from "react";
import { num, puntosDe, type Ruta, type User, usar } from "./api";

type Datos = { current: Ruta; places: [string, number][]; routes: { id: string; km: number }[] };

/**
 * Por dónde va la ruta: el tramo actual, de un pueblo al siguiente, y debajo la ruta entera.
 * `metros`, lo que se está andando y aún no se ha guardado; `quedan`, lo que falta de la sesión, para señalar dónde acabará. `hoy`: decir también cuánto es.
 * `ruta`: la elegida, si se sabe; al cambiar, la pide en el momento sin dejar de enseñar la anterior (no salta nada).
 */
export default function Etapa({ user, metros, quedan, hoy, ruta }: { user: User; metros: number; quedan: number; hoy?: boolean; ruta?: string }) {
  const { data: d, pedir } = usar<Datos>("get_route", { userId: user.id, ruta }, 10000);
  // Al guardarse el paseo, lo andado pasa de la cinta a la ruta.
  useEffect(() => void pedir(), [metros > 0]);
  if (!d) return null;
  const puntos = puntosDe(d.current, d.places);
  const fin = puntos.at(-1)!.k;
  const km = Math.min(fin, (d.routes.find((r) => r.id === d.current.id)?.km ?? 0) + metros / 1000);
  const meta = Math.min(fin, km + quedan / 1000);
  const i = puntos.findIndex((p) => p.k > km);
  if (i < 1) return <div className="etapa"><p><b>{d.current.name}</b> Ruta terminada. Puedes elegir otra en Ruta.</p></div>;
  const [de, al] = [puntos[i - 1], puntos[i]];
  const largo = al.k - de.k;
  const donde = (x: number) => `${Math.min(100, Math.max(0, ((x - de.k) / largo) * 100))}%`;
  const entera = (x: number) => `${(x / fin) * 100}%`;
  // Dónde acaba la sesión: antes del siguiente pueblo, o ya pasado alguno.
  const pasado = puntos.filter((p) => p.k <= meta).at(-1)!;
  const acaba = quedan < 20 ? "" : meta >= fin ? "Hoy terminas la ruta" : meta < al.k ? `Al acabar te faltarán ${num(al.k - meta, 2)} km` : `La sesión pasa de ${al.n}${pasado !== al ? `, llega a ${pasado.n}` : ""} y sigue ${num(meta - pasado.k, 2)} km más`;
  return (
    <div className="etapa">
      <p><b>Hacia {al.n}</b> Llevas <span className="num">{num(km - de.k, 2)}</span> de <span className="num">{num(largo, 2)} km</span> {hoy && quedan >= 20 && <span className="soft">Hoy te quedan <span className="num">{num(quedan / 1000, 2)} km</span></span>} {acaba && <span className="soft">{acaba}</span>}</p>
      <div className="camino"><span>{de.n}</span><i><b style={{ width: donde(km) }} />{quedan >= 20 && <u style={{ left: donde(meta) }} />}</i><span>{al.n}</span></div>
      <div className="camino entera"><span>{d.current.name}</span><i><b style={{ width: entera(km) }} />{puntos.filter((p) => p.parada).map((p) => <s key={p.n} title={p.n} style={{ left: entera(p.k) }} />)}</i><span>{num(km)} de {num(fin)} km</span></div>
    </div>
  );
}
