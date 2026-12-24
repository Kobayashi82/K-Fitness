import { type CSSProperties, type PointerEvent as PE, useEffect, useMemo, useRef, useState } from "react";
import { num } from "./api";
import { Avatar } from "./Avatares";
import { alturaEn, anima, desnivel, metros, quieto, type Quien, useAndado } from "./Mapa";

type Lugar = { n: string; k: number; parada: boolean };
type Alturas = [number, number][];

/** Cuestas, de menos a más: desde qué %, nombre y color. Llano y bajada, sin color. */
const CUESTAS = [[-Infinity, "Llano o bajada", "var(--alza)"], [2, "Suave, desde el 2 %", "#7dbb8a"], [5, "Media, 5 %", "#e9c46a"], [9, "Fuerte, 9 %", "#f08a4b"], [13, "Muy fuerte, 13 %", "#d9483b"]] as const;
const clase = (g: number) => CUESTAS.reduce((c, [desde], i) => (g >= desde ? i : c), 0);

/** La cuesta en un punto, en %, medida en 400 m: la misma que usa la cinta (core/src/relief.rs). Para los colores, en más trecho si la
 * ruta es larga: lo que no llega a verse se promedia. */
function cuesta(h: Alturas, km: number, medio = 0.2) {
  const a = Math.max(0, km - medio), b = Math.min(h.at(-1)![0], km + medio);
  return b - a < 0.05 ? 0 : ((alturaEn(h, b) ?? 0) - (alturaEn(h, a) ?? 0)) / (b - a) / 10;
}

/** Los kilómetros que se ven, que van poco a poco hasta los nuevos; con `ya` (moviéndolo a mano), de golpe. */
function useRango(de: number, a: number, ya = false) {
  const [v, setV] = useState<[number, number]>([de, a]);
  const actual = useRef(v);
  useEffect(() => {
    const [x, y] = actual.current;
    const pon = (p: number, q: number) => void ((actual.current = [p, q]), setV([p, q]));
    if (ya || Math.abs(x - de) + Math.abs(y - a) < 0.01 || quieto()) return pon(de, a);
    return anima(700, (t) => pon(x + (de - x) * t, y + (a - y) * t));
  }, [de.toFixed(2), a.toFixed(2)]);
  return v;
}

/** Lo que se enseña: la ruta entera, entre todos, o el tramo de uno, de parada a parada. */
function tramo(cerca: string, gente: Quien[], paradas: Lugar[], len: number): [number, number] {
  const suyo = gente.find((g) => g.id === cerca);
  let [a, b] = [0, len];
  if (cerca === "todos") [a, b] = [Math.min(...gente.map((g) => g.km)), Math.max(...gente.map((g) => g.km))];
  else if (suyo) {
    b = paradas.find((p) => p.k > suyo.km)?.k ?? len;
    a = [...paradas].reverse().find((p) => p.k < b)?.k ?? 0;
  } else return [a, b];
  const aire = Math.max(0.4, (b - a) * 0.12);
  const [de, hasta] = [Math.max(0, a - aire), Math.min(len, b + aire)];
  return hasta - de < 2 ? [Math.max(0, hasta - 2), Math.min(len, Math.max(0, hasta - 2) + 2)] : [de, hasta];
}

/** El tramo que enseñan a la vez el mapa y el terreno: `de`, quién lo ha movido; `n`, para saber que es nuevo. */
export type Enlace = { k: [number, number]; de: "mapa" | "perfil"; n: number };

/** El terreno: la silueta de la ruta con sus cuestas, quién va por dónde y lo que queda por subir. `mira`, el kilómetro
 * que se señala aquí o en el mapa. `paso`: por dónde iba cada uno, mientras se vuelve a ver en el mapa. */
