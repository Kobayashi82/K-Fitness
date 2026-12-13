import { type ReactNode, useEffect, useState } from "react";
import { type EnForma, frase, invoke, type User } from "./api";
import { useAtras } from "./atras";
import Figura from "./Figura";

const SALUD = [
  "¿Un médico te ha dicho que tienes un problema de corazón o la tensión alta?",
  "¿Notas dolor en el pecho, en reposo o al hacer esfuerzos?",
  "¿Te mareas a menudo, pierdes el equilibrio o te has desmayado en el último año?",
  "¿Tienes otra enfermedad crónica o tomas medicación para ella?",
  "¿Tienes algún problema de huesos o articulaciones que empeore con el ejercicio?",
  "¿Un médico te ha dicho que solo hagas ejercicio con supervisión?",
];
const MOLESTIAS = [["rodillas", "Rodillas"], ["hombros", "Hombros o muñecas"], ["espalda", "Espalda"], ["suelo", "Me cuesta tumbarme o levantarme del suelo"]];
const FLEXIONES = [
  { id: "flexion_mesa", nombre: "en la encimera", pasa: 18 },
  { id: "flexion_rodillas", nombre: "con las rodillas", pasa: 12 },
  { id: "flexion", nombre: "completas", pasa: 999 },
];

type R = { salud: (boolean | undefined)[]; cleared: boolean; avoid: string[]; walking?: number; days?: number; minutes?: number; chair?: number; pushups?: number; tipo: number; plank?: number };

