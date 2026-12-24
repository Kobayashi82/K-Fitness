import { C } from "./colores";
import urlCuerpo from "./cuerpo.bin?url";
import { coloca, entre, hueso, type Huesos, type Postura, punto, REPOSO } from "./esqueleto";
import { HUESOS, REF } from "./huesos";
import { gira, giro, mezcla, qq, RAD, res, suave, sum, topa, type V, Y } from "./mates";
import { EX, type Movimiento, type Opciones, postura } from "./movimientos";
import { MUSCULOS } from "./musculos";
import { OBJETOS, type Parte } from "./objetos";
import { cuerpo as progCuerpo, LEJOS, MAX_MUSCULOS, objeto as progObjeto } from "./sombreadores";

/**
 * Todos los muñecos salen de un solo lienzo de WebGL, que no está en la página: en cada fotograma se pintan juntos los que
 * se ven y cada uno se copia al suyo. Así da igual cuántos haya, y el navegador no se queda sin contextos.
 */

export type Pedido = Opciones & {
  id: string;
  /** En qué momento del movimiento va, si lo lleva otro. */
  t?: () => number;
  marcas?: boolean;
  grande?: boolean;
  /** Desde dónde se ve, en grados, si no es de lado como siempre: el giro y la altura. Así, siempre al mismo tamaño. */
  camara?: () => [number, number];
  /** Solo lo que hay alrededor de un hueso, a tantos metros: para retocar (hoja.ts). */
  lupa?: [string, number];
};

type Programa = { p: WebGLProgram; u: Record<string, WebGLUniformLocation | null> };
type Nivel = { vao: WebGLVertexArrayObject; tramos: [number, number][] };
type Caja = [number, number, number, number];

const N = HUESOS.length;
/** Con menos alto que esto (px de la página), unos 30 fotogramas por segundo y la sombra más sencilla. */
const CHICO = 200;
/** Con menos puntos de alto que esto, la malla ligera: no se nota. */
const LIGERA = 420;
const CAMBIO = 0.5;
/** Lo que se apoya, y a qué alto queda su articulación cuando toca el suelo. */
const APOYA: Record<string, number> = { punteraD: 0.04, punteraI: 0.04, pieD: 0.06, pieI: 0.06, piernaD: 0.07, piernaI: 0.07, manoD: 0.04, manoI: 0.04, cadera: 0.08 };

/** Cuánto se recoge la piel de la axila, en metros: nada hasta poner el brazo en cruz, y todo con él arriba del todo. */
const axila = (h: Huesos, l: "D" | "I") => {
  const q = h.q[hueso("pecho")];
  const b = gira([-q[0], -q[1], -q[2], q[3]], res(h.p[hueso(`ante${l}`)], h.p[hueso(`brazo${l}`)]));
  return 0.045 * suave(0, 0.95, b[1] / Math.hypot(b[0], b[1], b[2]));
};

const rgb = (h: string): V => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);

// ---------- La gráfica ----------
class Grafica {
  cv = document.createElement("canvas");
  gl: WebGL2RenderingContext;
  cuerpo!: Programa;
  objeto!: Programa;
  niveles: Nivel[] = [];
  piezas = new Map<string, { parte: Parte; vao: WebGLVertexArrayObject; n: number }[]>();
  perdida = false;

  constructor(private datos: ArrayBuffer) {
    const gl = this.cv.getContext("webgl2", { alpha: true, antialias: true, stencil: true, premultipliedAlpha: true });
    if (!gl) throw new Error("sin WebGL2");
    this.gl = gl;
    this.cv.addEventListener("webglcontextlost", (e) => (e.preventDefault(), (this.perdida = true)));
    this.cv.addEventListener("webglcontextrestored", () => (this.prepara(), (this.perdida = false)));
    this.prepara();
  }

