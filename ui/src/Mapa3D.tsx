import { type CSSProperties, type MouseEvent as ME, type PointerEvent as PE, type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { diaCorto, diaDe, num, puntosDe } from "./api";
import { useAtras } from "./atras";
import { Avatar, lugar } from "./Avatares";
import { alturaEn, Boton3D, cuadroDe, type DelMapa, Globo, ICONOS, masFino, metros, quieto, SITIO, type Sobre, useAndado, VISTAS } from "./Mapa";
import { type Camara, camino, type Camino, centro, encuadra, enCamino, enHistoria, enPantalla, type Historia, historia, indice, type Margen, ojo, type Ojo, type P3, type Pasado, rayo, realce, rumbo, suave, vuelta } from "./mapa3d/cuentas";
import { type Colores, HAY_3D, Motor } from "./mapa3d/motor";

type V3 = [number, number, number];
/** La cámara, como se ha dejado a mano mientras se vuelve a ver: va con `quien`, a `d` metros, con él siempre en el mismo sitio de la
 *  pantalla (`lado` y `frente`: lo que se separa de él el centro). `giro` y `alza`, solo si se han tocado; si no, van solos. */
type Mano = { quien: string; d: number; lado: number; frente: number; giro?: number; alza?: number };
/** Volver a ver lo andado. `s`: por dónde va, de los `pasos` de la historia; `van`, los km de cada uno ahí; `t`: segundos desde que
 *  se le ha dado; `de` y `e`: desde dónde llega la cámara, y hace cuánto; `mira`, cómo está (de alto, en metros de verdad). `corre`:
 *  se está pintando. `rueda`: lo que falta por acercar, a un punto de la pantalla o a quien se sigue. */
type Vuelo = { h: Historia; s: number; va: boolean; t: number; van: Record<string, number>; de: Camara; e: number; mira?: Camara; mano?: Mano; rueda?: { resto: number; x?: number; y?: number }; corre: boolean; queda: number; dicho: number };
/** `alto`: en la ventana, para mover la página; lo demás, en el mapa. */
type Dedo = { x: number; y: number; alto: number };
type Gesto = { en: Map<number, Dedo>; movido: boolean; modo?: "gira" | "dos" | "tumba"; ancla?: P3; de?: [Dedo, Dedo]; /** Lo girado y lo tumbado desde que se ha tocado. */ giro: number; alza: number };

const GRADO = Math.PI / 180;
/** Lo tumbada que va la cámara: con la ruta entera, cerca de alguien y al recorrerla. */
const ALZA = { entera: 50 * GRADO, cerca: 27 * GRADO, vuelo: 24 * GRADO };
/** El hueco que se deja alrededor: arriba van las caras, y a la derecha, los botones. */
const MARGEN: Margen = { arriba: 92, abajo: 62, izq: 64, der: 90 };
const mezcla = (a: number, b: number, t: number) => a + (b - a) * t;

/** De un color de la página («var(--cardio)», «#e6b8ff») a los tres números de la gráfica. */
function color(c: string): V3 {
  const s = document.createElement("i");
  s.style.color = c;
  document.body.append(s);
  const n = getComputedStyle(s).color.match(/[\d.]+/g)!.map(Number);
  s.remove();
  return [n[0] / 255, n[1] / 255, n[2] / 255];
}
/** `tema`: el cielo, con los colores del tema, y no a la luz del día. */
function colores(tema: boolean): Colores {
  const [suelo, hondo, zona, letra, vivo] = ["--floor", "--deep", "--zone", "--paint", "--cardio"].map((x) => color(`var(${x})`));
  const m = (a: V3, b: V3, t: number) => a.map((x, i) => mezcla(x, b[i], t)) as V3;
  return {
    bajo: m(zona, vivo, 0.2), medio: m(zona, letra, 0.3), alto: m(zona, letra, 0.88), linea: hondo, borde: hondo, resto: letra,
    ...(tema ? { mar: m(hondo, zona, 0.35), aire: m(suelo, letra, 0.16), cielo: hondo } : { mar: [0.09, 0.24, 0.4], aire: [0.7, 0.8, 0.9], cielo: [0.27, 0.48, 0.75] }),
  };
}

/** De una cámara a otra. Lo alto se mezcla en metros de verdad, que lo que se levanta el terreno cambia con la distancia. */
function entre(a: Camara, b: Camara, t: number, salto = 0): Camara {
  const d = Math.exp(mezcla(Math.log(a.d), Math.log(b.d), t)) * (1 + salto * Math.sin(Math.PI * t));
  return { x: mezcla(a.x, b.x, t), y: mezcla(a.y, b.y, t), z: mezcla(a.z / realce(a.d), b.z / realce(b.d), t) * realce(d), d, giro: a.giro + vuelta(b.giro - a.giro) * t, alza: mezcla(a.alza, b.alza, t) };
}
const total = (h: Historia) => h.pasos.at(-1)!;
/** Metros por segundo: en un minuto lo que haya, sin ir ni a paso de tortuga ni en cohete. */
const ritmo = (v: Vuelo) => Math.max(70, Math.min(900, (total(v.h) * 1000) / 60));
/** Al volver a verlo, la cámara sigue al que va delante y a los que lleva a menos de estos km. */
const JUNTOS = 5;

/** El mapa en 3D: el terreno de verdad con las mismas vistas que el plano, y la cara de quien anda por él, sobre su sitio.
 *  `plano`: volver al otro. `pasado`: lo andado día a día, para volver a verlo; mientras, `paso` dice por dónde va cada uno. */
export default function Mapa3D({ r, places, heights, gente: todos, cerca, setCerca, vistas, fina, fuera, propia, mira, setMira, enlace, enlaza, plano, pasado, paso }: DelMapa & { plano: () => void; pasado?: Pasado; paso: (km?: Record<string, number>) => void }) {
  const marco = useRef<HTMLDivElement>(null), lienzo = useRef<HTMLCanvasElement>(null), capa = useRef<HTMLDivElement>(null), aguja = useRef<SVGSVGElement>(null);
  const motor = useRef<Motor>(undefined);
  const [falla, setFalla] = useState(!HAY_3D);
  const [listo, setListo] = useState(false);
  const [sobre, setSobre] = useState<Sobre>();
  const [grande, setGrande] = useState(false);
  const [tope, setTope] = useState(false);
  const [elegida, setElegida] = useState(() => localStorage.getItem("mapa-vista-3d") ?? "satelite");
  const vista = vistas.includes(elegida) && VISTAS[elegida] ? elegida : "relieve";
  // El relieve y los mapas dibujados aquí van con los colores del tema: el cielo, también.
  const deTema = vista === "relieve" || (fuera && vista !== "satelite");
  const [pista, setPista] = useState(() => Number(localStorage.getItem("mapa-3d-pista") ?? 0) < 3);
  const [pasa, setPasa] = useState<{ h: Historia; s: number; va: boolean; mano: boolean }>();
  const vuelo = useRef<Vuelo>(undefined);

  // La ruta no cambia mientras se ve (la página pone otro mapa si cambia): se cuenta una vez.
  const len = r.stops.at(-1)![1];
  const c = useMemo(() => centro(r.legs.flat()), [r.id]);
  const via: Camino = useMemo(() => camino(r.legs, r.stops, c), [r.id]);
  const puntos = useMemo(() => puntosDe(r, places), [r.id, places.length]);
  const km = todos[0].km;
  const andado = useAndado(r.id, km);
  const gente = todos.map((x) => ({ ...x, km: Math.min(len, x.id === "yo" ? andado : x.km) }));
  /** Lo último de lo que usan los gestos y los fotogramas, que no esperan a que se pinte la página. */
  const vivo = useRef({ gente, mira, cerca, listo });
  vivo.current = { gente, mira, cerca, listo };
  const minimo = vista === "satelite" && fuera ? 2400 : fina && !fuera ? 420 : 750;

  // ---------- Adónde mirar ----------
  /** Los puntos de un tramo, con su altura: la del perfil, que está desde el principio. */
  const tramo = (a: number, b: number, d: number) =>
    Array.from({ length: 81 }, (_, i): P3 => {
      const k = mezcla(a, b, i / 80), [x, y] = enCamino(via, k);
      return [x, y, (alturaEn(heights, k) ?? 0) * realce(d)];
    });
  /** Encuadra un tramo de la ruta. Lo que se levanta el terreno depende de lo lejos que se quede: por eso, dos veces. */
  const aTramo = (a: number, b: number, giro: number, alza: number, cerca = 1500): Camara => {
    const [w, h] = [lienzo.current?.clientWidth || 800, lienzo.current?.clientHeight || 500];
    const m = w < 520 ? { ...MARGEN, izq: 26, der: 66 } : MARGEN;
    const uno = encuadra(tramo(a, b, 20000), w, h, m, giro, alza, cerca);
    return encuadra(tramo(a, b, uno.d), w, h, m, giro, alza, cerca);
  };
  /** La ruta entera, con el norte arriba si se ve bien así; si no, girada para que quede más cerca. */
  const entera = useRef<Camara>(undefined);
  const aEntera = () => {
    const l = [0, -30, 30, -60, 60].map((g) => ({ g, v: aTramo(0, len, g * GRADO, ALZA.entera) }));
    const pega = (x: (typeof l)[number]) => x.v.d * (1 + Math.abs(x.g) / 220);
    return (entera.current = l.reduce((a, b) => (pega(b) < pega(a) * 0.97 ? b : a)).v);
  };
  /** Detrás de alguien, un poco de lado, mirando hacia donde va. */
  const aUno = (k: number): Camara => {
    const [x, y] = enCamino(via, k), d = Math.max(3200, minimo);
    return { x, y, z: (alturaEn(heights, k) ?? 0) * realce(d), d, giro: rumbo(via, k, 0.3, 1.5) + 22 * GRADO, alza: ALZA.cerca };
  };
  const aTodos = (): Camara => {
    const l = vivo.current.gente.map((g) => g.km), [a, b] = [Math.min(...l), Math.max(...l)];
    return b - a < 1.5 ? aUno((a + b) / 2) : aTramo(a, b, (entera.current ?? aEntera()).giro, 38 * GRADO, 3500);
  };
  const aQuien = (q: string) => (q === "todos" ? aTodos() : q && q !== "mano" ? aUno(vivo.current.gente.find((g) => g.id === q)?.km ?? km) : aEntera());

  // ---------- Mover la cámara ----------
  /** Que el ojo no se meta en el suelo. */
  const libra = (m: Motor, v: Camara) => {
    for (; v.alza < 1.5; v.alza += 0.025) {
      const { en } = ojo(v, 100, 100);
      if (en[2] > m.alturas.en(en[0], en[1]) * realce(v.d) + Math.max(25, v.d * 0.04)) break;
    }
    return v;
  };
  /** Ya se ha movido: la entrada, si no había empezado, no le quita el sitio. */
  const tocado = useRef(false);
  const vuela = (a: Camara, ms = 1300) => {
    const m = motor.current;
    if (!m) return;
    tocado.current = true;
    setSobre(undefined);
    const de = { ...m.camara };
    if (quieto()) {
      m.camara = libra(m, { ...a });
      return m.anda();
    }
    // Si es lejos, se levanta para ir y vuelve a bajar.
    const salto = Math.min(1.5, Math.max(0, Math.hypot(a.x - de.x, a.y - de.y) / Math.max(a.d, de.d) - 0.8) * 0.5);
    let t = 0;
    m.anda((dt) => {
      t = Math.min(1, t + (dt * 1000) / ms);
      m.camara = libra(m, entre(de, a, (1 - Math.cos(Math.PI * t)) / 2, salto));
      return t < 1;
    });
  };
  /** Lo que queda en el centro de la pantalla pasa a ser a lo que mira, sin que se mueva nada. */
  const asienta = (m: Motor) => {
    const o = m.ojo, p = m.bajo(o.w / 2, o.h / 2, o);
    if (p) m.camara = { ...m.camara, x: p[0], y: p[1], z: p[2], d: Math.hypot(p[0] - o.en[0], p[1] - o.en[1], p[2] - o.en[2]) };
  };
  const avisado = useRef(0);
  /** Lo ha movido la persona: el terreno enseña los kilómetros que se ven aquí. `ya`: ha terminado. */
  const avisa = (ya: boolean) => {
    const m = motor.current;
    if (!m || (!ya && performance.now() - avisado.current < 90)) return;
    avisado.current = performance.now();
    setTope(m.camara.d <= minimo * 1.02);
    if (m.camara.d >= (entera.current?.d ?? Infinity) * 0.97) {
      if (ya) setCerca("");
      return enlaza([0, len], "mapa");
    }
    setCerca("mano");
    const o = m.ojo, l: number[] = [];
    for (let i = 0; i <= 400; i++) {
      const k = (len * i) / 400, [x, y] = enCamino(via, k), [a, b, z] = enPantalla(o, [x, y, m.suelo(x, y)]);
      if (z > 0 && z < m.camara.d * 2.5 && a > 0 && a < o.w && b > 0 && b < o.h) l.push(k);
    }
    if (l.length) enlaza([l[0], l.at(-1)!], "mapa");
  };
  /** Cuanto más cerca, más tumbada: de lejos se ve la ruta, y de cerca, los montes. Hasta que se tumba a mano. */
  const aMano = useRef(false);
  const alzaEn = (d: number) => (aMano.current ? 0 : mezcla(30 * GRADO, ALZA.entera, suave(Math.log(3000), Math.log(Math.max(9000, entera.current?.d ?? 9000)), Math.log(d))));
  /** Más cerca (f < 1) o más lejos, dejando quieto un punto del suelo. */
  const acerca = (m: Motor, f: number, p: P3) => {
    const v = m.camara, d = Math.max(minimo, Math.min((entera.current?.d ?? 1e6) * 1.05, v.d * f));
    f = d / v.d;
    m.camara = libra(m, { ...v, d, alza: Math.max(0.14, v.alza + alzaEn(d) - alzaEn(v.d)), x: p[0] + (v.x - p[0]) * f, y: p[1] + (v.y - p[1]) * f, z: (p[2] / realce(v.d)) * realce(d) + (v.z - p[2]) * f });
  };
  /** Hasta dónde se puede llevar: la ruta y un poco más. */
  const lados = useMemo(() => {
    const [x0, x1, y0, y1] = [Math.min(...via.x), Math.max(...via.x), Math.min(...via.y), Math.max(...via.y)];
    const m = Math.max(6000, Math.min(25000, 0.3 * Math.hypot(x1 - x0, y1 - y0)));
    return [x0 - m, x1 + m, y0 - m, y1 + m];
  }, [via]);
  /** Lo mueve de modo que un punto del suelo quede donde está el dedo. */
  const lleva = (m: Motor, p: P3, x: number, y: number) => {
    const o = m.ojo, q = rayo(o, x, y), t = (p[2] - o.en[2]) / q[2], v = m.camara, [x0, x1, y0, y1] = lados;
    if (q[2] > -0.01 || t > v.d * 6) return;
    m.camara = libra(m, { ...v, x: Math.max(x0, Math.min(x1, v.x + p[0] - o.en[0] - q[0] * t)), y: Math.max(y0, Math.min(y1, v.y + p[1] - o.en[1] - q[1] * t)) });
  };
  /** Lo gira alrededor de `p`, o de lo que se mira, y lo tumba o lo levanta. */
  const gira = (m: Motor, giro: number, alza: number, p?: P3) => {
    if (alza) aMano.current = true;
    const v = m.camara, [s, k] = [Math.sin(giro), Math.cos(giro)], [px, py] = p ?? [v.x, v.y], [dx, dy] = [v.x - px, v.y - py];
    m.camara = libra(m, { ...v, giro: v.giro + giro, alza: Math.max(0.14, Math.min(1.5, v.alza + alza)), x: px + dx * k + dy * s, y: py - dx * s + dy * k });
  };
  /** Los botones de más y menos. */
  const zoom = (f: number) => {
    const v = motor.current?.camara;
    if (!v) return;
    if (vuelo.current) return rueda3d(motor.current!, vuelo.current, Math.log(f));
    const d = Math.max(minimo, v.d * f);
    if (d >= (entera.current?.d ?? 1e6) * 0.97) return setCerca("");
    vuela({ ...v, d, z: (v.z / realce(v.d)) * realce(d), alza: Math.max(0.14, v.alza + alzaEn(d) - alzaEn(v.d)) }, 500);
    setCerca("mano");
    setTimeout(() => avisa(true), 560);
  };

  // ---------- Volver a ver lo andado ----------
  const para = () => {
    if (!vuelo.current) return;
    vuelo.current = undefined;
    setPasa(undefined);
    paso(undefined);
  };
  const corre = (m: Motor, v: Vuelo, queda = 1.2) => {
    v.queda = Math.max(v.queda, queda);
    if (v.corre) return;
    v.corre = true;
    m.anda(pasea);
  };
  /** A quién se sigue: al que está más cerca, en la pantalla, de lo que se señala (o del centro); si hay duda, a mí. El de antes,
   *  mientras siga por ahí. */
  const aQuienSigue = (m: Motor, v: Vuelo, x?: number, y?: number) => {
    const o = m.ojo, lejos = (id: string) => {
      const [a, b] = enCamino(via, v.van[id]), s = enPantalla(o, [a, b, m.suelo(a, b)]);
      return s[2] > 0 ? Math.hypot(s[0] - (x ?? o.w / 2), s[1] - (y ?? o.h / 2)) * (id === "yo" ? 0.5 : 1) : 1e6 + Math.hypot(m.camara.x - a, m.camara.y - b);
    };
    const q = Object.keys(v.van).reduce((a, b) => (lejos(b) < lejos(a) - 0.5 ? b : a));
    return v.mano && lejos(v.mano.quien) < lejos(q) + 60 ? v.mano.quien : q;
  };
  /** Se ha movido la cámara sin pararlo: desde ahora va con quien se sigue, tal como ha quedado. */
  const toma = (m: Motor, v: Vuelo, giro = false, alza = false, quien = aQuienSigue(m, v)) => {
    const c = m.camara, [x, y] = enCamino(via, v.van[quien]), [dx, dy, s, k] = [c.x - x, c.y - y, Math.sin(c.giro), Math.cos(c.giro)];
    v.mano = { quien, d: c.d, lado: dx * k - dy * s, frente: dx * s + dy * k, giro: giro || v.mano?.giro !== undefined ? c.giro : undefined, alza: alza || v.mano?.alza !== undefined ? c.alza : undefined };
    v.mira = { ...c, z: c.z / realce(c.d) };
    v.e = 9;
    setTope(c.d <= minimo * 1.02);
    corre(m, v);
  };
  /** Seguir a uno; sin decir a quién, otra vez la cámara sola. */
  const sigue = (quien?: string) => {
    const m = motor.current, v = vuelo.current;
    if (!m || !v || (quien && v.van[quien] === undefined)) return;
    v.mano = quien ? { quien, d: Math.max(minimo, Math.min(3200, m.camara.d)), lado: 0, frente: 0 } : undefined;
    [v.mira, v.rueda, v.de, v.e] = [undefined, undefined, { ...m.camara }, 0];
    setSobre(undefined);
    setTope(false);
    corre(m, v, 2.2);
  };
  const rueda3d = (m: Motor, v: Vuelo, mas: number, x?: number, y?: number) => {
    v.rueda = { resto: (v.rueda?.resto ?? 0) + mas, x, y };
    corre(m, v);
  };
  /** Detrás del que va delante y de los que lleva cerca, mirando hacia donde van; o como se haya dejado a mano. `dt` negativo: de golpe. */
  const camaraDe = (m: Motor, v: Vuelo, dt: number): Camara => {
    const a = v.mira, M = v.mano, l = Object.values(v.van), o = m.ojo, k = M ? v.van[M.quien] : Math.max(...l), [px, py] = enCamino(via, k);
    const va = (de: number | undefined, b: number, k: number) => (dt < 0 || de === undefined ? b : de + (b - de) * (1 - Math.exp(-dt * k)));
    const base = Math.max(minimo, Math.min(3200, 900 + ritmo(v) * 4));
    const pts = [...l.filter((q) => q > k - JUNTOS), Math.min(len, k + (0.08 * base) / 1500)].map((q) => enCamino(via, q));
    const [x0, x1, y0, y1] = [Math.min(...pts.map((p) => p[0])), Math.max(...pts.map((p) => p[0])), Math.min(...pts.map((p) => p[1])), Math.max(...pts.map((p) => p[1]))];
    // Lo lejos que hace falta para que quepan: en vertical, más.
    const d = M?.d ?? va(a?.d, Math.max(base, Math.hypot(x1 - x0, y1 - y0) * 0.5 * Math.max(2.4, (2.6 * o.f) / o.w)), 0.9), e = d / 1500;
    const hacia = M?.giro ?? rumbo(via, k, 0.3 * e, 1.1 * e), giro = a ? va(a.giro, a.giro + vuelta(hacia - a.giro), M?.giro === undefined ? 1 : 4) : hacia, [s, q] = [Math.sin(giro), Math.cos(giro)];
    const x = M ? px + M.lado * q + M.frente * s : va(a?.x, (x0 + x1) / 2, 2.5), y = M ? py - M.lado * s + M.frente * q : va(a?.y, (y0 + y1) / 2, 2.5);
    const c: Camara = { x, y, z: va(a?.z, m.alturas.en(x, y), 1.8), d, giro, alza: 0 };
    const con = (alza: number): Camara => ({ ...c, z: c.z * realce(d), alza });
    // Si hay un monte por medio, se mira desde más arriba; de lejos, también.
    let alza = M?.alza ?? mezcla(ALZA.vuelo, ALZA.entera, M ? suave(Math.log(3200), Math.log(Math.max(9000, entera.current?.d ?? 9000)), Math.log(d)) : 0);
    for (; M?.alza === undefined && alza < 1.05; alza += 0.09) {
      const q = ojo(con(alza), 100, 100);
      if (q.en[2] > m.alturas.en(q.en[0], q.en[1]) * realce(d) + 70 && !m.tapado([px, py, m.alturas.en(px, py) * realce(d) + 30], q)) break;
    }
    c.alza = M?.alza ?? va(a?.alza, alza, 1.6);
    v.mira = c;
    return con(c.alza);
  };
  const pasea = (dt: number) => {
    const m = motor.current, v = vuelo.current;
    if (!m || !v) return false;
    const fin = total(v.h);
    v.t += dt;
    v.e += dt;
    if (v.va) {
      v.s = Math.min(fin, v.s + (ritmo(v) * dt * (quieto() ? 1 : suave(0.9, 2.6, v.t))) / 1000);
      v.queda = 1.5;
      if (v.s >= fin) v.va = false;
    } else v.queda -= dt;
    v.van = enHistoria(v.h, v.s).km;
    const a = camaraDe(m, v, dt);
    m.camara = libra(m, v.e < 1.6 && !quieto() ? entre(v.de, a, suave(0, 1.6, v.e)) : a);
    const w = v.rueda;
    if (w) {
      const da = Math.abs(w.resto) < 0.002 || quieto() ? w.resto : w.resto * (1 - Math.exp(-dt * 13)), quien = aQuienSigue(m, v, w.x, w.y), [x, y] = enCamino(via, v.van[quien]);
      w.resto -= da;
      acerca(m, Math.exp(da), w.x === undefined ? [x, y, m.suelo(x, y)] : (m.bajo(w.x, w.y!) ?? [m.camara.x, m.camara.y, m.camara.z]));
      if (!w.resto) v.rueda = undefined;
      toma(m, v, false, false, quien);
    }
    pintaAndado(m);
    v.dicho -= dt;
    if (v.dicho <= 0 || !v.va) {
      v.dicho = m.movil ? 0.25 : 0.12;
      paso(v.van);
      setPasa((p) => (p && p.s === v.s && p.va === v.va && p.h === v.h && p.mano === !!v.mano ? p : { h: v.h, s: v.s, va: v.va, mano: !!v.mano }));
    }
    if (v.va || v.queda > 0) return true;
    v.corre = false;
    // Al acabar, que se vea a todos: también a los que iban más atrás. Si la cámara se ha puesto a mano, se queda como está.
    const l = Object.values(v.van);
    if (v.mano || v.s < fin || Math.min(...l) > Math.max(...l) - JUNTOS) return false;
    vuela(aTodos(), 1800);
    return true;
  };
  /** Con el terreno, desde el principio hasta donde va el primero. */
  const enlazaTodo = (h: Historia) => {
    setCerca("mano");
    enlaza([0, Math.min(len, Math.max(...Object.values(h.km).map((l) => l.at(-1)!)) * 1.04)], "mapa");
  };
  const arranca = (h: Historia, s: number, va = true, mano?: Mano) => {
    const m = motor.current;
    if (!m) return;
    tocado.current = true;
    const v: Vuelo = { h, s, va, t: 0, van: enHistoria(h, s).km, de: { ...m.camara }, e: 0, mano, corre: false, queda: 1.8, dicho: 0 };
    camaraDe(m, v, -1);
    vuelo.current = v;
    setSobre(undefined);
    setMira(undefined);
    setPista(false);
    enlazaTodo(h);
    corre(m, v);
  };
  /** Desde el principio hasta donde va cada uno; dándole otra vez, se para y sigue, y al acabar, vuelve a empezar. */
  const dale = () => {
    const v = vuelo.current, m = motor.current;
    if (v?.va) return void ((v.va = false), (v.queda = 0.5));
    if (m && v && v.s < total(v.h) - 1e-6) return (v.va = true), (v.t = 0.9), corre(m, v);
    arranca(historia(pasado, vivo.current.gente, len), 0);
  };

  const alNorte = () => {
    const m = motor.current, v = vuelo.current;
    if (!m) return;
    if (!v) return vuela({ ...m.camara, giro: 0 }, 600);
    toma(m, v, true);
    v.mano!.giro = 0;
    corre(m, v, 2);
  };

  // ---------- Lo que va encima: caras y nombres ----------
  const lado = useRef(new Map<string, number>()), anchos = useRef(new Map<string, number>());
  const caras = useRef(new Map<string, [number, number]>());
  /** Dónde tiene cada uno la cara, respecto a su punto: el sitio, y lo que lleva andado hacia él. */
  const puesto = useRef(new Map<string, { n: number; x: number; y: number }>());
  const coloca = (o: Ojo) => {
    const m = motor.current, e = capa.current;
    if (!m || !e) return;
    const { gente, mira, listo } = vivo.current;
    if (!listo && m.listo) setListo(true);
    if (aguja.current) aguja.current.style.transform = `rotate(${-m.camara.giro / GRADO}deg)`;
    const en = (k: number) => {
      const [x, y] = enCamino(via, k), p: P3 = [x, y, m.suelo(x, y) + 3];
      return { p, s: enPantalla(o, p) };
    };
    const fuera = (s: P3, por = 0) => s[2] <= 0 || s[0] < -por || s[0] > o.w + por || s[1] < -por || s[1] > o.h + por;
    const mueve = (h: HTMLElement, x: number, y: number) => void (h.style.transform = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px)`);
    // Lo que ya está cogido (izquierda, arriba, ancho y alto): los botones y, después, las caras y los nombres.
    const botones = [[0, 0, 46 * (vistas.length + 2) + 14, 60], [o.w - 60, 0, 60, 240], [0, o.h - 62, vuelo.current ? o.w : 64, 62]], cogido = [...botones];
    const cabe = (a: number[]) => a[0] > 4 && a[0] + a[2] < o.w - 4 && a[1] > 2 && a[1] + a[3] < o.h - 2 && cogido.every((b) => a[0] > b[0] + b[2] || a[0] + a[2] < b[0] || a[1] > b[1] + b[3] || a[1] + a[3] < b[1]);

    // La gente, de delante a atrás: un punto en su sitio y la cara por encima, con su raya.
    caras.current.clear();
    const puestas: { cx: number; cy: number }[] = [];
    const lista = gente.map((g) => ({ g, k: vuelo.current?.van[g.id] ?? g.km })).map((x) => ({ ...x, ...en(x.k) })).sort((a, b) => a.s[2] - b.s[2]);
    // El sitio para la cara, primero a mí.
    for (const [i, { g, p, s }] of [...lista.entries()].sort((a, b) => Number(b[1].g.id === "yo") - Number(a[1].g.id === "yo"))) {
      const h = e.querySelector<HTMLElement>(`[data-quien="${CSS.escape(g.id)}"]`);
      if (!h) continue;
      h.hidden = fuera(s, 30);
      if (h.hidden) {
        puesto.current.delete(g.id);
        continue;
      }
      // De cerca, más alta: que se vea el camino que tiene por delante.
      const alto = 48 + 30 * (1 - suave(3000, 12000, s[2]));
      // Si ahí ya hay otra o un botón, a los lados, más arriba o a su altura, donde quepa. Y si no estorba, donde estaba.
      const sitios = [[0, 0], [-46, 6], [46, 6], [-24, -46], [24, -46], [-70, -40], [70, -40], [0, -92], [-48, alto - 4], [48, alto - 4]].map(([a, b]) => [s[0] + a, s[1] - alto + b]);
      const libre = (c: number[]) => puestas.every((q) => Math.abs(q.cx - c[0]) > 42 || Math.abs(q.cy - c[1]) > 44);
      const bien = (c: number[]) => libre(c) && c[1] > 40 && c[0] > 22 && c[0] < o.w - 22 && botones.every((b) => c[0] + 20 < b[0] || c[0] - 20 > b[0] + b[2] || c[1] + 20 < b[1] || c[1] - 36 > b[1] + b[3]);
      const antes = puesto.current.get(g.id), orden = sitios.map((c, n) => ({ c, n }));
      const { c: [ax, ay], n } = orden.find(({ c, n }) => (!n || (vuelo.current && n === antes?.n)) && bien(c)) ?? orden.find(({ c }) => bien(c)) ?? orden.find(({ c }) => libre(c)) ?? orden[0];
      // Va hacia su sitio poco a poco, que no salte al adelantarse unos a otros.
      const pone = { n, x: ax - s[0], y: ay - s[1] };
      if (antes && !quieto()) {
        [pone.x, pone.y] = [mezcla(antes.x, pone.x, 0.2), mezcla(antes.y, pone.y, 0.2)];
        if (Math.hypot(pone.x + s[0] - ax, pone.y + s[1] - ay) > 0.6) m.pide();
        else [pone.x, pone.y] = [ax - s[0], ay - s[1]];
      }
      puesto.current.set(g.id, pone);
      const [cx, cy] = [s[0] + pone.x, s[1] + pone.y];
      puestas.push({ cx: ax, cy: ay });
      caras.current.set(g.id, [cx, cy]);
      mueve(h, s[0], s[1]);
      h.style.zIndex = String(200 - i);
      h.style.setProperty("--cx", `${(cx - s[0]).toFixed(1)}px`);
      h.style.setProperty("--cy", `${(cy - s[1]).toFixed(1)}px`);
      h.style.setProperty("--palo", `${Math.hypot(cx - s[0], cy - s[1]).toFixed(1)}px`);
      h.style.setProperty("--tuerce", `${Math.atan2(cx - s[0], s[1] - cy).toFixed(3)}rad`);
      h.classList.toggle("tapado", !vuelo.current && m.tapado(p, o));
      cogido.push([cx - 26, cy - 42, 52, 64], [s[0] - 6, cy, 12, s[1] - cy + 6]);
    }
    // Las paradas y, donde quepan, los pueblos de paso.
    const sitios = [...e.querySelectorAll<HTMLElement>("[data-sitio]")].sort((a, b) => Number(b.dataset.parada) - Number(a.dataset.parada));
    for (const h of sitios) {
      const { p, s } = en(Number(h.dataset.sitio));
      h.hidden = fuera(s) || s[2] > Math.max(30000, m.camara.d * 3) || m.tapado(p, o);
      if (h.hidden) continue;
      mueve(h, s[0], s[1]);
      h.style.zIndex = String(Math.max(1, 100 - Math.round((s[2] / m.camara.d) * 20)));
      const n = h.dataset.n!, letra = h.querySelector<HTMLElement>("b")!, al = h.dataset.parada === "1" ? 24 : 20;
      if (!anchos.current.get(n)) {
        letra.hidden = false;
        anchos.current.set(n, letra.offsetWidth);
      }
      const w = anchos.current.get(n)!;
      const donde = [[s[0] + 10, s[1] - al / 2, w, al], [s[0] - 10 - w, s[1] - al / 2, w, al], [s[0] - w / 2, s[1] - al - 9, w, al], [s[0] - w / 2, s[1] + 9, w, al]];
      // El lado que tenía, si aún cabe: que no salten al moverlo.
      const cual = [lado.current.get(n) ?? 0, 0, 1, 2, 3].find((i) => cabe(donde[i]));
      letra.hidden = cual === undefined;
      if (cual === undefined) continue;
      lado.current.set(n, cual);
      cogido.push(donde[cual]);
      h.dataset.lado = String(cual);
    }
    const dedo = e.querySelector<HTMLElement>(".mira3d")!, d = mira === undefined || vuelo.current ? undefined : en(mira).s;
    dedo.hidden = !d || fuera(d);
    if (d) mueve(dedo, d[0], d[1]);
  };
  const pone = useRef(coloca);
  pone.current = coloca;

  /** Hasta dónde llega el color de cada uno: al volver a verlo, va creciendo. */
  const tinta = useRef(new Map<string, V3>());
  const pintaAndado = (m: Motor) => {
    m.gente = vivo.current.gente.map((g) => {
      if (!tinta.current.has(g.color)) tinta.current.set(g.color, color(g.color));
      return { km: vuelo.current?.van[g.id] ?? g.km, color: tinta.current.get(g.color)! };
    });
  };

  // ---------- Encenderlo ----------
  useEffect(() => {
    if (falla) return;
    let m: Motor;
    try {
      m = motor.current = new Motor(lienzo.current!, SITIO, c, via);
    } catch (e) {
      console.warn("Mapa en 3D no disponible:", e);
      return setFalla(true);
    }
    if (import.meta.env.DEV) Object.assign(window, { motor3d: m });
    m.colores = colores(deTema);
    m.pintado = (o) => pone.current(o);
    aEntera();
    const destino = () => (cerca === "mano" && enlace ? aTramo(...enlace.k, entera.current!.giro, ALZA.entera) : aQuien(cerca));
    m.camara = destino();
    // Empieza como el plano, visto desde arriba, y en cuanto hay terreno se va tumbando.
    let espera = 0;
    tocado.current = false;
    if (!quieto()) {
      m.camara = { ...m.camara, giro: 0, alza: 1.45, d: m.camara.d * 1.05 };
      const t0 = performance.now();
      const mira = () => {
        if (tocado.current) return;
        if (m.listo || performance.now() - t0 > 2500) vuela(destino(), 1700);
        else espera = window.setTimeout(mira, 60);
      };
      espera = window.setTimeout(mira, 250);
    }
    const o = new ResizeObserver(() => {
      // Con la ruta entera, que siga entrando toda.
      const v = aEntera();
      if (vivo.current.cerca === "" && !vuelo.current && !m.mueve && vivo.current.listo) m.camara = v;
      m.pide();
    });
    o.observe(lienzo.current!);
    return () => (clearTimeout(espera), o.disconnect(), m.cierra(), void (motor.current = undefined));
  }, [falla]);
  useEffect(() => {
    const m = motor.current;
    if (!m) return;
    m.colores = colores(deTema);
    m.ponCapa(vista === "relieve" ? { modo: 2, max: 14 } : { modo: vista === "satelite" ? 0 : 1, max: masFino(vista, fuera, fina), svg: fuera && vista !== "satelite", url: (id) => cuadroDe(vista, id, fuera, r.id, propia?.rev) });
  }, [vista, falla]);
  // Lo que cambia sin tocar la cámara: por dónde va cada uno y lo que se señala.
  useEffect(() => {
    const m = motor.current;
    if (!m) return;
    pintaAndado(m);
    m.pide();
  });
  const primera = useRef(true);
  useEffect(() => {
    if (primera.current) return void (primera.current = false);
    if (cerca === "mano") return;
    // Elegir a alguien mientras se vuelve a ver: se le sigue, sin pararlo.
    if (vuelo.current) return sigue(cerca && cerca !== "todos" ? cerca : undefined), enlazaTodo(vuelo.current.h);
    setTope(false);
    aMano.current = false;
    vuela(aQuien(cerca));
  }, [cerca]);
  const visto = useRef(enlace?.n);
  useEffect(() => {
    if (enlace?.de !== "perfil" || enlace.n === visto.current || !motor.current || vuelo.current) return;
    const [a, b] = enlace.k, v = motor.current.camara;
    if (b - a >= len - 1e-6) return vuela(aEntera(), 700);
    // Sin cambiar desde dónde se estaba mirando.
    const t = aTramo(a, b, v.giro, Math.max(v.alza, 0.5));
    vuela(aMano.current ? t : aTramo(a, b, v.giro, alzaEn(t.d)), 350);
    setCerca("mano");
  }, [enlace?.n]);
  useEffect(() => {
    if (!pista || !listo) return;
    localStorage.setItem("mapa-3d-pista", String(Number(localStorage.getItem("mapa-3d-pista") ?? 0) + 1));
    const t = setTimeout(() => setPista(false), 7000);
    return () => clearTimeout(t);
  }, [listo]);

  // ---------- En grande ----------
  useAtras(grande, () => setGrande(false));
  useEffect(() => {
    if (!grande) return;
    const t = (e: KeyboardEvent) => void (e.key === "Escape" && setGrande(false));
    addEventListener("keydown", t);
    document.documentElement.classList.add("mapa-grande");
    return () => (removeEventListener("keydown", t), document.documentElement.classList.remove("mapa-grande"));
  }, [grande]);

  // ---------- Los gestos ----------
  const g = useRef<Gesto>({ en: new Map(), movido: false, giro: 0, alza: 0 });
  const sitio = (e: { clientX: number; clientY: number }): Dedo => {
    const q = lienzo.current!.getBoundingClientRect();
    return { x: e.clientX - q.left, y: e.clientY - q.top, alto: e.clientY };
  };
  /** Con la ruta entera, la rueda hacia abajo y un dedo mueven la página, como en el mapa plano. */
  const deLaPagina = () => vivo.current.cerca === "" && !vuelo.current && !grande;
  const rueda = useRef<{ resto: number; p?: P3; x: number; y: number }>(undefined);
  const alRodar = useRef<(e: WheelEvent) => void>(undefined);
  alRodar.current = (e) => {
    const m = motor.current;
    if (!m || (e.deltaY > 0 && deLaPagina())) return;
    e.preventDefault();
    tocado.current = true;
    setSobre(undefined);
    const { x, y } = sitio(e), p = m.bajo(x, y);
    const mas = Math.max(-150, Math.min(150, e.deltaMode ? e.deltaY * 33 : e.deltaY)) * 0.0021;
    if (vuelo.current) return rueda3d(m, vuelo.current, mas, x, y);
    if (rueda.current && m.mueve) return void Object.assign(rueda.current, { resto: rueda.current.resto + mas, p, x, y });
    const s = (rueda.current = { resto: mas, p, x, y } as NonNullable<typeof rueda.current>);
    // Va llegando poco a poco, que la rueda da saltos.
    m.anda((dt) => {
      const da = Math.abs(s.resto) < 0.002 || quieto() ? s.resto : s.resto * (1 - Math.exp(-dt * 13));
      s.resto -= da;
      acerca(m, Math.exp(da), s.p ?? [m.camara.x, m.camara.y, m.camara.z]);
      // Lo que se señala, debajo del ratón.
      if (s.p) lleva(m, (s.p = [s.p[0], s.p[1], m.suelo(s.p[0], s.p[1])]), s.x, s.y);
      if (!s.resto) (rueda.current = undefined), asienta(m);
      avisa(!s.resto);
      return !!s.resto;
    });
  };
  useEffect(() => {
    const e = marco.current;
    if (!e) return;
    const w = (e: WheelEvent) => alRodar.current!(e);
    // Con dos dedos, el mapa y no la página: hay que decirlo en cuanto llega el segundo.
    const t = (e: TouchEvent) => void (e.touches.length > 1 && e.cancelable && e.preventDefault());
    e.addEventListener("wheel", w, { passive: false });
    e.addEventListener("touchstart", t, { passive: false });
    e.addEventListener("touchmove", t, { passive: false });
    return () => (e.removeEventListener("wheel", w), e.removeEventListener("touchstart", t), e.removeEventListener("touchmove", t));
  }, [falla]);
  /** El punto del suelo que se ha cogido. */
  const coge = (d: Gesto) => {
    const l = [...d.en.values()];
    d.de = l.length > 1 ? [l[0], l[1]] : undefined;
    d.modo = undefined;
    d.ancla = l.length > 1 ? motor.current?.bajo((l[0].x + l[1].x) / 2, (l[0].y + l[1].y) / 2) : motor.current?.bajo(l[0].x, l[0].y);
  };
  const toca = (e: PE) => {
    const d = g.current;
    if (!motor.current) return;
    if (!d.en.size) [d.movido, d.giro, d.alza] = [false, 0, 0];
    if (!(e.target as Element).closest(".cara3d,.sitio3d")) setSobre(undefined);
    d.en.set(e.pointerId, sitio(e));
    coge(d);
    if (d.en.size === 1 && (e.button === 2 || e.ctrlKey || e.shiftKey)) d.modo = "gira";
    if (e.pointerType !== "mouse") senala(e);
  };
  const arrastra = (e: PE) => {
    const d = g.current, m = motor.current, antes = d.en.get(e.pointerId);
    if (!m) return;
    if (!antes) return void (e.pointerType === "mouse" && senala(e));
    const ahora = sitio(e), dy = ahora.y - antes.y;
    if (!d.movido) {
      if (d.en.size === 1 && Math.hypot(ahora.x - antes.x, dy) < 6) return;
      d.movido = tocado.current = true;
      setMira(undefined);
      setSobre(undefined);
    }
    capa.current!.setPointerCapture(e.pointerId);
    const v = vuelo.current;
    // Si se está moviendo solo, lo que hay ahora debajo de los dedos, y no lo que había al tocar.
    if (v) d.ancla = ((l) => m.bajo(l.reduce((s, q) => s + q.x, 0) / l.length, l.reduce((s, q) => s + q.y, 0) / l.length))([...d.en.values()].slice(0, 2));
    d.en.set(e.pointerId, ahora);
    if (d.en.size === 1 && e.pointerType === "touch" && deLaPagina()) return scrollBy(0, antes.alto - ahora.alto);
    setPista(false);
    if (!v) m.anda();
    const vira = (giro: number, alza: number, p?: P3) => (gira(m, giro, alza, p), (d.giro += giro), (d.alza += alza));
    if (d.en.size === 1) {
      if (d.modo === "gira" || !d.ancla) vira((ahora.x - antes.x) * 0.006, dy * 0.005);
      else lleva(m, d.ancla, ahora.x, ahora.y);
    } else {
      const [a, b] = [...d.en.values()], [a0, b0] = d.de!;
      // Los dos hacia arriba o hacia abajo a la vez, sin separarse: se tumba. Lo demás, acercarse, girar y mover.
      if (!d.modo) {
        const [ya, yb] = [a.y - a0.y, b.y - b0.y], abre = Math.abs(Math.hypot(a.x - b.x, a.y - b.y) - Math.hypot(a0.x - b0.x, a0.y - b0.y));
        if (Math.max(Math.abs(ya), Math.abs(yb), abre) < 9) return;
        d.modo = ya * yb > 0 && Math.min(Math.abs(ya), Math.abs(yb)) > 4 && abre < 12 ? "tumba" : "dos";
      }
      if (d.modo === "tumba") vira(0, dy * 0.004);
      else {
        const otro = [...d.en].find(([id]) => id !== e.pointerId)![1], p = d.ancla ?? ([m.camara.x, m.camara.y, m.camara.z] as P3);
        const lejos = (q: Dedo) => Math.max(24, Math.hypot(q.x - otro.x, q.y - otro.y)), hacia = (q: Dedo) => Math.atan2(q.y - otro.y, q.x - otro.x);
        acerca(m, lejos(antes) / lejos(ahora), p);
        vira(-vuelta(hacia(ahora) - hacia(antes)), 0, p);
        if (d.ancla) lleva(m, (d.ancla = [p[0], p[1], m.suelo(p[0], p[1])]), (a.x + b.x) / 2, (a.y + b.y) / 2);
      }
    }
    // Al pellizcar siempre se gira un poco: no cuenta hasta que se nota.
    if (v) return toma(m, v, Math.abs(d.giro) > 0.14, Math.abs(d.alza) > 0.05);
    avisa(false);
  };
  const suelta = (e: PE) => {
    const d = g.current;
    if (!d.en.delete(e.pointerId)) return;
    if (d.en.size) return coge(d);
    if (d.movido && motor.current && !deLaPagina()) {
      asienta(motor.current);
      motor.current.pide();
      if (vuelo.current) toma(motor.current, vuelo.current);
      else avisa(true);
    }
    // Después del clic con que acaba el arrastre, que no cuenta.
    setTimeout(() => (d.movido = d.en.size > 0 && d.movido));
  };
  /** Señalar el camino: el kilómetro más cercano, si pasa por ahí. */
  const senalado = useRef(false);
  const deja = () => senalado.current && ((senalado.current = false), setMira(undefined));
  const senala = (e: PE) => {
    const m = motor.current;
    if (!m || vuelo.current) return;
    const { x, y } = sitio(e), o = m.ojo;
    const lejos = (k: number) => {
      const [a, b] = enCamino(via, k), s = enPantalla(o, [a, b, m.suelo(a, b) + 3]);
      return s[2] > 0 ? Math.hypot(s[0] - x, s[1] - y) : Infinity;
    };
    // Primero a bulto y luego fino: en las rutas largas hay casi medio kilómetro de un punto a otro.
    const busca = (a: number, b: number, n: number) => {
      let [mejor, d] = [a, Infinity];
      for (let i = 0; i <= n; i++) {
        const k = mezcla(a, b, i / n), l = lejos(k);
        if (l < d) [mejor, d] = [k, l];
      }
      return { k: mejor, d };
    };
    const uno = busca(0, len, 400).k, dos = busca(Math.max(0, uno - len / 400), Math.min(len, uno + len / 400), 40), i = indice(via, dos.k);
    if (dos.d > (e.pointerType === "mouse" ? 14 : 24) || m.tapado([via.x[i], via.y[i], m.suelo(via.x[i], via.y[i]) + 10], o)) return void deja();
    senalado.current = true;
    setMira(dos.k);
  };
  /** Su globo, al pasar el ratón o al tocarlo. `de`: una persona, que lo tiene en la cara; mientras se mueven, tocarla es seguirla. */
  const pasaPor = (x: Omit<Sobre, "x" | "y">, de?: string) => {
    const pon = (e: PE | ME) => {
      if (de && vuelo.current) return void (e.type === "click" && sigue(de));
      const q = capa.current!.getBoundingClientRect(), b = (e.currentTarget as Element).getBoundingClientRect(), f = de && caras.current.get(de);
      setSobre({ ...x, x: f ? f[0] : b.left + b.width / 2 - q.left, y: f ? f[1] - 16 : b.top + b.height / 2 - q.top });
    };
    return { onPointerEnter: (e: PE) => void (e.pointerType === "mouse" && !g.current.en.size && pon(e)), onPointerLeave: (e: PE) => void (e.pointerType === "mouse" && setSobre(undefined)), onClick: pon };
  };

  if (falla)
    return <div className="mapa-caja"><div className="mapa sin-3d"><p>Este dispositivo no puede enseñar el mapa en 3D.</p><button className="go b" onClick={plano}>Volver al mapa plano</button></div></div>;
  // Mientras se vuelve a ver, por dónde iba yo; y quién iba delante.
  const antes = pasa && enHistoria(pasa.h, pasa.s), voy = antes?.km.yo ?? km;
  const sig = puntos.find((p) => p.parada && p.k > voy)?.n;
  const luego = puntos.find((p) => p.k > voy + 0.02);
  const primero = antes && todos.reduce((a, b) => ((antes.km[b.id] ?? 0) > (antes.km[a.id] ?? 0) + 0.005 ? b : a));
  const nuevo = todos.every((x) => x.km < 0.3);
  const boton = (t: string, haz: () => void, dibujo: ReactNode, mas: object = {}) => <button aria-label={t} title={t} onClick={haz} {...mas}>{dibujo}</button>;
  const trazo = { fill: "none", stroke: "currentColor", strokeWidth: 2, strokeLinecap: "round", strokeLinejoin: "round", "aria-hidden": true } as const;
  return (
    <div ref={marco} className={`mapa-caja en-3d ${grande ? "grande" : ""}`}>
      <canvas ref={lienzo} className="mapa" role="img" aria-label={`Mapa en 3D de ${r.name}: vas por el kilómetro ${num(km)}`} />
      <div ref={capa} className={`capa3d ${cerca === "" && !pasa ? "" : "cerca"} ${listo ? "listo" : ""}`} onPointerDown={toca} onPointerMove={arrastra} onPointerUp={suelta} onPointerCancel={suelta} onLostPointerCapture={(e) => e.target === e.currentTarget && suelta(e)} onPointerLeave={(e) => void (e.pointerType === "mouse" && !g.current.en.size && deja())} onClickCapture={(e) => g.current.movido && e.stopPropagation()} onContextMenu={(e) => e.preventDefault()}>
        {puntos.map((p, i) => (
          <span key={`${i}-${p.n}`} hidden className={`sitio3d ${p.parada ? "parada" : ""} ${p.n === sig ? "siguiente" : ""} ${voy >= p.k ? "hecha" : ""} ${p.parada && p.k === len ? "fin" : ""}`} data-sitio={p.k} data-n={p.n} data-parada={p.parada ? 1 : 0} {...pasaPor({ n: p.n, k: p.k, parada: p.parada })}><i /><b>{p.n}</b></span>
        ))}
        {gente.map((x) => (
          <span key={x.id} hidden className="anda3d" data-quien={x.id} style={{ "--c": x.color } as CSSProperties}>
            <i /><u />
            <span className="cara3d" {...pasaPor({ n: x.nombre, k: x.km, parada: false, ...(x.id === "yo" ? { yo: true } : { otro: lugar(r.stops, x.km) }) }, x.id)}><b>{x.nombre}</b><Avatar icono={x.icono} color={x.color} /></span>
          </span>
        ))}
        <i className="mira3d" hidden />
      </div>
      {!listo ? <p className="aviso3d">Preparando el terreno…</p> : pista && !pasa && <p className="aviso3d pista">{matchMedia("(pointer: coarse)").matches ? "Con dos dedos te acercas, lo giras y lo tumbas" : "Arrastra para moverlo, acércate con la rueda y gíralo con el botón derecho"}</p>}
      {sobre && <Globo s={sobre} km={km} h={heights} vista={{ x: 0, y: 0, w: lienzo.current?.clientWidth || 1, h: lienzo.current?.clientHeight || 1 }} />}
      <div className="fondos" role="group" aria-label="Vista del mapa">
        {["relieve", ...vistas].map((v) => VISTAS[v] && <button key={v} aria-label={VISTAS[v]} title={VISTAS[v]} aria-pressed={v === vista} onClick={() => (localStorage.setItem("mapa-vista-3d", v), setElegida(v))}><svg viewBox="0 0 24 24" width="22" height="22" {...trazo} strokeWidth="1.8">{ICONOS[v]}</svg></button>)}
        <Boton3D en cambia={plano} />
      </div>
      <div className="zoom">
        {boton("Acercar", () => zoom(0.5), "+", { disabled: tope })}
        {boton("Alejar", () => zoom(2), "−", { disabled: cerca === "" && !pasa })}
        {boton("Poner el norte arriba", alNorte, <svg ref={aguja} viewBox="0 0 24 24" width="24" height="24" aria-hidden><path d="M12 2.500 15.600 12H8.400z" fill="var(--fuerza)" /><path d="M12 21.500 8.400 12h7.200z" fill="currentColor" /></svg>)}
        {(gente.length > 1 || pasa?.mano) && boton(!pasa ? "Acercar a todos" : pasa.mano ? "Volver a la cámara automática" : "Cámara automática", () => (pasa ? sigue() : setCerca(cerca === "todos" ? "" : "todos")), <svg viewBox="0 0 24 24" width="20" height="20" {...trazo}><circle cx="12" cy="7.500" r="3" /><circle cx="5.500" cy="10" r="2.300" /><circle cx="18.500" cy="10" r="2.300" /><path d="M7 20c0-3 2.200-5 5-5s5 2 5 5M1.500 19c0-2.300 1.700-3.800 4-3.800M22.500 19c0-2.300-1.700-3.800-4-3.800" /></svg>, { "aria-pressed": pasa ? !pasa.mano : cerca === "todos" })}
        {boton(grande ? "Volver a la página" : "Verlo en grande", () => setGrande(!grande), <svg viewBox="0 0 20 20" width="18" height="18" {...trazo}><path d={grande ? "M7 3v4H3M13 3v4h4M17 13h-4v4M3 13h4v4" : "M3 7V3h4M13 3h4v4M17 13v4h-4M7 17H3v-4"} /></svg>, { "aria-pressed": grande })}
      </div>
      <div className={`vuelo3d ${pasa ? "abierto" : ""}`}>
        {boton(pasa?.va ? "Parar" : !pasa ? (nuevo ? "Recorrer la ruta" : todos.length > 1 ? "Ver cómo habéis llegado hasta aquí" : "Ver cómo has llegado hasta aquí") : pasa.s < total(pasa.h) - 1e-6 ? "Seguir" : "Volver a empezar", dale, <svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor" aria-hidden><path d={pasa?.va ? "M7 5h3.500v14H7zM13.500 5H17v14h-3.500z" : "M8 5l11.500 7L8 19z"} /></svg>)}
        {pasa && antes && <>
          <input type="range" min={0} max={total(pasa.h)} step={total(pasa.h) / 1000} value={pasa.s} aria-label="Por dónde vais" onChange={(e) => arranca(pasa.h, Number(e.target.value), false, vuelo.current?.mano)} />
          <p>{antes.dia ? <><b>{diaDe(antes.dia).slice(0, 3)} {diaCorto(antes.dia)}</b> · <span>Tú, </span>km {num(voy)}{todos.length > 1 && <span> · {primero!.id === "yo" ? "Vas delante" : `${primero!.nombre} va delante, a ${num(antes.km[primero!.id] - voy)} km`}</span>}</>
            : <><b>km {num(voy)}</b> · {metros(alturaEn(heights, voy) ?? 0)}{luego && <span> · {luego.n}, a {num(luego.k - voy)} km</span>}</>}</p>
          {boton("Dejar de verlo", () => (para(), setCerca("")), <svg viewBox="0 0 24 24" width="20" height="20" {...trazo}><path d="M6 6l12 12M18 6 6 18" /></svg>)}
        </>}
      </div>
    </div>
  );
}
