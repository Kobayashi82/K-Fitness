import { HUESOS, REF, SUELA } from "./huesos";
import { arco, cruz, dot, gira, giro, inv, largo, lleva, NADA, por, type Q, qmez, qq, RAD, recto, res, sum, topa, torsion, uni, type V, X, Y, Z } from "./mates";

/**
 * Una postura, en números que se pueden interpolar. En metros y grados. Lo de los lados se da con «D» (derecha) o «I»
 * (izquierda) al final; sin letra, vale para los dos, y lo que va hacia los lados (pz, mz, pg, rod, cod…) es siempre hacia fuera.
 *
 * Cadera: x, y, z; inc, tronco hacia delante; gir, hacia su derecha; lad, inclinado a su derecha.
 * Columna: esp, encorvada; espG, girada; espL, de lado. Cabeza: cab, mirada hacia abajo (0, al frente); cabG, cabL.
 * Piernas con el pie puesto: px, py, pz, dónde pisa el tobillo; pro, pie de puntillas (-) o de talón (+); pg, girado hacia
 *   fuera; ded, si la puntera sigue en el suelo (1) o recta (0); rod, rodillas hacia fuera. cuesta: la del suelo, en grados.
 * Piernas sueltas (`suelta`): mu, muslo desde abajo hacia delante; ab, abierto; fl, rodilla doblada; tob, pie estirado; dob, dedos.
 * Brazos con la mano puesta: mx, my, mz, la muñeca; cod, codo hacia fuera. Con `mano`, hacia dónde van los dedos y la palma.
 * Brazos sueltos: br, hacia delante desde el pecho; ba, abierto; bt, girado hacia dentro; co, codo doblado; pr, palma hacia
 *   atrás o abajo; mun, muñeca doblada.
 * lib, cuánto se suelta la mano de `mano` para seguir al antebrazo (0 a 1). puno, 0 plana a 1 cerrada; abre, dedos juntos (0) o separados (1); te1 a te4, cada dedo un poco más doblado; hom, hombro subido; ade, hombro adelantado; res, aire en el pecho (0 a 1); ojos, cerrados (1).
 */
export type Postura = Record<string, number>;
export type Lado = "D" | "I";
export type Modo = {
  /** La pierna va por ángulos, no por dónde pisa. */
  suelta?: Partial<Record<Lado, boolean>> | boolean;
  /** El brazo va por dónde está la muñeca, y no por ángulos. */
  puesta?: Partial<Record<Lado, boolean>> | boolean;
  /** La mano, orientada: dedos y palma, para la derecha (la otra, en espejo). Sin esto, sigue al antebrazo. */
  mano?: { dedos: V; palma: V } | ((p: Postura, l: Lado) => { dedos: V; palma: V } | undefined);
  /** La muñeca va pegada a un hueso: mx, my, mz son de un punto del cuerpo en reposo, y `mano`, en los ejes del hueso. */
  ancla?: Partial<Record<Lado, string>> | string;
  /** Descalzo: el pie apoya más bajo. */
  descalzo?: boolean;
};
export type Huesos = { q: Q[]; p: V[] };

const N = HUESOS.length;
const IDX = Object.fromEntries(HUESOS.map(([n], i) => [n, i])) as Record<string, number>;
export const hueso = (n: string) => IDX[n];
export const REPOSO: V[] = HUESOS.map((h) => h[2]);
const PADRE = HUESOS.map((h) => h[1]);
const DESDE: V[] = REPOSO.map((p, i) => (PADRE[i] < 0 ? p : res(p, REPOSO[PADRE[i]])));
const LADOS: Lado[] = ["D", "I"];
const signo = { D: 1, I: -1 };
const al = (v: V, l: Lado): V => (l === "D" ? v : [v[0], v[1], -v[2]]);

const DEDOS = ["indice", "medio", "anular", "menique"];
/** Cada dedo en reposo: alrededor de qué se dobla, lo doblado que viene ya y lo que se abre del medio. */
type Dedo = { eje: V; ya: number[]; abierto: number };

