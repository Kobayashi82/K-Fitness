/** Cuentas del editor de rutas: paradas, kilómetros y archivos GPX. */
export type Punto = [number, number];
/** Una parada. `linea`, el camino desde la anterior; sin ella, aún hay que buscarlo. */
export type Parada = { id: number; nombre: string | null; en: Punto; linea: Punto[] | null; km: number; recta?: boolean; gpx?: boolean };

/** Kilómetros entre dos puntos, en línea recta. */
export const lejos = (a: Punto, b: Punto) => Math.hypot(b[0] - a[0], (b[1] - a[1]) * Math.cos((a[0] * Math.PI) / 180)) * 111.2;

/** Las paradas con su kilómetro, siempre a más: dos no pueden caer en el mismo. */
export function conKm(l: Parada[]): [string, number][] {
  let k = 0, ultimo = 0;
  return l.map((p, i) => {
    k += i ? p.km : 0;
    if (i) ultimo = Math.max(ultimo + 0.1, k);
    return [p.nombre?.trim() || (i ? `Parada ${i + 1}` : "Salida"), Math.round(ultimo * 10) / 10];
  });
}

/** Quita una. En un GPX, las dos mitades de su camino se juntan; si no, hay que buscar el nuevo. */
export function quita(l: Parada[], i: number): Parada[] {
  const p = l[i], q = l[i + 1];
  const resto = l.filter((_, j) => j !== i);
  if (!q) return resto;
  const unido = i > 0 && p.gpx && q.gpx && p.linea && q.linea;
  return resto.map((x) => (x !== q ? x : unido ? { ...q, linea: [...p.linea!, ...q.linea!.slice(1)], km: p.km + q.km } : { ...q, linea: null, km: 0, recta: false, gpx: false }));
}

/** Cambia de sitio la parada `i`, o su lugar en la lista: los caminos que tocaba hay que buscarlos otra vez. */
export function cambia(l: Parada[], tocadas: number[]): Parada[] {
  return l.map((p, i) => (i === 0 ? { ...p, linea: null, km: 0, recta: false } : tocadas.includes(i) ? { ...p, linea: null, km: 0, recta: false, gpx: false } : p));
}

/** El nombre del archivo, sin lo que le ponen las webs («Wikiloc - …»). */
const limpia = (s: string) => s.replace(/^wikiloc\s*-\s*/i, "").replace(/\s*-\s*wikilo\S*$/i, "").trim().slice(0, 60);

/** Saca la ruta de los puntos de un GPX. Las paradas, en sus marcas; sin marcas, cada 5 km más o menos. */
export function deGpx(linea: Punto[], marcas: { en: Punto; nombre: string }[], titulo: string): { nombre: string; paradas: Omit<Parada, "id">[] } {
  const sano = (p: Punto) => Number.isFinite(p[0]) && Number.isFinite(p[1]) && Math.abs(p[0]) <= 85 && Math.abs(p[1]) <= 180;
  const l = linea.filter(sano).filter((p, i, a) => !i || p[0] !== a[i - 1][0] || p[1] !== a[i - 1][1]);
  if (l.length < 2) throw "Ese archivo no tiene un recorrido.";
  const suma = [0];
  for (let i = 1; i < l.length; i++) suma.push(suma[i - 1] + lejos(l[i - 1], l[i]));
  const largo = suma[suma.length - 1];
  const cerca = (p: Punto) => l.reduce((m, q, i) => (lejos(p, q) < lejos(p, l[m]) ? i : m), 0);
  const puestas = marcas.filter((m) => sano(m.en)).map((m) => ({ i: cerca(m.en), ...m })).filter((m) => lejos(m.en, l[m.i]) < 0.5);
  const nombre = (i: number) => puestas.find((m) => Math.abs(suma[m.i] - suma[i]) < 0.1)?.nombre || null;
  let cortes = puestas.map((m) => m.i);
  if (!cortes.some((i) => suma[i] > 0.1 && suma[i] < largo - 0.1)) {
    // Una vuelta empieza y acaba en el mismo sitio: alguna parada en medio hace falta.
    const vuelta = largo > 2 && lejos(l[0], l[l.length - 1]) < 0.3;
    const n = Math.max(vuelta ? 3 : 1, Math.min(10, Math.round(largo / 5)));
    cortes = Array.from({ length: n - 1 }, (_, j) => suma.findIndex((s) => s >= (largo * (j + 1)) / n));
  }
  const en = [0, ...new Set(cortes.filter((i) => suma[i] > 0.1 && suma[i] < largo - 0.1).sort((a, b) => a - b)), l.length - 1].slice(0, 29);
  if (en[en.length - 1] !== l.length - 1) en.push(l.length - 1);
  return {
    nombre: limpia(titulo),
    paradas: en.map((i, j) => ({ nombre: nombre(i), en: l[i], linea: j ? l.slice(en[j - 1], i + 1) : null, km: j ? suma[i] - suma[en[j - 1]] : 0, gpx: true })),
  };
}

// ---- El mapa del editor ----

const LADO = 256;
export const aMundo = ([la, lo]: Punto, z: number): Punto => {
  const n = LADO * 2 ** z;
  return [((lo + 180) / 360) * n, ((1 - Math.asinh(Math.tan((la * Math.PI) / 180)) / Math.PI) / 2) * n];
};
export const deMundo = ([x, y]: Punto, z: number): Punto => {
  const n = LADO * 2 ** z;
  return [(Math.atan(Math.sinh(Math.PI * (1 - (2 * y) / n))) * 180) / Math.PI, (x / n) * 360 - 180];
};

/** Centro y nivel para que quepa todo. */
export function encuadra(l: Punto[], w: number, h: number): { en: Punto; z: number } {
  const m = l.map((p) => aMundo(p, 0));
  const [x0, x1, y0, y1] = [Math.min(...m.map((p) => p[0])), Math.max(...m.map((p) => p[0])), Math.min(...m.map((p) => p[1])), Math.max(...m.map((p) => p[1]))];
  const z = Math.min(14, Math.log2(Math.min((w - 90) / (x1 - x0 || 1e-9), (h - 90) / (y1 - y0 || 1e-9))));
  return { en: deMundo([(x0 + x1) / 2, (y0 + y1) / 2], 0), z: Math.max(5, z) };
}
