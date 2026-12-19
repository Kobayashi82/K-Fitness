import { cruz, giro, gira, mezcla, por, type Q, recto, res, suave, sum, TAU, uni, type V, X, Y } from "./mates";

/** Materiales, por su sitio en la paleta del sombreador (pinta.ts). */
export const MAT = { objeto: 0, claro: 1, acento: 2, pantalla: 3, tela: 4, banda: 5, oscuro: 6 } as const;
type Mat = keyof typeof MAT;

/** Puntos de una pieza: posición, normal y material seguidos. */
export class Pieza {
  v: number[] = [];
  f: number[] = [];
  private punto(p: V, n: V, m: number) {
    this.v.push(p[0], p[1], p[2], n[0], n[1], n[2], m);
    return this.v.length / 7 - 1;
  }
  /** Una rejilla de puntos, cerrada o no a lo ancho. */
  private rejilla(filas: [V, V][][], m: Mat) {
    const i = filas.map((f) => f.map(([p, n]) => this.punto(p, n, MAT[m])));
    for (let a = 0; a + 1 < i.length; a++) for (let b = 0; b + 1 < i[a].length; b++) this.f.push(i[a][b], i[a][b + 1], i[a + 1][b], i[a][b + 1], i[a + 1][b + 1], i[a + 1][b]);
    return this;
  }
  /** Caja de cantos redondos, con su centro, sus lados y, si hace falta, girada. */
  caja(c: V, l: V, r: number, m: Mat = "objeto", g?: Q) {
    r = Math.min(r, l[0] / 2, l[1] / 2, l[2] / 2);
    const k = 3;
    const filas: [V, V][][] = [];
    for (const sy of [-1, 1]) for (let a = 0; a <= k; a++) {
      const la = ((sy < 0 ? a - k : a) / k) * (Math.PI / 2);
      const fila: [V, V][] = [];
      for (let e = 0; e < 5; e++) for (let b = 0; b <= k; b++) {
        if (e === 4 && b) break;
        const lo = ((e + b / k) * Math.PI) / 2;
        const n: V = [Math.cos(la) * Math.cos(lo), Math.sin(la), -Math.cos(la) * Math.sin(lo)];
        const q = e % 4;
        const s: V = [q === 0 || q === 3 ? 1 : -1, sy, q < 2 ? -1 : 1];
        const p: V = [0, 1, 2].map((i) => s[i] * (l[i] / 2 - r) + n[i] * r);
        fila.push([sum(c, g ? gira(g, p) : p), g ? gira(g, n) : n]);
      }
      filas.push(fila);
    }
    // Tapas
    for (const [i, s] of [[0, -1], [filas.length - 1, 1]] as const) {
      const n: V = g ? gira(g, [0, s, 0]) : [0, s, 0];
      const fila = filas[i].map(([p]) => [p, n] as [V, V]);
      const medio = por(fila.reduce((t, [p]) => sum(t, p), [0, 0, 0]), 1 / fila.length);
      this.rejilla(s < 0 ? [fila.map(() => [medio, n] as [V, V]), fila] : [fila, fila.map(() => [medio, n] as [V, V])], m);
    }
    return this.rejilla(filas, m);
  }
  /** Tubo por unos puntos, con las curvas redondeadas. `r` puede cambiar a lo largo. */
  tubo(p: V[], r: number | ((k: number) => number), m: Mat = "objeto", vuelta = 10, aplana = 1) {
    const g = typeof r === "number" ? () => r : r;
    const cam: V[] = [];
    const pasos = p.length > 2 ? 7 : 1;
    for (let i = 0; i + 1 < p.length; i++) for (let j = 0; j < pasos; j++) {
      const [a, b, c, d] = [p[Math.max(0, i - 1)], p[i], p[i + 1], p[Math.min(p.length - 1, i + 2)]];
      const f = j / pasos;
      cam.push([0, 1, 2].map((q) => b[q] + 0.5 * f * (c[q] - a[q] + f * (2 * a[q] - 5 * b[q] + 4 * c[q] - d[q] + f * (3 * (b[q] - c[q]) + d[q] - a[q])))));
    }
    cam.push(p[p.length - 1]);
    let n: V | undefined;
    const filas: [V, V][][] = [];
    const anillo = (c: V, t: V, rr: number, k: number) => {
      const b = cruz(t, n!);
      const fila: [V, V][] = [];
      for (let j = 0; j <= vuelta; j++) {
        const a = (j / vuelta) * TAU;
        const d = sum(por(n!, Math.cos(a)), por(b, Math.sin(a) * aplana));
        fila.push([sum(c, por(d, rr)), uni(sum(por(d, Math.sqrt(Math.max(0, 1 - k * k))), por(t, k)))]);
      }
      filas.push(fila);
    };
    cam.forEach((c, i) => {
      const t = uni(res(cam[Math.min(cam.length - 1, i + 1)], cam[Math.max(0, i - 1)]));
      n = recto(n ?? (Math.abs(t[1]) > 0.8 ? X : Y), t);
      const rr = g(i / (cam.length - 1));
      // Puntas redondas
      if (i === 0) for (const a of [0.02, 0.5, 0.85]) anillo(sum(c, por(t, -rr * Math.sqrt(1 - a * a))), t, rr * a, -Math.sqrt(1 - a * a));
      anillo(c, t, rr, 0);
      if (i === cam.length - 1) for (const a of [0.85, 0.5, 0.02]) anillo(sum(c, por(t, rr * Math.sqrt(1 - a * a))), t, rr * a, Math.sqrt(1 - a * a));
    });
    return this.rejilla(filas, m);
  }
  /** Rueda o disco: centro, eje hacia z, radio y ancho. */
  disco(c: V, r: number, ancho: number, m: Mat = "objeto", canto = 0.006, vuelta = 28) {
    const perfil: [number, number, number, number][] = [[0, -ancho / 2, 0, -1], [r - canto, -ancho / 2, 0, -1], [r - canto * 0.3, -ancho / 2 + canto * 0.3, 0.7, -0.7], [r, -ancho / 2 + canto, 1, 0], [r, ancho / 2 - canto, 1, 0], [r - canto * 0.3, ancho / 2 - canto * 0.3, 0.7, 0.7], [r - canto, ancho / 2, 0, 1], [0, ancho / 2, 0, 1]];
    return this.rejilla(perfil.map(([q, z, nr, nz]) => Array.from({ length: vuelta + 1 }, (_, j) => {
      const a = (j / vuelta) * TAU;
      return [[c[0] + Math.cos(a) * q, c[1] + Math.sin(a) * q, c[2] + z], [Math.cos(a) * nr, Math.sin(a) * nr, nz]] as [V, V];
    })), m);
  }
  /** Una silueta en el plano de perfil, con grosor y los cantos abombados. */
  placa(borde: [number, number][], ancho: number, z = 0, m: Mat = "objeto", canto = 0.03) {
    // Silueta suavizada
    const p: [number, number][] = [];
    borde.forEach((b, i) => {
      const a = borde[(i + borde.length - 1) % borde.length];
      const c = borde[(i + 1) % borde.length];
      for (let j = 0; j < 4; j++) {
        const f = j / 4;
        const u = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
        const w = [(b[0] + c[0]) / 2, (b[1] + c[1]) / 2];
        p.push([(1 - f) ** 2 * u[0] + 2 * f * (1 - f) * b[0] + f * f * w[0], (1 - f) ** 2 * u[1] + 2 * f * (1 - f) * b[1] + f * f * w[1]]);
      }
    });
    const area = p.reduce((t, a, i) => t + a[0] * p[(i + 1) % p.length][1] - p[(i + 1) % p.length][0] * a[1], 0);
    if (area < 0) p.reverse();
    const s = 1;
    const norma = p.map((_, i) => {
      const a = p[(i + p.length - 1) % p.length];
      const c = p[(i + 1) % p.length];
      const d = Math.hypot(c[0] - a[0], c[1] - a[1]) || 1;
      return [(s * (c[1] - a[1])) / d, (-s * (c[0] - a[0])) / d];
    });
    const medio = [p.reduce((t, a) => t + a[0], 0) / p.length, p.reduce((t, a) => t + a[1], 0) / p.length];
    const filas: [V, V][][] = [];
    const capa = (dentro: number, zz: number, nr: number, nz: number) => filas.push([...p, p[0]].map((q, i) => {
      const n = norma[i % p.length];
      return [[q[0] - n[0] * dentro, q[1] - n[1] * dentro, z + zz], uni([n[0] * nr, n[1] * nr, nz])] as [V, V];
    }));
    const centro = (zz: number, nz: number) => filas.push([...p, p[0]].map(() => [[medio[0], medio[1], z + zz], [0, 0, nz]] as [V, V]));
    const h = ancho / 2;
    centro(-h, -1);
    for (let i = 0; i <= 4; i++) { const a = (i / 4) * (Math.PI / 2); capa(canto * (1 - Math.sin(a)), -h + canto * (1 - Math.cos(a)), Math.sin(a), -Math.cos(a)); }
    for (let i = 4; i >= 0; i--) { const a = (i / 4) * (Math.PI / 2); capa(canto * (1 - Math.sin(a)), h - canto * (1 - Math.cos(a)), Math.sin(a), Math.cos(a)); }
    centro(h, 1);
    return this.rejilla(filas, m);
  }
}

