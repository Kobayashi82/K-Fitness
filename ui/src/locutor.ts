import { invoke as tauri } from "@tauri-apps/api/core";
import { enVentana } from "./api";
import guion from "./voz-guion.json";
import { archivo, type Dicho, elige, opciones, recuerda, vozDeSesion } from "./voz-logica";

/** `voz`: la carpeta grabada que se usa, o `AL_AZAR`; vacía, solo se escribe. */
export type AjustesVoz = { voz: string; voces: string[]; nivel: 0 | 1 | 2; contar: boolean; volumen: number; bajar?: boolean; bajada?: number };

const GUION: Record<string, string[]> = guion;
const RECIENTES = "voz-recientes";
/** El ejercicio, si esa clave tiene frases propias de él; si no, nada: valen las de todos. */
const propio = (clave: string, ejercicio: string) => (GUION[`${clave}:${ejercicio}`] ? ejercicio : "");
/** Entre una frase y la que va detrás, en segundos. */
const SEGUIDO = 0.18;

/** Dice frases grabadas. Si falta alguna, o no hay voz, devuelve igualmente el texto para enseñarlo. */
export class Locutor {
  private ctx?: AudioContext;
  private suena?: { nodos: AudioBufferSourceNode[]; prioridad: number };
  /** Lo bajado, sin descomprimir: son muchas frases y casi todas cortas. */
  private sonidos = new Map<string, Promise<ArrayBuffer | null>>();
  /** La próxima variante de cada cosa, ya elegida para tenerla cargada. */
  private listas = new Map<string, number>();
  private recientes: Record<string, number[]>;
  private turno = 0;
  /** El guion y, de la ruta, lo de sus sitios. */
  private guion = GUION;
  private a: AjustesVoz;

  constructor(a: AjustesVoz) {
    // Se elige aquí una vez: la misma voz durante toda la sesión.
    this.a = { ...a, voz: vozDeSesion(a.voz, a.voces) };
    try {
      this.recientes = JSON.parse(localStorage.getItem(RECIENTES) ?? "{}");
    } catch {
      this.recientes = {};
    }
    if (this.a.voz) this.ctx = new AudioContext();
  }

  /** Frases que no están en el guion: las de los sitios de la ruta. */
  anade(frases: Record<string, string[]>) {
    this.guion = { ...this.guion, ...frases };
  }

  /** Se está oyendo algo. */
  get habla() {
    return !!this.suena;
  }

  private carga(nombre: string) {
    let p = this.sonidos.get(nombre);
    if (!p) {
      p = this.baja(nombre).catch(() => null);
      this.sonidos.set(nombre, p);
    }
    return p;
  }

  /** Si un sitio aún no está grabado (una ruta recién hecha), lo mismo sin decir cuál. */
  private generica(nombre: string) {
    const c = /^(ruta-(?:llega|hacia))_/.exec(nombre)?.[1];
    return c ? this.carga(archivo(c, Math.floor(Math.random() * GUION[c].length))) : null;
  }

  private async baja(nombre: string): Promise<ArrayBuffer> {
    if (enVentana) return tauri<ArrayBuffer>("voice_clip", { voice: this.a.voz, name: nombre });
    const r = await fetch(`/voz/${encodeURIComponent(this.a.voz)}/${nombre}.mp3`);
    if (!r.ok) throw new Error(String(r.status));
    return r.arrayBuffer();
  }

  /** Elige la próxima variante y la deja cargada. */
  private alista(clave: string, para: string) {
    const ejercicio = propio(clave, para);
    const l = opciones(this.guion, clave, ejercicio);
    if (!l.length) return;
    const de = `${clave}|${ejercicio}`;
    const i = elige(de, l.length, this.recientes);
    this.listas.set(de, i);
    if (this.ctx) void this.carga(archivo(...l[i]));
  }

  /** Deja cargada una frase de cada cosa que se vaya a decir, para que ninguna llegue tarde. */
  prepara(claves: string[], ejercicios: string[] = []) {
    for (const c of claves) for (const e of new Set(["", ...ejercicios].map((x) => propio(c, x)))) this.alista(c, e);
    if (this.ctx && this.a.contar) for (let n = 1; n <= 30; n++) void this.carga(archivo(`numero:${n}`, 0));
  }

  /** Texto para la pantalla, o `null` si es solo un número. */
  decir(d: Dicho, para = ""): string | null {
    const textos: string[] = [];
    const nombres: string[] = [];
    for (const c of d.luego ? [d.clave, d.luego] : [d.clave]) {
      const ejercicio = propio(c, para);
      const l = opciones(this.guion, c, ejercicio);
      if (!l.length) {
        nombres.push(archivo(c, 0));
        continue;
      }
      const de = `${c}|${ejercicio}`;
      const i = this.listas.get(de) ?? elige(de, l.length, this.recientes);
      recuerda(de, i, l.length, this.recientes);
      const [clave, k] = l[i] ?? l[0];
      textos.push(this.guion[clave][k]);
      nombres.push(archivo(clave, k));
      this.alista(c, ejercicio);
    }
    localStorage.setItem(RECIENTES, JSON.stringify(this.recientes));
    void this.reproduce(nombres, d.prioridad);
    return textos.join(" ") || null;
  }

  private async reproduce(nombres: string[], prioridad: number) {
    const ctx = this.ctx;
    if (!ctx) return;
    // Lo menos importante no pisa a lo que ya se está diciendo.
    if (this.suena && prioridad < this.suena.prioridad) return;
    const mio = ++this.turno;
    // Se descomprime una copia: lo bajado sirve para otra vez.
    const sonidos = (await Promise.all(nombres.map((n) => this.carga(n).then((b) => b ?? this.generica(n)).then((b) => (b ? ctx.decodeAudioData(b.slice(0)) : null)).catch(() => null)))).filter((b) => b !== null);
    if (!sonidos.length || mio !== this.turno) return;
    if (ctx.state === "suspended") await ctx.resume();
    this.calla();
    const g = ctx.createGain();
    g.gain.value = this.a.volumen / 100;
    g.connect(ctx.destination);
    let cuando = ctx.currentTime;
    const nodos = sonidos.map((b) => {
      const nodo = ctx.createBufferSource();
      nodo.buffer = b;
      nodo.connect(g);
      nodo.start(cuando);
      cuando += b.duration + SEGUIDO;
      return nodo;
    });
    const esta = { nodos, prioridad };
    // En el PC, la música baja mientras habla (y vuelve sola si algo falla).
    if (enVentana) void tauri("duck", { seconds: cuando - ctx.currentTime + 1 }).catch(() => {});
    nodos[nodos.length - 1].onended = () => {
      if (this.suena === esta) this.suena = undefined;
      if (enVentana && !this.suena) void tauri("duck", { seconds: 0 }).catch(() => {});
    };
    this.suena = esta;
  }

  calla() {
    this.suena?.nodos.forEach((n) => n.stop());
    this.suena = undefined;
  }

  cierra() {
    this.turno++;
    this.calla();
    void this.ctx?.close();
    this.ctx = undefined;
  }
}
