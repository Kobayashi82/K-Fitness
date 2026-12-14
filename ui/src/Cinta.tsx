import { type FormEvent, useEffect, useRef, useState } from "react";
import { type Cinta as Datos, frase, invoke, num, type Paseo, reloj, type User, usar } from "./api";
import Figura from "./Figura";

const km = (m: number) => num(m / 1000, 2);

/** Lo que se está andando en la cinta, en directo, y los paseos recién terminados. Sin nada de eso, no sale. */
export default function Cinta({ user, cambia, anda }: { user: User; cambia?: () => void; anda?: (metros: number) => void }) {
  const [viva, setViva] = useState(false);
  const { data: d, pedir } = usar<Datos>("get_treadmill", { userId: user.id }, viva ? 1000 : 3000);
  const w = d?.walk;
  const metros = w?.meters ?? 0;
  useEffect(() => setViva(!!w), [!w]);
  useEffect(() => anda?.(metros), [metros]);
  // Se acaba de guardar uno: puede traer un logro.
  const cuantos = d?.done.length;
  const antes = useRef<number>(undefined);
  useEffect(() => {
    if (antes.current !== undefined && cuantos! > antes.current) {
      dispatchEvent(new Event("apuntado"));
      cambia?.();
    }
    antes.current = cuantos;
  }, [cuantos]);
  if (!d || (!w && !d.done.length)) return null;
  return (
    <div className="cintas">
      {w && (
        <section className="en-cinta">
          <div className="veloz"><p>{!d.connected ? "Sin señal de la cinta" : w.speed ? "En la cinta" : "En pausa"}</p><p className="num">{num(w.speed)}<i> km/h</i></p></div>
          <dl>
            {[["Distancia", `${km(w.meters)} km`], ["Tiempo", reloj(w.seconds)], ["Inclinación", `${num(w.incline, 0)} %`], ["Calorías", `${w.kcal}`], ...(w.pulse ? [["Pulso aproximado", `${w.pulse}`]] : [])].map(([n, v]) => <div key={n}><dt>{n}</dt><dd className="num">{v}</dd></div>)}
          </dl>
          <Figura id={w.speed >= 7 ? "correr" : "cinta"} />
        </section>
      )}
      {d.done.map((p) => <Hecho key={p.ts} p={p} user={user} listo={() => (pedir(), cambia?.())} />)}
    </div>
  );
}

function Hecho({ p, user, listo }: { p: Paseo; user: User; listo: () => void }) {
  const [v, set] = useState<{ km: string; min: string }>();
  const [msg, setMsg] = useState("");
  const n = (s: string) => +s.replace(",", ".");
  const responde = (keep: boolean, fix: [number, number] | null = null) =>
    invoke("answer_walk", { userId: user.id, ts: p.ts, keep, fix }).then(listo, (x) => setMsg(frase(String(x))));
  const corrige = (e: FormEvent) => {
    e.preventDefault();
    void responde(true, [Math.round(n(v!.min) * 60), n(v!.km) * 1000]);
  };
  const resumen = `${km(p.meters)} km en ${reloj(p.seconds)}`;
  return (
    <section className="bloque paseo">
      <div><h2>{p.id === null ? "¿Has andado tú en la cinta?" : `Guardado: ${resumen}`}</h2>
        <p className="soft">{p.id === null ? `${resumen}. Mientras tanto se estaba usando el ordenador, así que no lo he guardado.` : `${p.kcal} kcal según la cinta${p.incline ? `, con una inclinación media del ${num(p.incline)} %` : ""}.`}</p></div>
      {v ? (
        <form className="fila" onSubmit={corrige}>
          <label>Kilómetros<input required inputMode="decimal" value={v.km} onChange={(e) => set({ ...v, km: e.target.value })} /></label>
          <label>Minutos<input required inputMode="decimal" value={v.min} onChange={(e) => set({ ...v, min: e.target.value })} /></label>
          <button className="go">Guardar</button><button type="button" className="enlace dentro" onClick={() => set(undefined)}>Cancelar</button>
        </form>
      ) : (
        <div className="fila">
          <button className="go" onClick={() => responde(true)}>{p.id === null ? "Sí, guardarlo" : "Vale"}</button>
          <button className="go b" onClick={() => responde(false)}>No era yo</button>
          <button className="enlace dentro" onClick={() => set({ km: km(p.meters), min: num(p.seconds / 60) })}>Corregir</button>
        </div>
      )}
      {msg && <p role="status" className="error">{msg}</p>}
    </section>
  );
}
