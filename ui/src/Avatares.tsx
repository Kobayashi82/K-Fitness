import type { CSSProperties } from "react";
import { type Amigo, num } from "./api";

/** Los que ofrece Weight Tracker, y más. */
export const AVATARES: [string, string][] = [["🚶", "Caminante"], ["🚶‍♀️", "Caminante, mujer"], ["🏃", "Corredor"], ["🏃‍♀️", "Corredora"], ["🚴", "Ciclista"], ["🦘", "Canguro"], ["🐢", "Tortuga"], ["🐕", "Perro"], ["🐈", "Gato"], ["🦊", "Zorro"], ["🐻", "Oso"], ["🐧", "Pingüino"], ["🦄", "Unicornio"], ["🦸", "Superhéroe"], ["🧙", "Mago"], ["🤖", "Robot"],
  // Los de K-Fitness: Weight Tracker enseña igual cualquier emoji.
  ["🏊", "Nadador"], ["🧗", "Escalador"], ["🤸", "Acróbata"], ["🏋️", "Pesas"], ["🧘", "Yoga"], ["⛹️", "Baloncesto"], ["🥷", "Ninja"], ["🧑‍🚀", "Astronauta"],
  ["🦁", "León"], ["🐯", "Tigre"], ["🐼", "Panda"], ["🐨", "Koala"], ["🐺", "Lobo"], ["🦉", "Búho"], ["🦅", "Águila"], ["🐸", "Rana"],
  ["🐬", "Delfín"], ["🐙", "Pulpo"], ["🦋", "Mariposa"], ["🐝", "Abeja"], ["🦖", "Dinosaurio"], ["🐉", "Dragón"], ["👽", "Extraterrestre"], ["👻", "Fantasma"]];

export const Avatar = ({ icono, color }: { icono: string; color: string }) => <span className="avatar" style={{ "--c": color } as CSSProperties} aria-hidden="true">{icono}</span>;

type Paradas = [string, number][];

/** Entre qué paradas va. */
export function lugar(paradas: Paradas, km: number) {
  const i = paradas.findIndex(([, k]) => k > km);
  if (i < 0) return `ha llegado a ${paradas.at(-1)?.[0] ?? "el final"}`;
  if (i === 0) return "";
  return km - paradas[i - 1][1] < 0.05 ? `en ${paradas[i - 1][0]}` : `entre ${paradas[i - 1][0]} y ${paradas[i][0]}`;
}

/** Quien va por otra ruta: la suya en una línea, con sus paradas. */
export function OtraRuta({ a, color }: { a: Amigo; color: string }) {
  const len = a.stops.at(-1)?.[1] || a.len;
  if (!len) return null;
  const pos = (k: number) => `${Math.min(100, (k / len) * 100)}%`;
  return (
    <section className="bloque otra-ruta">
      <h2>{a.name} va por {a.routeName}</h2>
      <p className="soft">Kilómetro {num(a.km)} de {num(len)}{a.stops.length > 1 && `, ${lugar(a.stops, a.km)}`}.</p>
      <div className="tira"><i style={{ width: pos(a.km), background: color }} />
        {a.stops.map(([n, k]) => <u key={n} title={`${n}, km ${num(k)}`} style={{ left: pos(k), background: k <= a.km ? color : undefined }} />)}
        <span style={{ left: pos(a.km) }}><Avatar icono={a.icon} color={color} /></span></div>
      {a.stops.length > 1 && <p className="soft extremos"><span>{a.stops[0][0]}</span><span>{a.stops.at(-1)![0]}</span></p>}
    </section>
  );
}