/** Una parte de un objeto. `mueve`: dónde va en cada momento. */
export type Parte = { pieza: Pieza; mueve?: (c: Contexto) => { p?: V; q?: Q } | null; /** Va pegada a un hueso; la pieza, en los sitios del cuerpo en reposo. */ hueso?: string };
/** Lo que necesita saber lo que se mueve: el momento del movimiento, cuánto ha corrido la banda y la cuesta, en grados. */
export type Contexto = { t: number; banda: number; cuesta: number };

const nueva = () => new Pieza();
const espejo = (f: (z: number) => void) => (f(1), f(-1));

/** Pedales: centro, radio de la biela y a qué ancho van. Los pies de la bici salen de aquí. */
export const PEDAL = { c: [0.13, 0.33] as const, r: 0.155, z: 0.125 };
export const ALTO_CINTA = 0.15;
export const ASIENTO = 0.455;
export const MESA = 0.735;
/** La cama, a lo largo de z, con la cabecera en +z: alto del colchón y el borde por el que se sale. */
export const CAMA = { alto: 0.46, borde: 0.1, ancho: 0.95 };

const silla = (): Parte[] => {
  const s = nueva();
  s.caja([-0.02, ASIENTO - 0.03, 0], [0.46, 0.07, 0.46], 0.034, "tela");
  s.caja([-0.265, 0.80, 0], [0.055, 0.46, 0.42], 0.026, "tela", giro([0, 0, 1], 9));
  s.tubo([[-0.06, ASIENTO - 0.07, 0], [-0.22, ASIENTO - 0.075, 0], [-0.285, ASIENTO + 0.02, 0], [-0.285, 0.72, 0]], 0.018);
  s.tubo([[-0.02, ASIENTO - 0.06, 0], [-0.02, 0.10, 0]], 0.024);
  for (let i = 0; i < 5; i++) {
    const a = (i / 5) * TAU + 0.3;
    const p: V = [-0.02 + Math.cos(a) * 0.27, 0.065, Math.sin(a) * 0.27];
    s.tubo([[-0.02, 0.115, 0], p], 0.017);
    s.caja([p[0], 0.03, p[2]], [0.055, 0.06, 0.035], 0.017, "oscuro", giro(Y, (-a * 180) / Math.PI + 30));
  }
  return [{ pieza: s }];
};

