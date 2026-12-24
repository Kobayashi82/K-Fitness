import { type FormEvent, useEffect, useRef, useState } from "react";
import { type Bascula, type Cintura, fechaHora, frase, horaLogica, invoke, num, type Peso, reloj, type Tension, type User, usar, type VezTension } from "./api";
import { useAtras } from "./atras";
import Borrar from "./Borrar";
import { FilaCorregible } from "./Corregir";
import Grafica from "./Grafica";
import PaginaPeso from "./PaginaPeso";
import Figura from "./Figura";
import { DatosCintura, DatosPeso, DatosTension } from "./DatosSalud";
import { Accion, BotonSes } from "./platos";
import { type Medicion, NOMBRE, queDia, queToca } from "./toca";
import { useVerMas } from "./VerMas";

type Paso = {
  fig: string; titulo: string; puntos: string[]; nota?: string;
  /** Segundos de espera. */
  espera?: number;
  /** Apuntar una toma. */
  toma?: boolean;
  peso?: boolean; fin?: boolean;
  /** Apuntar la cintura. */
  cintura?: boolean;
};

const QUIETO = ["Espalda apoyada.", "Los dos pies en el suelo.", "Brazo quieto y sin hablar hasta que termine."];
const ANTES: Paso = {
  fig: "andar", titulo: "Antes de empezar",
  puntos: ["Ve al baño.", "Todavía sin café, sin desayunar y sin hacer ejercicio.", "Levántate siempre despacio, sobre todo de la cama."],
};
const TENSION: Paso[] = [
  { fig: "reposo", titulo: "Siéntate y descansa", puntos: ["Espalda apoyada en el respaldo.", "Los dos pies en el suelo, sin cruzar las piernas.", "Manos quietas y sin hablar."], espera: 300 },
  {
    fig: "manguito", titulo: "Ponte el manguito",
    puntos: ["En el brazo desnudo, a la altura del corazón.", "Con el borde unos 2 cm por encima del codo. Ajustado, pero que entre un dedo.", "El antebrazo apoyado en la mesa, con la palma hacia arriba."],
    nota: "Si tu tensiómetro es de muñeca, sigue su manual y ponla a la altura del corazón.",
  },
  { fig: "tension", titulo: "Primera toma", puntos: QUIETO, toma: true },
  { fig: "reposo", titulo: "Espera un minuto", puntos: ["Sigue con la espalda apoyada.", "No te levantes.", "Afloja la mano."], espera: 60 },
  { fig: "tension", titulo: "Segunda toma", puntos: QUIETO, toma: true },
];
const PESO: Paso = {
  fig: "peso", titulo: "Sube a la báscula", peso: true,
  puntos: ["Mirada al frente y quieto hasta que termine.", "Con poca ropa, siempre parecida.", "Descalzo, con los pies secos y uno a cada lado."],
};
const CINTURA: Paso = {
  fig: "cintura", titulo: "Mide la cintura", cintura: true,
  puntos: ["La cinta métrica, a la altura del ombligo.", "Recta alrededor, también por la espalda: compruébalo en un espejo.", "De pie, con los pies juntos y la tripa al aire."],
  nota: "Suelta el aire sin forzar y mide sin meter tripa y sin apretar la cinta. Siempre igual: por la mañana, antes de desayunar.",
};
const FIN: Paso = { fig: "peso", titulo: "Hecho", puntos: [], fin: true };

/** La tensión, por la mañana con lo de antes de empezar. */
const guiaTension = () => (horaLogica() < 14 ? [ANTES, ...TENSION] : TENSION);

/** Segundos que se ve lo medido antes de pasar solo a lo siguiente. */
const PASA_SOLO = 8;

/** `toca`: todo lo que toque ahora, una guía detrás de otra. */
type Que = "tension" | "peso" | "cintura" | "toca";

