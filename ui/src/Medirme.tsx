import { type FormEvent, useEffect, useState } from "react";
import { type Bascula, type Cintura, fechaHora, frase, invoke, num, type Peso, reloj, type Tension, type User, usar, type VezTension } from "./api";
import { useAtras } from "./atras";
import Borrar from "./Borrar";
import Grafica from "./Grafica";
import PaginaPeso from "./PaginaPeso";
import Figura from "./Figura";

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
const guiaTension = () => (new Date().getHours() < 14 ? [ANTES, ...TENSION] : TENSION);

type Que = "tension" | "peso" | "cintura";

/** `solo`: la página de la tensión, la del peso o la de la cintura, con su historia. `empezar`: abrir ya la guía de uno de ellos. */
export default function Medirme({ user, solo, empezar: ya }: { user: User; solo?: Que; empezar?: Que }) {
  const { data: t, pedir } = usar<Tension>("get_pressure", { userId: user.id });
  const { data: pesos, pedir: pedirPesos } = usar<Peso[]>("get_weights", { userId: user.id });
  const { data: c, pedir: pedirCintura } = usar<Cintura>("get_waist", { userId: user.id });
  const [guia, setGuia] = useState<Paso[]>();
  const [i, setI] = useState(0);
  useAtras(!!guia, () => setGuia(undefined));
  // Al pesarse, si toca, también la cintura: es la misma hora y la misma condición (en ayunas).
  const conPeso = () => (c?.due ? [PESO, CINTURA] : [PESO]);
  const empezar = (g: Paso[]) => (setGuia([...g, FIN]), setI(0));
  useEffect(() => {
    if (ya && c && !guia) empezar(ya === "peso" ? conPeso() : ya === "cintura" ? [CINTURA] : guiaTension());
  }, [!!c]);
  if (!t || !pesos || !c || (ya && !guia)) return null;

  if (guia) {
    const p = guia[i];
    const seguir = () => setI(i + 1);
    const conTension = guia.some((x) => x.toma);
    return (
      <div className="guia">
        <div className="escena"><Figura key={p.fig} id={p.fig} marcas={!p.fin} /></div>
        <div className="texto">
          {!p.fin && <p className="soft">Paso {i + 1} de {guia.length - 1}</p>}
          <h1>{p.titulo}</h1>
          {p.puntos.length > 0 && <ol>{p.puntos.map((x) => <li key={x}>{x}</li>)}</ol>}
          {p.nota && <p className="soft nota">{p.nota}</p>}
          {p.espera && <Espera key={i} segundos={p.espera} fin={seguir} />}
          {p.toma && <Toma key={i} user={user} fin={() => pedir().then(seguir)} />}
          {p.peso && <Pesar user={user} ultimo={pesos.at(-1)?.id} fin={() => pedirPesos().then(seguir)} />}
          {p.cintura && <Medir user={user} fin={() => pedirCintura().then(seguir)} />}
          {p.fin && conTension && t.current && <><p className="num crono">{t.current[0]}/{t.current[1]}</p><p>Es la media de ahora. Lo que cuenta es la de varios días.</p></>}
          {p.fin && !conTension && <p className="num crono">{[guia.some((x) => x.peso) && pesos.length > 0 && `${num(pesos.at(-1)!.weight)} kg`, guia.some((x) => x.cintura) && c.list.length > 0 && `${num(c.list.at(-1)!.cm)} cm`].filter(Boolean).join(" · ")}</p>}
          {p.fin && conTension && <Mensajes t={t} />}
          {!p.espera && !p.toma && !p.peso && !p.cintura && !p.fin && <button className="go" onClick={seguir}>Listo</button>}
          <button className="enlace" onClick={() => setGuia(undefined)}>{p.fin ? "Volver" : "Dejarlo"}</button>
        </div>
      </div>
    );
  }

  if (solo === "peso") return <PaginaPeso user={user} pesos={pesos} pesarme={() => empezar(conPeso())} recarga={pedirPesos} />;
  if (solo === "cintura") return <PaginaCintura c={c} medir={() => empezar([CINTURA])} borrar={(id) => invoke("delete_waist", { userId: user.id, id }).then(pedirCintura)} />;
  if (solo === "tension") return <PaginaTension t={t} tomar={() => empezar(TENSION)} borrar={(v) => Promise.all(v.readings.map((r) => invoke("delete_pressure", { userId: user.id, ts: r.ts }))).then(pedir)} />;
  const ultimo = pesos.at(-1);
  return (
    <>
      <h1>Resumen</h1>
      <p className="soft baja">{t.due > 0 ? "Tienes pendiente la tensión." : "La tensión no toca ahora."} El peso, cada mañana antes de desayunar; la cintura, {c.due ? "hoy toca" : "una vez a la semana"}.</p>
      <Mensajes t={t} />
      <div className="pie tres">
        <button onClick={() => empezar(conPeso())}><Figura id="peso" /><span><span>Peso</span><b className="num azul">{ultimo ? `${num(ultimo.weight)} kg` : "Sin datos"}</b><span className="soft">Pesarme ahora</span></span></button>
        <button onClick={() => empezar(guiaTension())}><Figura id="tension" /><span><span>Tensión</span><b className="num azul">{t.mean ? `${t.mean[0]}/${t.mean[1]}` : "Sin datos"}</b><span className="soft">{t.due > 0 ? "Toca ahora: tomármela" : "Tomármela ahora"}</span></span></button>
        <button onClick={() => empezar([CINTURA])}><Figura id="cintura" /><span><span>Cintura</span><b className="num azul">{c.list.length ? `${num(c.list.at(-1)!.cm)} cm` : "Sin datos"}</b><span className="soft">{c.due ? "Toca esta semana: medirla" : "Medirla ahora"}</span></span></button>
      </div>
    </>
  );
}