const tablero = (x0: number, x1: number, z0: number, z1: number) => {
  const m = nueva();
  m.caja([(x0 + x1) / 2, MESA - 0.017, (z0 + z1) / 2], [x1 - x0, 0.034, z1 - z0], 0.012);
  for (const x of [x0 + 0.05, x1 - 0.05]) for (const z of [z0 + 0.05, z1 - 0.05]) m.tubo([[x, MESA - 0.03, z], [x, 0.012, z]], 0.017);
  return m;
};

/**
 * La mesa del ordenador, con las patas en T hacia el fondo: con cuatro patas en las esquinas, la de delante se cruzaba
 * con las piernas de quien está sentado, y en pequeño parecía que estaba metido debajo de la mesa.
 */
const mesaT = (x0: number, x1: number, z0: number, z1: number) => {
  const m = nueva();
  m.caja([(x0 + x1) / 2, MESA - 0.017, (z0 + z1) / 2], [x1 - x0, 0.034, z1 - z0], 0.012);
  const [col, pie0, pie1] = [0.76, 0.54, x1 - 0.03];
  for (const z of [z0 + 0.08, z1 - 0.08]) {
    m.caja([col, MESA / 2, z], [0.06, MESA - 0.04, 0.045], 0.012);
    m.caja([(x0 + 0.12 + x1 - 0.05) / 2, MESA - 0.05, z], [x1 - x0 - 0.17, 0.03, 0.04], 0.01);
    m.caja([(pie0 + pie1) / 2, 0.02, z], [pie1 - pie0, 0.04, 0.065], 0.016, "oscuro");
  }
  return m;
};