/** `solo`: la página de la tensión, la del peso o la de la cintura, con su historia. `empezar`: abrir ya la guía de uno de ellos. */
export default function Medirme({ user, solo, empezar: ya }: { user: User; solo?: Exclude<Que, "toca">; empezar?: Que }) {
  const { data: t, pedir } = usar<Tension>("get_pressure", { userId: user.id });
  const { data: pesos, pedir: pedirPesos } = usar<Peso[]>("get_weights", { userId: user.id });
  const { data: c, pedir: pedirCintura } = usar<Cintura>("get_waist", { userId: user.id });
  const [guia, setGuia] = useState<Paso[]>();
  const [i, setI] = useState(0);
  // Las guías que quedan después de esta. Van sueltas, no en una: así la X de una no borra lo que se midió en otra.
  const [luego, setLuego] = useState<Paso[][]>([]);
  const salir = () => (setLuego([]), setGuia(undefined));
  useAtras(!!guia, salir);
  // Al pesarse, si toca, también la cintura: es la misma hora y la misma condición (en ayunas). Y detrás, si toca, la tensión.
  const pesarse = (): [Paso[], Paso[][]] => [c?.due ? [PESO, CINTURA] : [PESO], horaLogica() < 14 && t!.due > 0 ? [TENSION] : []];
  // Lo que había al empezar: lo demás es de esta guía, y la X o «otra vez» lo quitan.
  const antes = useRef<{ pesos: number[]; tomas: number[]; cintura: number[] }>(undefined);
  const [msg, setMsg] = useState("");
  const listo = !!t && !!pesos && !!c;
  const empezar = (g: Paso[], mas: Paso[][] = []) => {
    antes.current = { pesos: pesos!.map((x) => x.id), tomas: t!.readings.map((x) => x.ts), cintura: c!.list.map((x) => x.id) };
    setMsg("");
    setLuego(mas);
    setGuia([...g, FIN]);
    setI(0);
  };
  /** Lo que toca ahora: primero, de pie, el peso y la cintura; después, la tensión. Lo de antes de empezar, al principio. */
  const loQueToca = () => {
    const l = queToca(t!, pesos!, c!);
    const dePie = [...(l.includes("peso") ? [PESO] : []), ...(l.includes("cintura") ? [CINTURA] : [])];
    if (!l.includes("tension")) return dePie.length ? [dePie] : [];
    return dePie.length ? [[ANTES, ...dePie], TENSION] : [guiaTension()];
  };
  // Si no toca nada (ya se ha medido), se queda en el resumen.
  const [mirado, setMirado] = useState(!ya);
  useEffect(() => {
    if (mirado || !listo) return;
    const [g, ...mas] = ya === "toca" ? loQueToca() : [ya === "cintura" ? [CINTURA] : guiaTension()];
    if (ya === "peso") empezar(...pesarse());
    else if (g) empezar(g, mas);
    setMirado(true);
  }, [listo]);
  if (!t || !pesos || !c || !mirado) return null;

  if (guia) {
    const p = guia[i];
    const seguir = () => setI(i + 1);
    const conTension = guia.some((x) => x.toma);
    /** Quita lo apuntado en esta guía. Se vuelve a pedir todo: la báscula puede haber guardado algo hace un momento. */
    const descarta = async (luego: () => void) => {
      const a = antes.current!, userId = user.id;
      try {
        if (guia.some((x) => x.peso)) for (const x of await invoke<Peso[]>("get_weights", { userId })) if (!a.pesos.includes(x.id)) await invoke("delete_weight", { id: x.id });
        if (conTension) for (const x of (await invoke<Tension>("get_pressure", { userId })).readings) if (!a.tomas.includes(x.ts)) await invoke("delete_pressure", { userId, ts: x.ts });
        if (guia.some((x) => x.cintura)) for (const x of (await invoke<Cintura>("get_waist", { userId })).list) if (!a.cintura.includes(x.id)) await invoke("delete_waist", { userId, id: x.id });
        await Promise.all([pedir(), pedirPesos(), pedirCintura()]);
        luego();
      } catch (e) {
        setMsg(frase(String(e)));
      }
    };
    const otraVez = () => void descarta(() => setI(guia.findIndex((x) => x.toma || x.peso || x.cintura)));
    const alSiguiente = () => empezar(luego[0], luego.slice(1));
    /** Lo que viene después de este paso, y si en esta guía ya se ha apuntado algo. */
    const sigue: Medicion | undefined = guia[i + 1]?.cintura ? "cintura" : luego.length > 0 ? "tension" : undefined;
    const algo = pesos.some((x) => !antes.current!.pesos.includes(x.id)) || c.list.some((x) => !antes.current!.cintura.includes(x.id));
    /** Sin medir esto, a lo que venga detrás. Si no se ha apuntado nada, no hay nada que enseñar al final. */
    const salta = () => (guia[i + 1].fin && !algo ? alSiguiente() : seguir());
    return (
      <div className="guia">
        <div className="escena"><Figura key={p.fig} id={p.fig} marcas={!p.fin} /></div>
        <div className="texto">
          <Accion ico="cerrar" className="cerrar-guia" titulo="Cancelar sin guardar" onClick={() => void descarta(salir)} sinAyuda />
          {!p.fin && <p className="soft">Paso {i + 1} de {guia.length - 1}</p>}
          <h1>{p.titulo}</h1>
          {p.puntos.length > 0 && <ol>{p.puntos.map((x) => <li key={x}>{x}</li>)}</ol>}
          {p.nota && <p className="soft nota">{p.nota}</p>}
          {p.espera && <Espera key={i} segundos={p.espera} fin={seguir} />}
          {p.toma && <Toma key={i} user={user} fin={() => pedir().then(seguir)} />}
          {p.peso && <Pesar user={user} ultimo={pesos.at(-1)?.id} fin={() => pedirPesos().then(seguir)} />}
          {p.cintura && <Medir user={user} fin={() => pedirCintura().then(seguir)} />}
          {(p.peso || p.cintura) && (sigue || algo) && <button className="enlace salta" onClick={salta}>{sigue ? `Hoy no, seguir con ${NOMBRE[sigue]}` : "Hoy no la mido"}</button>}
          {p.fin && conTension && t.current && <><p className="num crono">{t.current[0]}/{t.current[1]}</p><p>Es la media de ahora. Lo que cuenta es la de varios días.</p></>}
          {p.fin && !conTension && pesos.some((x) => !antes.current!.pesos.includes(x.id)) && <p className="num crono">{num(pesos.at(-1)!.weight, 2)} kg</p>}
          {p.fin && !conTension && c.list.some((x) => !antes.current!.cintura.includes(x.id)) && <p className="num crono">{num(c.list.at(-1)!.cm)} cm</p>}
          {p.fin && conTension && <Mensajes t={t} />}
          {!p.espera && !p.toma && !p.peso && !p.cintura && !p.fin && <button className="go" onClick={seguir}>Listo</button>}
          {p.fin && (
            <>
              <p className="soft">Ya está guardado. Con la X de arriba no se guarda.{luego.length > 0 && <Sigue segundos={PASA_SOLO} fin={alSiguiente} />}</p>
              <div className="botones-ses resumen-ses">
                <BotonSes ico="volver" texto={conTension ? "Tomármela otra vez" : guia.some((x) => x.peso) ? "Pesarme otra vez" : "Medirla otra vez"} onClick={otraVez} />
                {luego.length > 0
                  ? <BotonSes ico="empezar" texto="Ahora, la tensión" onClick={alSiguiente} />
                  : <BotonSes ico="listo" texto="Hecho" onClick={salir} />}
              </div>
              {luego.length > 0 && <button className="enlace salta" onClick={salir}>Dejarlo por ahora</button>}
            </>
          )}
          {msg && <p className="error" role="alert">{msg}</p>}
        </div>
      </div>
    );
  }

  if (solo === "peso") return <PaginaPeso user={user} pesos={pesos} pesarme={() => empezar(...pesarse())} recarga={pedirPesos} />;
  if (solo === "cintura") return <PaginaCintura c={c} medir={() => empezar([CINTURA])} borrar={(id) => invoke("delete_waist", { userId: user.id, id }).then(pedirCintura)} corregir={(id, cm) => invoke("fix_waist", { userId: user.id, id, cm }).then(pedirCintura)} />;
  if (solo === "tension") return <PaginaTension t={t} tomar={() => empezar(TENSION)} borrar={(v) => Promise.all(v.readings.map((r) => invoke("delete_pressure", { userId: user.id, ts: r.ts }))).then(pedir)}
    corregir={async (l) => { for (const r of l) await invoke("fix_pressure", { userId: user.id, ...r }); pedir(); }} />;
  return (
    <>
      <h1>Resumen</h1>
      <div className="pie tres datos-salud">
        <button onClick={() => empezar(...pesarse())}><Figura id="peso" /><span><DatosPeso user={user} pesos={pesos} /><span className="hacer">Pesarme ahora</span></span></button>
        <button onClick={() => empezar(guiaTension())}><Figura id="tension" /><span><DatosTension t={t} /><span className="hacer">Tomármela ahora</span></span></button>
        <button onClick={() => empezar([CINTURA])}><Figura id="cintura" /><span><DatosCintura c={c} /><span className="hacer">Medirla ahora</span></span></button>
      </div>
    </>
  );
}