export default function Asistente({ user, cerrar }: { user: User; cerrar: () => void }) {
  const [r, setR] = useState<R>({ salud: SALUD.map(() => undefined), cleared: false, avoid: [], tipo: 0 });
  const [paso, setPaso] = useState(0);
  const [fin, setFin] = useState<EnForma>();
  const [error, setError] = useState("");
  const pon = (n: Partial<R>) => setR((x) => ({ ...x, ...n }));
  const ojo = r.salud.some(Boolean);
  const suave = ojo && !r.cleared;
  const pruebas = suave ? [] : ["silla", ...(r.avoid.includes("hombros") ? [] : ["flexiones"]), ...(r.avoid.some((a) => a === "suelo" || a === "hombros") ? [] : ["plancha"])];
  const pasos = ["salud", "molestias", "costumbre", ...(pruebas.length ? ["antes"] : []), ...pruebas];
  const cual = pasos[paso];
  // Atrás, la pregunta anterior; en la primera, se sale.
  useAtras(true, () => {
    if (fin || paso === 0) return cerrar(), false;
    setPaso(paso - 1);
    return true;
  });
  useEffect(() => {
    scrollTo(0, 0);
  }, [paso, fin]);

  const sigue = (n: Partial<R> = {}) => {
    const x = { ...r, ...n };
    pon(n);
    if (paso + 1 < pasos.length) return setPaso(paso + 1);
    const answers = { caution: ojo, cleared: x.cleared, avoid: x.avoid, walking: x.walking, days: x.days, minutes: x.minutes, chair: x.chair ?? null, pushups: x.pushups ?? null, pushupKind: x.pushups === undefined ? null : FLEXIONES[x.tipo].id, plank: x.plank ?? null };
    invoke<EnForma>("assess", { userId: user.id, answers }).then(setFin, (e) => setError(frase(String(e))));
  };

  if (fin) return <Resultado f={fin} cerrar={cerrar} />;
  const salir = <button className="enlace" onClick={cerrar}>Dejarlo para otro momento</button>;
  return (
    <div className="asiste">
      <div className="avance" role="progressbar" aria-valuemin={1} aria-valuemax={pasos.length} aria-valuenow={paso + 1} aria-label="Paso del asistente">{pasos.map((p, i) => <i key={p} className={i <= paso ? "si" : ""} />)}</div>
      {error && <p className="error" role="alert">{error}</p>}

      {cual === "salud" && (
        <>
          <h1>Antes de nada, tu salud</h1>
          <p className="soft baja">Es para no proponerte algo que no te convenga. Se queda en tu PC y no se comparte.</p>
          <div className="preguntas">
            {SALUD.map((q, i) => (
              <div key={q}><p>{q}</p><span className="dos">
                {[true, false].map((v) => <button key={String(v)} aria-pressed={r.salud[i] === v} onClick={() => pon({ salud: r.salud.map((x, j) => (j === i ? v : x)) })}>{v ? "Sí" : "No"}</button>)}</span></div>
            ))}
          </div>
          {ojo && (
            <div className="ojo">
              <p>Conviene que lo hables con tu médico antes de hacer ejercicio más fuerte. Mientras, te propongo un plan muy suave y sin pruebas.</p>
              <label className="marca"><input type="checkbox" checked={r.cleared} onChange={(e) => pon({ cleared: e.target.checked })} />Ya lo he consultado y puedo hacer ejercicio normal</label>
            </div>
          )}
          <div className="fila"><button className="go" disabled={r.salud.includes(undefined)} onClick={() => sigue()}>Seguir</button></div>
          {salir}
        </>
      )}

      {cual === "molestias" && (
        <>
          <h1>¿Algo te molesta?</h1>
          <p className="soft baja">Quitaré los ejercicios que más lo cargan.</p>
          <div className="opciones">{MOLESTIAS.map(([k, t]) => <button key={k} role="checkbox" aria-checked={r.avoid.includes(k)} onClick={() => pon({ avoid: r.avoid.includes(k) ? r.avoid.filter((x) => x !== k) : [...r.avoid, k] })}>{t}</button>)}</div>
          <div className="fila"><button className="go" onClick={() => sigue()}>{r.avoid.length ? "Seguir" : "Nada, seguir"}</button></div>
        </>
      )}

      {cual === "costumbre" && (
        <>
          <h1>Tu día a día</h1>
          <Elige titulo="¿Cuánto caminas ahora un día normal?" v={r.walking} pon={(walking) => pon({ walking })} de={[[10, "Casi nada"], [20, "Unos 20 minutos"], [30, "Media hora"], [45, "Más de 45 minutos"]]} />
          <Elige titulo="¿Cuántos días quieres hacer ejercicios?" v={r.days} pon={(days) => pon({ days })} de={[[2, "2 días"], [3, "3 días"]]} />
          <Elige titulo="¿Cuánto tiempo cada vez, sin contar el paseo?" v={r.minutes} pon={(minutes) => pon({ minutes })} de={[[15, "Un cuarto de hora"], [20, "20 minutos"], [30, "Media hora o más"]]} />
          <div className="fila"><button className="go" disabled={!r.walking || !r.days || !r.minutes} onClick={() => sigue()}>{pruebas.length ? "Seguir" : "Ver mi plan"}</button></div>
        </>
      )}

      {cual === "antes" && (
        <>
          <h1>Ahora, unas pruebas cortas</h1>
          <p className="baja">Son {pruebas.length}, y se tarda menos de 10 minutos. Sirven para saber por dónde empezar.</p>
          <ol>
            <li>Calienta 2 minutos andando por casa y moviendo los brazos.</li>
            <li>No llegues al límite: para cuando te quedarían un par más.</li>
            <li>Si te mareas, te falta el aire o te duele algo, para y siéntate.</li>
          </ol>
          <div className="fila"><button className="go" onClick={() => sigue()}>Estoy listo</button><button className="go b" onClick={() => setPaso(pasos.length - 1)}>Saltar las pruebas</button></div>
        </>
      )}

      {cual === "silla" && (
        <Prueba fig="sentarse" titulo="Levantarse de la silla" unidad="veces" crono={30} atras={false}
          texto="Con los brazos cruzados o estirados, levántate y siéntate todas las veces que puedas en 30 segundos, sin prisa por caer. Usa una silla firme, pegada a la pared." listo={(chair) => sigue({ chair })} />
      )}
      {cual === "flexiones" && (
        <Prueba key={r.tipo} fig={FLEXIONES[r.tipo].id} titulo={`Flexiones ${FLEXIONES[r.tipo].nombre}`} unidad="flexiones"
          texto={r.tipo === 0 ? "Las que hagas seguidas con buena forma. Apóyate en una encimera o una mesa que no se mueva." : "Descansa un par de minutos y prueba estas, que son más difíciles. Si no salen, pon 0."}
          listo={(n) => {
            const f = FLEXIONES[r.tipo];
            const otra = FLEXIONES[r.tipo + 1];
            const vale = otra && n !== undefined && n >= f.pasa && !r.avoid.includes("suelo") && !(otra.id === "flexion_rodillas" && r.avoid.includes("rodillas"));
            if (vale) return pon({ pushups: n, tipo: r.tipo + 1 });
            // Si en la difícil no sale ninguna, cuenta la anterior.
            if (!n && r.tipo > 0) return sigue({ tipo: r.tipo - 1 });
            sigue({ pushups: n });
          }} />
      )}
      {cual === "plancha" && (
        <Prueba fig="plancha" titulo="Plancha" unidad="segundos" crono={-60} texto="Codos debajo de los hombros y el cuerpo recto. Aguanta hasta que se te hunda la cadera, o un minuto como mucho. Si no puedes, pon 0." listo={(plank) => sigue({ plank })} />
      )}
    </div>
  );
}