/** Lo que no cambia de cada lado, en reposo. */
const FIJO = Object.fromEntries(LADOS.map((l) => {
  const o = (n: string) => REPOSO[IDX[n + l]];
  const muslo = uni(res(o("pierna"), o("muslo")));
  const pierna = uni(res(o("pie"), o("pierna")));
  const brazo = uni(res(o("ante"), o("brazo")));
  const ante = uni(res(o("mano"), o("ante")));
  const dedos = uni(res(al(REF.medio, l), o("mano")));
  const ancho = res(al(REF.indice, l), al(REF.menique, l));
  const palma = recto(por(cruz(ancho, dedos), signo[l]), dedos);
  const punta = res(al(REF.punta, l), o("medio3"));
  const manos: Dedo[] = DEDOS.map((d) => {
    const [a, b, c] = [1, 2, 3].map((j) => o(d + j));
    const t = [uni(res(b, a)), uni(res(c, b)), uni(punta)];
    const eje = uni(cruz(t[0], palma));
    const dobla = (x: V, y: V) => Math.atan2(dot(cruz(x, y), eje), dot(x, y)) / RAD;
    const llano = uni(res(t[0], por(palma, dot(t[0], palma))));
    const medio = uni(res(res(o("medio2"), o("medio1")), por(palma, dot(res(o("medio2"), o("medio1")), palma))));
    // La última falange sigue a la segunda: la punta de cada dedo no está en el esqueleto.
    return { eje, ya: [dobla(llano, t[0]), dobla(t[0], t[1]), 14], abierto: Math.atan2(dot(cruz(medio, llano), palma), dot(medio, llano)) / RAD };
  });
  const bola = o("puntera");
  // El pulgar en el puño: sale hacia delante y cruza por encima de los dedos.
  const canto = uni(ancho);
  const junta = (d: number, p: number, c: number) => uni(sum(sum(por(dedos, d), por(palma, p)), por(canto, c)));
  const pulgar1 = arco(uni(res(o("pulgar2"), o("pulgar1"))), junta(0.78, 0.6, 0.12));
  const pulgar2 = arco(uni(res(al(REF.pulgar, l), o("pulgar2"))), junta(0.42, 0.12, -0.9));
  return [l, {
    muslo, pierna, brazo, ante, dedos, palma,
    lm: largo(res(o("pierna"), o("muslo"))), lp: largo(res(o("pie"), o("pierna"))),
    lb: largo(res(o("ante"), o("brazo"))), la: largo(res(o("mano"), o("ante"))),
    bisagra: uni(cruz(brazo, ante)), curva: uni(cruz(dedos, palma)),
    manos, pulgar1, pulgar2, plano: giro(uni(sum(dedos, por(uni(cruz(dedos, palma)), 0.35))), signo[l] * 22),
    tobillo: o("pie"), bola, talon: al(REF.talon, l),
  }];
})) as unknown as Record<Lado, { muslo: V; pierna: V; brazo: V; ante: V; dedos: V; palma: V; lm: number; lp: number; lb: number; la: number; bisagra: V; curva: V; manos: Dedo[]; pulgar1: Q; pulgar2: Q; plano: Q; tobillo: V; bola: V; talon: V }>;

/** Largos, para colocar las posturas: muslo, pierna, brazo, antebrazo y alto del tobillo. */
export const MEDIDAS = { muslo: FIJO.D.lm, pierna: FIJO.D.lp, brazo: FIJO.D.lb, ante: FIJO.D.la, tobillo: FIJO.D.tobillo[1], cadera: REPOSO[IDX.musloD][2], puntera: FIJO.D.bola[0] - FIJO.D.tobillo[0] };

const inclina = (g: number) => giro(Z, -g);

/**
 * Cuánto hay que alargar un miembro para llegar a `d`. Cerca de estirarse del todo, la rodilla o el codo darían un tirón:
 * en vez de eso se estiran poco a poco y los huesos ceden unos milímetros, que no se ven y dejan el pie clavado.
 */
const cede = (d: number, largo: number, margen: number) => {
  const a = largo * (1 - margen);
  if (d <= a) return 1;
  const r = a + (largo - a) * (1 - Math.exp(-(d - a) / (largo - a)));
  return Math.min(d / r, 1.035);
};