const NIVEL = { normal: "En casa se considera normal.", borderline: "Un poco por encima de lo ideal.", high: "" };

function PaginaTension({ t, tomar, borrar, corregir }: { t: Tension; tomar: () => void; borrar: (v: VezTension) => void; corregir: (l: { ts: number; systolic: number; diastolic: number; pulse: number | null }[]) => Promise<unknown> }) {
  const [tomas, mas] = useVerMas([...t.sessions].reverse());
  // Las tomas seguidas salen como una, con su media.
  const serie = (nombre: string, color: string, v: "systolic" | "diastolic") => ({ nombre, color, puntos: t.sessions.map((r) => ({ ts: r.ts, v: r[v] })) });
  return (
    <>
      <div className="cab con-boton">
        <div><h1>Tensión</h1><p className="soft baja">{t.due > 0 ? "Ahora toca tomártela." : `La próxima, ${queDia(t.next)}. Puedes tomártela cuando quieras.`}</p></div>
        <button className="go" onClick={tomar}>Tomármela</button>
      </div>
      {t.mean && <div className="dato tension"><p className="num crono azul">{t.mean[0]}/{t.mean[1]}</p><p>Media de las dos últimas semanas con tomas. {t.level && NIVEL[t.level]}</p></div>}
      <Mensajes t={t} />
      {t.readings.length === 0 ? <p className="baja">Aún no hay ninguna toma. Con dos mañanas a la semana basta, con dos tomas seguidas cada vez.</p> : (
        <>
          <Grafica titulo="Evolución de la tensión" unidad="mmHg" series={[serie("Alta (SYS)", "var(--peso)", "systolic"), serie("Baja (DIA)", "var(--comida)", "diastolic")]}
            limites={[{ v: 135, texto: "135", color: "var(--peso)", zona: true }, { v: 85, texto: "85", color: "var(--comida)" }]}
            ayuda={{ titulo: "La raya de cada color es su límite", texto: "En casa, desde 135 la alta o 85 la baja ya se considera alta. La zona sombreada es la de la alta." }} />
          <h2 className="sep">Todas las tomas</h2>
          <div className="bloque">{tomas.map((r) => {
            const varias = r.readings.length > 1;
            const cual = (i: number) => (varias ? ` (${i + 1}.ª)` : "");
            return (
              <FilaCorregible key={r.ts} que={varias ? `las tomas de ${fechaHora(r.ts)}` : `la toma de ${fechaHora(r.ts)}`}
                campos={r.readings.flatMap((x, i) => { const grupo = varias ? `${i + 1}.ª` : undefined; return [{ etiqueta: `Alta${cual(i)}`, unidad: "/", valor: x.systolic, grupo }, { etiqueta: `Baja${cual(i)}`, unidad: "", valor: x.diastolic, grupo }, { etiqueta: `Pulso${cual(i)}`, unidad: "lpm", valor: x.pulse, vacio: true, grupo }]; })}
                guardar={(v) => corregir(r.readings.map((x, i) => ({ ts: x.ts, systolic: v[i * 3]!, diastolic: v[i * 3 + 1]!, pulse: v[i * 3 + 2] })))}
                fila={(lapiz) => (
                  <p className="linea con-borrar">
                    <span>{fechaHora(r.ts)}{varias && <small className="soft vez">Media de {r.readings.length}: {r.readings.map((x) => `${x.systolic}/${x.diastolic}`).join(", ")}</small>}</span>
                    <b>{r.systolic}/{r.diastolic}</b><span className="soft">{r.pulse ? `${r.pulse} lpm` : ""}</span>
                    <span className="iconos-de-fila">{lapiz}<Borrar icono que={varias ? `las ${r.readings.length} tomas de ${fechaHora(r.ts)}` : `la toma de ${fechaHora(r.ts)}`} si={() => borrar(r)} /></span>
                  </p>
                )} />
            );
          })}</div>{mas}
        </>
      )}
    </>
  );
}

