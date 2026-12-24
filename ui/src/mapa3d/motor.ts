import { type Alto, Alturas, clave, cuestas } from "./alturas";
import { type Camara, type Camino, type Centro, choca, HONDO, LADO, ojo, type Ojo, type P2, type P3, rayo, realce } from "./cuentas";
import { cielo as progCielo, linea as progLinea, terreno as progTerreno } from "./sombreadores";

/**
 * El mapa en 3D: un lienzo de WebGL que pinta el terreno por cuadros, con más detalle cuanto más cerca, el camino encima y
 * el cielo. Solo pinta cuando algo cambia. Lo que va con letras (paradas, caras) lo pone la página por encima (Mapa3D.tsx).
 */

type V3 = [number, number, number];
/** Lo que se ve: los cuadros de imagen, si los hay, y hasta qué nivel llegan. */
export type Capa = { /** 0 satélite, 1 mapa, 2 relieve */ modo: 0 | 1 | 2; url?: (id: string) => string; max: number; /** Dibujados en SVG. */ svg?: boolean };
export type Colores = { bajo: V3; medio: V3; alto: V3; linea: V3; mar: V3; aire: V3; cielo: V3; borde: V3; resto: V3 };
type Programa = { p: WebGLProgram; u: Record<string, WebGLUniformLocation | null> };
type Malla = { vao: WebGLVertexArrayObject; n: number };
/** Un cuadro del terreno. `foto`: sin pedir, `null` si no la hay, o su textura. */
type Nodo = { z: number; x: number; y: number; padre?: Nodo; hijos?: Nodo[]; oeste: number; norte: number; lado: number; foto?: WebGLTexture | null; visto: number };

/** Si el navegador puede con ello: sin esto, ni se intenta. */
export const HAY_3D = typeof WebGL2RenderingContext !== "undefined" && typeof DecompressionStream !== "undefined";
/** Cuántos andan por la ruta, como mucho, con su color en el camino. */
const GENTE = 12;
const A_LA_VEZ = 8;
/** Los niveles más de lejos: se piden antes que nada. */
const RAIZ = 7;

export class Motor {
  private gl: WebGL2RenderingContext;
  private tierra!: Programa;
  private raya!: Programa;
  private aire!: Programa;
  private mallas = new Map<number, Malla>();
  private trozos!: { vao: WebGLVertexArrayObject; buf: WebGLBuffer; n: number };
  private raices: Nodo[] = [];
  private fotos = new Set<Nodo>();
  private fotograma = 0;
  private pidiendo = new Set<string>();
  private fallos = new Map<string, number>();
  private quiere: { que: "alto" | "foto"; n: Nodo; lejos: number }[] = [];
  private reloj = 0;
  private antes = 0;
  private muerto = false;
  private rayaDe = -1;
  private version = 0;
  alturas: Alturas;
  capa: Capa = { modo: 2, max: HONDO + 1 };
  colores!: Colores;
  camara: Camara = { x: 0, y: 0, z: 0, d: 10000, giro: 0, alza: 0.9 };
  gente: { km: number; color: V3 }[] = [];
  /** Lo que se mueve solo (acercarse, el vuelo): se llama en cada fotograma, y devuelve si sigue. */
  mueve?: (dt: number) => boolean;
  /** Tras cada fotograma: para poner lo que va encima. */
  pintado?: (o: Ojo) => void;
  perdido?: () => void;
  readonly movil = matchMedia("(pointer: coarse)").matches;

  constructor(public cv: HTMLCanvasElement, sitio: string, private c: Centro, private camino: Camino) {
    const gl = cv.getContext("webgl2", { alpha: false, antialias: true, powerPreference: "high-performance" });
    if (!gl) throw new Error("sin WebGL2");
    this.gl = gl;
    this.alturas = new Alturas(sitio, c);
    // Lo que rodea a la ruta: los cuadros de más lejos que la tocan, con lo que se ve al fondo.
    const s = 2 ** RAIZ, m = 70000 / c.k;
    const [x0, x1] = [c.x + Math.min(...camino.x) / c.k - m, c.x + Math.max(...camino.x) / c.k + m], [y0, y1] = [c.y - Math.max(...camino.y) / c.k - m, c.y - Math.min(...camino.y) / c.k + m];
    for (let x = Math.floor(x0 * s); x <= Math.floor(x1 * s); x++) for (let y = Math.floor(y0 * s); y <= Math.floor(y1 * s); y++) this.raices.push(this.nodo(RAIZ, x, y));
    cv.addEventListener("webglcontextlost", (e) => (e.preventDefault(), this.perdido?.()));
    cv.addEventListener("webglcontextrestored", () => {
      this.olvida();
      this.prepara();
      this.pide();
    });
    this.prepara();
  }