  private programa([v, f]: string[]): Programa {
    const gl = this.gl;
    const p = gl.createProgram();
    for (const [tipo, texto] of [[gl.VERTEX_SHADER, v], [gl.FRAGMENT_SHADER, f]] as const) {
      const s = gl.createShader(tipo)!;
      gl.shaderSource(s, texto);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS) && !gl.isContextLost()) throw new Error(gl.getShaderInfoLog(s) ?? "sombreador");
      gl.attachShader(p, s);
    }
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS) && !gl.isContextLost()) throw new Error(gl.getProgramInfoLog(p) ?? "programa");
    const u: Programa["u"] = {};
    for (let i = 0; i < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i++) {
      const n = gl.getActiveUniform(p, i)!.name;
      u[n.replace("[0]", "")] = gl.getUniformLocation(p, n);
    }
    return { p, u };
  }

  private prepara() {
    const gl = this.gl;
    this.cuerpo = this.programa(progCuerpo(N));
    this.objeto = this.programa(progObjeto());
    this.piezas.clear();
    this.niveles = [];
    let o = 0;
    while (o < this.datos.byteLength) {
      const [v, i, ...t] = new Uint32Array(this.datos, o, 8);
      o += 32;
      const vao = gl.createVertexArray()!;
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, new Uint8Array(this.datos, o, v * 20), gl.STATIC_DRAW);
      o += v * 20;
      gl.vertexAttribPointer(0, 3, gl.SHORT, false, 20, 0);
      gl.vertexAttribPointer(1, 3, gl.BYTE, true, 20, 8);
      gl.vertexAttribPointer(2, 1, gl.UNSIGNED_BYTE, true, 20, 11);
      gl.vertexAttribIPointer(3, 4, gl.UNSIGNED_BYTE, 20, 12);
      gl.vertexAttribPointer(4, 4, gl.UNSIGNED_BYTE, true, 20, 16);
      for (let k = 0; k < 5; k++) gl.enableVertexAttribArray(k);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(this.datos, o, i), gl.STATIC_DRAW);
      o += Math.ceil((i * 2) / 4) * 4;
      this.niveles.push({ vao, tramos: [[t[0], t[1]], [t[2], t[3]], [t[4], t[5]]] });
    }
    gl.bindVertexArray(null);
    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.SCISSOR_TEST);
    gl.enable(gl.CULL_FACE);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  /** Las piezas de un objeto, hechas la primera vez que hacen falta. */
  partes(id: string) {
    let l = this.piezas.get(id);
    if (!l) {
      const gl = this.gl;
      l = OBJETOS[id]().map((parte) => {
        const vao = gl.createVertexArray()!;
        gl.bindVertexArray(vao);
        gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
        gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(parte.pieza.v), gl.STATIC_DRAW);
        gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 28, 0);
        gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 28, 12);
        gl.vertexAttribPointer(2, 1, gl.FLOAT, false, 28, 24);
        for (let k = 0; k < 3; k++) gl.enableVertexAttribArray(k);
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
        gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(parte.pieza.f), gl.STATIC_DRAW);
        return { parte, vao, n: parte.pieza.f.length };
      });
      gl.bindVertexArray(null);
      this.piezas.set(id, l);
    }
    return l;
  }
}

// ---------- Cada muñeco ----------
/** Lo cerrados que están los ojos: un parpadeo cada pocos segundos, a ratos desiguales y alguna vez doble. */
const azar = (n: number) => Math.abs(Math.sin(n * 127.1 + 3.7) * 43758.5) % 1;
const parpadea = (s: number) => {
  const CADA = 4.2;
  const k = Math.floor(s / CADA);
  const cierra = (t: number) => (t > 0 && t < 0.2 ? Math.sin((t / 0.2) * Math.PI) ** 0.5 : 0);
  const t = s - k * CADA - azar(k) * (CADA - 0.7);
  return Math.max(cierra(t), azar(k + 0.5) > 0.75 ? cierra(t - 0.3) : 0);
};

