import { type FormEvent, useEffect, useRef, useState } from "react";
import { type Cinta as Datos, enTiempo, frase, hms, horaDe, invoke, num, type Paseo, type User, usar } from "./api";
import Figura from "./Figura";

const km = (m: number) => num(m / 1000, 2);

/** Lo que se está andando en la cinta, en directo, y los paseos recién terminados. Sin nada de eso, no sale. */
export default function Cinta({ user, cambia, anda, abrir }: { user: User; cambia?: () => void; anda?: (metros: number) => void; abrir?: () => void }) {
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
  const g = d?.guide && d.guide.state !== "done" ? d.guide : null;
  if (!d || (!w && !d.done.length && !g)) return null;
  return (
    <div className="cintas">
      {g && abrir && (
        <section className="bloque paseo">
          <div><small className="soft">{g.state === "paused" || g.state === "parked" ? "Sesión de cinta a medias" : "Sesión de cinta"}</small><h2>{g.title}</h2><p className="soft">{g.state === "cooling" ? "Hecha. Un rato suave y paramos." : g.state === "waiting" ? "Súbete a la cinta y pulsa su botón de arrancar." : g.state === "paused" || g.state === "parked" ? `En pausa, con ${km(g.meters)} km en ${hms(g.seconds)} y ${num(g.kcal, 0)} kcal. ${g.state === "paused" ? "Arranca la cinta para seguir." : ""}` : `Llevas ${km(g.meters)} km en ${hms(g.seconds)}.`}</p></div>
          <div className="fila"><button className="go" onClick={abrir}>Ver la sesión</button></div>
        </section>
      )}
      {w && (
        <section className="en-cinta">
          <div className="veloz"><p>{!d.connected ? "Sin señal de la cinta" : w.speed && d.walking === false ? "No te veo andar: no cuenta" : w.speed ? "En la cinta" : "En pausa"}</p><p className="num">{num(w.speed)}<i> km/h</i></p></div>
          <dl>
            {[["Distancia", `${km(w.meters)} km`], ["Tiempo", hms(w.seconds)], ["Inclinación", `${num(w.incline, 0)} %`], ["Calorías", num(w.kcal, 0)], ...(w.pulse ? [["Pulso aproximado", `${w.pulse}`]] : [])].map(([n, v]) => <div key={n}><dt>{n}</dt><dd className="num">{v}</dd></div>)}
          </dl>
          <Figura id={w.speed >= 7 ? "correr" : "cinta"} vel={d.connected ? w.speed : 0} cuesta={w.incline} />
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
  return (
    <section className="bloque paseo">
      <div><h2>Guardado: {`${km(p.meters)} km en ${enTiempo(p.seconds)}`}</h2>
        <p className="soft">A las {horaDe(p.ts)} · {p.kcal} kcal{p.incline ? `, con una inclinación media del ${num(p.incline)} %` : ""}.</p></div>
      {v ? (
        <form className="fila" onSubmit={corrige}>
          <label>Kilómetros<input required inputMode="decimal" value={v.km} onChange={(e) => set({ ...v, km: e.target.value })} /></label>
          <label>Minutos<input required inputMode="decimal" value={v.min} onChange={(e) => set({ ...v, min: e.target.value })} /></label>
          <button className="go">Guardar</button><button type="button" className="enlace dentro" onClick={() => set(undefined)}>Cancelar</button>
        </form>
      ) : (
        <div className="fila">
          <button className="go" onClick={() => responde(true)}>Vale</button>
          <button className="go b" onClick={() => responde(false)}>No era yo</button>
          <button className="enlace dentro" onClick={() => set({ km: km(p.meters), min: num(p.seconds / 60) })}>Corregir</button>
        </div>
      )}
      {msg && <p role="status" className="error">{msg}</p>}
    </section>
  );
}