/** Los huesos en su sitio. `avisa` recibe lo que no llega a su sitio (solo para comprobar). */
export function coloca(p: Postura, m: Modo = {}, avisa?: (que: string, cuanto: number) => void): Huesos {
  const q: Q[] = new Array(N);
  const o: V[] = new Array(N);
  const v = (n: string, l?: Lado, d = 0) => (l && p[n + l] !== undefined ? p[n + l] : (p[n] ?? d));
  const pon = (i: number, giroDe: Q, donde?: V) => {
    q[i] = giroDe;
    o[i] = donde ?? sum(o[PADRE[i]], gira(q[PADRE[i]], DESDE[i]));
  };
  // Tronco
  pon(IDX.cadera, qq(qq(giro(Y, -v("gir")), inclina(v("inc"))), giro(X, v("lad"))), [v("x"), v("y"), v("z")]);
  const vertebra = (n: string, k: number) => {
    const a = PADRE[IDX[n]];
    pon(IDX[n], qq(q[a], qq(qq(inclina(v("esp") * k), giro(Y, -v("espG") * k)), giro(X, v("espL") * k))));
  };
  vertebra("lumbar", 0.42);
  vertebra("dorsal", 0.36);
  vertebra("pecho", 0.22);
  const pecho = q[IDX.pecho];
  const mira = qq(qq(giro(Y, -v("cabG")), inclina(v("cab"))), giro(X, v("cabL")));
  pon(IDX.cuello, qmez(pecho, mira, 0.45));
  pon(IDX.cabeza, mira);

  for (const l of LADOS) {
    const f = FIJO[l];
    const s = signo[l];
    const k = (n: string) => IDX[n + l];
    // ---- Pierna
    const cad = sum(o[IDX.cadera], gira(q[IDX.cadera], DESDE[k("muslo")]));
    const lateral = gira(q[IDX.cadera], Z);
    let rodilla: V;
    let pie: V;
    let bisagra: V;
    if (m.suelta === true || (m.suelta && m.suelta[l])) {
      const g = qq(giro(Y, -v("gir")), qq(giro(Z, v("mu", l)), giro(X, -s * v("ab", l))));
      const dir = gira(g, [0, -1, 0]);
      bisagra = gira(qq(giro(dir, s * v("rod", l)), g), Z);
      rodilla = sum(cad, por(dir, f.lm));
      pie = sum(rodilla, por(gira(giro(bisagra, -v("fl", l)), dir), f.lp));
      pon(k("muslo"), lleva(f.muslo, Z, dir, bisagra));
      const canilla = uni(res(pie, rodilla));
      pon(k("pierna"), lleva(f.pierna, Z, canilla, bisagra));
      pon(k("pie"), qq(q[k("pierna")], inclina(v("tob", l))));
      pon(k("puntera"), qq(q[k("pie")], inclina(-v("dob", l))));
    } else {
      const pro = v("pro", l);
      const yaw = qq(giro(Z, v("cuesta")), giro(Y, -s * v("pg", l)));
      const pos: V = [v("px", l), v("py", l), s * v("pz", l)];
      const base: V = [f.tobillo[0], m.descalzo ? SUELA : 0, f.tobillo[2]];
      const gp = qq(yaw, inclina(-pro));
      const eje = pro < 0 ? f.bola : f.talon;
      const tob = sum(sum(gira(yaw, res(eje, base)), pos), gira(gp, res(f.tobillo, eje)));
      const a = res(tob, cad);
      const d = largo(a);
      const n = uni(a);
      const e = cede(d, f.lm + f.lp, 0.02);
      const [lm, lp] = [f.lm * e, f.lp * e];
      const r = Math.min(d, (lm + lp) * 0.9995);
      avisa?.(`pierna${l}`, d / (f.lm + f.lp));
      bisagra = gira(giro(n, s * v("rod", l)), recto(lateral, n));
      const c = (r * r + lm * lm - lp * lp) / (2 * r);
      const alto = Math.sqrt(Math.max(0, lm * lm - c * c));
      rodilla = sum(cad, sum(por(n, c), por(cruz(bisagra, n), alto)));
      pie = sum(cad, por(n, r));
      pon(k("muslo"), lleva(f.muslo, Z, uni(res(rodilla, cad)), bisagra));
      pon(k("pierna"), lleva(f.pierna, Z, uni(res(pie, rodilla)), bisagra), rodilla);
      pon(k("pie"), gp, pie);
      pon(k("puntera"), qmez(gp, qq(yaw, inclina(-Math.max(0, pro))), v("ded", l, 1)));
    }
    // La parte de arriba del muslo gira menos sobre sí misma que la de abajo.
    const gm = qq(inv(q[IDX.cadera]), q[k("muslo")]);
    pon(k("muslo0"), qq(q[k("muslo")], giro(f.muslo, -0.5 * torsion(gm, f.muslo))));

  }
  // Los brazos, después de las dos piernas, y el que se agarra del otro, el último.
  const tira = typeof m.ancla === "object" && /^(ante|mano|brazo)I$/.test(m.ancla.D ?? "");
  for (const l of tira ? (["I", "D"] as Lado[]) : LADOS) {
    const f = FIJO[l];
    const s = signo[l];
    const k = (n: string) => IDX[n + l];
    // ---- Brazo. El hombro acompaña: sube y se adelanta según adónde va el brazo.
    const anc = typeof m.ancla === "string" ? m.ancla : m.ancla?.[l];
    const suelto = !(anc || m.puesta === true || (m.puesta && m.puesta[l]));
    const h0 = sum(o[IDX.pecho], gira(pecho, sum(DESDE[k("hombro")], DESDE[k("brazo")])));
    const ia = anc === undefined ? -1 : (IDX[anc] ?? IDX[anc + l]);
    let objetivo: V = [v("mx", l), v("my", l), s * v("mz", l)];
    if (ia >= 0) objetivo = sum(o[ia], gira(q[ia], res(objetivo, REPOSO[ia])));
    const gb = qq(qq(giro(Z, v("br", l)), giro(X, -s * v("ba", l))), giro(Y, s * v("bt", l)));
    const loc = suelto ? gira(gb, [0, -1, 0]) : gira(inv(pecho), uni(res(objetivo, h0)));
    const sube = topa((Math.acos(topa(-loc[1], -1, 1)) * 57.3 - 25) * 0.24, 0, 34) + v("hom", l);
    const adel = loc[0] * 9 + v("ade", l);
    pon(k("hombro"), qq(pecho, qq(giro(X, -s * sube), giro(Y, s * adel))));
    const hom = sum(o[k("hombro")], gira(q[k("hombro")], DESDE[k("brazo")]));
    const lat = gira(pecho, Z);
    let codo: V;
    let man: V;
    let h: V;
    if (suelto) {
      const g = qq(pecho, gb);
      const dir = gira(g, [0, -1, 0]);
      h = gira(g, Z);
      codo = sum(hom, por(dir, f.lb));
      man = sum(codo, por(gira(giro(h, v("co", l)), dir), f.la));
    } else {
      const a = res(objetivo, hom);
      const d = largo(a);
      const n = uni(a);
      const e = cede(d, f.lb + f.la, 0.025);
      const [lb, la] = [f.lb * e, f.la * e];
      const r = Math.min(d, (lb + la) * 0.9995);
      avisa?.(`brazo${l}`, d / (f.lb + f.la));
      // Con el brazo casi en la línea de los hombros, el codo mira hacia abajo.
      const apoyo = sum(lat, por(gira(pecho, Y), -s * 0.35 * Math.abs(dot(lat, n))));
      h = gira(giro(n, -s * v("cod", l)), recto(apoyo, n));
      const c = (r * r + lb * lb - la * la) / (2 * r);
      const alto = Math.sqrt(Math.max(0, lb * lb - c * c));
      codo = sum(hom, sum(por(n, c), por(cruz(n, h), alto)));
      man = sum(hom, por(n, r));
    }
    const db = uni(res(codo, hom));
    const da = uni(res(man, codo));
    pon(k("brazo"), lleva(f.brazo, f.bisagra, db, h));
    pon(k("brazo0"), qq(q[k("brazo")], giro(f.brazo, -0.55 * torsion(qq(inv(q[k("hombro")]), q[k("brazo")]), f.brazo))));
    const ante0 = lleva(f.ante, f.bisagra, da, h);
    const fija = typeof m.mano === "function" ? m.mano(p, l) : m.mano;
    const palma = gira(giro(da, -s * v("pr", l)), por(h, -s));
    const w = giro(uni(cruz(da, palma)), v("mun", l));
    let mano = lleva(f.dedos, f.palma, gira(w, da), gira(w, palma));
    if (fija) {
      const enHueso = (x: V) => (ia >= 0 ? gira(q[ia], uni(al(x, l))) : uni(al(x, l)));
      mano = qmez(lleva(f.dedos, f.palma, enHueso(fija.dedos), enHueso(fija.palma)), mano, v("lib", l));
    }
    // El antebrazo reparte el giro de la mano.
    const tor = torsion(qq(inv(ante0), mano), f.ante);
    pon(k("ante0"), qq(ante0, giro(f.ante, tor * 0.2)), codo);
    pon(k("ante"), qq(ante0, giro(f.ante, tor * 0.62)), codo);
    pon(k("mano"), mano, man);
    const pu = v("puno", l, 0.22);
    const ola = Math.sin(Math.PI * Math.min(1, pu * 1.25));
    f.manos.forEach((d, i) => {
      // De plana a puño. A medias, cada dedo algo más doblado que el anterior, como una mano en reposo.
      const mas = ola * (i - 1) * 7 + v(`te${i + 1}`, l);
      const junta = giro(f.palma, d.abierto * (v("abre", l, 0.3) - 1));
      const g1 = qq(qq(mano, junta), giro(d.eje, pu * 80 + mas - d.ya[0]));
      const g2 = qq(g1, giro(d.eje, pu * 98 + mas * 0.8 - d.ya[1]));
      pon(k(`${DEDOS[i]}1`), g1);
      pon(k(`${DEDOS[i]}2`), g2);
      pon(k(`${DEDOS[i]}3`), qq(g2, giro(d.eje, pu * 62 + mas * 0.5 - d.ya[2])));
    });
    // El pulgar: abierto en el plano de la mano cuando está plana (`pul`, grados de más, para apoyarla en el suelo), y cruzado por delante de los dedos al cerrar el puño.
    const abre = qmez(NADA, qq(giro(f.dedos, s * v("pul", l)), f.plano), (1 - pu) ** 7);
    const cierra = topa(pu * 1.15 - 0.15);
    pon(k("pulgar1"), qq(mano, qmez(abre, f.pulgar1, cierra)));
    pon(k("pulgar2"), qq(mano, qmez(abre, f.pulgar2, cierra)));
  }
  return { q, p: o };
}