const quieto = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Por dónde pasa el movimiento entero, para que siempre quepa: en metros de pantalla, [izquierda, abajo, derecha, arriba]. */
const cajas = new Map<string, Caja>();
const proyecta = (p: V, m: Movimiento, giroMas = 0): V => {
  const [a, b] = [(m.camara?.[0] ?? 28) + giroMas, m.camara?.[1] ?? 9].map((g) => g * RAD);
  const q = res(p, MIRA);
  const v = [Math.cos(a) * q[0] - Math.sin(a) * q[2], q[1], Math.sin(a) * q[0] + Math.cos(a) * q[2]];
  const w = [v[0], Math.cos(b) * v[1] - Math.sin(b) * v[2], Math.sin(b) * v[1] + Math.cos(b) * v[2]];
  const k = LEJOS / (LEJOS - w[2]);
  return [w[0] * k, w[1] * k, w[2]];
};
const MIRA: V = [0, 0.8, 0];
/** Lo que ocupa de pie y andando, se mire desde donde se mire. */
const SUELTO: Caja = [-0.62, -1, 0.62, 1.05];
/** A qué altura de su lienzo tiene los pies, visto desde `alza` grados: para plantarlo en un punto. De 0, abajo, a 1. */
export function piesEn(alza: number) {
  const [s, c] = [Math.sin(alza * RAD), Math.cos(alza * RAD)];
  return 0.035 + ((-0.8 * c * LEJOS) / (LEJOS + 0.8 * s) - SUELTO[1]) * (0.935 / (SUELTO[3] - SUELTO[1]));
}
const GORDO: Record<string, number> = { cabeza: 0.02, manoD: 0.07, manoI: 0.07, punteraD: 0.05, punteraI: 0.05, pecho: 0.12, cadera: 0.13, piernaD: 0.06, piernaI: 0.06, anteD: 0.05, anteI: 0.05, pieD: 0.07, pieI: 0.07, brazoD: 0.07, brazoI: 0.07 };
function encuadra(id: string, m: Movimiento, op: Opciones): Caja {
  const clave = `${id}|${Math.round((op.cuesta ?? 0) / 3)}`;
  let c = cajas.get(clave);
  if (!c) {
    c = [9, 9, -9, -9];
    const mete = (p: V, r: number) => {
      const v = proyecta(p, m);
      c![0] = Math.min(c![0], v[0] - r);
      c![1] = Math.min(c![1], v[1] - r);
      c![2] = Math.max(c![2], v[0] + r);
      c![3] = Math.max(c![3], v[1] + r);
    };
    if (!m.nadie) for (let i = 0; i < 48; i++) {
      const h = coloca(postura(m, i / 24, op), m.modo);
      for (const n in GORDO) mete(h.p[hueso(n)], GORDO[n]);
      mete(punto(h, "cabeza", REF.coronilla), 0.02);
      for (const s of [1, -1]) mete(punto(h, s > 0 ? "medio3D" : "medio3I", [REF.punta[0], REF.punta[1], s * REF.punta[2]]), 0.015);
    }
    for (const [o, donde, g] of m.objetos ?? []) for (const x of OBJETOS[o]()) {
      if (x.hueso) continue;
      const d = typeof donde === "function" ? donde(0) : donde;
      const s = x.mueve?.({ t: 0, banda: 0, cuesta: cuestaDe(op) });
      const q = giro(Y, g ?? 0);
      for (let i = 0; i < x.pieza.v.length; i += 7) {
        const p = [x.pieza.v[i], x.pieza.v[i + 1], x.pieza.v[i + 2]];
        mete(sum(gira(q, sum(s?.q ? gira(s.q, p) : p, s?.p ?? [0, 0, 0])), d ?? [0, 0, 0]), 0);
      }
    }
    if (m.recorte) c = m.recorte;
    cajas.set(clave, c);
  }
  return c;
}
const cuestaDe = (op: Opciones) => Math.atan((op.cuesta ?? 0) / 100) / RAD;

export class Muneco {
  private g2: CanvasRenderingContext2D;
  private fase = 0;
  private antes = 0;
  private pintado = 0;
  private caja?: Caja;
  private ultimo?: Huesos;
  private desde?: Huesos;
  private cambio = 1;
  private clave = "";
  private tAntes = 0;
  /** Para que no parpadeen todos a la vez. */
  private semilla = Math.random() * 1000;
  /** Sitio que se le ha dado en el lienzo común. */
  sitio = [0, 0, 0, 0];

  constructor(private cv: HTMLCanvasElement, public op: Pedido) {
    this.g2 = cv.getContext("2d")!;
  }

  /** Lo que mide en puntos, o nada si ahora no le toca pintarse. */
  mide(ahora: number): boolean {
    const [w, h] = [this.cv.clientWidth, this.cv.clientHeight];
    if (!w || !h || !EX[this.op.id]) return false;
    const chico = h < CHICO;
    if (chico && ahora - this.pintado < 28) return false;
    const d = Math.min(devicePixelRatio || 1, chico ? 2 : 2.5);
    this.sitio[2] = Math.min(2400, Math.round(w * d));
    this.sitio[3] = Math.min(2400, Math.round(h * d));
    this.pintado = ahora;
    return true;
  }