const NIVEL_CINTURA = { normal: "Menos de la mitad de tu altura: lo recomendado.", borderline: "Más de la mitad de tu altura: conviene bajarla.", high: "Bastante más de la mitad de tu altura: coméntalo con tu médico." };

function PaginaCintura({ c, medir, borrar, corregir }: { c: Cintura; medir: () => void; borrar: (id: number) => void; corregir: (id: number, cm: number) => Promise<unknown> }) {
  const [medidas, mas] = useVerMas([...c.list].reverse());
  const u = c.list.at(-1);
  const primera = c.list[0];
  const dif = u && primera && u !== primera ? Math.round((u.cm - primera.cm) * 10) / 10 : null;
  const [riesgo, mucho] = c.limits;
  return (
    <>
      <div className="cab con-boton">
        <div><h1>Cintura</h1><p className="soft baja">{c.due ? "Esta semana toca medirla." : "Una vez a la semana, por la mañana y antes de desayunar."}</p></div>
        <button className="go" onClick={medir}>Medirla</button>
      </div>
      {!u ? <p className="baja">Aún no te la has medido. Hace falta una cinta métrica de costura.</p> : (
        <>
          <div className="dato cintura">
            <p className="num crono azul">{num(u.cm)} cm</p>
            <p>{dif === null ? "La primera medida: desde aquí se ve cómo cambia." : dif === 0 ? `Igual que el ${fechaHora(primera.ts)}.` : `${num(Math.abs(dif))} cm ${dif < 0 ? "menos" : "más"} que la primera, del ${fechaHora(primera.ts)}.`}
              {c.ratio !== null && c.level && ` Cintura entre altura: ${num(c.ratio, 2)}. ${NIVEL_CINTURA[c.level]}`}</p>
          </div>
          <Grafica titulo="Evolución de la cintura" decimales={1} unidad="cm" ayuda={{ titulo: `La raya es la mitad de tu altura: ${num(c.height / 2)} cm`, texto: `Lo recomendado es no pasar de ahí. La OMS da además ${riesgo} cm, desde donde el riesgo sube, y ${mucho}, desde donde sube mucho.` }} series={[{ nombre: "Cintura", color: "var(--peso)", puntos: c.list.map((x) => ({ ts: x.ts, v: x.cm })) }]}
            limites={[{ v: Math.round(c.height / 2), texto: String(Math.round(c.height / 2)), color: "var(--comida)" }]} />
          <h2 className="sep">Todas las medidas</h2>
          <div className="bloque">{medidas.map((x) => (
            <FilaCorregible key={x.id} que={`la medida de ${fechaHora(x.ts)}`} campos={[{ etiqueta: "Centímetros", unidad: "cm", valor: x.cm }]} guardar={([cm]) => corregir(x.id, cm!)}
              fila={(lapiz) => (
                <p className="linea con-borrar">
                  <span>{fechaHora(x.ts)}</span><b>{num(x.cm)} cm</b><span className="soft">{num(x.cm / c.height, 2)}</span>
                  <span className="iconos-de-fila">{lapiz}<Borrar icono que={`la medida de ${fechaHora(x.ts)}`} si={() => borrar(x.id)} /></span>
                </p>
              )} />
          ))}</div>{mas}
        </>
      )}
    </>
  );
}

