import { type CSSProperties, type PointerEvent as PE, type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { tema } from "./temas";
import { enVentana, num, puntosDe, type Ruta as R } from "./api";
import { lugar, CaraSvg } from "./Avatares";
import mapas from "./mapas.json";
import type { Enlace } from "./Perfil";
import { acerca, type Caja, cuadros, dentro, enPlano, metrosPorPixel, nivel } from "./teselas";

type Punto = [number, number];

/** Pasa el trazado a puntos del dibujo, y sabe dónde cae cada kilómetro. */
function plano(r: R, alto: number) {
  const todos = r.legs.flat();
  const lat = todos.map((p) => p[0]);
  const lon = todos.map((p) => p[1]);
  const k = Math.cos(((Math.min(...lat) + Math.max(...lat)) / 2) * (Math.PI / 180));
  const [x0, x1, y0, y1] = [Math.min(...lon) * k, Math.max(...lon) * k, Math.min(...lat), Math.max(...lat)];
  const W = 1000;
  const M = 80;
  const s = Math.min((W - 2 * M) / (x1 - x0 || 1), (alto - 2 * M) / (y1 - y0 || 1));
  // Solo lo alto que haga falta: sin franjas vacías.
  const H = Math.max(380, (y1 - y0) * s + 2 * M);
  const a = ([la, lo]: Punto): Punto => [(W - (x1 - x0) * s) / 2 + (lo * k - x0) * s, (H - (y1 - y0) * s) / 2 + (y1 - la) * s];
  const vuelve = ([x, y]: Punto): Punto => [y1 - (y - (H - (y1 - y0) * s) / 2) / s, ((x - (W - (x1 - x0) * s) / 2) / s + x0) / k];
  const tramos = r.legs.map((l) => l.map(a));
  const largo = (l: Punto[]) => l.slice(1).reduce((t, p, i) => t + Math.hypot(p[0] - l[i][0], p[1] - l[i][1]), 0);
  /** Puntos desde el principio hasta un kilómetro. */
  const hasta = (km: number) => {
    const out: Punto[] = [tramos[0][0]];
    for (let i = 0; i < tramos.length; i++) {
      const [de, al] = [r.stops[i][1], r.stops[i + 1][1]];
      if (km >= al) {
        out.push(...tramos[i].slice(1));
        continue;
      }
      let queda = largo(tramos[i]) * Math.max(0, (km - de) / (al - de));
      for (let j = 1; j < tramos[i].length; j++) {
        const [p, q] = [tramos[i][j - 1], tramos[i][j]];
        const d = Math.hypot(q[0] - p[0], q[1] - p[1]);
        if (d >= queda) {
          out.push([p[0] + ((q[0] - p[0]) * queda) / (d || 1), p[1] + ((q[1] - p[1]) * queda) / (d || 1)]);
          break;
        }
        queda -= d;
        out.push(q);
      }
      break;
    }
    return out;
  };
  /** Metros de una unidad del dibujo. */
  const m = 111200 / s;
  return { W, H, a, vuelve, m, tramos, hasta, paradas: [tramos[0][0], ...tramos.map((t) => t.at(-1)!)] };
}

/** Altura en un kilómetro, entre los dos puntos conocidos más cercanos. */
export const alturaEn = (h: [number, number][], km: number) => {
  if (!h.length) return null;
  const i = h.findIndex((p) => p[0] >= km);
  if (i <= 0) return i === 0 ? h[0][1] : h.at(-1)![1];
  const [a, b] = [h[i - 1], h[i]];
  return a[1] + ((b[1] - a[1]) * (km - a[0])) / (b[0] - a[0] || 1);
};
/** Lo que se sube y se baja entre dos kilómetros. */
export const desnivel = (h: [number, number][], de: number, a: number) => {
  const l = [[de, alturaEn(h, de) ?? 0], ...h.filter((p) => p[0] > de && p[0] < a), [a, alturaEn(h, a) ?? 0]];
  let sube = 0, baja = 0;
  for (let i = 1; i < l.length; i++) {
    const d = l[i][1] - l[i - 1][1];
    if (d > 0) sube += d; else baja -= d;
  }
  return { sube: Math.round(sube), baja: Math.round(baja) };
};
export const metros = (m: number) => `${Math.round(m).toLocaleString("es")} m`;
export type Sobre = { n: string; k: number; parada: boolean; x: number; y: number; yo?: boolean; otro?: string };

const linea = (p: Punto[]) => p.map((q, i) => `${i ? "L" : "M"}${q[0].toFixed(3)} ${q[1].toFixed(3)}`).join("");

export type Quien = { id: string; nombre: string; icono: string; km: number; color: string };
/** El relieve de cada ruta que lo tiene (scripts/relieve_mapa.py): sur, oeste, norte y este de la imagen. */
const RELIEVE = mapas as Record<string, number[]>;
/** Las vistas: el relieve y las que haya de scripts/mapas.py. */
export const VISTAS: Record<string, string> = { relieve: "Relieve", satelite: "Satélite", topografico: "Topográfico", calles: "Calles" };
/** Unos montes, un satélite, curvas de nivel y un cruce de calles. */
export const ICONOS: Record<string, ReactNode> = {
  relieve: <path d="M2.5 19 9 7.5l4 7 2.500-4L21.500 19zM7.200 10.800l1.800 1.700 1.700-1.700" />,
  satelite: <><rect x="9.300" y="9.300" width="5.400" height="5.400" rx="1" transform="rotate(45 12 12)" /><path d="m9.500 9.500-2-2M14.500 14.500l2 2M3.500 7.500l4-4 3 3-4 4zM13.500 17.500l4-4 3 3-4 4zM5 14.500A5.500 5.500 0 0 0 9.500 19M2.500 16.500a7.500 7.500 0 0 0 5 5" /></>,
  topografico: <><path d="M12 3.500c5 0 9 3 9 8s-3.500 9-8.500 9S3 17.500 3 12.500s4-9 9-9z" /><path d="M12.500 7.300c3 0 5 1.700 5 4.500s-2 5-5 5-5.500-1.500-5.500-4.500 2.500-5 5.500-5z" /><path d="M12.700 10.700c1 0 1.500.5 1.500 1.400s-.6 1.400-1.600 1.400-1.500-.6-1.500-1.400.6-1.400 1.600-1.400z" /></>,
  calles: <path d="M8.500 3 6 21M15.500 3 18 21M12 4.500v2.500M12 10.500v3M12 17v2.500" />,
};
/** Una ruta hecha en el programa: el sitio de su relieve, si ya está, y las veces que se ha cambiado. */
export type Propia = { id: string; rev: number; relief: number[] | null };
/** Sube al cambiar cómo se dibujan los mapas de fuera: si no, el navegador seguiría con los que guardó. */
const DIBUJO = 2;
export const SITIO = enVentana ? "http://mapa.localhost" : "/mapa";
/** De dónde sale un cuadro («nivel/columna/fila») de una vista. */
export const cuadroDe = (vista: string, id: string, fuera: boolean, ruta: string, rev = 0) => (fuera ? `${SITIO}/mundo/${vista}/${id}?t=${tema()}&r=${ruta}.${rev}&d=${DIBUJO}` : `${SITIO}/${vista}/${id}`);
/** Hasta qué nivel hay imágenes: más cerca saldrían borrosas. */
export const masFino = (vista: string, fuera: boolean, fina: boolean) => (fuera ? (vista === "satelite" ? 14 : 17) : fina ? 17 : 16);
export const quieto = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Llama en cada fotograma con lo que va de 0 a 1, arrancando y parando despacio. Devuelve cómo cortarlo. */
export function anima(ms: number, paso: (t: number) => void) {
  const desde = performance.now();
  let id = requestAnimationFrame(function sigue(ahora) {
    const t = Math.min(1, Math.max(0, (ahora - desde) / ms));
    paso((1 - Math.cos(Math.PI * t)) / 2);
    if (t < 1) id = requestAnimationFrame(sigue);
  });
  return () => cancelAnimationFrame(id);
}

/** El trozo que se ve, que va poco a poco hasta el nuevo; moviéndolo a mano, de golpe. */
function useVista(meta: Caja, ya: boolean) {
  const [v, setV] = useState(meta);
  const actual = useRef(meta);
  const clave = [meta.x, meta.y, meta.w, meta.h].map((n) => n.toFixed(4)).join();
  useEffect(() => {
    const de = actual.current;
    const pon = (c: Caja) => void ((actual.current = c), setV(c));
    if (ya || Math.abs(de.x - meta.x) + Math.abs(de.y - meta.y) + Math.abs(de.w - meta.w) < de.w / 2000 || quieto()) return pon(meta);
    return anima(700, (t) => pon({ x: de.x + (meta.x - de.x) * t, y: de.y + (meta.y - de.y) * t, w: de.w + (meta.w - de.w) * t, h: de.h + (meta.h - de.h) * t }));
  }, [clave]);
  return v;
}

/** Por dónde voy: al abrir, anda desde donde iba la última vez que se miró. */
export function useAndado(ruta: string, km: number) {
  const guardado = `mapa-km:${ruta}`;
  const [v, setV] = useState(() => Math.min(km, Number(localStorage.getItem(guardado) ?? km) || 0));
  const actual = useRef(v);
  useEffect(() => {
    localStorage.setItem(guardado, String(km));
    const de = actual.current;
    const pon = (x: number) => void ((actual.current = x), setV(x));
    // En la cinta crece metro a metro: eso, directo.
    if (km - de < 0.03 || quieto()) return pon(km);
    return anima(Math.min(4500, 1500 + (km - de) * 900), (t) => pon(de + (km - de) * t));
  }, [km]);
  return v;
}

/** Lo que se le da a los dos mapas, el plano y el de 3D. `cerca`: a nadie (toda la ruta), a «todos», a uno o «mano», adonde se lleve. */
export type DelMapa = { enlace?: Enlace; enlaza: (k: [number, number], de: Enlace["de"]) => void; /** Fuera de España: los mapas los dibuja el programa. */ fuera: boolean; /** Con un nivel más de detalle en los mapas. */ fina: boolean; propia?: Propia; r: R; places: [string, number][]; heights: [number, number][]; gente: Quien[]; cerca: string; setCerca: (c: string) => void; vistas: string[]; mira?: number; setMira: (k?: number) => void };

/** Pasar del plano al de 3D, o al revés. `falta`: lo que queda por bajar del terreno, de 0 a 100. */
export const Boton3D = ({ en, falta, cambia }: { en: boolean; falta?: number; cambia: () => void }) => {
  const t = en ? "Volver al mapa plano" : falta === undefined ? "Ver en 3D" : `Preparando el 3D: ${falta} %`;
  return <button className="a-3d" aria-label={t} title={t} aria-pressed={en} disabled={falta !== undefined} onClick={cambia}>3D</button>;
};

/** El mapa de una ruta, con quien anda por ella. `en3d`: para pasar al otro, si la ruta tiene con qué. */
export default function Mapa({ r, places, heights, gente: todos, cerca, setCerca, vistas, fina, fuera, propia, mira, setMira, enlace, enlaza, en3d }: DelMapa & { en3d?: { falta?: number; cambia: () => void } }) {
  const [sobre, setSobre] = useState<Sobre>();
  useEffect(() => setSobre(undefined), [cerca]);
  const svg = useRef<SVGSVGElement>(null);
  const [ancho, setAncho] = useState<[number, number]>([0, 0]);
  // Adonde se ha llevado el mapa con la rueda, los dedos o los botones.
  const [mano, setMano] = useState<{ c: Caja; ya: boolean }>();
  const dedos = useRef({ en: new Map<number, Punto>(), movido: false });
  const [elegida, setElegida] = useState(() => localStorage.getItem("mapa-vista") ?? "relieve");
  const fondoDe = vistas.includes(elegida) && VISTAS[elegida] ? elegida : "relieve";
  const movil = innerWidth <= 640;
  const p = useMemo(() => plano(r, movil ? 900 : 560), [r.id, movil]);
  const entero = useMemo(() => linea(p.tramos.flat()), [p]);
  const km = todos[0].km;
  const len = r.stops.at(-1)![1];
  // Un punto cada poco, para saber qué kilómetro se señala.
  const muestras = useMemo(() => Array.from({ length: 501 }, (_, i) => ({ k: (len * i) / 500, en: p.hasta((len * i) / 500).at(-1)! })), [p]);
  const senala = (e: PE<SVGPathElement>) => {
    const m = e.currentTarget.getScreenCTM();
    if (!m) return;
    const q = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    const d = (x: Punto) => Math.hypot(x[0] - q.x, x[1] - q.y);
    if (dedos.current.movido) return;
    // Primero, la muestra más cercana; luego, fino alrededor: en las rutas largas hay casi 1 km de una a otra.
    const c = muestras.reduce((a, b) => (d(b.en) < d(a.en) ? b : a));
    const paso = len / 500;
    const fino = Array.from({ length: 41 }, (_, i) => Math.max(0, Math.min(len, c.k + paso * (i / 20 - 1)))).map((k) => ({ k, en: p.hasta(k).at(-1)! }));
    setMira(fino.reduce((a, b) => (d(b.en) < d(a.en) ? b : a)).k);
  };
  const andado = useAndado(r.id, km);
  const gente = todos.map((x) => ({ ...x, en: p.hasta(x.id === "yo" ? andado : x.km).at(-1)! }));
  const foco = cerca === "todos" ? gente : gente.filter((x) => x.id === cerca);
  // Al acercarse, letras y trazos no crecen: se dividen por lo mismo (z).
  const meta = (() => {
    if (cerca === "mano" && mano) return mano.c;
    if (!foco.length) return { x: 0, y: 0, w: p.W, h: p.H };
    const xs = foco.map((g) => g.en[0]), ys = foco.map((g) => g.en[1]);
    const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    const w = Math.min(p.W, Math.max(p.W * 0.3, (x1 - x0) * 1.6, ((y1 - y0) * 1.8 * p.W) / p.H));
    const h = (w * p.H) / p.W;
    return dentro({ x: (x0 + x1 - w) / 2, y: (y0 + y1 - h) / 2, w, h }, p.W, p.H);
  })();
  const vista = useVista(meta, cerca === "mano" && !!mano?.ya);
  /** Lo último que se ve, para los gestos, que llegan más deprisa de lo que se pinta. */
  const actual = useRef(vista);
  actual.current = vista;
  // Hasta donde las imágenes dan detalle: más cerca saldrían borrosas.
  const lat = p.vuelve([0, p.H / 2])[0];
  const maximo = masFino(fondoDe, fuera, fina);
  const minimo = fondoDe === "relieve" ? p.W * 0.12 : Math.min(p.W * 0.5, ((ancho[0] || 1000) * metrosPorPixel(maximo, lat)) / 1.15 / p.m);
  /** `avisa`: lo ha movido la persona, y el terreno lo sigue; lo que llega del terreno no se devuelve. */
  const lleva = (c: Caja, ya = true, avisa = true) => {
    const w = Math.max(minimo, Math.min(p.W, c.w));
    const n = dentro({ ...c, w, h: (w * p.H) / p.W }, p.W, p.H);
    if (ya) actual.current = n;
    setSobre(undefined);
    setMano({ c: n, ya });
    setCerca(w >= p.W * 0.999 ? "" : "mano");
    if (avisa) {
      // Los kilómetros de la ruta que se ven: del primero al último.
      const dentroDe = muestras.filter((m) => m.en[0] >= n.x && m.en[0] <= n.x + n.w && m.en[1] >= n.y && m.en[1] <= n.y + n.h).map((m) => m.k);
      if (w >= p.W * 0.999) enlaza([0, len], "mapa");
      else if (dentroDe.length) enlaza([Math.min(...dentroDe), Math.max(...dentroDe)], "mapa");
    }
  };
  // El terreno se ha movido: el mapa se encuadra en ese tramo.
  useEffect(() => {
    if (enlace?.de !== "perfil") return;
    const [a, b] = enlace.k;
    if (b - a >= len - 1e-6) return void lleva({ x: 0, y: 0, w: p.W, h: p.H }, false, false);
    const pts = muestras.filter((m) => m.k >= a && m.k <= b).map((m) => m.en).concat([p.hasta(a).at(-1)!, p.hasta(b).at(-1)!]);
    const xs = pts.map((q) => q[0]), ys = pts.map((q) => q[1]);
    const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    const w = Math.max((x1 - x0) * 1.2, ((y1 - y0) * 1.2 * p.W) / p.H);
    lleva({ x: (x0 + x1 - w) / 2, y: (y0 + y1 - (w * p.H) / p.W) / 2, w, h: (w * p.H) / p.W }, false, false);
  }, [enlace?.n]);
  /** Más cerca (f < 1) o más lejos, sin que se mueva el punto que se señala. */
  const zoom = (f: number, en?: Punto, ya = true) => {
    const v = ya ? actual.current : meta;
    lleva(acerca(v, Math.max(minimo / v.w, Math.min(p.W / v.w, f)), en ?? [v.x + v.w / 2, v.y + v.h / 2]), ya);
  };
  const sitio = (x: number, y: number) => enPlano(svg.current!.getBoundingClientRect(), actual.current, x, y);
  const rueda = useRef<(e: WheelEvent) => void>(undefined);
  rueda.current = (e) => {
    // Con la ruta entera, bajar la rueda mueve la página.
    if (e.deltaY > 0 && actual.current.w >= p.W * 0.999) return;
    e.preventDefault();
    zoom(Math.exp(Math.max(-150, Math.min(150, e.deltaMode ? e.deltaY * 33 : e.deltaY)) * 0.0018), sitio(e.clientX, e.clientY));
  };
  useEffect(() => {
    const s = svg.current!;
    const r = (e: WheelEvent) => rueda.current!(e);
    // Con dos dedos, el mapa y no la página: hay que decirlo en cuanto llega el segundo, o el navegador se queda el gesto.
    const t = (e: TouchEvent) => void (e.touches.length > 1 && e.cancelable && e.preventDefault());
    s.addEventListener("wheel", r, { passive: false });
    s.addEventListener("touchstart", t, { passive: false });
    s.addEventListener("touchmove", t, { passive: false });
    const o = new ResizeObserver(() => setAncho([s.clientWidth, s.clientHeight]));
    o.observe(s);
    return () => (s.removeEventListener("wheel", r), s.removeEventListener("touchstart", t), s.removeEventListener("touchmove", t), o.disconnect());
  }, []);
  const toca = (e: PE) => {
    const d = dedos.current;
    if (!d.en.size) d.movido = false;
    d.en.set(e.pointerId, [e.clientX, e.clientY]);
  };
  const arrastra = (e: PE) => {
    const d = dedos.current, antes = d.en.get(e.pointerId);
    if (!antes) return;
    const ahora: Punto = [e.clientX, e.clientY];
    if (!d.movido && d.en.size === 1 && Math.hypot(ahora[0] - antes[0], ahora[1] - antes[1]) < 6) return;
    if (!d.movido) {
      d.movido = true;
      setMira(undefined);
    }
    svg.current!.setPointerCapture(e.pointerId);
    const otro = [...d.en].find(([id]) => id !== e.pointerId)?.[1];
    d.en.set(e.pointerId, ahora);
    const medio = (a: Punto): Punto => (otro ? [(a[0] + otro[0]) / 2, (a[1] + otro[1]) / 2] : a);
    const lejos = (a: Punto) => (otro ? Math.max(20, Math.hypot(a[0] - otro[0], a[1] - otro[1])) : 1);
    const de = sitio(...medio(antes)), a = sitio(...medio(ahora));
    const v = actual.current;
    const f = Math.max(minimo / v.w, Math.min(p.W / v.w, lejos(antes) / lejos(ahora)));
    // Con la ruta entera, un dedo mueve la página: el mapa se queda los gestos para que el pellizco no se lo lleve el navegador.
    if (!otro && v.w >= p.W * 0.999) return void (e.pointerType === "touch" && scrollBy(0, antes[1] - ahora[1]));
    lleva(acerca({ ...v, x: v.x + de[0] - a[0], y: v.y + de[1] - a[1] }, f, de));
  };
  const suelta = (e: PE) => {
    const d = dedos.current;
    d.en.delete(e.pointerId);
    // Después del clic con que acaba el arrastre, que no cuenta.
    if (!d.en.size) setTimeout(() => (d.movido = d.en.size > 0 && d.movido));
  };
  const z = vista.w / p.W;
  const u = z * (movil ? 1.9 : 1);
  // Cada cara va un poco por encima de la ruta, con una raya hasta el punto donde está de verdad (su decisión, 2026-12-18):
  // así no tapa el camino. Si dos chocan, la segunda prueba a los lados, debajo y cada vez más lejos.
  // `arriba`: la cara queda por encima del punto, y su nombre va encima, para no pisar la raya.
  const caras: { x: number; y: number; arriba: boolean }[] = [];
  for (const g of gente) {
    const [x0, y0] = g.en;
    const libre = (c: { x: number; y: number }) => caras.every((o) => Math.hypot(o.x - c.x, o.y - c.y) >= 46 * u);
    // A los lados primero, a la misma altura, que se lee como «juntos»; luego abajo y arriba, cada vez más lejos, sin salirse de lo que se ve.
    const sitios = [[0, -1], [-1, -0.8], [1, -0.8], [0, 1], [-1, 0.8], [1, 0.8], [0, -2], [-2, -1], [2, -1], [0, 2]].map(([a, b]) => ({ x: x0 + a * 46 * u, y: y0 + b * 50 * u }));
    const { x, y } = sitios.find((c, i) => libre(c) && (i === 0 || (c.x > vista.x + 28 * u && c.x < vista.x + vista.w - 28 * u && c.y > vista.y + 22 * u && c.y < vista.y + vista.h - 42 * u))) ?? sitios[0];
    caras.push({ x, y, arriba: y < y0 - 1e-9 });
  }
  // Cada nombre, donde no pise a los demás ni a los caminantes.
  const tapado = [...caras.map(({ x, y, arriba }) => ({ x: x - 36 * u, y: y - (arriba ? 34 : 20) * u, w: 72 * u, h: (arriba ? 54 : 50) * u })),
    // Y la raya de cada uno hasta su punto.
    ...caras.map(({ x, y }, i) => ({ x: Math.min(x, gente[i].en[0]) - 5 * u, y: Math.min(y, gente[i].en[1]) - 5 * u, w: Math.abs(x - gente[i].en[0]) + 10 * u, h: Math.abs(y - gente[i].en[1]) + 10 * u })), ...p.paradas.map(([x, y]) => ({ x: x - 10 * z, y: y - 10 * z, w: 20 * z, h: 20 * z }))];
  const letras = r.stops.map(([n], i) => {
    const [x, y] = p.paradas[i];
    if (x < vista.x || x > vista.x + vista.w || y < vista.y || y > vista.y + vista.h) return undefined;
    const w = n.length * (movil ? 17 : 10.5) * z; // la letra del mapa es mayor en el móvil
    const sitios = [[15, -11, 0], [-15, -11, 1], [15, 25, 0], [-15, 25, 1], [0, -34, 2], [0, 44, 2]].map(([dx, dy, a]) => ({ dx: dx * z, dy: dy * z, a, caja: { x: x + dx * z - (a === 1 ? w : a === 2 ? w / 2 : 0), y: y + dy * z - 17 * u, w, h: 22 * u } }));
    const libre = sitios.find(({ caja: c }) => c.x > vista.x + 6 * z && c.x + c.w < vista.x + vista.w - 6 * z && c.y > vista.y + 4 * z && tapado.every((t) => c.x > t.x + t.w || c.x + c.w < t.x || c.y > t.y + t.h || c.y + c.h < t.y));
    if (libre) tapado.push(libre.caja);
    return libre;
  });
  // Los pueblos de paso, más pequeños y solo donde quepan, después de las paradas.
  const deco = places.map(([n, k]) => {
    const [x, y] = p.hasta(k).at(-1)!;
    if (x < vista.x || x > vista.x + vista.w || y < vista.y || y > vista.y + vista.h) return undefined;
    const w = n.length * (movil ? 12.5 : 7.6) * z;
    const sitios = [[10, -8, 0], [-10, -8, 1], [10, 18, 0], [-10, 18, 1]].map(([dx, dy, a]) => ({ dx: dx * z, dy: dy * z, a, caja: { x: x + dx * z - (a === 1 ? w : 0), y: y + dy * z - 13 * u, w, h: 16 * u } }));
    const libre = sitios.find(({ caja: c }) => c.x > vista.x + 6 * z && c.x + c.w < vista.x + vista.w - 6 * z && c.y > vista.y + 4 * z && tapado.every((t) => c.x > t.x + t.w || c.x + c.w < t.x || c.y > t.y + t.h || c.y + c.h < t.y));
    if (libre) tapado.push(libre.caja);
    return libre;
  });
  // Al pasar el ratón o al tocar un punto sale su globo.
  const pasa = (x: Sobre) => ({ onPointerEnter: (e: PE) => e.pointerType === "mouse" && setSobre(x), onPointerLeave: (e: PE) => e.pointerType === "mouse" && setSobre(undefined), onClick: () => setSobre(x), style: { cursor: "pointer" } });
  const sig = puntosDe(r, []).find((x) => x.parada && x.k > km)?.n;
  const detalle = (w: number, h: number) => nivel(w, ancho, h, p.m, lat, maximo);
  const z1 = detalle(vista.w, vista.h);
  // Los dibujados aquí ya tapan lo que falta: basta el que toca, sobre el de la ruta entera mientras llega.
  const dibujado = fuera && fondoDe !== "satelite";
  const teselas = fondoDe !== "relieve" && ancho[0] > 0 ? cuadros(vista, ancho, p, z1, dibujado ? [...new Set([detalle(p.W, p.H), z1])] : undefined) : [];
  const cuadro = (id: string) => cuadroDe(fondoDe, id, fuera, r.id, propia?.rev);
  const cambia = (v: string) => {
    localStorage.setItem("mapa-vista", v);
    setElegida(v);
    // Al volver al relieve desde muy cerca, hasta donde se ve bien.
    if (v === "relieve" && vista.w < p.W * 0.12) lleva(acerca(vista, (p.W * 0.12) / vista.w, [vista.x + vista.w / 2, vista.y + vista.h / 2]));
  };
  const relieve = propia ? propia.relief : RELIEVE[r.id];
  const sombra = relieve && (() => {
    const [s, o, n, e] = relieve;
    const [x, y] = p.a([n, o]), [x1, y1] = p.a([s, e]);
    return { x, y, width: x1 - x, height: y1 - y };
  })();
  const fondo = fondoDe === "relieve" && sombra;
  const fin = r.stops.length - 1;
  return (
    <div className="mapa-caja" onPointerDown={(e) => !(e.target as Element).closest(".punto") && setSobre(undefined)}>
      <svg ref={svg} className={`mapa ${fondo || teselas.length ? "con-relieve" : ""} ${vista.w < p.W * 0.999 ? "cerca" : ""}`} onPointerDown={toca} onPointerMove={arrastra} onPointerUp={suelta} onPointerCancel={suelta} onLostPointerCapture={(e) => e.target === e.currentTarget && suelta(e)} onPointerLeave={suelta} onClickCapture={(e) => dedos.current.movido && e.stopPropagation()} viewBox={`${vista.x} ${vista.y} ${vista.w} ${vista.h}`} style={{ "--z": z } as CSSProperties} role="img" aria-label={`Mapa de ${r.name}: vas por el kilómetro ${num(km)}`}>
        {fondo && <g className="relieve"><rect {...fondo} fill="var(--zone)" /><image {...fondo} href={propia ? `${SITIO}/relieve/${r.id}?v=${propia.rev}` : `/mapas/${r.id}.webp`} preserveAspectRatio="none" /></g>}
        {teselas.length > 0 && <g className="teselas">{teselas.map(({ id, ...q }) => <image key={`${fondoDe}/${id}`} {...q} href={cuadro(id)} preserveAspectRatio="none" onError={(e) => (e.currentTarget.style.display = "none")} />)}</g>}
        {dibujado && fondoDe === "topografico" && sombra && <image className="sombra" {...sombra} href={`${SITIO}/relieve/${r.id}?v=${propia!.rev}`} preserveAspectRatio="none" />}
        <g fill="none" strokeLinecap="round" strokeLinejoin="round">
          <path d={entero} stroke="var(--deep)" className="suelo" strokeWidth={9 * z} opacity=".85" />
          <path d={entero} stroke="var(--paint)" strokeWidth={3.5 * z} opacity=".9" />
          {/* Del que más lleva al que menos: cada color asoma desde donde se queda el de detrás. */}
          {[...gente].sort((a, b) => b.km - a.km).map((x) => {
            const d = linea(p.hasta(x.id === "yo" ? andado : x.km));
            return <g key={x.id}><path d={d} stroke="var(--deep)" strokeWidth={10 * z} /><path d={d} stroke={x.color} strokeWidth={6 * z} /></g>;
          })}
        </g>
        <path d={entero} fill="none" stroke="transparent" strokeWidth={40 * z} pointerEvents="stroke" onPointerMove={senala} onPointerDown={senala} onPointerLeave={(e) => e.pointerType === "mouse" && setMira(undefined)} />
        {places.map(([n, k], i) => {
          const [x, y] = p.hasta(k).at(-1)!;
          const l = deco[i];
          return <g key={`${i}-${n}`} className="pueblo punto" {...pasa({ n, k, parada: false, x, y })}><circle cx={x} cy={y} r={18 * z} fill="transparent" /><circle cx={x} cy={y} r={4.5 * z} fill={km >= k ? "var(--cardio)" : "var(--paint)"} stroke="var(--deep)" strokeWidth={2 * z} />{l && <text className="de-paso" x={x + l.dx} y={y + l.dy} textAnchor={l.a ? "end" : "start"}>{n}</text>}</g>;
        })}
        {r.stops.map(([n, k], i) => {
          const [x, y] = p.paradas[i];
          const l = letras[i];
          return (
            <g key={`${i}-${n}`} className={`punto ${n === sig ? "siguiente" : ""}`} {...pasa({ n, k, parada: true, x, y })}>
              <circle cx={x} cy={y} r={20 * z} fill="transparent" />
              {n === sig && <circle className="late" cx={x} cy={y} r={15 * z} fill="none" stroke="var(--cardio)" strokeWidth={3 * z} />}
              <circle cx={x} cy={y} r={8 * z} fill={km >= k ? "var(--cardio)" : "var(--floor)"} stroke="var(--paint)" strokeWidth={3 * z} />
              {i === fin && <g transform={`translate(${x} ${y}) scale(${u})`}><path d="M0 -7V-38" stroke="var(--paint)" strokeWidth="3" strokeLinecap="round" /><path d="M1 -38c8 -5 12 4 22 0v14c-10 4 -14 -5 -22 0z" fill="var(--cardio)" stroke="var(--deep)" strokeWidth="1.5" /></g>}
              {l && <text x={x + l.dx} y={y + l.dy} textAnchor={(["start", "end", "middle"] as const)[l.a]}>{n}</text>}
            </g>
          );
        })}
        {mira !== undefined && (() => {
          const [x, y] = p.hasta(mira).at(-1)!;
          return <g pointerEvents="none"><circle cx={x} cy={y} r={15 * u} fill="var(--paint)" opacity=".3" /><circle cx={x} cy={y} r={7 * u} fill="var(--paint)" stroke="var(--deep)" strokeWidth={3 * u} /></g>;
        })()}
        {gente.map((x, i) => {
          const { x: a, y: b, arriba } = caras[i];
          return (
            <g key={x.id} className="punto" {...pasa({ n: x.nombre, k: x.km, parada: false, x: a, y: b - 14 * u, ...(x.id === "yo" ? { yo: true } : { otro: lugar(r.stops, x.km) }) })}>
              {<><line x1={x.en[0]} y1={x.en[1]} x2={a} y2={b} stroke={x.color} strokeWidth={2 * u} /><circle cx={x.en[0]} cy={x.en[1]} r={4.5 * u} fill={x.color} stroke="var(--deep)" strokeWidth={1.5 * u} /></>}
              <g transform={`translate(${a} ${b}) scale(${u})`}><circle r="17" fill="var(--floor)" stroke={x.color} strokeWidth="2.5" /><CaraSvg id={x.id} r={15} icono={x.icono} className="cara" textAnchor="middle" dominantBaseline="central" /><text className="quien" y={arriba ? -23 : 30} textAnchor="middle" style={{ fill: x.color }}>{x.nombre}</text></g>
            </g>
          );
        }).reverse()}
      </svg>
      {sobre && <Globo s={sobre} km={km} h={heights} vista={vista} />}
      {vistas.length > 0 && <div className="fondos" role="group" aria-label="Vista del mapa">{["relieve", ...vistas].map((v) => VISTAS[v] && <button key={v} aria-label={VISTAS[v]} title={VISTAS[v]} aria-pressed={v === fondoDe} onClick={() => cambia(v)}><svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden>{ICONOS[v]}</svg></button>)}{en3d && <Boton3D en={false} {...en3d} />}</div>}
      <div className="zoom">
        <button aria-label="Acercar el mapa" title="Acercar" disabled={meta.w <= minimo * 1.001} onClick={() => zoom(0.5, undefined, false)}>+</button>
        <button aria-label="Alejar el mapa" title="Alejar" disabled={meta.w >= p.W * 0.999} onClick={() => zoom(2, undefined, false)}>−</button>
        {gente.length > 1 && <button aria-label="Acercar a todos" title="Acercar a todos" aria-pressed={cerca === "todos"} onClick={() => setCerca(cerca === "todos" ? "" : "todos")}><svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><circle cx="12" cy="7.5" r="3" /><circle cx="5.5" cy="10" r="2.3" /><circle cx="18.5" cy="10" r="2.3" /><path d="M7 20c0-3 2.2-5 5-5s5 2 5 5M1.5 19c0-2.3 1.7-3.8 4-3.8M22.5 19c0-2.3-1.7-3.8-4-3.8" /></svg></button>}
        {meta.w < p.W * 0.999 && <button aria-label="Ver toda la ruta" title="Ver toda la ruta" onClick={() => setCerca("")}><svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M3 7V3h4M13 3h4v4M17 13v4h-4M7 17H3v-4" /></svg></button>}
      </div>
    </div>
  );
}

/** El globo de un punto del mapa: dónde está, a qué altura, y cuánto falta o cuándo se pasó. */
export function Globo({ s, km, h, vista }: { s: Sobre; km: number; h: [number, number][]; vista: { x: number; y: number; w: number; h: number } }) {
  const [x, y] = [(s.x - vista.x) / vista.w, (s.y - vista.y) / vista.h];
  const alt = alturaEn(h, s.k);
  const falta = s.k - km;
  const tramo = falta > 0.01 ? desnivel(h, km, s.k) : null;
  return (
    <div className={`globo ${y < 0.3 ? "debajo" : ""}`} role="tooltip" style={{ left: `${x * 100}%`, top: `${y * 100}%`, "--tx": x < 0.2 ? "-12%" : x > 0.8 ? "-88%" : "-50%" } as CSSProperties}>
      <b>{s.yo ? "Vas por aquí" : s.n}</b>
      <small>{s.yo || s.otro !== undefined ? `Kilómetro ${num(s.k, 2)}` : `${s.parada ? "Parada" : "De paso"}, en el km ${num(s.k)}`}{alt !== null && ` · ${metros(alt)} de altura`}</small>
      {s.otro !== undefined && <><small className="lugar">{s.otro}</small><small>{Math.abs(falta) < 0.05 ? "Va a tu lado." : falta > 0 ? `Te lleva ${num(falta)} km.` : `Le llevas ${num(-falta)} km.`}</small></>}
      {!s.yo && s.otro === undefined && <small>{falta <= 0.01 ? "Ya has pasado por aquí." : `Te faltan ${num(falta, falta < 10 ? 2 : 1)} km${tramo && (tramo.sube > 5 || tramo.baja > 5) ? `: subes ${metros(tramo.sube)} y bajas ${metros(tramo.baja)}` : ""}.`}</small>}
    </div>
  );
}