  /** Avanza y deja preparado todo lo que hay que pintar. */
  prepara(ahora: number) {
    const { op } = this;
    const m = EX[op.id];
    const dt = this.antes ? Math.min(0.1, (ahora - this.antes) / 1000) : 0;
    this.antes = ahora;
    const seg = typeof m.s === "function" ? m.s(op) : m.s;
    const parado = op.vel === 0 || (op.t === undefined && quieto());
    let t: number;
    if (op.t) t = this.fase = op.t();
    else t = this.fase = parado ? (op.vel === 0 ? this.fase : 0) : this.fase + dt / seg;
    const p = postura(op.vel === 0 && m.parado ? m.parado : m, t, op);
    // Vivo también cuando espera: respira y se mueve un poco.
    const s = ahora / 1000;
    if (!quieto()) {
      const calma = m.cd ? 0.35 : 1;
      p.res = topa((p.res ?? 0) + 0.5 * calma * (1 + Math.sin(s * 1.55)) * 0.5);
      p.cab = (p.cab ?? 0) + 0.7 * Math.sin(s * 0.9) * calma;
      p.cabG = (p.cabG ?? 0) + 1.2 * Math.sin(s * 0.53) * calma;
    }
    let h = coloca(p, m.modo);
    // Al cambiar de ejercicio, o si el momento salta, va de una postura a otra en vez de aparecer en ella.
    const clave = `${op.id}${op.vel === 0}`;
    const salto = Math.abs(t - this.tAntes);
    if (this.ultimo && (clave !== this.clave || (op.t && salto > 0.12 && Math.abs(salto - Math.round(salto)) > 0.06))) {
      this.desde = this.ultimo;
      this.cambio = 0;
    }
    this.clave = clave;
    this.tAntes = t;
    if (this.cambio < 1) {
      this.cambio = Math.min(1, this.cambio + dt / CAMBIO);
      h = entre(this.desde!, h, this.cambio ** 2 * (3 - 2 * this.cambio));
      // A medio camino, nada por debajo del suelo.
      let hunde = 0;
      for (const n in APOYA) hunde = Math.max(hunde, (m.suelo ?? 0) + APOYA[n] - h.p[hueso(n)][1]);
      if (hunde) h = { q: h.q, p: h.p.map((x) => [x[0], x[1] + hunde, x[2]]) };
    }
    this.ultimo = h;
    // Encuadre: entero y apoyado abajo. Si cambia, se va acercando.
    const [w, al] = [this.sitio[2], this.sitio[3]];
    let c = op.camara ? SUELTO : encuadra(op.id, m, op);
    if (op.lupa) {
      const [x, y] = proyecta(h.p[hueso(op.lupa[0])], m);
      const r = op.lupa[1];
      c = [x - r, y - r, x + r, y + r];
    }
    const pie = op.grande ? Math.min(0.2, 96 / this.cv.clientHeight) : 0.035;
    const alto = 1 - pie - 0.03;
    const esc = Math.min((w * 0.95) / (c[2] - c[0]), (al * alto) / (c[3] - c[1]));
    const hueco = (al * alto) / esc - (c[3] - c[1]);
    const abajo = c[1] - (op.grande ? Math.min(hueco * 0.35, 0.25) : 0) - (al * pie) / esc;
    const meta: Caja = [(c[0] + c[2]) / 2, abajo + al / esc / 2, (2 * esc) / w, (2 * esc) / al];
    const k = this.caja && dt < 0.1 ? 1 - Math.exp(-dt * 7) : 1;
    this.caja = this.caja ? (this.caja.map((x, i) => (i < 2 ? mezcla(x, meta[i], k) : x * (meta[i] / x) ** k)) as Caja) : meta;
    return { m, h, p, t, caja: this.caja, chico: this.cv.clientHeight < CHICO, vaiven: op.grande && !quieto() ? 7 * Math.sin(s * 0.28) : 0, banda: m.zancada ? t * m.zancada(op) : 0, fundido: this.cambio < 1 ? this.cambio : 1 };
  }