function Medir({ user, fin }: { user: User; fin: () => void }) {
  const [cm, setCm] = useState("");
  const [error, setError] = useState("");
  const guardar = (e: FormEvent) => {
    e.preventDefault();
    invoke("add_waist", { userId: user.id, cm: +cm.replace(",", ".") }).then(fin, (x) => setError(String(x)));
  };
  return (
    <form onSubmit={guardar}>
      <div className="campos"><label>Cintura (cm)<input autoFocus required inputMode="decimal" maxLength={5} value={cm} onChange={(e) => setCm(e.target.value.replace(/[^\d,.]/g, ""))} /></label></div>
      {error && <p className="error" role="alert">{frase(error)}</p>}
      <button className="go">Guardar</button>
    </form>
  );
}

function Espera({ segundos, fin }: { segundos: number; fin: () => void }) {
  const [hasta] = useState(() => Date.now() + segundos * 1000);
  const [quedan, set] = useState(segundos);
  useEffect(() => {
    const t = setInterval(() => set(Math.max(0, Math.ceil((hasta - Date.now()) / 1000))), 250);
    return () => clearInterval(t);
  }, [hasta]);
  useEffect(() => {
    if (quedan === 0) fin();
  }, [quedan === 0]);
  return (
    <>
      <div className="espera"><p className="num crono">{reloj(quedan)}</p><Accion ico="saltar" titulo="Ya está, seguir" texto="Sin esperar a que acabe" onClick={fin} /></div>
    </>
  );
}