export default function Perfil({ ruta, h, len, puntos, gente, cerca, setCerca, mira, setMira, enlace, enlaza, paso }: { paso?: Record<string, number>; ruta: string; h: Alturas; len: number; puntos: Lugar[]; gente: Quien[]; cerca: string; setCerca: (c: string) => void; mira?: number; setMira: (k?: number) => void; enlace?: Enlace; enlaza: (k: [number, number], de: Enlace["de"]) => void }) {
  const caja = useRef<HTMLDivElement>(null);
  const [ancho, setAncho] = useState(1000);
  useEffect(() => {
    if (!caja.current) return;
    const o = new ResizeObserver(([e]) => setAncho(e.contentRect.width));
    o.observe(caja.current);
    return () => o.disconnect();
  }, []);
  const km = gente[0].km;
  const ya = useAndado(ruta, km), andado = paso?.yo ?? ya;
  const paradas = useMemo(() => puntos.filter((p) => p.parada), [ruta, puntos.length]);
  // Adonde se ha llevado a mano (rueda, dedos o botones); al elegir a alguien, vuelve a lo suyo.
  const [mano, setMano] = useState<{ r: [number, number]; ya: boolean }>();
  // «mano» es que se ha movido el mapa: el tramo llega por `enlace`.
  useEffect(() => void (cerca !== "mano" && setMano(undefined)), [cerca]);
  useEffect(() => {
    if (enlace?.de !== "mapa") return;
    const [a, b] = enlace.k;
    setMano({ r: [Math.max(0, a), Math.min(len, Math.max(b, a + Math.min(len, 0.3)))], ya: true });
  }, [enlace?.n]);
  const [k0, k1] = useRango(...(mano?.r ?? tramo(cerca, gente, paradas, len)), !!mano?.ya);
  const vivo = useRef([k0, k1]);
  vivo.current = [k0, k1];
  const MIN = Math.min(len, 0.3);
  /** Lleva la vista a [a, b] sin salirse de la ruta ni acercarse más de MIN. */
  const lleva = (a: number, b: number, ya = true) => {
    let w = Math.max(MIN, Math.min(len, b - a));
    let de = Math.max(0, Math.min(len - w, (a + b) / 2 - w / 2));
    if (w >= len - 1e-6) [de, w] = [0, len];
    setMano({ r: [de, de + w], ya });
    enlaza([de, de + w], "perfil");
  };
  /** Acerca (f < 1) o aleja sin mover el kilómetro `en`. */
  const zoom = (f: number, en?: number, ya = true) => {
    const [a, b] = vivo.current;
    const c = en ?? (a + b) / 2;
    lleva(c - (c - a) * f, c + (b - c) * f, ya);
  };
  const kmDe = (clientX: number) => {
    const r = caja.current!.getBoundingClientRect();
    const [a, b] = vivo.current;
    return a + ((clientX - r.left) / r.width) * (b - a);
  };
  const rueda = useRef<(e: WheelEvent) => void>(undefined);
  rueda.current = (e) => {
    const [a, b] = vivo.current;
    // Con la ruta entera, bajar la rueda mueve la página.
    if (e.deltaY > 0 && b - a >= len - 1e-6) return;
    e.preventDefault();
    zoom(Math.exp(Math.max(-150, Math.min(150, e.deltaMode ? e.deltaY * 33 : e.deltaY)) * 0.0018), kmDe(e.clientX));
  };
  useEffect(() => {
    const c = caja.current;
    if (!c) return;
    const r = (e: WheelEvent) => rueda.current!(e);
    const t = (e: TouchEvent) => void (e.touches.length > 1 && e.cancelable && e.preventDefault());
    c.addEventListener("wheel", r, { passive: false });
    c.addEventListener("touchstart", t, { passive: false });
    c.addEventListener("touchmove", t, { passive: false });
    return () => (c.removeEventListener("wheel", r), c.removeEventListener("touchstart", t), c.removeEventListener("touchmove", t));
  }, [h.length > 1]);
  const dedos = useRef({ en: new Map<number, number>(), movido: false });
  if (h.length < 2) return null;

  const W = 1000;
  const N = Math.min(320, Math.max(120, Math.round(ancho / 3)));
  const medio = Math.max(0.2, ((k1 - k0) * 9) / ancho);
  const muestras = Array.from({ length: N + 1 }, (_, i) => {
    const k = k0 + ((k1 - k0) * i) / N;
    return { k, m: alturaEn(h, k) ?? 0, c: clase(cuesta(h, k, medio)) };
  });
  const alts = muestras.map((p) => p.m);
  let [lo, hi] = [Math.min(...alts), Math.max(...alts)];
  // Un tramo llano no tiene que parecer una montaña.
  if (hi - lo < 80) [lo, hi] = [lo - (80 - hi + lo) / 2, hi + (80 - hi + lo) / 2];
  const x = (k: number) => ((k - k0) / (k1 - k0)) * W;
  // A qué altura va cada cara: si dos van muy juntas, una sube más.
  const vis = gente.map((o) => ({ ...o, k: o.id === "yo" ? andado : (paso?.[o.id] ?? o.km) })).filter((o) => o.k >= k0 - 1e-6 && o.k <= k1 + 1e-6);
  const px = (k: number) => (x(k) / W) * ancho;
  const palo = new Map<string, number>();
  for (const o of [...vis].sort((a, b) => px(a.k) - px(b.k))) {
    let n = 0;
    // Tres alturas como mucho: con mucha gente junta, mejor que se toquen a que suban fuera del terreno.
    while (n < 2 && vis.some((q) => palo.get(q.id) === 18 + n * 38 && Math.abs(px(q.k) - px(o.k)) < 38)) n++;
    palo.set(o.id, 18 + n * 38);
  }
  // El hueco de arriba, en píxeles: crece, y con él el dibujo, si las caras no caben y taparían la cabecera.
  const base = innerWidth <= 640 ? 210 : 250;
  const cae = (m: number) => (1 - (m - lo) / (hi - lo)) * (base - 88);
  const arriba = Math.max(62, ...vis.map((o) => palo.get(o.id)! + 40 - cae(alturaEn(h, o.k) ?? lo)));
  const H = base - 62 + arriba;
  const y = (m: number) => arriba + cae(m);
  const pto = (p: { k: number; m: number }) => `${x(p.k).toFixed(1)} ${y(p.m).toFixed(1)}`;
  const linea = (l: { k: number; m: number }[]) => l.map((p, i) => `${i ? "L" : "M"}${pto(p)}`).join("");
  const relleno = (l: { k: number; m: number }[]) => `${linea(l)}L${x(l.at(-1)!.k).toFixed(1)} ${H}L${x(l[0].k).toFixed(1)} ${H}Z`;
  // Trozos seguidos con la misma cuesta.
  const trozos: { c: number; l: typeof muestras }[] = [];
  for (const [i, p] of muestras.entries()) {
    const ultimo = trozos.at(-1);
    if (!ultimo || ultimo.c !== p.c) {
      if (ultimo) ultimo.l.push(p);
      trozos.push({ c: p.c, l: [p] });
    } else ultimo.l.push(p);
    if (i === N && trozos.at(-1)!.l.length < 2) trozos.pop();
  }
  // Los muy finos no se distinguen: se quedan con la cuesta de al lado.
  const fino = (p: { l: typeof muestras }) => ((x(p.l.at(-1)!.k) - x(p.l[0].k)) / W) * ancho < 9;
  for (let i = 0; i < trozos.length && trozos.length > 1; ) {
    if (!fino(trozos[i])) {
      i++;
      continue;
    }
    const [p] = trozos.splice(i, 1);
    if (i > 0) trozos[i - 1].l.push(...p.l.slice(1));
    else trozos[0].l.unshift(...p.l.slice(0, -1));
    if (i > 0 && i < trozos.length && trozos[i - 1].c === trozos[i].c) trozos[i - 1].l.push(...trozos.splice(i, 1)[0].l.slice(1));
  }
  // Detrás, la misma sierra más alta y sin detalle: solo da fondo.
  const sierra = muestras.filter((_, i) => i % 8 === 0 || i === N).map((p) => {
    const cerca = muestras.filter((q) => Math.abs(q.k - p.k) < (k1 - k0) * 0.07);
    return { k: p.k, m: cerca.reduce((t, q) => t + q.m, 0) / cerca.length + (hi - lo) * 0.17 };
  });
  const hecho = muestras.filter((p) => p.k <= andado);
  if (andado > k0 && andado < k1) hecho.push({ k: andado, m: alturaEn(h, andado) ?? 0, c: 0 });
  const cima = muestras.reduce((a, b) => (b.m > a.m ? b : a));
  const en = (k: number) => k >= k0 - 1e-6 && k <= k1 + 1e-6;
  const sitio = (k: number, m: number) => ({ left: `${(x(k) / W) * 100}%`, top: `${(y(m) / H) * 100}%` });

  // Los nombres, en dos filas y solo los que caben. Los extremos, antes.
  const filas: [number, number][][] = [[], []];
  const orden = [...paradas].filter((p) => en(p.k)).sort((a, b) => Number(b.k === 0 || b.k === len) - Number(a.k === 0 || a.k === len));
  const nombres = orden.flatMap((p) => {
    const w = Math.max(p.n.length * 7.2, 46), c = (x(p.k) / W) * ancho;
    const izq = Math.max(0, Math.min(ancho - w, c - w / 2));
    const fila = filas.findIndex((f) => f.every(([a, b]) => izq > b + 8 || izq + w < a - 8));
    if (fila < 0) return [];
    filas[fila].push([izq, izq + w]);
    return [{ ...p, izq, w, fila }];
  });

  const senala = (e: PE<SVGSVGElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    setMira(Math.max(0, Math.min(len, k0 + ((e.clientX - r.left) / r.width) * (k1 - k0))));
  };
  const toca = (e: PE<SVGSVGElement>) => {
    const d = dedos.current;
    if (!d.en.size) d.movido = false;
    d.en.set(e.pointerId, e.clientX);
    senala(e);
  };
  /** Un dedo (o el ratón apretado) lo mueve de lado; dos, lo acercan o alejan. Sin apretar, señala. */
  const mueve = (e: PE<SVGSVGElement>) => {
    const d = dedos.current, antes = d.en.get(e.pointerId);
    if (antes === undefined) return senala(e);
    const [a, b] = vivo.current;
    const entera = b - a >= len - 1e-6;
    const otro = [...d.en].find(([id]) => id !== e.pointerId)?.[1];
    if (!d.movido && otro === undefined && (Math.abs(e.clientX - antes) < 6 || entera)) return senala(e);
    d.movido = true;
    e.currentTarget.setPointerCapture(e.pointerId);
    d.en.set(e.pointerId, e.clientX);
    const ancho = caja.current!.getBoundingClientRect().width;
    if (otro !== undefined) {
      const f = Math.max(20, Math.abs(antes - otro)) / Math.max(20, Math.abs(e.clientX - otro));
      return zoom(f, kmDe((e.clientX + otro) / 2));
    }
    const dk = ((e.clientX - antes) / ancho) * (b - a);
    setMira(undefined);
    lleva(a - dk, b - dk);
  };
  const suelta = (e: PE<SVGSVGElement>) => void dedos.current.en.delete(e.pointerId);
  const yo = alturaEn(h, km) ?? 0;
  const sig = paradas.find((p) => p.k > km + 0.01);
  const queda = sig && desnivel(h, km, sig.k);
  const t = desnivel(h, k0, k1);
  const entera = k0 < 0.01 && k1 > len - 0.01;
  const junto = mira === undefined ? undefined : puntos.reduce((a, b) => (Math.abs(b.k - mira) < Math.abs(a.k - mira) ? b : a));
  const g = mira === undefined ? 0 : Math.round(cuesta(h, mira));
  return (
    <section className="bloque perfil-ruta">
      <div className="cab"><h2>El terreno</h2><p className="soft">{entera ? "En toda la ruta" : `Del km ${num(k0)} al ${num(k1)}`}, {metros(t.sube)} de subida y {metros(t.baja)} de bajada</p>
        {/* En la cabecera, para no tapar ninguna cara ni la silueta (su decisión, 2026-12-18). */}
        <div className="zoom perfil-zoom">
            {!entera && <button aria-label="Ver toda la ruta" title="Ver toda la ruta" onClick={() => lleva(0, len, false)}><svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M3 7V3h4M13 3h4v4M17 13v4h-4M7 17H3v-4" /></svg></button>}
            {gente.length > 1 && <button aria-label="Acercar a todos" title="Acercar a todos" aria-pressed={cerca === "todos"} onClick={() => setCerca(cerca === "todos" ? "" : "todos")}><svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"><circle cx="12" cy="7.5" r="3" /><circle cx="5.5" cy="10" r="2.3" /><circle cx="18.5" cy="10" r="2.3" /><path d="M7 20c0-3 2.2-5 5-5s5 2 5 5M1.5 19c0-2.3 1.7-3.8 4-3.8M22.5 19c0-2.3-1.7-3.8-4-3.8" /></svg></button>}
            <button aria-label="Acercar el terreno" title="Acercar" disabled={k1 - k0 <= MIN + 1e-6} onClick={() => zoom(0.5, mira !== undefined && en(mira) ? mira : undefined, false)}>+</button>
            <button aria-label="Alejar el terreno" title="Alejar" disabled={entera} onClick={() => zoom(2, undefined, false)}>−</button>
          </div>
      </div>
      <div className={`perfil-caja ${paso ? "pasando" : ""}`} ref={caja} style={{ height: H }}>
        <svg className={entera ? "" : "cerca"} viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" onPointerMove={mueve} onPointerDown={toca} onPointerUp={suelta} onPointerCancel={suelta} onPointerLeave={(e) => (suelta(e), e.pointerType === "mouse" && setMira(undefined))} role="img" aria-label={`Perfil de la ruta: de ${metros(Math.min(...alts))} a ${metros(Math.max(...alts))}`}>
          <defs>
            <linearGradient id="perfil-luz" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stopColor="#fff" stopOpacity=".34" /><stop offset=".55" stopColor="#fff" stopOpacity=".04" /><stop offset="1" stopColor="#000" stopOpacity=".3" /></linearGradient>
          </defs>
          <path className="sierra" d={relleno(sierra)} />
          {trozos.map((p, i) => <path key={i} d={relleno(p.l)} fill={CUESTAS[p.c][2]} className={p.c ? "cuesta" : ""} />)}
          <path d={relleno(muestras)} fill="url(#perfil-luz)" />
          {hecho.length > 1 && <path d={relleno(hecho)} fill="var(--cardio)" opacity=".3" />}
          {paradas.filter((p) => en(p.k)).map((p, i) => <line key={i} x1={x(p.k)} x2={x(p.k)} y1={y(alturaEn(h, p.k) ?? lo)} y2={H} stroke="var(--paint)" strokeOpacity=".4" strokeDasharray="3 5" vectorEffect="non-scaling-stroke" />)}
          <g fill="none" strokeLinejoin="round" strokeLinecap="round">
            <path d={linea(muestras)} stroke="var(--paint)" strokeWidth="2" strokeOpacity=".75" vectorEffect="non-scaling-stroke" />
            {hecho.length > 1 && <><path d={linea(hecho)} stroke="var(--cardio)" strokeWidth="12" strokeOpacity=".3" vectorEffect="non-scaling-stroke" /><path d={linea(hecho)} stroke="var(--cardio)" strokeWidth="4" vectorEffect="non-scaling-stroke" /></>}
          </g>
          {mira !== undefined && en(mira) && <line x1={x(mira)} x2={x(mira)} y1={arriba - 18} y2={H} stroke="var(--paint)" strokeWidth="1.5" vectorEffect="non-scaling-stroke" />}
        </svg>
        {/* Fuera del SVG, para que no se estire con el dibujo. */}
        {mira === undefined && !vis.some((o) => Math.abs(x(o.k) - x(cima.k)) < 60) && !(x(cima.k) > W - 140 && y(cima.m) < 90) && <span className="perfil-cima" style={{ ...sitio(cima.k, cima.m), "--tx": x(cima.k) < 60 ? "0%" : x(cima.k) > W - 60 ? "-100%" : "-50%" } as CSSProperties}>▲ {metros(cima.m)}</span>}
        {/* Cada cara, un poco por encima de la silueta, con una raya hasta su punto (como en el mapa). */}
        {[...vis].reverse().map((o) => <span key={o.id} className="perfil-cara" title={`${o.nombre}, km ${num(o.k)}, a ${metros(alturaEn(h, o.k) ?? lo)} de altura`} style={{ ...sitio(o.k, alturaEn(h, o.k) ?? lo), "--palo": `${palo.get(o.id)}px`, "--c": o.color } as CSSProperties}><Avatar icono={o.icono} color={o.color} /></span>)}
        {mira !== undefined && en(mira) && <>
          <i className="perfil-punto" style={sitio(mira, alturaEn(h, mira) ?? lo)} />
          <span className="perfil-dato" style={{ left: `${(x(mira) / W) * 100}%`, "--tx": x(mira) < 180 ? "-8%" : x(mira) > W - 180 ? "-92%" : "-50%" } as CSSProperties}><b>{metros(alturaEn(h, mira) ?? 0)}</b> km {num(mira)} · {g > 0 ? `sube al ${g} %` : g < 0 ? `baja al ${-g} %` : "llano"}{junto && Math.abs(junto.k - mira) < (k1 - k0) / 60 ? ` · ${junto.n}` : ""}</span>
        </>}
      </div>
      <div className="perfil-nombres" style={{ height: filas[1].length ? 78 : 40 }}>{nombres.map((p, i) => <span key={i} style={{ left: p.izq, width: p.w, top: p.fila * 38 }}>{p.n}<small>{metros(alturaEn(h, p.k) ?? 0)}</small></span>)}</div>
      <p className="cuestas">{CUESTAS.map(([, n, c]) => <span key={n}><i style={{ background: c }} />{n}</span>)}</p>
      <p className="soft">{km >= len ? "Ruta terminada." : <>Estás a {metros(yo)}.{sig && queda && ` Hasta ${sig.n} te quedan ${num(sig.k - km)} km: subes ${metros(queda.sube)} y bajas ${metros(queda.baja)}.`}</>}</p>
    </section>
  );
}
