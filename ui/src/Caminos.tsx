import { type FormEvent, useState } from "react";
import { Avatar, cara } from "./Avatares";
import { type Amigo, type Camino, type Casa, diaCorto, frase, invoke, type User } from "./api";

/** Un camino de dos (core/src/roads.rs): yo salgo de mi casa, a la izquierda; él, de la suya. */
type Road = NonNullable<Camino["road"]>;

/** Lo que falta va en km redondos; lo andado, con un decimal mientras es poco (4,3 km de 2.039 no puede salir «4 km»). */
const km = (n: number) => `${(n < 100 ? Math.round(n * 10) / 10 : Math.round(n)).toLocaleString("es")} km`;

/** Dónde va cada uno, de 0 (mi casa) a 1 (la suya). */
function donde(r: Road): [number, number] {
  const p = r.progress;
  if (p.phase === "ida") return [p.mine / r.km, 1 - p.theirs / r.km];
  if (p.phase === "vuelta") return [(r.legs[0] - p.mine) / r.km, (r.legs[0] + p.theirs) / r.km];
  return [0, 1];
}

/** Lo que pasa, en pocas palabras. */
export function comoVa(r: Road, nombre: string) {
  const p = r.progress;
  if (p.phase === "ida") return `Os faltan ${km(p.left)}`;
  if (p.phase === "vuelta") return `De vuelta: te faltan ${km(p.mine_of - p.mine)}, a ${nombre} ${km(p.theirs_of - p.theirs)}`;
  return `Ida y vuelta, ${diaCorto(r.back!)}`;
}

/** Por qué aún no hay camino. */
export function porQue(c: Camino, nombre: string) {
  switch (c.status) {
    case "sinMiCasa": return "Pon dónde vives en Ajustes → Juntos";
    case "mismoSitio": return "Vivís en el mismo sitio";
    case "sinCasa": return `${nombre} aún no ha dicho dónde vive`;
    case "buscando": return `Buscando «${c.said}»…`;
    case "noEncontrado": return `No encuentro «${c.said}»: elige dónde vive`;
    case "duda": return `Hay varios «${c.said}»: elige cuál`;
    case "malo": return `Lo que manda ${nombre} no es un sitio: elige dónde vive`;
    case "trazando": return "Buscando el camino a pie…";
    default: return "";
  }
}

/** La barra: en la ida, cada uno desde su punta; de vuelta, desde donde nos juntamos. Con las caras: yo a la izquierda,
 * la otra persona a la derecha. */
function Barra({ r, color, yoCara, suCara }: { r: Road; color: string; yoCara: string; suCara: string }) {
  const [yo, el] = donde(r);
  const p = r.progress;
  const pc = (x: number) => `${Math.max(0, Math.min(1, x)) * 100}%`;
  return (
    <div className="barra-camino" role="img" aria-label={`Tú ${km(p.mine)}, ${km(p.theirs)} la otra persona`}>
      {p.phase === "ida" && <><i style={{ left: 0, width: pc(yo), background: "var(--cardio)" }} /><i style={{ left: pc(el), right: 0, background: color }} /></>}
      {p.phase === "vuelta" && <><i style={{ left: pc(yo), width: pc(r.legs[0] / r.km - yo), background: "var(--cardio)" }} /><i style={{ left: pc(r.legs[0] / r.km), width: pc(el - r.legs[0] / r.km), background: color }} /><u style={{ left: pc(r.legs[0] / r.km) }} /></>}
      {p.phase === "hecho" && <><i style={{ left: 0, width: pc(r.legs[0] / r.km), background: "var(--cardio)" }} /><i style={{ left: pc(r.legs[0] / r.km), right: 0, background: color }} /></>}
      {r.stops.map(([n, k]) => <u key={n + k} className={`ciudad ${k / r.km <= yo || k / r.km >= el ? "si" : ""}`} style={{ left: pc(k / r.km) }} title={`${n}, km ${Math.round(k)}`} />)}
      <span className="cara-va" style={{ left: pc(yo) }}><Avatar icono={yoCara} color="var(--cardio)" /></span>
      <span className="cara-va" style={{ left: pc(el) }}><Avatar icono={suCara} color={color} /></span>
    </div>
  );
}