/** Pasa solo a lo siguiente: quien se acaba de bajar de la báscula no tiene el ratón a mano. */
function Sigue({ segundos, fin }: { segundos: number; fin: () => void }) {
  const [quedan, set] = useState(segundos);
  useEffect(() => {
    if (quedan <= 0) return fin();
    const t = setTimeout(() => set(quedan - 1), 1000);
    return () => clearTimeout(t);
  }, [quedan]);
  return <> Sigue solo en {Math.max(1, quedan)} s.</>;
}

function Toma({ user, fin }: { user: User; fin: () => void }) {
  const [v, set] = useState({ alta: "", baja: "", pulso: "" });
  const [error, setError] = useState("");
  const guardar = (e: FormEvent) => {
    e.preventDefault();
    invoke("add_pressure", { userId: user.id, systolic: +v.alta, diastolic: +v.baja, pulse: v.pulso ? +v.pulso : null })
      .then(fin, (x) => setError(String(x)));
  };
  return (
    <form onSubmit={guardar}>
      <div className="campos">
        {([["alta", "Alta (SYS)"], ["baja", "Baja (DIA)"], ["pulso", "Pulso"]] as const).map(([k, n]) => (
          <label key={k}>{n}
            <input autoFocus={k === "alta"} required={k !== "pulso"} inputMode="numeric" maxLength={3} value={v[k]}
              onChange={(e) => set({ ...v, [k]: e.target.value.replace(/\D/g, "") })} />
          </label>
        ))}
      </div>
      {error && <p className="error" role="alert">{frase(error)}</p>}
      <button className="go">Guardar</button>
    </form>
  );
}

function Pesar({ user, ultimo, fin }: { user: User; ultimo?: number; fin: () => void }) {
  const b = usar<Bascula>("get_scale", undefined, 700).data ?? { type: "searching" as const };
  const { data: pesos } = usar<Peso[]>("get_weights", { userId: user.id }, 1500);
  const nueva = pesos && pesos.at(-1)?.id !== ultimo;
  const [kg, setKg] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    if (!nueva) return;
    const t = setTimeout(fin, 1200);
    return () => clearTimeout(t);
  }, [nueva]);
  const guardar = (e: FormEvent) => {
    e.preventDefault();
    invoke("add_weight", { userId: user.id, weight: +kg.replace(",", ".") }).then(fin, (x) => setError(String(x)));
  };
  return (
    <>
      {"weight" in b && <p className="num crono">{num(b.weight, 2)} kg</p>}
      <p className="soft">{b.type === "error" ? b.message : "weight" in b ? "Quieto un momento…" : "La báscula se conecta sola cuando te subes."}</p>
      <form className="fila" onSubmit={guardar}>
        <label className="junto">O apúntalo a mano<input required inputMode="decimal" value={kg} onChange={(e) => setKg(e.target.value)} /></label>
        <button className="go b">Guardar</button>
      </form>
      {error && <p className="error" role="alert">{frase(error)}</p>}
    </>
  );
}

function Mensajes({ t }: { t: Tension }) {
  return (
    <>
      {t.rest && (
        <p className="ojo">Está muy alta para hacer ejercicio hoy. Descansa 5 minutos y repite la toma; si sigue igual, llama a tu médico.
          Con dolor en el pecho, falta de aire o problemas para hablar o ver, llama al 112.</p>
      )}
      {t.level === "high" && !t.rest && <p className="ojo">La media llega a 135/85, que en casa ya se considera alta. Enséñale estas tomas a tu médico.</p>}
    </>
  );
}