  private nodo(z: number, x: number, y: number, padre?: Nodo): Nodo {
    const lado = this.c.k / 2 ** z;
    return { z, x, y, padre, lado, oeste: x * lado - this.c.x * this.c.k, norte: this.c.y * this.c.k - y * lado, visto: 0 };
  }

  private programa([v, f]: string[]): Programa {
    const gl = this.gl, p = gl.createProgram();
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
    this.tierra = this.programa(progTerreno);
    this.raya = this.programa(progLinea(GENTE));
    this.aire = this.programa(progCielo);
    this.mallas.clear();
    // Un trozo del camino: un rectángulo, repetido con sus dos puntas.
    const vao = gl.createVertexArray()!, buf = gl.createBuffer()!;
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, 0, 1, 0, -1, 1, 1, 1]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    for (const i of [1, 2]) {
      gl.enableVertexAttribArray(i);
      gl.vertexAttribPointer(i, 4, gl.FLOAT, false, 16, (i - 1) * 16);
      gl.vertexAttribDivisor(i, 1);
    }
    gl.bindVertexArray(null);
    this.trozos = { vao, buf, n: this.camino.k.length - 1 };
    this.rayaDe = -1;
    gl.enable(gl.CULL_FACE);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  /** Una cuadrícula de `n` casillas de lado, con una falda alrededor que tapa las juntas entre cuadros de distinto detalle. */
  private malla(n: number): Malla {
    let m = this.mallas.get(n);
    if (m) return m;
    const gl = this.gl, v: number[] = [], f: number[] = [];
    for (let j = 0; j <= n; j++) for (let i = 0; i <= n; i++) v.push(i / n, j / n, 0);
    for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
      const a = j * (n + 1) + i, b = a + n + 1;
      f.push(a, b, a + 1, a + 1, b, b + 1);
    }
    const borde = (de: (i: number) => [number, number]) => {
      const o = v.length / 3;
      for (let i = 0; i <= n; i++) {
        const [x, y] = de(i);
        v.push(x / n, y / n, 0, x / n, y / n, 1);
      }
      for (let i = 0; i < n; i++) f.push(o + 2 * i, o + 2 * i + 2, o + 2 * i + 1, o + 2 * i + 2, o + 2 * i + 3, o + 2 * i + 1);
    };
    // Cada lado, en el sentido en que su falda mira hacia fuera.
    borde((i) => [i, 0]);
    borde((i) => [n - i, n]);
    borde((i) => [0, n - i]);
    borde((i) => [n, i]);
    const vao = gl.createVertexArray()!;
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(v), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(f), gl.STATIC_DRAW);
    gl.bindVertexArray(null);
    m = { vao, n: f.length };
    this.mallas.set(n, m);
    return m;
  }

  /** Las texturas se han ido con el contexto: se vuelven a hacer. */
  private olvida() {
    for (const n of this.fotos) n.foto = undefined;
    this.fotos.clear();
    for (const a of this.alturas.cuadros.values()) if (a) a.tex = a.cuestas = undefined;
  }

  ponCapa(c: Capa) {
    this.capa = c;
    this.version++;
    const quita = (n: Nodo) => {
      if (n.foto) this.gl.deleteTexture(n.foto);
      n.foto = undefined;
      n.hijos?.forEach(quita);
    };
    this.raices.forEach(quita);
    this.fotos.clear();
    this.pide();
  }

  /** Que se pinte en el próximo fotograma. */
  pide() {
    if (!this.reloj && !this.muerto) this.reloj = requestAnimationFrame((t) => this.vuelta(t));
  }

  /** Mueve algo hasta que diga que ha acabado. */
  anda(f?: (dt: number) => boolean) {
    this.mueve = f;
    this.antes = 0;
    this.pide();
  }

  cierra() {
    this.muerto = true;
    cancelAnimationFrame(this.reloj);
    this.gl.getExtension("WEBGL_lose_context")?.loseContext();
  }

  // ---------- Preguntas ----------
  get realce() {
    return realce(this.camara.d);
  }
  suelo = (x: number, y: number) => this.alturas.en(x, y) * this.realce;
  get ojo() {
    return ojo(this.camara, this.cv.clientWidth || 1, this.cv.clientHeight || 1);
  }
  /** Lo que hay debajo de un punto de la pantalla. */
  bajo(x: number, y: number, o = this.ojo): P3 | undefined {
    return choca(o.en, rayo(o, x, y), this.suelo, Math.max(150000, this.camara.d * 4));
  }
  /** Si entre el ojo y un punto hay un monte. */
  tapado(p: P3, o: Ojo) {
    const v = [p[0] - o.en[0], p[1] - o.en[1], p[2] - o.en[2]], d = Math.hypot(...v), r = this.realce;
    for (let i = 1; i < 32; i++) {
      const t = 1 - (1 - i / 32) ** 1.6;
      if (this.alturas.en(o.en[0] + v[0] * t, o.en[1] + v[1] * t) * r > o.en[2] + v[2] * t + 15 + d * 0.006 * (1 - t)) return true;
    }
    return false;
  }
  /** Ya hay suelo que enseñar. */
  get listo() {
    return this.alturas.cuadros.size > 0 && !this.quiere.some((q) => q.que === "alto" && q.n.z < 11);
  }

  // ---------- Pintar ----------
  private vuelta(ahora: number) {
    this.reloj = 0;
    const { gl, cv } = this;
    if (gl.isContextLost()) return;
    const dt = this.antes ? Math.min(0.1, (ahora - this.antes) / 1000) : 1 / 60;
    this.antes = ahora;
    if (this.mueve && !this.mueve(dt)) this.mueve = undefined;
    const [w, h] = [cv.clientWidth, cv.clientHeight];
    if (!w || !h) return;
    const px = Math.min(devicePixelRatio || 1, 2);
    if (cv.width !== Math.round(w * px) || cv.height !== Math.round(h * px)) [cv.width, cv.height] = [Math.round(w * px), Math.round(h * px)];
    this.fotograma++;
    const o = this.ojo, r = this.realce;
    // Lo más cerca y lo más lejos que se pinta: cuanto más juntos, menos se pelean dos cosas pegadas.
    const alto = Math.max(20, o.en[2] - this.suelo(o.en[0], o.en[1]));
    const cerca = Math.max(4, Math.min(alto, this.camara.d) * 0.12), lejos = 420000 + this.camara.d;
    const [C, E] = [(lejos + cerca) / (lejos - cerca), (2 * lejos * cerca) / (lejos - cerca)];
    const [sx, sy] = [(2 * o.f) / w, (2 * o.f) / h];
    const M = new Float32Array(16);
    for (let i = 0; i < 3; i++) [M[i * 4], M[i * 4 + 1], M[i * 4 + 2], M[i * 4 + 3]] = [o.der[i] * sx, o.arr[i] * sy, C * o.fre[i], o.fre[i]];
    M[14] = -E;
    this.quiere = [];
    const hojas: { n: Nodo; d: number }[] = [];
    for (const n of this.raices) this.recorre(n, o, r, px, hojas);
    hojas.sort((a, b) => a.d - b.d);

    const k = this.colores;
    gl.viewport(0, 0, cv.width, cv.height);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    // El cielo.
    gl.disable(gl.DEPTH_TEST);
    gl.useProgram(this.aire.p);
    const va = (u: string, a: V3 | P3, f = 1) => gl.uniform3f(this.aire.u[u], a[0] * f, a[1] * f, a[2] * f);
    va("uDer", o.der, w / 2 / o.f), va("uArr", o.arr, h / 2 / o.f), va("uFre", o.fre), va("uAire", k.aire), va("uCielo", k.cielo);
    gl.bindVertexArray(this.malla(16).vao);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.enable(gl.DEPTH_TEST);

    // El terreno.
    const { p, u } = this.tierra;
    gl.useProgram(p);
    const bruma = Math.max(60000, this.camara.d * 3.2);
    gl.uniformMatrix4fv(u.uVista, false, M);
    gl.uniform1f(u.uRealce, r);
    gl.uniform1f(u.uLejos, bruma);
    for (const [n, c] of [["uAire", k.aire], ["uBajo", k.bajo], ["uMedio", k.medio], ["uAlto", k.alto], ["uLinea", k.linea], ["uMar", k.mar]] as const) gl.uniform3f(u[n], ...c);
    gl.uniform1f(u.uLuz, this.capa.modo === 2 ? 1 : this.capa.modo === 0 ? 0.55 : 0.65);
    gl.uniform1f(u.uCada, this.camara.d > 60000 ? 200 : this.camara.d > 22000 ? 100 : this.camara.d > 7000 ? 50 : 20);
    gl.uniform1f(u.uTope, Math.max(400, ...[...this.alturas.cuadros.values()].map((a) => (a ? a.max : 0))));
    gl.uniform1i(u.uAlturas, 0);
    gl.uniform1i(u.uCuestas, 1);
    gl.uniform1i(u.uFoto, 2);
    for (const { n } of hojas) {
      const a = this.alto(n);
      if (!a) continue;
      this.texturas(a.a, a.n);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, a.a.tex!);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, a.a.cuestas!);
      gl.uniform3f(u.uTrozoA, ...trozo(n, a.n));
      let f: Nodo | undefined = this.capa.url ? n : undefined;
      while (f && !f.foto) f = f.padre;
      if (f) {
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, f.foto!);
        gl.uniform3f(u.uTrozoF, ...trozo(n, f));
        f.visto = this.fotograma;
      }
      gl.uniform1i(u.uModo, this.capa.url ? (f ? this.capa.modo : 3) : 2);
      gl.uniform3f(u.uEsquina, n.oeste - o.en[0], n.norte - o.en[1], -o.en[2]);
      gl.uniform1f(u.uLado, n.lado);
      gl.uniform1f(u.uFalda, (n.lado * 0.04 + 20) * r);
      const m = this.malla(Math.max(8, Math.min(this.movil ? 32 : 64, 128 / 2 ** Math.max(0, n.z - HONDO))));
      gl.bindVertexArray(m.vao);
      gl.drawElements(gl.TRIANGLES, m.n, gl.UNSIGNED_SHORT, 0);
    }
    this.pintaCamino(M, o, r, [C, E], cerca, bruma, w, h);
    gl.bindVertexArray(null);
    this.trae();
    this.limpia();
    this.pintado?.(o);
    if (this.mueve) this.pide();
  }

  private pintaCamino(M: Float32Array, o: Ojo, r: number, fondo: P2, cerca: number, bruma: number, w: number, h: number) {
    const gl = this.gl, { p, u } = this.raya, k = this.colores;
    gl.bindVertexArray(this.trozos.vao);
    if (this.rayaDe !== this.alturas.n) {
      this.rayaDe = this.alturas.n;
      const c = this.camino, d = new Float32Array(c.k.length * 4);
      for (let i = 0; i < c.k.length; i++) d.set([c.x[i], c.y[i], this.alturas.en(c.x[i], c.y[i]) + 3, c.k[i]], i * 4);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.trozos.buf);
      gl.bufferData(gl.ARRAY_BUFFER, d, gl.DYNAMIC_DRAW);
    }
    gl.useProgram(p);
    gl.uniformMatrix4fv(u.uVista, false, M);
    gl.uniform3f(u.uOjo, ...o.en);
    gl.uniform2f(u.uPantalla, w, h);
    gl.uniform2f(u.uFondo, ...fondo);
    gl.uniform1f(u.uRealce, r);
    gl.uniform1f(u.uCerca, cerca * 1.02);
    gl.uniform1f(u.uLejos, bruma);
    gl.uniform3f(u.uAire, ...k.aire);
    const g = [...this.gente].sort((a, b) => a.km - b.km).slice(0, GENTE);
    gl.uniform1i(u.uCuantos, g.length);
    if (g.length) {
      gl.uniform1fv(u.uAndado, g.map((x) => x.km));
      gl.uniform4fv(u.uColor, g.flatMap((x) => [...x.color, 1]));
    }
    gl.uniform4f(u.uResto, ...k.resto, 0.92);
    gl.enable(gl.BLEND);
    gl.disable(gl.CULL_FACE);
    gl.depthMask(false);
    const pasa = (grosor: number, uno: [number, number, number, number], fuerza: number, trazo = 0) => {
      gl.uniform1f(u.uGrosor, grosor);
      gl.uniform4f(u.uUno, ...uno);
      gl.uniform1f(u.uFuerza, fuerza);
      gl.uniform1f(u.uTrazo, trazo);
      gl.uniform1f(u.uPuntas, trazo ? 0 : 1);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, this.trozos.n);
    };
    // Lo que tapa un monte, a trazos y flojo.
    gl.depthFunc(gl.GREATER);
    pasa(2.4, [0, 0, 0, 0], 0.5, (22 * this.camara.d) / o.f / 1000);
    gl.depthFunc(gl.LEQUAL);
    pasa(5.4, [...k.borde, 0.85], 1);
    pasa(3.4, [0, 0, 0, 0], 1);
    gl.depthFunc(gl.LESS);
    gl.depthMask(true);
    gl.enable(gl.CULL_FACE);
    gl.disable(gl.BLEND);
  }

  /** Las alturas con que se pinta un cuadro: las suyas o las del más fino que haya por encima. */
  private alto(n: Nodo): { a: Alto; n: Nodo } | undefined {
    for (let m: Nodo | undefined = n; m; m = m.padre) {
      const a = m.z <= HONDO ? this.alturas.cuadros.get(clave(m.z, m.x, m.y)) : undefined;
      if (a) return { a, n: m };
    }
  }

  private recorre(n: Nodo, o: Ojo, r: number, px: number, hojas: { n: Nodo; d: number }[]) {
    const a = this.alto(n);
    const [bajo, arriba] = a ? [a.a.min * r, a.a.max * r] : [0, 1000];
    const caja = [n.oeste - o.en[0], n.oeste + n.lado - o.en[0], n.norte - n.lado - o.en[1], n.norte - o.en[1], bajo - o.en[2], arriba - o.en[2]];
    if (!dentro(caja, o)) return;
    const fuera = (i: number) => Math.max(0, caja[i], -caja[i + 1]);
    const d = Math.max(1, Math.hypot(fuera(0), fuera(2), fuera(4)));
    const id = clave(n.z, n.x, n.y);
    const suyo = n.z > HONDO ? undefined : this.alturas.cuadros.get(id);
    if (n.z <= HONDO && suyo === undefined) this.quiere.push({ que: "alto", n, lejos: d });
    if (this.capa.url && n.foto === undefined && n.z <= this.capa.max) this.quiere.push({ que: "foto", n, lejos: d });
    const grande = ((n.lado / d) * o.f * px) / 256 > (this.movil ? 2 : 1.15);
    // Hay más detalle si está el de este nivel: los cuadros van por franjas, cada vez más estrechas.
    const sinFoto = !this.capa.url || n.foto === null, sinAlto = n.z >= HONDO + (this.capa.url ? 0 : 1) || suyo === null;
    if (grande && n.z < Math.max(this.capa.max, HONDO) && !(sinFoto && sinAlto)) {
      n.hijos ??= [0, 1, 2, 3].map((i) => this.nodo(n.z + 1, n.x * 2 + (i & 1), n.y * 2 + (i >> 1), n));
      for (const h of n.hijos) this.recorre(h, o, r, px, hojas);
    } else hojas.push({ n, d });
  }

  private texturas(a: Alto, n: Nodo) {
    if (a.tex) return;
    const gl = this.gl;
    const nueva = (dentro: number, formato: number, tipo: number, datos: ArrayBufferView, filtro: number) => {
      const t = gl.createTexture()!;
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
      gl.texImage2D(gl.TEXTURE_2D, 0, dentro, LADO, LADO, 0, formato, tipo, datos);
      for (const [p, v] of [[gl.TEXTURE_MIN_FILTER, filtro], [gl.TEXTURE_MAG_FILTER, filtro], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, p, v);
      return t;
    };
    a.tex = nueva(gl.R16I, gl.RED_INTEGER, gl.SHORT, a.v, gl.NEAREST);
    a.cuestas = nueva(gl.RG16F, gl.RG, gl.FLOAT, cuestas(a.v, n.lado / (LADO - 3)), gl.LINEAR);
  }

  // ---------- Traer lo que falta ----------
  private trae() {
    // Primero lo de lejos, que tapa los huecos, y de cada nivel lo más cercano.
    this.quiere.sort((a, b) => a.n.z - b.n.z || Number(a.que === "foto") - Number(b.que === "foto") || a.lejos - b.lejos);
    const ahora = performance.now();
    for (const q of this.quiere) {
      if (this.pidiendo.size >= A_LA_VEZ) return;
      const id = `${q.n.z}/${q.n.x}/${q.n.y}`, cual = `${q.que}${q.que === "foto" ? this.version : ""}/${id}`;
      if (this.pidiendo.has(cual) || (this.fallos.get(cual) ?? 0) > ahora) continue;
      this.pidiendo.add(cual);
      (q.que === "alto" ? this.alturas.trae(q.n.z, q.n.x, q.n.y) : this.foto(q.n, id))
        // Si falla, se prueba otra vez, pero no enseguida.
        .catch(() => (this.fallos.set(cual, performance.now() + 4000), void setTimeout(() => this.pide(), 4100)))
        .finally(() => (this.pidiendo.delete(cual), this.pide()));
    }
  }

  private async foto(n: Nodo, id: string) {
    const { version, capa } = this;
    const r = await fetch(capa.url!(id));
    if (!r.ok) throw new Error(`cuadro ${id}: ${r.status}`);
    const b = r.status === 204 ? undefined : await (capa.svg ? dibuja(await r.blob()) : createImageBitmap(await r.blob()));
    if (this.muerto || version !== this.version) return;
    if (!b) return void (n.foto = null);
    const gl = this.gl, t = gl.createTexture()!;
    gl.activeTexture(gl.TEXTURE3);
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, b);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    // De refilón, sin esto, todo sale borroso.
    const e = gl.getExtension("EXT_texture_filter_anisotropic");
    if (e) gl.texParameteri(gl.TEXTURE_2D, e.TEXTURE_MAX_ANISOTROPY_EXT, 8);
    if ("close" in b) b.close();
    n.foto = t;
    n.visto = this.fotograma;
    this.fotos.add(n);
  }

  /** Las fotos que hace más que no se ven dejan sitio. */
  private limpia() {
    const tope = this.movil ? 220 : 500;
    if (this.fotos.size <= tope) return;
    const l = [...this.fotos].filter((n) => n.visto < this.fotograma - 60 && n.z > RAIZ + 2).sort((a, b) => a.visto - b.visto);
    for (const n of l.slice(0, this.fotos.size - tope + 40)) {
      this.gl.deleteTexture(n.foto!);
      n.foto = undefined;
      this.fotos.delete(n);
    }
  }
}