/** Mis caminos con la gente que se ve, uno por fila: lo que cabe al lado del duelo. */
export function Caminos({ lista, gente, colores, icono, ajustes, ver }: { lista: Camino[]; gente: Amigo[]; colores: string[]; icono: string; ajustes: () => void; ver: (id: string) => void }) {
  const filas = gente.map((f, i) => ({ f, color: colores[i % colores.length], c: lista.find((c) => c.id === f.id) })).filter((x) => x.c);
  const sinCasa = filas.some((x) => x.c!.status === "sinMiCasa");
  return (
    <section className="caminos">
      <h2>Vuestros caminos</h2>
      <p className="soft">Cada uno sale de su casa y andáis el uno hacia el otro. Al juntaros, volvéis.</p>
      {sinCasa && <p>Para tener un camino con cada uno, di dónde vives. <button className="enlace" onClick={ajustes}>Ponerlo</button></p>}
      {!sinCasa && filas.map(({ f, color, c }) => (
        <button key={f.id} className="camino-fila" onClick={() => ver(f.id)}>
          <span className="quien"><b>{f.name}</b><small>{c!.road ? `${c!.road.from} → ${c!.road.to} · ${km(c!.road.km)}${c!.road.straight ? " en línea recta" : ""}` : porQue(c!, f.name)}</small></span>
          {c!.road && <Barra r={c!.road} color={color} yoCara={icono} suCara={cara(f)} />}
          {c!.road && <small className="como-va">{comoVa(c!.road, f.name)}</small>}
          {c!.road && c!.road.progress.phase !== "hecho" && <small className="lleva-camino"><span>Tú: {km(c!.road.progress.mine)}</span><span>{f.name}: {km(c!.road.progress.theirs)}</span></small>}
        </button>
      ))}
    </section>
  );
}

/** El camino en una barra: tú sales de la izquierda y la otra persona de la derecha; en medio, sus ciudades. */
function Recorrido({ r, a, icono, color }: { r: Road; a: Amigo; icono: string; color: string }) {
  const [yo, el] = donde(r);
  const pc = (x: number) => `${Math.max(0, Math.min(1, x)) * 100}%`;
  const p = r.progress;
  // Lo andado: en la ida, desde cada punta; de vuelta, desde donde os juntasteis.
  const mio = p.phase === "ida" ? [0, yo] : p.phase === "vuelta" ? [yo, r.legs[0] / r.km] : [0, r.legs[0] / r.km];
  const suyo = p.phase === "ida" ? [el, 1] : p.phase === "vuelta" ? [r.legs[0] / r.km, el] : [r.legs[0] / r.km, 1];
  return (
    <div className="recorrido" role="img" aria-label={`De ${r.from} a ${r.to}: tú ${km(p.mine)}, ${a.name} ${km(p.theirs)}`}>
      <div className="via">
        <i style={{ left: pc(mio[0]), width: pc(mio[1] - mio[0]), background: "var(--cardio)" }} />
        <i style={{ left: pc(suyo[0]), width: pc(suyo[1] - suyo[0]), background: color }} />
        {/* Abajo, junto a las puntas, va el nombre de cada casa: ahí la ciudad se queda sin el suyo. */}
        {r.stops.map(([n, k], i) => <u key={n + k} className={`${k / r.km <= yo || k / r.km >= el ? "si" : ""} ${i % 2 ? "abajo" : ""}`} style={{ left: pc(k / r.km) }}>{!(i % 2 && (k / r.km < 0.1 || k / r.km > 0.9)) && <small>{n}</small>}</u>)}
        <b className="punta" style={{ left: 0 }} /><small className="punta-nombre" style={{ left: 0 }}>{r.from}</small>
        <b className="punta" style={{ left: "100%" }} /><small className="punta-nombre" style={{ left: "100%" }}>{r.to}</small>
        <span className="va-yo" style={{ left: pc(yo) }}><Avatar icono={icono} color="var(--cardio)" /></span>
        <span className="va-el" style={{ left: pc(el) }}><Avatar icono={cara(a)} color={color} /></span>
      </div>
    </div>
  );
}

