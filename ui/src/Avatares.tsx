import type { CSSProperties, SVGProps } from "react";
import { type Amigo, num } from "./api";

/** Los que ofrece Weight Tracker, y más. */
export const AVATARES: [string, string][] = [["🚶", "Caminante"], ["🚶‍♀️", "Caminante, mujer"], ["🏃", "Corredor"], ["🏃‍♀️", "Corredora"], ["🚴", "Ciclista"], ["🦘", "Canguro"], ["🐢", "Tortuga"], ["🐕", "Perro"], ["🐈", "Gato"], ["🦊", "Zorro"], ["🐻", "Oso"], ["🐧", "Pingüino"], ["🦄", "Unicornio"], ["🦸", "Superhéroe"], ["🧙", "Mago"], ["🤖", "Robot"],
  // Los de K-Fitness: Weight Tracker enseña igual cualquier emoji.
  ["🏊", "Nadador"], ["🧗", "Escalador"], ["🤸", "Acróbata"], ["🏋️", "Pesas"], ["🧘", "Yoga"], ["⛹️", "Baloncesto"], ["🥷", "Ninja"], ["🧑‍🚀", "Astronauta"],
  ["🦁", "León"], ["🐯", "Tigre"], ["🐼", "Panda"], ["🐨", "Koala"], ["🐺", "Lobo"], ["🦉", "Búho"], ["🦅", "Águila"], ["🐸", "Rana"],
  ["🐬", "Delfín"], ["🐙", "Pulpo"], ["🦋", "Mariposa"], ["🐝", "Abeja"], ["🦖", "Dinosaurio"], ["🐉", "Dragón"], ["👽", "Extraterrestre"], ["👻", "Fantasma"]];

/** Una foto para el avatar: recortada al centro en cuadrado, a 128 px y comprimida (webp; si no se puede, jpeg) para
 * que quepa en la tarjeta que se envía a la familia (como mucho 24.000 caracteres, igual que en share.rs). */
export async function fotoAvatar(f: File): Promise<string> {
  const img = await createImageBitmap(f).catch(() => {
    throw "Esa imagen no se puede abrir.";
  });
  const lado = Math.min(img.width, img.height);
  const c = document.createElement("canvas");
  c.width = c.height = 128;
  const g = c.getContext("2d")!;
  g.imageSmoothingQuality = "high";
  g.drawImage(img, (img.width - lado) / 2, (img.height - lado) / 2, lado, lado, 0, 0, 128, 128);
  for (const [tipo, q] of [["image/webp", 0.82], ["image/webp", 0.65], ["image/jpeg", 0.8], ["image/jpeg", 0.6], ["image/jpeg", 0.4]] as const) {
    const d = c.toDataURL(tipo, q);
    if (d.startsWith(`data:${tipo}`) && d.length <= 24000) return d;
  }
  throw "La imagen no se ha podido comprimir.";
}

/** La cara de alguien: su foto si la ha puesto, o su emoji. */
export const cara = (x: { icon: string; photo?: string | null }) => x.photo || x.icon;
const esFoto = (icono: string) => icono.startsWith("data:image/");

export const Avatar = ({ icono, color }: { icono: string; color: string }) => (
  <span className={`avatar ${esFoto(icono) ? "con-foto" : ""}`} style={{ "--c": color } as CSSProperties} aria-hidden="true">{esFoto(icono) ? <img src={icono} alt="" /> : icono}</span>
);

/** En una línea de texto: el emoji tal cual, o la foto pequeña y redonda. */
export const Cara = ({ icono }: { icono: string }) => (esFoto(icono) ? <img className="cara-linea" src={icono} alt="" /> : <>{icono}</>);

/** Dentro de un SVG, centrada en 0,0 con radio `r`. */
export function CaraSvg({ icono, r, id, ...p }: { icono: string; r: number; id: string } & SVGProps<SVGTextElement>) {
  if (!esFoto(icono)) return <text {...p}>{icono}</text>;
  return (
    <>
      <clipPath id={`cara-${id}`}><circle r={r} /></clipPath>
      <image href={icono} x={-r} y={-r} width={2 * r} height={2 * r} clipPath={`url(#cara-${id})`} preserveAspectRatio="xMidYMid slice" />
    </>
  );
}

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
        <span style={{ left: pos(a.km) }}><Avatar icono={cara(a)} color={color} /></span></div>
      {a.stops.length > 1 && <p className="soft extremos"><span>{a.stops[0][0]}</span><span>{a.stops.at(-1)![0]}</span></p>}
    </section>
  );
}
