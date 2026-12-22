import { useState } from "react";
import { Accion } from "./platos";
import { type Carga, diaCorto, enTiempo, frase, invoke, type Lesiones, type User, usar } from "./api";

/** Lo que conviene saber de cada cosa mientras dura. */
const CUIDA: Record<string, string> = {
  ampolla: "No la revientes y llévala tapada. Si se pone roja, caliente o supura, que la vean.",
  pie: "Si no puedes apoyarlo, o está muy hinchado o deformado, ve a urgencias.",
  pierna: "Si la pantorrilla está hinchada, caliente y duele sin moverla, ve al médico hoy.",
  rodilla: "Si se hincha, se bloquea o te falla al andar, que la vean.",
  mano: "Si está deformada, muy hinchada o no puedes mover los dedos, ve a urgencias.",
  hombro: "Si no puedes levantar el brazo o está deformado, ve a urgencias.",
  espalda: "Moverse un poco ayuda más que quedarse en la cama. Si se duerme una pierna o pierdes fuerza, ve al médico.",
};
/** Lo que se resiente al andar de golpe mucho más que antes. */
export const CARGA: Record<string, string> = { ampolla: "los pies", pie: "los pies", pierna: "las piernas", rodilla: "las rodillas" };
const DUELE = ["", "Molesta", "Duele mucho"];

/** «Me he hecho daño» en Hoy: elegirlo (`abierto`) y, mientras dura, qué se está cuidando y cómo va. */
export function Lesion({ user, abierto, cerrar, cambiado, carga }: { user: User; abierto: boolean; /** Se ha andado mucho de golpe. */ carga?: Carga | null; cerrar: () => void; cambiado: () => void }) {
  const { data: d, pedir } = usar<Lesiones>("get_injuries", { userId: user.id }, 60000);
  const [que, setQue] = useState<string>();
  const [msg, setMsg] = useState("");
  if (!d) return null;
  const manda = (cmd: string, args: Record<string, unknown>) =>
    invoke(cmd, { userId: user.id, ...args }).then(() => (setMsg(""), setQue(undefined), cerrar(), pedir(), cambiado()), (e) => setMsg(frase(String(e))));
  const pon = (part: string, pain: number) => void manda("set_injury", { part, pain });
  const libres = d.parts.filter(([id]) => !d.now.some((x) => x.part === id));
  return (
    <>
      {d.now.map((x) => (
        <section key={x.part} className="bloque en-viaje lesion">
          <div>
            <h2>{x.ask ? `¿Cómo va? ${x.name}` : x.name}</h2>
            <p className="soft">{DUELE[x.pain]}, desde el {diaCorto(x.since)}. El plan evita lo que lo carga: lo que no puedas hacer por esto ni rompe la racha ni quita puntos.</p>
            {carga && CARGA[x.part] && <p><b>{carga.today ? "En dos días has andado" : "En los dos últimos días anduviste"} {enTiempo(carga.minutes * 60)} y el plan pedía {enTiempo(carga.planned * 60)}.</b> Un salto así es lo que más carga {CARGA[x.part]}: con lo del plan basta.</p>}
            <p className="soft">{CUIDA[x.part]}</p>
            {x.doctor && <p className="consulta"><b>{x.pain === 2 ? "Lleva días doliendo mucho" : "Lleva muchos días"}: consúltalo con el médico.</b></p>}
          </div>
          <div className="viaje-datos">
            {x.ask && <button className="go b" onClick={() => pon(x.part, x.pain)}>Sigue igual</button>}
            <button className="go b" onClick={() => pon(x.part, 3 - x.pain)}>{x.pain === 2 ? "Ya solo molesta" : "Duele mucho"}</button>
            <button className="go" onClick={() => void manda("stop_injury", { part: x.part })}>Ya estoy bien</button>
          </div>
        </section>
      ))}
      {d.back.length > 0 && !d.now.length && (
        <section className="bloque en-viaje lesion"><div><h2>Volviendo poco a poco</h2><p className="soft">{d.back.join(", ")}: unos días más suaves y sin prisa. Si vuelve a molestar, dilo en la tirita de la racha.</p></div></section>
      )}
      {abierto && (
        <section className="bloque en-viaje lesion">
          <Accion ico="cerrar" className="cerrar-receta" titulo="Cerrar" sinAyuda onClick={() => (setQue(undefined), cerrar())} />
          <div><h2>¿Qué te has hecho?</h2><p className="soft">El plan se adapta hasta que digas que ya estás bien.</p></div>
          <div className="zonas-agujetas">{libres.map(([id, n]) => <button key={id} className="go b" aria-pressed={que === id} onClick={() => setQue(id)}>{n}</button>)}</div>
          {que && (
            <div className="cuanto-duele">
              <p className="soft">{CUIDA[que]}</p>
              <div className="viaje-datos">
                <button className="go" onClick={() => pon(que, 1)}>Molesta</button>
                <button className="go b" onClick={() => pon(que, 2)}>Duele mucho</button>
              </div>
            </div>
          )}
        </section>
      )}
      {msg && <p className="error" role="alert">{msg}</p>}
    </>
  );
}