/** En la ficha de una persona: nuestro camino, o por qué no lo hay y cómo arreglarlo. */
export function NuestroCamino({ c, a, user, color, icono, pedir }: { c?: Camino; a: Amigo; user: User; color: string; icono: string; pedir: () => void }) {
  const [q, setQ] = useState("");
  const [sitios, setSitios] = useState<{ name: string; detail: string; at: [number, number] }[]>();
  const [error, setError] = useState("");
  if (!c) return null;
  const elige = (home: Casa | null) => invoke("set_home_fix", { userId: user.id, id: a.id, home }).then(() => (setSitios(undefined), setQ(""), setError(""), pedir()), (e) => setError(frase(String(e))));
  const busca = (e: FormEvent) => (e.preventDefault(), void invoke<typeof sitios>("route_find", { q }).then((l) => (setSitios(l ?? []), setError(l?.length ? "" : `No encuentro «${q}»`)), (x) => setError(frase(String(x)))));
  const arreglar = ["noEncontrado", "duda", "malo", "sinCasa"].includes(c.status);
  const r = c.road;
  return (
    <section className="bloque nuestro-camino">
      <h2>Vuestro camino</h2>
      {r ? <>
        <p>{r.from} → {r.to}: {km(r.km)}{r.straight && ", en línea recta: no hay camino a pie conocido"}. {comoVa(r, a.name)}.</p>
        {r.assumed && <p className="soft">{a.name} no ha dicho dónde vive: sale de Londres, la otra punta del camino que ya teníais.</p>}
        <Recorrido r={r} a={a} icono={icono} color={color} />
        <p className="soft leyenda-camino"><span><i style={{ background: "var(--cardio)" }} />Tú: {km(r.progress.mine)}{r.progress.phase === "vuelta" && ` de ${km(r.progress.mine_of)}`}</span><span><i style={{ background: color }} />{a.name}: {km(r.progress.theirs)}{r.progress.phase === "vuelta" && ` de ${km(r.progress.theirs_of)}`}</span>{r.met && <span>Os juntasteis el {diaCorto(r.met)}</span>}</p>
      </> : <p>{porQue(c, a.name)}.</p>}
      {c.status === "duda" && <div className="sitios-casa">{c.options.map((o, i) => <button key={i} className="go b" onClick={() => void elige({ name: o.name, lat: o.lat, lon: o.lon })}><b>{o.name}</b> <small>{o.detail}</small></button>)}</div>}
      {(arreglar || c.fixed) && (
        <form className="fila buscar-casa" onSubmit={busca}>
          <input value={q} placeholder={c.fixed ? "Otro sitio" : "Dónde vive: pueblo o ciudad"} aria-label={`Dónde vive ${a.name}`} onChange={(e) => setQ(e.target.value)} />
          <button className="go b" disabled={!q.trim()}>Buscar</button>
          {c.fixed && <button type="button" className="go b" onClick={() => void elige(null)}>Lo que dice {a.name}</button>}
        </form>
      )}
      {sitios && sitios.length > 0 && <div className="sitios-casa">{sitios.map((s, i) => <button key={i} className="go b" onClick={() => void elige({ name: s.name, lat: s.at[0], lon: s.at[1] })}><b>{s.name}</b> <small>{s.detail}</small></button>)}</div>}
      {c.fixed && <p className="soft">Elegido aquí: a {a.name} no le cambia nada.</p>}
      {error && <p className="error">{error}</p>}
    </section>
  );
}