const NIVEL = { normal: "En casa se considera normal.", borderline: "Un poco por encima de lo ideal.", high: "" };

function PaginaTension({ t, tomar, borrar }: { t: Tension; tomar: () => void; borrar: (v: VezTension) => void }) {
  // Las tomas seguidas salen como una, con su media.
  const serie = (nombre: string, color: string, v: "systolic" | "diastolic") => ({ nombre, color, puntos: t.sessions.map((r) => ({ ts: r.ts, v: r[v] })) });
  return (
    <>
      <div className="cab">
        <div><h1>Tensión</h1><p className="soft baja">{t.due > 0 ? "Ahora toca tomártela." : "Ahora no toca, pero puedes tomártela cuando quieras."}</p></div>
        <button className="go" onClick={tomar}>Tomármela</button>
      </div>
      {t.mean && <div className="dato"><p className="num crono azul">{t.mean[0]}/{t.mean[1]}</p><p>Media de los últimos 7 días con tomas. {t.level && NIVEL[t.level]}</p></div>}
      <Mensajes t={t} />
      {t.readings.length === 0 ? <p className="baja">Aún no hay ninguna toma. La primera semana, mañana y noche; después, una mañana a la semana.</p> : (
        <>
          <Grafica titulo="Evolución de la tensión" series={[serie("Alta (SYS)", "var(--peso)", "systolic"), serie("Baja (DIA)", "var(--comida)", "diastolic")]} limites={[{ v: 135, texto: "Alta (SYS): 135" }, { v: 85, texto: "Baja (DIA): 85" }]} />
          <h2 className="sep">Todas las tomas</h2>
          <div className="bloque">{[...t.sessions].reverse().map((r) => (
            <p key={r.ts} className="linea con-borrar">
              <span>{fechaHora(r.ts)}{r.readings.length > 1 && <small className="soft vez">Media de {r.readings.length}: {r.readings.map((x) => `${x.systolic}/${x.diastolic}`).join(", ")}</small>}</span>
              <b>{r.systolic}/{r.diastolic}</b><span className="soft">{r.pulse ? `${r.pulse} lpm` : ""}</span>
              <Borrar que={r.readings.length > 1 ? `las ${r.readings.length} tomas de ${fechaHora(r.ts)}` : `la toma de ${fechaHora(r.ts)}`} si={() => borrar(r)} />
            </p>
          ))}</div>
        </>
      )}
    </>
  );
}

const NIVEL_CINTURA = { normal: "Menos de la mitad de tu altura: lo recomendado.", borderline: "Más de la mitad de tu altura: conviene bajarla.", high: "Bastante más de la mitad de tu altura: coméntalo con tu médico." };

function PaginaCintura({ c, medir, borrar }: { c: Cintura; medir: () => void; borrar: (id: number) => void }) {
  const u = c.list.at(-1);
  const primera = c.list[0];
  const dif = u && primera && u !== primera ? Math.round((u.cm - primera.cm) * 10) / 10 : null;
  const [riesgo, mucho] = c.limits;
  return (
    <>
      <div className="cab">
        <div><h1>Cintura</h1><p className="soft baja">{c.due ? "Esta semana toca medirla." : "Una vez a la semana, por la mañana y antes de desayunar."}</p></div>
        <button className="go" onClick={medir}>Medirla</button>
      </div>
      {!u ? <p className="baja">Aún no te la has medido. Hace falta una cinta métrica de costura.</p> : (
        <>
          <div className="dato">
            <p className="num crono azul">{num(u.cm)} cm</p>
            <p>{dif === null ? "La primera medida: desde aquí se ve cómo cambia." : dif === 0 ? `Igual que el ${fechaHora(primera.ts)}.` : `${num(Math.abs(dif))} cm ${dif < 0 ? "menos" : "más"} que la primera, del ${fechaHora(primera.ts)}.`}
              {c.ratio !== null && c.level && ` Cintura entre altura: ${num(c.ratio, 2)}. ${NIVEL_CINTURA[c.level]}`}</p>
          </div>
          <Grafica titulo="Evolución de la cintura" decimales={1} series={[{ nombre: "Cintura", color: "var(--peso)", puntos: c.list.map((x) => ({ ts: x.ts, v: x.cm })) }]}
            limites={[{ v: Math.round(c.height / 2), texto: `La mitad de tu altura: ${Math.round(c.height / 2)}` }]} />
          <p className="soft nota">La referencia es que no pase de la mitad de tu altura ({num(c.height / 2)} cm). La OMS da además {riesgo} cm, desde donde el riesgo sube, y {mucho}, desde donde sube mucho. Cuando la báscula se para unas semanas, la cintura muchas veces sigue bajando.</p>
          <h2 className="sep">Todas las medidas</h2>
          <div className="bloque">{[...c.list].reverse().map((x) => (
            <p key={x.id} className="linea con-borrar">
              <span>{fechaHora(x.ts)}</span><b>{num(x.cm)} cm</b><span className="soft">{num(x.cm / c.height, 2)}</span>
              <Borrar que={`la medida de ${fechaHora(x.ts)}`} si={() => borrar(x.id)} />
            </p>
          ))}</div>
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
      <p className="num crono">{reloj(quedan)}</p>
      <button className="enlace" onClick={fin}>Ya está, seguir</button>
    </>
  );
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