const PLIEGUES = 12;
const trozoPared = (alto: number, ancho: number): Parte[] => [{ pieza: nueva().caja([0, alto / 2, 0], [0.05, alto, ancho], 0.02, "tela").caja([0.018, 0.045, 0], [0.04, 0.09, ancho], 0.01, "objeto") }];

export const OBJETOS: Record<string, () => Parte[]> = {
  silla,
  // La cinta: se inclina desde atrás, con la banda corriendo.
  cinta: () => {
    const base = nueva();
    const banda = nueva();
    const largo = 1.62;
    const x = 0.02;
    banda.caja([x, ALTO_CINTA - 0.016, 0], [largo - 0.10, 0.03, 0.46], 0.012, "banda");
    espejo((s) => base.caja([x, ALTO_CINTA - 0.02, s * 0.285], [largo, 0.055, 0.10], 0.022, "objeto"));
    base.tubo([[x - largo / 2 + 0.045, ALTO_CINTA - 0.03, -0.3], [x - largo / 2 + 0.045, ALTO_CINTA - 0.03, 0.3]], 0.034, "oscuro");
    base.caja([x, ALTO_CINTA - 0.055, 0], [largo - 0.14, 0.04, 0.5], 0.018, "oscuro");
    base.placa([[0.74, 0.075], [0.71, 0.17], [0.78, 0.235], [0.92, 0.24], [1.0, 0.19], [1.01, 0.08]], 0.62, 0, "objeto", 0.035);
    const alto = nueva();
    espejo((s) => {
      alto.tubo([[0.9, 0.16, s * 0.315], [0.94, 0.62, s * 0.315], [0.985, 1.12, s * 0.30]], (k) => 0.027 - k * 0.006);
      alto.tubo([[0.975, 1.06, s * 0.30], [0.86, 1.045, s * 0.32], [0.68, 0.995, s * 0.325]], 0.019, "claro");
      alto.caja([0.905, 0.07, s * 0.315], [0.16, 0.12, 0.07], 0.03, "oscuro");
    });
    const inc = giro([0, 0, 1], 24);
    alto.caja([1.0, 1.15, 0], [0.045, 0.2, 0.62], 0.02, "objeto", inc);
    alto.caja([0.977, 1.16, 0], [0.012, 0.13, 0.34], 0.005, "pantalla", inc);
    alto.caja([0.985, 1.115, 0.235], [0.014, 0.035, 0.06], 0.006, "acento", inc);
    const gira1 = (c: Contexto) => {
      const q = giro([0, 0, 1], c.cuesta);
      const eje: V = [-0.74, 0.06, 0];
      return { q, p: res(eje, gira(q, eje)) };
    };
    return [{ pieza: base, mueve: gira1 }, { pieza: banda, mueve: gira1 }, { pieza: alto }];
  },
  bici: () => {
    const b = nueva();
    const [cx, cy] = PEDAL.c;
    b.tubo([[-0.42, 0.035, -0.25], [-0.42, 0.035, 0.25]], 0.034, "oscuro").tubo([[0.62, 0.035, -0.25], [0.62, 0.035, 0.25]], 0.034, "oscuro");
    b.tubo([[-0.42, 0.06, 0], [-0.2, 0.09, 0], [0.4, 0.09, 0], [0.62, 0.06, 0]], 0.032);
    b.placa([[-0.14, 0.11], [-0.16, 0.30], [-0.06, 0.47], [0.14, 0.53], [0.36, 0.56], [0.52, 0.50], [0.57, 0.30], [0.50, 0.11]], 0.15, 0, "objeto", 0.05);
    b.placa([[-0.02, 0.18], [0.0, 0.42], [0.2, 0.47], [0.44, 0.47], [0.50, 0.30], [0.42, 0.16]], 0.165, 0, "claro", 0.02);
    b.tubo([[-0.06, 0.42, 0], [-0.135, 0.66, 0], [-0.185, 0.86, 0]], 0.03).tubo([[-0.16, 0.78, 0], [-0.21, 0.985, 0]], 0.02, "claro");
    b.placa([[-0.37, 1.02], [-0.38, 0.985], [-0.30, 0.975], [-0.16, 0.985], [-0.02, 0.995], [-0.01, 1.015], [-0.15, 1.025], [-0.30, 1.035]], 0.15, 0, "tela", 0.022);
    b.tubo([[0.40, 0.50, 0], [0.50, 0.72, 0], [0.49, 0.98, 0], [0.43, 1.16, 0]], (k) => 0.042 - k * 0.012);
    b.tubo([[0.43, 1.14, 0], [0.425, 1.19, 0]], 0.034);
    espejo((s) => b.tubo([[0.43, 1.165, 0], [0.405, 1.17, s * 0.07], [0.362, 1.18, s * 0.13], [0.355, 1.182, s * 0.2], [0.355, 1.182, s * 0.275]], 0.0165, "oscuro"));
    b.caja([0.47, 1.25, 0], [0.04, 0.14, 0.22], 0.018, "objeto", giro([0, 0, 1], 28)).caja([0.452, 1.257, 0], [0.012, 0.085, 0.15], 0.005, "pantalla", giro([0, 0, 1], 28));
    const bielas = nueva();
    bielas.disco([0, 0, 0], 0.052, 0.19, "oscuro");
    espejo((s) => bielas.tubo([[0, 0, s * 0.095], [s * PEDAL.r, 0, s * 0.1]], 0.015, "claro"));
    const pedal = (s: number): Parte => ({
      pieza: nueva().caja([0, 0, 0], [0.10, 0.022, 0.085], 0.009, "oscuro"),
      mueve: ({ t }) => {
        const a = -t * TAU + (s > 0 ? 0 : Math.PI);
        return { p: [cx + Math.cos(a) * PEDAL.r, cy + Math.sin(a) * PEDAL.r, s * PEDAL.z], q: giro([0, 0, 1], -inclinaPedal(a)) };
      },
    });
    return [{ pieza: b }, { pieza: bielas, mueve: ({ t }) => ({ p: [cx, cy, 0], q: giro([0, 0, 1], -t * 360) }) }, pedal(1), pedal(-1)];
  },
  escritorio: () => {
    const m = mesaT(0.14, 0.92, -0.62, 0.42);
    m.caja([0.66, MESA + 0.008, -0.1], [0.2, 0.016, 0.26], 0.007).tubo([[0.69, MESA + 0.01, -0.1], [0.69, MESA + 0.2, -0.1]], 0.018);
    m.caja([0.66, MESA + 0.30, -0.1], [0.028, 0.36, 0.62], 0.012, "objeto", giro([0, 0, 1], -4)).caja([0.643, MESA + 0.302, -0.1], [0.008, 0.325, 0.585], 0.003, "pantalla", giro([0, 0, 1], -4));
    m.caja([0.36, MESA + 0.01, 0], [0.13, 0.02, 0.42], 0.008, "oscuro").caja([0.357, MESA + 0.019, 0], [0.10, 0.008, 0.38], 0.003, "claro");
    m.caja([0.368, MESA + 0.013, 0.278], [0.098, 0.026, 0.054], 0.012, "oscuro");
    return [{ pieza: m }];
  },
  cama: () => {
    const { alto, borde, ancho } = CAMA;
    const c = nueva();
    const x = borde - ancho / 2;
    c.caja([x, alto - 0.1, 0], [ancho, 0.2, 2.02], 0.055, "claro").caja([x, alto - 0.235, 0], [ancho + 0.02, 0.1, 2.06], 0.02);
    c.caja([x, 0.47, 1.045], [ancho + 0.04, 0.9, 0.05], 0.024);
    for (const s of [-1, 1]) for (const z of [-0.94, 0.94]) c.tubo([[x + s * (ancho / 2 - 0.07), 0.2, z], [x + s * (ancho / 2 - 0.07), 0.02, z]], 0.024, "oscuro");
    c.caja([x, alto + 0.045, 0.77], [0.66, 0.13, 0.36], 0.062, "claro", giro(X, -8));
    return [{ pieza: c }];
  },
  // La manta, acolchada: cada pliegue es una pieza, y al apartarla se van juntando a los pies.
  manta: () => Array.from({ length: PLIEGUES }, (_, i) => {
    const { alto, borde, ancho } = CAMA;
    const x = borde - ancho / 2;
    const k = i / (PLIEGUES - 1);
    const h = alto + mezcla(0.305, 0.345, suave(0.5, 1, k));
    const l = ancho / 2 + 0.05;
    return {
      pieza: nueva().tubo([[x - l, alto - 0.13, 0], [x - l + 0.02, alto + 0.03, 0], [x - 0.22, h - 0.05, 0], [x, h, 0], [x + 0.22, h - 0.05, 0], [x + l - 0.02, alto + 0.03, 0], [x + l, alto - 0.13, 0]], 0.062, "tela", 12),
      mueve: ({ t }: Contexto) => {
        const f = t - Math.floor(t);
        // Primero hasta las espinillas, al incorporarse; y hasta el final, al sacar los pies.
        const [a, b] = [suave(0.17, 0.27, f), suave(0.28, 0.35, f)];
        const z0 = 0.03 - k * 0.99;
        const z1 = Math.min(z0, -0.5 - k * 0.46);
        return { p: [0, -0.15 * suave(0.33, 0.39, f), mezcla(mezcla(z0, z1, a), -0.82 - k * 0.17, b)] as V };
      },
    };
  }),
  mesa: () => [{ pieza: tablero(0.10, 0.80, -0.42, 0.44) }],
  // El aparato sobre la mesa, el manguito en el brazo derecho y la goma entre los dos.
  tensiometro: () => {
    const m = nueva();
    m.caja([0.58, MESA + 0.035, 0.08], [0.15, 0.07, 0.19], 0.026, "objeto", giro([0, 0, 1], 6)).caja([0.568, MESA + 0.069, 0.08], [0.085, 0.01, 0.13], 0.004, "pantalla", giro([0, 0, 1], 6));
    m.caja([0.522, MESA + 0.062, 0.08], [0.018, 0.012, 0.05], 0.005, "acento", giro([0, 0, 1], 6));
    m.tubo([[-0.045, 0.93, 0.262], [0.04, 0.87, 0.30], [0.14, MESA + 0.012, 0.335], [0.34, MESA + 0.007, 0.34], [0.50, MESA + 0.008, 0.25], [0.56, MESA + 0.03, 0.17]], 0.0065, "acento", 8);
    const [a, b]: V[] = [[0.018, 1.335, 0.269], [0.018, 1.262, 0.333]];
    const c = nueva().tubo([a, sum(por(a, 0.5), por(b, 0.5)), b], (k) => 0.064 - k * 0.006, "pantalla", 20, 1.04);
    return [{ pieza: m }, { pieza: c, hueso: "brazoD" }];
  },
  bascula: () => [{ pieza: nueva().caja([0.02, 0.017, 0], [0.31, 0.026, 0.33], 0.012, "claro").caja([0.135, 0.032, 0], [0.05, 0.004, 0.10], 0.002, "pantalla").caja([0.02, 0.006, 0], [0.27, 0.012, 0.29], 0.004, "oscuro") }],
  // Pared a la espalda, más baja para que no achique la figura, y pared delante.
  pared: () => trozoPared(1.42, 0.78),
  muro: () => trozoPared(1.66, 1.05),
  cajon: () => [{ pieza: nueva().caja([0, 0.1, 0], [0.36, 0.2, 0.62], 0.022, "objeto").caja([0, 0.197, 0], [0.33, 0.012, 0.58], 0.005, "claro") }],
  banco: () => {
    const b = nueva().caja([0, 0.425, 0], [0.34, 0.07, 0.92], 0.032, "tela");
    for (const x of [-0.11, 0.11]) for (const z of [-0.36, 0.36]) b.tubo([[x * 0.8, 0.4, z], [x * 1.15, 0.014, z * 1.04]], 0.018);
    return [{ pieza: b }];
  },
  encimera: () => [{ pieza: nueva().caja([0.31, 0.885, 0], [0.62, 0.045, 1.15], 0.016, "claro").caja([0.33, 0.45, 0], [0.54, 0.83, 1.09], 0.01, "objeto").caja([0.055, 0.62, 0.27], [0.014, 0.4, 0.5], 0.004, "tela").caja([0.055, 0.62, -0.27], [0.014, 0.4, 0.5], 0.004, "tela").caja([0.04, 0.78, 0.27], [0.016, 0.014, 0.16], 0.006, "claro").caja([0.04, 0.78, -0.27], [0.016, 0.014, 0.16], 0.006, "claro") }],
  // La esterilla, para lo del suelo.
  esterilla: () => [{ pieza: nueva().caja([0, 0.006, 0], [1.95, 0.012, 0.68], 0.006, "tela") }],
};

/** Grados que baja la punta del pie en cada punto de la pedalada. `a`: ángulo de la biela. */
export const inclinaPedal = (a: number) => 13 - 10 * Math.sin(a + 0.6);