function Elige({ titulo, v, pon, de }: { titulo: string; v?: number; pon: (n: number) => void; de: [number, string][] }) {
  return <section role="group" aria-label={titulo}><h2>{titulo}</h2><div className="opciones">{de.map(([n, t]) => <button key={n} aria-pressed={v === n} onClick={() => pon(n)}>{t}</button>)}</div></section>;
}

/** `crono`: segundos de cuenta atrás; en negativo, cuenta hacia arriba hasta ese tope y rellena el resultado. */
function Prueba({ fig, titulo, texto, unidad, crono, listo }: { fig: string; titulo: string; texto: string; unidad: string; crono?: number; atras?: boolean; listo: (n?: number) => void }) {
  const [v, set] = useState("");
  const [desde, setDesde] = useState<number>();
  const [t, setT] = useState(0);
  const tope = Math.abs(crono ?? 0);
  const PREVIO = 5;
  const va = t - PREVIO;
  const corre = desde !== undefined;
  const parar = (s: number) => (setDesde(undefined), crono! < 0 && set(String(Math.max(0, Math.min(tope, Math.floor(s))))));
  useEffect(() => {
    if (desde === undefined) return;
    const r = setInterval(() => setT((Date.now() - desde) / 1000), 100);
    return () => clearInterval(r);
  }, [desde]);
  useEffect(() => {
    if (corre && va >= tope) parar(tope);
  }, [corre && va >= tope]);
  let reloj: ReactNode = null;
  if (crono) {
    reloj = corre ? (
      <><p className="num crono">{va < 0 ? Math.ceil(-va) : crono > 0 ? Math.ceil(tope - va) : Math.floor(va)}</p>
        <div className="fila"><button className="go" onClick={() => parar(va)}>{va < 0 ? "Cancelar" : "Parar"}</button><span className="soft">{va < 0 ? "Prepárate" : crono > 0 ? "Ve contando" : "Aguanta, respirando"}</span></div></>
    ) : <div className="fila"><button className="go b" onClick={() => (setT(0), setDesde(Date.now()))}>{v || t ? "Repetir" : crono > 0 ? `Empezar los ${tope} segundos` : "Empezar a contar"}</button></div>;
  }
  return (
    <div className="guia">
      <div className="escena"><Figura id={fig} /></div>
      <form className="texto" onSubmit={(e) => (e.preventDefault(), listo(+v))}>
        <h1>{titulo}</h1>
        <p>{texto}</p>
        {reloj}
        {!corre && (
          <>
            <div className="campos"><label>¿Cuántas {unidad === "segundos" ? "" : unidad}{unidad === "segundos" ? "segundos?" : "?"}<input required inputMode="numeric" maxLength={3} value={v} onChange={(e) => set(e.target.value.replace(/\D/g, ""))} /></label></div>
            <div className="fila"><button className="go">Seguir</button><button type="button" className="enlace" onClick={() => listo(undefined)}>Saltar esta</button></div>
          </>
        )}
      </form>
    </div>
  );
}

const NIVEL = (s: number) => (s >= 8 ? "Muy bien" : s >= 4 ? "Bien" : "Empezando");
const ZONAS: Record<string, string> = { piernas: "Piernas", brazos: "Brazos y pecho", abdomen: "Abdomen", espalda: "Glúteos y espalda" };

function Resultado({ f, cerrar }: { f: EnForma; cerrar: () => void }) {
  return (
    <div className="asiste">
      <h1>Listo, ya tienes tu plan</h1>
      <p className="soft baja">{f.gentle ? "Es muy suave a propósito. Cuando lo consultes con tu médico, repite el asistente y lo ajusto." : "Esto es por donde empiezas. Irá subiendo con cada semana que cumplas."}</p>
      <div className="ajustes">
        {Object.entries(ZONAS).map(([k, t]) => (
          <div key={k}><h2>{t}</h2><span className="grado"><span className="soft">{NIVEL(f.steps[k])}</span><span className="barras" aria-hidden>{Array.from({ length: 12 }, (_, i) => <i key={i} className={i <= f.steps[k] ? "si" : ""} />)}</span></span></div>
        ))}
        <div><h2>Caminar</h2><span>Desde {f.walking} minutos</span></div>
      </div>
      <p className="soft nota">Al terminar cada sesión te preguntaré si ha sido fácil o dura, y la siguiente se ajusta. En 4 semanas repetimos las pruebas para ver cuánto has mejorado.</p>
      <div className="fila"><button className="go" onClick={cerrar}>Ver mi plan</button></div>
    </div>
  );
}
