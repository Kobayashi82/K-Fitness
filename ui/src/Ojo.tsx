import { BotonSes } from "./platos";
import { useEffect, useRef, useState } from "react";
import { type Camaras, frase, invoke, usar } from "./api";

export type Mirada = { stage: "off" | "opening" | "on" | "lost"; n: number; mirror: boolean; turned: boolean; fps: number; delay: number; battery: number; heat: number; walking: boolean | null; /** En el escritorio: si hay alguien. */ chair: boolean | null; pose: [number, number, number][] | null; jpeg: string | null };
const HUESOS = [[11, 12], [23, 24], [11, 23], [12, 24], [11, 13], [13, 15], [12, 14], [14, 16], [23, 25], [25, 27], [24, 26], [26, 28], [27, 29], [29, 31], [27, 31], [28, 30], [30, 32], [28, 32]];
const ARTICULACIONES = [0, 11, 12, 13, 14, 15, 16, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32];

/** Dibuja en un lienzo lo que ve una cámara, con el esqueleto encima. Mientras se usa, la cámara está encendida. */
export function useMirada(id: string | undefined, solo: boolean, alFallar: (e: string) => void = () => {}) {
  const lienzo = useRef<HTMLCanvasElement>(null);
  const [m, setM] = useState<Mirada>();
  const sinFoto = useRef(solo);
  sinFoto.current = solo;
  useEffect(() => {
    if (!id) return;
    let vivo = true;
    let n = 0;
    let cifras = 0;
    const pinta = async (d: Mirada) => {
      const c = lienzo.current;
      const x = c?.getContext("2d");
      if (!c || !x) return;
      const foto = d.jpeg ? await createImageBitmap(new Blob([Uint8Array.from(atob(d.jpeg), (l) => l.charCodeAt(0))], { type: "image/jpeg" })) : undefined;
      if (foto && (c.width !== foto.width || c.height !== foto.height)) [c.width, c.height] = [foto.width, foto.height];
      const [w, h] = [c.width, c.height];
      x.setTransform(d.mirror ? -1 : 1, 0, 0, 1, d.mirror ? w : 0, 0);
      x.clearRect(0, 0, w, h);
      if (sinFoto.current || !foto) (x.fillStyle = "#000", x.fillRect(0, 0, w, h));
      else x.drawImage(foto, 0, 0);
      foto?.close();
      const p = d.pose;
      if (!p) return;
      // Los mismos en todos los temas: van sobre la foto o sobre negro.
      const [izq, der, centro] = ["#a5dc78", "#f8cb4a", "#fff"];
      // En pequeño, más gruesas, para que se vean.
      const g = Math.max(1, (w / (c.clientWidth || w)) * 0.6);
      x.lineWidth = 5 * g;
      x.lineCap = "round";
      for (const [a, b] of HUESOS) {
        x.globalAlpha = Math.min(p[a][2], p[b][2]) > 0.5 ? 1 : 0.28;
        x.strokeStyle = a % 2 !== b % 2 ? centro : a % 2 ? izq : der;
        x.beginPath();
        x.moveTo(p[a][0] * w, p[a][1] * h);
        x.lineTo(p[b][0] * w, p[b][1] * h);
        x.stroke();
      }
      x.fillStyle = centro;
      for (const i of ARTICULACIONES) {
        x.globalAlpha = p[i][2] > 0.5 ? 1 : 0.28;
        x.beginPath();
        x.arc(p[i][0] * w, p[i][1] * h, 5 * g, 0, 7);
        x.fill();
      }
      x.globalAlpha = 1;
    };
    void (async () => {
      while (vivo) {
        try {
          const d = await invoke<Mirada>("look_camera", { id, after: n, photo: !sinFoto.current });
          if (!vivo) return;
          if (d.stage === "on" && d.n !== n) await pinta(d);
          n = d.n;
          if (Date.now() - cifras > 500) (setM(d), (cifras = Date.now()));
        } catch (e) {
          if (vivo) alFallar(frase(String(e)));
          await new Promise((r) => setTimeout(r, 1500));
        }
        await new Promise((r) => setTimeout(r, 35));
      }
    })();
    return () => void (vivo = false);
  }, [id]);
  return { lienzo, m };
}

const CLAVE = "ver-camara";

/** En pequeño, dentro de una sesión: para ver si la cámara te ve. Cada dispositivo recuerda si la quiere. */
export default function Ojo({ sitio }: { sitio: "ejercicio" | "cinta" }) {
  const { data: d } = usar<Camaras>("get_cameras");
  const [abierto, setAbierto] = useState(() => localStorage.getItem(CLAVE) !== "no");
  const l = d?.cameras.filter((c) => c.place.split("+").includes(sitio)) ?? [];
  // La misma que cuenta: de lado, si la hay.
  const c = l.find((x) => x.view === "lateral") ?? l[0];
  const { lienzo, m } = useMirada(abierto ? c?.id : undefined, false);
  if (!c) return null;
  const cambia = () => {
    localStorage.setItem(CLAVE, abierto ? "no" : "si");
    setAbierto(!abierto);
  };
  const viendo = m?.stage === "on";
  return (
    <div className="mirilla">
      {abierto && <canvas ref={lienzo} width={640} height={480} hidden={!viendo} role="img" aria-label="Lo que ve la cámara, con el esqueleto" />}
      {abierto && !viendo && <p>{m?.stage === "lost" ? "No encuentro la cámara" : "Encendiendo la cámara…"}</p>}
      {sitio === "cinta" ? <BotonSes ico="camara" texto={abierto ? "Sin cámara" : "Cámara"} onClick={cambia} /> : <button onClick={cambia}>{abierto ? "Ocultar" : "Ver la cámara"}</button>}
    </div>
  );
}