  pinta(g: Grafica, ahora: number) {
    const gl = g.gl;
    const { m, h, p, t, caja, chico, vaiven, banda, fundido } = this.prepara(ahora);
    const [x, y, w, al] = this.sitio;
    gl.viewport(x, y, w, al);
    gl.scissor(x, y, w, al);
    const [gc, ac] = this.op.camara?.() ?? [m.camara?.[0] ?? 28, m.camara?.[1] ?? 9];
    const cam = [(gc + vaiven) * RAD, ac * RAD];
    const suelo = m.suelo ?? 0;
    const comun = (u: Programa["u"]) => {
      gl.uniform4f(u.uGiro, Math.cos(cam[0]), Math.sin(cam[0]), Math.cos(cam[1]), Math.sin(cam[1]));
      gl.uniform3f(u.uMira, MIRA[0], MIRA[1], MIRA[2]);
      gl.uniform4f(u.uCaja, ...caja);
      gl.uniform3f(u.uTinte, TINTE[0], TINTE[1], TINTE[2]);
    };
    // Objetos, con sus partes en su sitio.
    const cosas: { vao: WebGLVertexArrayObject; n: number; q: number[]; p: V; sombra: boolean }[] = [];
    for (const [id, donde, gy] of m.objetos ?? []) for (const { parte, vao, n } of g.partes(id)) {
      const d = typeof donde === "function" ? donde(t - Math.floor(t)) : donde;
      const ih = parte.hueso ? hueso(parte.hueso) : -1;
      const s = ih >= 0 ? { q: h.q[ih], p: res(h.p[ih], gira(h.q[ih], REPOSO[ih])) } : parte.mueve?.({ t, banda, cuesta: cuestaDe(this.op) });
      const q = giro(Y, gy ?? 0);
      cosas.push({ vao, n, q: s?.q ? qq(q, s.q) : q, p: sum(gira(q, s?.p ?? [0, 0, 0]), d ?? [0, 0, 0]), sombra: !["esterilla", "pared", "muro"].includes(id) });
    }
    const nivel = g.niveles[al < LIGERA ? 1 : 0];
    const ligero = g.niveles[1];
    const { p: po, u: uo } = g.objeto;
    const { p: pc, u: uc } = g.cuerpo;
    // Lo que no cambia entre la figura y sus sombras se manda una sola vez.
    if (cosas.length) {
      gl.useProgram(po);
      comun(uo);
      gl.uniform3fv(uo.uMat, MATERIALES);
      gl.uniform1f(uo.uBanda, banda);
      gl.uniform1f(uo.uFundido, fundido);
    }
    if (!m.nadie) {
      gl.useProgram(pc);
      comun(uc);
      this.huesos(gl, uc, h);
      gl.uniform1f(uc.uAire, p.res ?? 0);
      gl.uniform2f(uc.uAxila, axila(h, "D"), axila(h, "I"));
      for (const [n, c] of COLORES) gl.uniform3f(uc[n], c[0], c[1], c[2]);
      this.musculos(gl, uc, m, p, Math.max(p.ojos ?? 0, quieto() ? 0 : parpadea(ahora / 1000 + this.semilla)));
    }
    const pinta = (sombra: V | null, fuerza = 0) => {
      const us = (u: Programa["u"], alto: number) => {
        gl.uniform4f(u.uSombra, sombra?.[0] ?? 0, sombra?.[1] ?? 0, alto, sombra ? 1 : 0);
        gl.uniform4f(u.uNegra, NEGRO[0] * fuerza, NEGRO[1] * fuerza, NEGRO[2] * fuerza, fuerza);
      };
      if (cosas.length) {
        gl.useProgram(po);
        us(uo, 0);
        for (const o of cosas) {
          if (sombra && !o.sombra) continue;
          gl.uniform4fv(uo.uQ, o.q);
          gl.uniform3f(uo.uT, o.p[0], o.p[1], o.p[2]);
          gl.bindVertexArray(o.vao);
          gl.drawElements(gl.TRIANGLES, o.n, gl.UNSIGNED_SHORT, 0);
        }
      }
      if (m.nadie) return;
      gl.useProgram(pc);
      us(uc, suelo);
      const malla = sombra ? ligero : nivel;
      gl.bindVertexArray(malla.vao);
      for (const k of [0, m.modo?.descalzo ? 2 : 1]) {
        if (!sombra) gl.uniform1f(uc.uParte, k || (m.modo?.descalzo ? -1 : 0));
        gl.drawElements(gl.TRIANGLES, malla.tramos[k][1], gl.UNSIGNED_SHORT, malla.tramos[k][0] * 2);
      }
    };
    gl.disable(gl.BLEND);
    pinta(null);
    // Sombra en el suelo: la silueta aplastada, varias veces con la luz un poco movida para que el borde sea blando.
    gl.enable(gl.BLEND);
    gl.enable(gl.STENCIL_TEST);
    gl.depthMask(false);
    const capas = chico ? 3 : 10;
    for (let i = 0; i < capas; i++) {
      // Repartidas en espiral: el centro queda oscuro y el borde se va.
      const a = i * 2.4;
      const r = (chico ? 0.05 : 0.085) * Math.sqrt((i + 0.5) / capas);
      // Cada capa, una sola vez por punto: un brazo sobre otro no hace más sombra.
      gl.stencilFunc(gl.GREATER, i + 1, 255);
      gl.stencilOp(gl.KEEP, gl.KEEP, gl.REPLACE);
      pinta([-0.2 + Math.cos(a) * r, -0.12 + Math.sin(a) * r], SOMBRA / capas);
    }
    gl.depthMask(true);
    gl.disable(gl.STENCIL_TEST);
    this.hecho = { m, h, caja, vaiven };
  }