/** Qué trozo de un cuadro mayor es otro de dentro: esquina y tamaño. */
function trozo(n: Nodo, de: Nodo): P3 {
  const s = 1 / 2 ** (n.z - de.z);
  return [n.x * s - de.x, n.y * s - de.y, s];
}

/** Si una caja (restada ya del ojo) asoma por la pantalla. */
function dentro(c: number[], o: Ojo) {
  const mira = (n: P3) => n[0] * c[n[0] > 0 ? 1 : 0] + n[1] * c[n[1] > 0 ? 3 : 2] + n[2] * c[n[2] > 0 ? 5 : 4] >= 0;
  const lado = (e: P3, s: number, m: number): P3 => [0, 1, 2].map((i) => s * e[i] * o.f + o.fre[i] * m) as P3;
  return mira(o.fre) && mira(lado(o.der, 1, o.w / 2)) && mira(lado(o.der, -1, o.w / 2)) && mira(lado(o.arr, 1, o.h / 2)) && mira(lado(o.arr, -1, o.h / 2));
}

/** Los mapas de fuera llegan en SVG: se pintan en un lienzo, al doble para que las letras no salgan borrosas. */
async function dibuja(b: Blob) {
  const i = new Image();
  i.src = `data:image/svg+xml,${encodeURIComponent(await b.text())}`;
  await i.decode();
  const c = document.createElement("canvas");
  c.width = c.height = 512;
  c.getContext("2d")!.drawImage(i, 0, 0, 512, 512);
  return c;
}
