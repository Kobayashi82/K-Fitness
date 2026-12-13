import { invoke as tauri } from "@tauri-apps/api/core";
import { enVentana } from "./api";
import guion from "./voz-guion.json";
import { archivo, type Dicho, variante, vozDeSesion } from "./voz-logica";

/** `voz`: la carpeta grabada que se usa, o `AL_AZAR`; vacía, solo se escribe. */
export type AjustesVoz = { voz: string; voces: string[]; nivel: 0 | 1 | 2; contar: boolean; volumen: number };

const GUION: Record<string, string[]> = guion;
const RECIENTES = "voz-recientes";

/** Dice frases grabadas. Si falta alguna, o no hay voz, devuelve igualmente el texto para enseñarlo. */
export class Locutor {
  private ctx?: AudioContext;
  private suena?: { nodo: AudioBufferSourceNode; prioridad: number };
  private sonidos = new Map<string, Promise<AudioBuffer | null>>();
  private recientes: Record<string, number[]>;
  private turno = 0;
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

  private carga(nombre: string) {
    let p = this.sonidos.get(nombre);
    if (!p) {
      p = this.baja(nombre).then((d) => this.ctx!.decodeAudioData(d)).catch(() => null);
      this.sonidos.set(nombre, p);
    }
    return p;
  }

  private async baja(nombre: string): Promise<ArrayBuffer> {
    if (enVentana) return tauri<ArrayBuffer>("voice_clip", { voice: this.a.voz, name: nombre });
    const r = await fetch(`/voz/${encodeURIComponent(this.a.voz)}/${nombre}.mp3`);
    if (!r.ok) throw new Error(String(r.status));
    return r.arrayBuffer();
  }

  /** Deja cargadas las frases de una sesión, para que ninguna llegue tarde. */
  prepara(claves: string[]) {
    if (!this.ctx) return;
    for (const c of claves) GUION[c]?.forEach((_, i) => void this.carga(archivo(c, i)));
    if (this.a.contar) for (let n = 1; n <= 30; n++) void this.carga(archivo(`numero:${n}`, 0));
  }

  /** Texto para la pantalla, o `null` si es solo un número. */
  decir(d: Dicho): string | null {
    const textos = GUION[d.clave];
    const i = textos ? variante(d.clave, textos.length, this.recientes) : 0;
    localStorage.setItem(RECIENTES, JSON.stringify(this.recientes));
    void this.reproduce(archivo(d.clave, i), d.prioridad);
    return textos?.[i] ?? null;
  }

  private async reproduce(nombre: string, prioridad: number) {
    if (!this.ctx) return;
    // Lo menos importante no pisa a lo que ya se está diciendo.
    if (this.suena && prioridad < this.suena.prioridad) return;
    const mio = ++this.turno;
    const b = await this.carga(nombre);
    if (!b || mio !== this.turno) return;
    if (this.ctx.state === "suspended") await this.ctx.resume();
    this.calla();
    const nodo = this.ctx.createBufferSource();
    const g = this.ctx.createGain();
    g.gain.value = this.a.volumen / 100;
    nodo.buffer = b;
    nodo.connect(g).connect(this.ctx.destination);
    const esta = { nodo, prioridad };
    nodo.onended = () => {
      if (this.suena === esta) this.suena = undefined;
    };
    this.suena = esta;
    nodo.start();
  }

  calla() {
    this.suena?.nodo.stop();
    this.suena = undefined;
  }

  cierra() {
    this.turno++;
    this.calla();
    void this.ctx?.close();
    this.ctx = undefined;
  }
}