/** Entre dos esqueletos, sin estirar ningún hueso: se mezclan los giros y los sitios salen de ellos. */
export function entre(a: Huesos, b: Huesos, k: number): Huesos {
  const q = a.q.map((x, i) => qmez(x, b.q[i], k));
  const p: V[] = [];
  for (let i = 0; i < N; i++) p.push(i ? sum(p[PADRE[i]], gira(q[PADRE[i]], DESDE[i])) : sum(por(a.p[0], 1 - k), por(b.p[0], k)));
  return { q, p };
}

/** La misma postura en el otro lado. */
export function espejo(p: Postura): Postura {
  const r: Postura = {};
  for (const n in p) {
    const u = n.at(-1);
    if (["z", "gir", "lad", "espG", "espL", "cabG", "cabL"].includes(n)) r[n] = -p[n];
    else if (u === "D") r[`${n.slice(0, -1)}I`] = p[n];
    else if (u === "I") r[`${n.slice(0, -1)}D`] = p[n];
    else r[n] = p[n];
  }
  return r;
}

/** Dónde está ahora un punto del cuerpo que en reposo está en `x`. */
export const punto = (h: Huesos, n: string, x: V): V => sum(h.p[IDX[n]], gira(h.q[IDX[n]], res(x, REPOSO[IDX[n]])));
