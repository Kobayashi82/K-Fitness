import { type PointerEvent as PE, useEffect, useRef, useState } from "react";
import { SITIO } from "./Mapa";
import { tema } from "./temas";
import { aMundo, deMundo, encuadra, type Parada, type Punto } from "./trazado";

type Vista = { en: Punto; z: number };
const acota = (z: number) => Math.max(5, Math.min(18, z));
const ESPANA: Vista = { en: [40.2, -3.7], z: 6 };

/** El mapa para crear rutas: se pulsa para añadir una parada y se arrastran las que hay. `mira` lo lleva a un sitio. */
export default function MapaEditor({ paradas, fin, mira, pulsa, mueve }: { paradas: Parada[]; fin: string; mira?: { en: Punto[]; n: number }; pulsa: (p: Punto) => void; mueve: (i: number, p: Punto) => void }) {
  const caja = useRef<HTMLDivElement>(null);
  const [tam, setTam] = useState<Punto>([0, 0]);
  const [v, setV] = useState(ESPANA);
  const actual = useRef(v);
  const pon = (x: Vista) => void ((actual.current = x), setV(x));
  const gesto = useRef({ dedos: new Map<number, Punto>(), movido: false, parada: -1 });
  const [lleva, setLleva] = useState<{ i: number; en: Punto }>();

  const [w, h] = tam;
  const [cx, cy] = aMundo(v.en, v.z);
  const enPantalla = (p: Punto, x = v): Punto => {
    const [a, b] = aMundo(p, x.z), [c, d] = aMundo(x.en, x.z);
    return [a - c + w / 2, b - d + h / 2];
  };
  const sitio = (e: { clientX: number; clientY: number }): Punto => {
    const r = caja.current!.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  };
  /** Qué punto del mapa hay en uno de la pantalla. */
  const bajo = ([x, y]: Punto): Punto => {
    const a = actual.current, [c, d] = aMundo(a.en, a.z);
    return deMundo([c + x - w / 2, d + y - h / 2], a.z);
  };
  const acerca = (dz: number, [x, y]: Punto = [w / 2, h / 2]) => {
    const a = actual.current, z = acota(a.z + dz), [px, py] = aMundo(bajo([x, y]), z);
    pon({ z, en: deMundo([px - x + w / 2, py - y + h / 2], z) });
  };
  const rueda = useRef<(e: WheelEvent) => void>(undefined);
  rueda.current = (e) => (e.preventDefault(), acerca(-Math.max(-150, Math.min(150, e.deltaMode ? e.deltaY * 33 : e.deltaY)) / 250, sitio(e)));
  useEffect(() => {
    const c = caja.current!;
    const r = (e: WheelEvent) => rueda.current!(e);
    c.addEventListener("wheel", r, { passive: false });
    const o = new ResizeObserver(() => setTam([c.clientWidth, c.clientHeight]));
    o.observe(c);
    return () => (c.removeEventListener("wheel", r), o.disconnect());
  }, []);
  useEffect(() => {
    if (mira?.en.length && w) pon(mira.en.length === 1 ? { en: mira.en[0], z: Math.max(13, Math.min(15, actual.current.z)) } : encuadra(mira.en, w, h));
  }, [mira?.n, w > 0]);

  const toca = (e: PE) => {
    const g = gesto.current;
    if (!g.dedos.size) [g.movido, g.parada] = [false, Number((e.target as Element).closest("[data-parada]")?.getAttribute("data-parada") ?? -1)];
    g.dedos.set(e.pointerId, sitio(e));
    caja.current!.setPointerCapture(e.pointerId);
  };
  const arrastra = (e: PE) => {
    const g = gesto.current, antes = g.dedos.get(e.pointerId);
    if (!antes) return;
    const ahora = sitio(e);
    if (!g.movido && g.dedos.size === 1 && Math.hypot(ahora[0] - antes[0], ahora[1] - antes[1]) < 6) return;
    g.movido = true;
    const otro = [...g.dedos].find(([id]) => id !== e.pointerId)?.[1];
    g.dedos.set(e.pointerId, ahora);
    if (g.parada >= 0 && !otro) return setLleva({ i: g.parada, en: bajo(ahora) });
    const medio = (a: Punto): Punto => (otro ? [(a[0] + otro[0]) / 2, (a[1] + otro[1]) / 2] : a);
    const ancho = (a: Punto) => (otro ? Math.max(20, Math.hypot(a[0] - otro[0], a[1] - otro[1])) : 1);
    const [a, b] = [medio(antes), medio(ahora)];
    const x = actual.current, [px, py] = aMundo(x.en, x.z);
    pon({ z: x.z, en: deMundo([px - b[0] + a[0], py - b[1] + a[1]], x.z) });
    if (otro) acerca(Math.log2(ancho(ahora) / ancho(antes)), b);
  };
  const suelta = (e: PE) => {
    const g = gesto.current;
    if (!g.dedos.delete(e.pointerId) || g.dedos.size) return;
    if (lleva) {
      mueve(lleva.i, lleva.en);
      setLleva(undefined);
    } else if (!g.movido && g.parada < 0 && e.type === "pointerup") pulsa(bajo(sitio(e)));
  };

  // Los cuadros del nivel más cercano, agrandados o encogidos lo que falte.
  const nivel = Math.min(17, Math.round(v.z)), k = 2 ** (v.z - nivel), lado = 256 * k;
  const cuadros: { id: string; x: number; y: number }[] = [];
  if (w)
    for (let x = Math.floor((cx - w / 2) / lado); x <= (cx + w / 2) / lado; x++)
      for (let y = Math.max(0, Math.floor((cy - h / 2) / lado)); y <= (cy + h / 2) / lado && y < 2 ** nivel; y++) if (x >= 0 && x < 2 ** nivel) cuadros.push({ id: `${nivel}/${x}/${y}`, x: x * lado - cx + w / 2, y: y * lado - cy + h / 2 });
  const trazo = (l: Punto[]) => l.map((p, i) => `${i ? "L" : "M"}${enPantalla(p).map((n) => n.toFixed(1)).join(" ")}`).join("");
  const de = (i: number) => (lleva?.i === i ? lleva.en : paradas[i].en);
  return (
    <div className="mapa-editor" ref={caja} onPointerDown={toca} onPointerMove={arrastra} onPointerUp={suelta} onPointerCancel={suelta} role="application" aria-label="Mapa: pulsa para añadir una parada">
      {cuadros.map((c) => <img key={c.id} src={`${SITIO}/vivo/mundo/calles/${c.id}?t=${tema()}`} alt="" draggable={false} style={{ left: c.x, top: c.y, width: lado + 0.5, height: lado + 0.5 }} onError={(e) => (e.currentTarget.style.visibility = "hidden")} />)}
      <svg width={w} height={h} aria-hidden>
        {paradas.map((p, i) => i > 0 && (
          p.linea && lleva?.i !== i && lleva?.i !== i - 1
            ? <g key={p.id} fill="none" strokeLinecap="round" strokeLinejoin="round"><path d={trazo(p.linea)} stroke="#fff" strokeWidth="9" opacity=".85" /><path d={trazo(p.linea)} stroke="#17666b" strokeWidth="5" strokeDasharray={p.recta ? "2 10" : undefined} /></g>
            : <path key={p.id} d={trazo([de(i - 1), de(i)])} stroke="#17666b" strokeWidth="3" strokeDasharray="4 8" opacity=".7" />
        ))}
      </svg>
      {paradas.map((p, i) => {
        const [x, y] = enPantalla(de(i));
        return <span key={p.id} className="punto-ruta" data-parada={i} style={{ left: x, top: y }} title={p.nombre ?? undefined}>{i && i === paradas.length - 1 ? fin : i + 1}</span>;
      })}
      <div className="zoom" onPointerDown={(e) => e.stopPropagation()}>
        <button type="button" aria-label="Acercar el mapa" title="Acercar" onClick={() => acerca(1)}>+</button>
        <button type="button" aria-label="Alejar el mapa" title="Alejar" onClick={() => acerca(-1)}>−</button>
      </div>
    </div>
  );
}