  private huesos(gl: WebGL2RenderingContext, u: Programa["u"], h: Huesos) {
    for (let i = 0; i < N; i++) {
      let q = h.q[i];
      const o = res(h.p[i], gira(q, REPOSO[i]));
      // Un giro y su opuesto son el mismo, pero al mezclarlos no da igual: cada hueso, con el signo del anterior. Si lo
      // decidiera cada punto por su cuenta, con el brazo arriba unos irían por un lado y sus vecinos por el otro.
      const a = ANTES[i] * 4;
      if (a >= 0 && q[0] * QS[a] + q[1] * QS[a + 1] + q[2] * QS[a + 2] + q[3] * QS[a + 3] < 0) q = q.map((x) => -x);
      QS.set(q, i * 4);
      DS[i * 4] = 0.5 * (o[0] * q[3] + o[1] * q[2] - o[2] * q[1]);
      DS[i * 4 + 1] = 0.5 * (-o[0] * q[2] + o[1] * q[3] + o[2] * q[0]);
      DS[i * 4 + 2] = 0.5 * (o[0] * q[1] - o[1] * q[0] + o[2] * q[3]);
      DS[i * 4 + 3] = -0.5 * (o[0] * q[0] + o[1] * q[1] + o[2] * q[2]);
    }
    gl.uniform4fv(u.uQ, QS);
    gl.uniform4fv(u.uD, DS);
  }

  private musculos(gl: WebGL2RenderingContext, u: Programa["u"], m: Movimiento, p: Postura, parpado: number) {
    const c = m.cd ? COLOR_C : COLOR_F;
    gl.uniform3f(u.uMusculo, c[0], c[1], c[2]);
    gl.uniform1f(u.uManga, m.manga ?? 0.6);
    let n = 0;
    let mayor = 0;
    for (const q of m.on) {
      const f = (l: string) => topa(p[`e_${q}${l}`] ?? p[`e_${q}`] ?? p[`esf${l}`] ?? p.esf ?? 1);
      mayor = Math.max(mayor, f("D"), f("I"));
      for (const z of MUSCULOS[q]) {
        if (n >= MAX_MUSCULOS) break;
        MA.set(z.slice(0, 4), n * 4);
        MB.set(z.slice(4, 8), n * 4);
        MF.set([f("D"), f("I"), Math.cos(z[8] * RAD), Math.sin(z[8] * RAD)], n * 4);
        n++;
      }
    }
    // En los de ritmo el gesto es fijo: si siguiera a cada pierna, iría a tirones.
    gl.uniform2f(u.uGesto, parpado, m.gesto ?? suave(0.5, 1, mayor));
    gl.uniform1i(u.uCuantos, n);
    if (!n) return;
    gl.uniform4fv(u.uMa, MA, 0, n * 4);
    gl.uniform4fv(u.uMb, MB, 0, n * 4);
    gl.uniform4fv(u.uMf, MF, 0, n * 4);
  }

  private hecho?: { m: Movimiento; h: Huesos; caja: Caja; vaiven: number };

  /** Del lienzo común al suyo, y encima los números de la guía. */
  copia(g: Grafica) {
    const [x, y, w, h] = this.sitio;
    if (this.cv.width !== w || this.cv.height !== h) [this.cv.width, this.cv.height] = [w, h];
    else this.g2.clearRect(0, 0, w, h);
    const { m, h: hu, caja } = this.hecho!;
    const f = this.fase - Math.floor(this.fase);
    this.g2.globalAlpha = m.corte ? topa(Math.min(f / 0.03, (0.985 - f) / 0.03)) : 1;
    this.g2.drawImage(g.cv, x, g.cv.height - y - h, w, h, 0, 0, w, h);
    this.g2.globalAlpha = 1;
    if (this.op.marcas && m.marcas) this.numera(m, hu, caja);
  }

