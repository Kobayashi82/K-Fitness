import { type FormEvent, useEffect, useRef, useState } from "react";
import { frase, invoke, num } from "./api";
import MapaEditor from "./MapaEditor";
import { cambia, conKm, deGpx, lejos, type Parada, type Punto, quita } from "./trazado";

type Sitio = { name: string; detail: string; at: Punto };
export type Hecha = { id: string; name: string; end: string; stops: [string, number][]; legs: Punto[][]; share: boolean; maps: boolean };

const FINALES = ["🏁", "🏔️", "🏖️", "🏰", "⛪", "🌳", "🏞️", "🌅", "🏠", "⭐"];
let serie = 0;
const nueva = (en: Punto, nombre: string | null): Parada => ({ id: ++serie, nombre, en, linea: null, km: 0 });
const abre = (r: Hecha): Parada[] => r.stops.map(([nombre, k], i) => ({ id: ++serie, nombre, en: i ? r.legs[i - 1].at(-1)! : r.legs[0][0], linea: i ? r.legs[i - 1] : null, km: i ? k - r.stops[i - 1][1] : 0, gpx: true }));

/** Crear una ruta, o cambiar una mía: escribiendo los sitios, pulsando en el mapa o con un archivo GPX. */
export default function NuevaRuta({ ruta, familia, cerrar, hecha }: { ruta?: Hecha; familia: boolean; cerrar: () => void; hecha: (id: string) => void }) {
  const [l, setL] = useState<Parada[]>(() => (ruta ? abre(ruta) : []));
  const [nombre, setNombre] = useState(ruta?.name ?? "");
  const [fin, setFin] = useState(ruta?.end ?? FINALES[0]);
  const [comparte, setComparte] = useState(ruta?.share ?? familia);
  const [mapas, setMapas] = useState(ruta?.maps ?? true);
  const [mb, setMb] = useState<number>();
  const [que, setQue] = useState("");
  const [sitios, setSitios] = useState<Sitio[]>();
  const [buscando, setBuscando] = useState(false);
  const [error, setError] = useState("");
  const [guardando, setGuardando] = useState(false);
  const [mira, setMira] = useState<{ en: Punto[]; n: number } | undefined>(() => (ruta ? { en: ruta.legs.flat(), n: 0 } : undefined));
  const archivo = useRef<HTMLInputElement>(null);
  const lleva = (en: Punto[]) => setMira((m) => ({ en, n: (m?.n ?? 0) + 1 }));

  // Un camino cada vez, el primero que falte. Si mientras tanto se mueve una parada, ese ya no vale.
  const falta = l.findIndex((p, i) => i > 0 && !p.linea);
  const [a, b] = [l[falta - 1], l[falta]];
  const tramo = falta > 0 ? `${a.en}|${b.en}|${b.id}` : "";
  useEffect(() => {
    if (!tramo || error) return;
    let sigue = true;
    invoke<{ km: number; line: Punto[]; straight: boolean }>("route_path", { from: a.en, to: b.en }).then(
      (c) => sigue && setL((l) => l.map((p) => (p.id === b.id ? { ...p, linea: c.line, km: c.km, recta: c.straight } : p))),
      (x) => sigue && setError(frase(String(x))),
    );
    return () => void (sigue = false);
  }, [tramo, error]);
  // Y cómo se llaman los sitios pulsados en el mapa.
  const anonima = l.find((p) => p.nombre === null);
  useEffect(() => {
    if (!anonima) return;
    const pon = (n: string) => setL((l) => l.map((p) => (p.id === anonima.id && p.nombre === null ? { ...p, nombre: n && l.some((x) => x.nombre === n) ? `Cerca de ${n}` : n } : p)));
    invoke<string>("route_name", { at: anonima.en }).then(pon, () => pon(""));
  }, [anonima?.id]);

  const paradas = conKm(l);
  const largo = l.length > 1 ? paradas.at(-1)![1] : 0;
  const lista = l.length > 1 && falta < 0;
  const datos = () => ({ id: ruta?.id ?? "", name: nombre.trim() || `${paradas[0][0]} → ${paradas.at(-1)![0]}`, end: fin, stops: paradas, legs: l.slice(1).map((p) => p.linea) });
  const huella = lista ? l.map((p) => p.id + ":" + p.en).join() : "";
  useEffect(() => {
    setMb(undefined);
    if (!huella) return;
    let sigue = true;
    invoke<{ mb: number }>("route_size", { route: datos() }).then((x) => sigue && setMb(x.mb), () => {});
    return () => void (sigue = false);
  }, [huella]);

  const pon = (x: Parada[]) => (setError(""), setL(x));
  const anade = (en: Punto, n: string | null) => l.length < 30 && pon([...l, nueva(en, n)]);
  const busca = (e: FormEvent) => {
    e.preventDefault();
    if (!que.trim()) return;
    setBuscando(true);
    setError("");
    invoke<Sitio[]>("route_find", { q: que }).then(setSitios, (x) => setError(frase(String(x)))).finally(() => setBuscando(false));
  };
  const elige = (s: Sitio) => {
    setSitios(undefined);
    setQue("");
    anade(s.at, s.name);
    lleva([...l.map((p) => p.en), s.at]);
  };
  const lee = async (f: File) => {
    try {
      const x = new DOMParser().parseFromString(await f.text(), "application/xml");
      const en = (e: Element): Punto => [+(+e.getAttribute("lat")!).toFixed(5), +(+e.getAttribute("lon")!).toFixed(5)];
      const puntos = (t: string) => [...x.querySelectorAll(t)].map(en);
      const titulo = ["trk > name", "rte > name", "metadata > name"].map((t) => x.querySelector(t)?.textContent?.trim()).find(Boolean) ?? "";
      const tr = puntos("trkpt");
      const g = deGpx(tr.length > 1 ? tr : puntos("rtept"), [...x.querySelectorAll("wpt")].map((w) => ({ en: en(w), nombre: w.querySelector("name")?.textContent?.trim().slice(0, 60) ?? "" })), titulo);
      pon(g.paradas.map((p) => ({ ...p, id: ++serie })));
      if (!nombre) setNombre(g.nombre);
      lleva(g.paradas.flatMap((p) => p.linea ?? [p.en]));
    } catch (x) {
      setError(typeof x === "string" ? x : "Ese archivo no se puede leer.");
    }
  };
  const ordena = (i: number, d: number) => {
    const x = [...l];
    [x[i], x[i + d]] = [x[i + d], x[i]];
    const desde = Math.min(i, i + d);
    pon(cambia(x, [desde, desde + 1, desde + 2]));
  };
  const guarda = () => {
    setGuardando(true);
    invoke<string>("route_save", { route: datos(), share: comparte, maps: mapas }).then(hecha, (x) => (setError(frase(String(x))), setGuardando(false)));
  };
  const vuelta = l.length > 1 && lejos(l[0].en, l.at(-1)!.en) > 0.1;
  return (
    <>
      <div className="cab"><h1>{ruta ? "Cambiar la ruta" : "Nueva ruta"}</h1><button className="go b" onClick={cerrar}>Volver sin guardar</button></div>
      <div className="editor-ruta">
        <MapaEditor paradas={l} fin={fin} mira={mira} pulsa={(p) => anade(p, null)} mueve={(i, en) => pon(cambia(l.map((p, j) => (j === i ? { ...p, en, nombre: null } : p)), [i, i + 1]))} />
        <div className="bloque">
          <form className="fila busca-sitio" onSubmit={busca}>
            <input type="search" value={que} onChange={(e) => setQue(e.target.value)} placeholder={l.length ? "La siguiente parada" : "De dónde sales"} aria-label="Buscar un sitio" autoFocus={!ruta} />
            <button className="go" disabled={buscando || !que.trim()}>{buscando ? "Buscando…" : "Buscar"}</button>
          </form>
          {sitios && <div className="sitios">{sitios.map((s, i) => <button type="button" key={i} onClick={() => elige(s)}><b>{s.name}</b><small className="soft">{s.detail}</small></button>)}{sitios.length === 0 && <p className="soft">No hay ningún sitio con ese nombre.</p>}</div>}
          {l.length === 0 && !sitios && <><p className="soft">Escribe un pueblo, un monte o una calle, o pulsa en el mapa. Después, la parada siguiente: el camino a pie lo busco yo.</p>
            <button type="button" className="go b" onClick={() => archivo.current!.click()}>Abrir un archivo GPX</button><p className="soft nota">De Wikiloc, un reloj o cualquier web de senderismo. Sigue el sendero curva a curva.</p></>}
          <input ref={archivo} type="file" accept=".gpx,application/gpx+xml" hidden onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) void lee(f); }} />
          {l.length > 0 && <ol className="paradas">
            {l.map((p, i) => (
              <li key={p.id}>
                <i>{i && i === l.length - 1 ? fin : i + 1}</i>
                <input value={p.nombre ?? ""} maxLength={60} placeholder={p.nombre === null ? "Mirando cómo se llama…" : i ? `Parada ${i + 1}` : "Salida"} aria-label={`Nombre de la parada ${i + 1}`} onChange={(e) => setL(l.map((x) => (x === p ? { ...x, nombre: e.target.value } : x)))} />
                <small className="soft">{i === 0 ? "salida" : p.linea ? `${num(paradas[i][1])} km${p.recta ? ", en línea recta" : ""}` : "buscando…"}</small>
                <span><button type="button" className="enlace" disabled={!i} aria-label={`Subir ${paradas[i][0]}`} title="Subir" onClick={() => ordena(i, -1)}>↑</button>
                  <button type="button" className="enlace" disabled={i === l.length - 1} aria-label={`Bajar ${paradas[i][0]}`} title="Bajar" onClick={() => ordena(i, 1)}>↓</button>
                  <button type="button" className="enlace" aria-label={`Quitar ${paradas[i][0]}`} title="Quitar" onClick={() => pon(quita(l, i))}>×</button></span>
              </li>
            ))}
          </ol>}
          {vuelta && lista && l.length < 30 && <button type="button" className="enlace" onClick={() => anade(l[0].en, l[0].nombre)}>Volver al punto de salida</button>}
          {l.some((p) => p.recta) && <p className="ojo">Entre dos paradas no hay camino conocido y va en línea recta. Prueba a mover alguna un poco.</p>}
          {error && <p className="error" role="alert">{error} {falta > 0 && <button type="button" className="enlace dentro" onClick={() => setError("")}>Probar otra vez</button>}</p>}
        </div>
      </div>
      {l.length > 1 && (
        <div className="bloque guardar-ruta">
          <label>Nombre<input className="ancho" maxLength={60} value={nombre} placeholder={`${paradas[0][0]} → ${paradas.at(-1)![0]}`} onChange={(e) => setNombre(e.target.value)} /></label>
          <div><p>Al llegar</p><div className="finales" role="radiogroup" aria-label="Dibujo del final">{[...new Set([...FINALES, fin])].map((f) => <button type="button" key={f} role="radio" aria-checked={f === fin} onClick={() => setFin(f)}>{f}</button>)}</div></div>
          <div>
            <label className="marca"><input type="checkbox" checked={comparte} onChange={() => setComparte(!comparte)} /><span>Compartirla con la familia<small className="soft">Les llega un aviso y cada uno decide si la añade</small></span></label>
            <label className="marca"><input type="checkbox" checked={mapas} onChange={() => setMapas(!mapas)} /><span>Bajar sus mapas{mb !== undefined && `, unos ${num(mb, 0)} MB`}<small className="soft">Satélite, topográfico y calles, para verlos sin internet. Solo en España</small></span></label>
          </div>
          <button className="go" disabled={!lista || guardando || largo < 0.3} onClick={guarda}>{guardando ? "Guardando…" : !lista ? "Buscando el camino…" : `Guardar, ${num(largo)} km`}</button>
        </div>
      )}
    </>
  );
}
