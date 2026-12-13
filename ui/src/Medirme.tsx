import { type FormEvent, useEffect, useState } from "react";
import { type Bascula, fechaHora, frase, invoke, num, type Peso, reloj, type Tension, type User, usar } from "./api";
import { useAtras } from "./atras";
import Figura from "./Figura";

type Paso = {
  fig: string; titulo: string; puntos: string[]; nota?: string;
  /** Segundos de espera. */
  espera?: number;
  /** Apuntar una toma. */
  toma?: boolean;
  peso?: boolean; fin?: boolean;
};

const QUIETO = ["Espalda apoyada.", "Los dos pies en el suelo.", "Brazo quieto y sin hablar hasta que termine."];
const ANTES: Paso = {
  fig: "silla", titulo: "Antes de empezar",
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
const FIN: Paso = { fig: "peso", titulo: "Hecho", puntos: [], fin: true };

export default function Medirme({ user }: { user: User }) {
  const { data: t, pedir } = usar<Tension>("get_pressure", { userId: user.id });
  const { data: pesos, pedir: pedirPesos } = usar<Peso[]>("get_weights", { userId: user.id });
  const [guia, setGuia] = useState<Paso[]>();
  const [i, setI] = useState(0);
  useAtras(!!guia, () => setGuia(undefined));
  if (!t || !pesos) return null;
  const empezar = (g: Paso[]) => (setGuia([...g, FIN]), setI(0));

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
          {p.fin && conTension && t.current && <><p className="num crono">{t.current[0]}/{t.current[1]}</p><p>Es la media de ahora. Lo que cuenta es la de varios días.</p></>}
          {p.fin && !conTension && pesos.length > 0 && <p className="num crono">{num(pesos.at(-1)!.weight)} kg</p>}
          {p.fin && conTension && <Mensajes t={t} />}
          {!p.espera && !p.toma && !p.peso && !p.fin && <button className="go" onClick={seguir}>Listo</button>}
          <button className="enlace" onClick={() => setGuia(undefined)}>{p.fin ? "Volver" : "Dejarlo"}</button>
        </div>
      </div>
    );
  }

  const manana = new Date().getHours() < 14;
  return (
    <>
      <h1>Medirme</h1>
      <p className="soft baja">{t.due > 0 ? "Tienes pendiente la tensión." : "La tensión no toca ahora."} El peso, cada mañana antes de desayunar.</p>
      <div className="fila">
        <button className="go" onClick={() => empezar(manana ? [ANTES, ...TENSION, PESO] : TENSION)}>{manana ? "Tensión y peso" : "Tomarme la tensión"}</button>
        <button className="go b" onClick={() => empezar([PESO])}>Solo el peso</button>
      </div>
      <Mensajes t={t} />
      <div className="listas">
        <div>
          <h2>Tensión</h2>
          {t.readings.length === 0 && <p className="soft">Aún no hay ninguna toma.</p>}
          {t.readings.slice(-12).reverse().map((r, k) => (
            <p key={k} className="linea">
              <span>{fechaHora(r.ts)}</span><b>{r.systolic}/{r.diastolic}</b>
              <span className="soft">{r.pulse ? `${r.pulse} lpm` : ""}</span>
            </p>
          ))}
        </div>
        <div>
          <h2>Peso</h2>
          {pesos.length === 0 && <p className="soft">Aún no hay ninguna pesada.</p>}
          {pesos.slice(-12).reverse().map((p) => <p key={p.id} className="linea"><span>{fechaHora(p.timestamp)}</span><b>{num(p.weight, 2)} kg</b><span /></p>)}
        </div>
      </div>
    </>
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