  private numera(m: Movimiento, h: Huesos, c: Caja) {
    const g = this.g2;
    const [, , W, H] = this.sitio;
    const d = H / this.cv.clientHeight;
    g.font = `700 ${17 * d}px Bahnschrift,system-ui,sans-serif`;
    g.textAlign = "center";
    g.textBaseline = "middle";
    m.marcas!.forEach((q, i) => {
      const v = proyecta(typeof q[0] === "string" ? punto(h, q[0] as string, q[1] as V) : (q as V), m, this.hecho!.vaiven);
      const x = ((v[0] - c[0]) * c[2] * 0.5 + 0.5) * W;
      const y = (0.5 - (v[1] - c[1]) * c[3] * 0.5) * H;
      g.fillStyle = C.acento;
      g.beginPath();
      g.arc(x, y, 15 * d, 0, 7);
      g.fill();
      g.fillStyle = C.sombra;
      g.fillText(`${i + 1}`, x, y + d);
    });
  }

  /** Sin WebGL: la figura en trazos gruesos. */
  plano(ahora: number) {
    const g = this.g2;
    const [, , W, H] = this.sitio;
    if (this.cv.width !== W || this.cv.height !== H) [this.cv.width, this.cv.height] = [W, H];
    g.clearRect(0, 0, W, H);
    const { m, h, caja: c, vaiven } = this.prepara(ahora);
    this.hecho = { m, h, caja: c, vaiven };
    if (m.nadie) return;
    const en = (n: string) => {
      const v = proyecta(h.p[hueso(n)], m, vaiven);
      return [((v[0] - c[0]) * c[2] * 0.5 + 0.5) * W, (0.5 - (v[1] - c[1]) * c[3] * 0.5) * H] as const;
    };
    g.lineCap = g.lineJoin = "round";
    const metro = c[3] * 0.5 * H;
    const linea = (color: string, ancho: number, ...n: string[]) => {
      g.strokeStyle = color;
      g.lineWidth = ancho * metro;
      g.beginPath();
      n.forEach((x, i) => (i ? g.lineTo(...en(x)) : g.moveTo(...en(x))));
      g.stroke();
    };
    for (const l of ["I", "D"]) {
      if (l === "D") linea(C.camiseta, 0.22, "cadera", "dorsal", "pecho"), linea(C.piel, 0.1, "cuello", "cabeza");
      linea(l === "D" ? C.piel : C.claro, 0.11, `muslo${l}`, `pierna${l}`, `pie${l}`);
      linea(C.suela, 0.07, `pie${l}`, `puntera${l}`);
      linea(l === "D" ? C.piel : C.claro, 0.08, `brazo${l}`, `ante${l}`, `mano${l}`);
    }
    const [x, y] = en("cabeza");
    g.fillStyle = C.pelo;
    g.beginPath();
    g.arc(x, y - 0.05 * metro, 0.1 * metro, 0, 7);
    g.fill();
    if (this.op.marcas && m.marcas) this.numera(m, h, c);
  }
}

/** De qué hueso toma el signo cada uno: de su mitad de arriba, si la tiene, o de su padre. */
const ANTES = HUESOS.map(([n, padre]) => {
  const mitad = /[DI]$/.test(n) ? hueso(n.replace(/([DI])$/, "0$1")) : undefined;
  return mitad ?? padre;
});
const QS = new Float32Array(N * 4);
const DS = new Float32Array(N * 4);
const MA = new Float32Array(MAX_MUSCULOS * 4);
const MB = new Float32Array(MAX_MUSCULOS * 4);
const MF = new Float32Array(MAX_MUSCULOS * 4);
const SOMBRA = 0.42;
let COLORES: [string, V][] = [];
let COLOR_F: V = [];
let COLOR_C: V = [];
let TINTE: V = [];
let NEGRO: V = [];
const MATERIALES = new Float32Array(21);
let paleta = "";
/** Los colores del tema, por si ha cambiado. */
function colores() {
  const k = Object.values(C).join();
  if (k === paleta) return;
  paleta = k;
  COLORES = [["uPiel", rgb(C.piel)], ["uPelo", rgb(C.pelo)], ["uCamiseta", rgb(C.camiseta)], ["uPantalon", rgb(C.pantalon)], ["uZapatilla", rgb(C.zapatilla)], ["uSuela", rgb(C.suela)]];
  COLOR_F = rgb(C.f);
  COLOR_C = rgb(C.c);
  NEGRO = rgb(C.sombra);
  // Las sombras tiran al color del fondo, no al gris.
  const s = NEGRO.map((x) => x + 0.25);
  const alto = Math.max(...s);
  TINTE = s.map((x) => mezcla(1, x / alto, 0.55));
  [C.objeto, C.claro, C.acento, C.p, C.tela, C.objeto, C.oscuro].forEach((c, i) => MATERIALES.set(rgb(c), i * 3));
}

// ---------- El taller: todos a la vez ----------
const todos = new Set<Muneco>();
let grafica: Grafica | null | undefined;
let reloj = 0;
let cargando = false;

async function carga() {
  if (cargando) return;
  cargando = true;
  try {
    const r = await fetch(urlCuerpo);
    if (!r.ok) throw new Error(`cuerpo.bin: ${r.status}`);
    grafica = new Grafica(await r.arrayBuffer());
  } catch (e) {
    console.warn("Muñeco en 3D no disponible:", e);
    grafica = null;
  }
}

function vuelta(ahora: number) {
  reloj = todos.size ? requestAnimationFrame(vuelta) : 0;
  if (grafica === undefined || grafica?.perdida) return;
  const toca = [...todos].filter((m) => m.mide(ahora));
  if (!toca.length) return;
  colores();
  if (!grafica) return toca.forEach((m) => m.plano(ahora));
  const g = grafica;
  // De más alto a más bajo, en filas. Lo que no cabe, en otra tanda.
  toca.sort((a, b) => b.sitio[3] - a.sitio[3]);
  const MAX = 4096;
  while (toca.length) {
    let [x, y, fila, ancho] = [0, 0, 0, 0];
    const tanda: Muneco[] = [];
    while (toca.length) {
      const [, , w, h] = toca[0].sitio;
      if (x && x + w > Math.max(2048, ancho)) [x, y, fila] = [0, y + fila, 0];
      if (tanda.length && y + h > MAX) break;
      const m = toca.shift()!;
      m.sitio[0] = x;
      m.sitio[1] = y;
      x += w;
      fila = Math.max(fila, h);
      ancho = Math.max(ancho, x);
      tanda.push(m);
    }
    const [W, H] = [Math.max(g.cv.width, ancho), Math.max(g.cv.height, y + fila)];
    if (g.cv.width !== W || g.cv.height !== H) [g.cv.width, g.cv.height] = [W, H];
    const gl = g.gl;
    gl.disable(gl.SCISSOR_TEST);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT | gl.STENCIL_BUFFER_BIT);
    gl.enable(gl.SCISSOR_TEST);
    for (const m of tanda) m.pinta(g, ahora);
    for (const m of tanda) m.copia(g);
  }
}

/** Empieza a moverse; devuelve cómo pararlo. */
export function anima(m: Muneco) {
  void carga();
  todos.add(m);
  reloj ||= requestAnimationFrame(vuelta);
  return () => void todos.delete(m);
}

/** Para comprobar y sacar hojas: pinta ya uno en un momento dado. */
export async function pintaYa(m: Muneco, ahora: number) {
  await carga();
  while (grafica === undefined) await new Promise((r) => setTimeout(r, 20));
  colores();
  if (!m.mide(ahora + 1e6)) return;
  if (!grafica) return m.plano(ahora);
  const g = grafica;
  m.sitio[0] = m.sitio[1] = 0;
  if (g.cv.width < m.sitio[2] || g.cv.height < m.sitio[3]) [g.cv.width, g.cv.height] = [Math.max(g.cv.width, m.sitio[2]), Math.max(g.cv.height, m.sitio[3])];
  g.gl.disable(g.gl.SCISSOR_TEST);
  g.gl.clear(g.gl.COLOR_BUFFER_BIT | g.gl.DEPTH_BUFFER_BIT | g.gl.STENCIL_BUFFER_BIT);
  g.gl.enable(g.gl.SCISSOR_TEST);
  m.pinta(g, ahora);
  m.copia(g);
}
