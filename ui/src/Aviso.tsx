import { useEffect, useState } from "react";
import { type Agenda, ahoraMin, type Animado, type Cinta, hace, type Hoy, hora, horaLogica, invoke, type User, usar, cuanto, llevado, llevas, quedaCardio } from "./api";
import { Avatar, cara } from "./Avatares";
import Figura from "./Figura";
import { type AjustesVoz, Locutor } from "./locutor";

const TEXTOS = [
  ["Toca medirse", "La tensión, el peso o, una vez a la semana, la cintura. Te voy guiando."],
  ["Llevas un buen rato sentado", "Levántate despacio y muévete al menos 5 minutos."],
  ["Sigues en la silla", "Levántate despacio y muévete al menos 5 minutos: una vuelta por casa, un vaso de agua."],
  ["Venga, arriba", "Camina al menos 5 minutos. Apoya los pies, espera un momento y levántate despacio."],
];

/** Segundos que dura en pantalla cada aviso de levantarse. El de medirse (0) no se oculta: solo sale una vez. */
const DURA = [0, 60, 120, 300];

/** Cierra el aviso a los `segundos` (0, nunca), sin contar los que pasa el ratón encima. Cuenta como ignorado. */
function useOcultar(segundos: number, cerrar = () => void invoke("open_measure", { go: false })) {
  useEffect(() => {
    if (!segundos) return;
    const raiz = document.documentElement;
    let quedan = segundos;
    let encima = false;
    const entra = () => void (encima = true);
    const sale = () => void (encima = false);
    raiz.addEventListener("mouseenter", entra);
    raiz.addEventListener("mouseleave", sale);
    const t = setInterval(() => {
      if (encima || --quedan > 0) return;
      clearInterval(t);
      cerrar();
    }, 1000);
    return () => {
      clearInterval(t);
      raiz.removeEventListener("mouseenter", entra);
      raiz.removeEventListener("mouseleave", sale);
    };
  }, [segundos]);
}

/** Ventana pequeña de aviso. Nivel 0: medirse; de 1 a 3: levantarse; 4, toca ejercicio; 5, alguien me anima; 6, logro conseguido. */
/** La X de arriba a la derecha. */
const Cerrar = ({ titulo, onClick }: { titulo: string; onClick: () => void }) => (
  <button className="cerrar-aviso" aria-label={titulo} title={titulo} onClick={onClick}><svg viewBox="0 0 24 24" aria-hidden><path d="M6 6l12 12M18 6L6 18" /></svg></button>
);

export default function Aviso({ nivel }: { nivel: number }) {
  return nivel === 6 ? <AvisoLogro /> : nivel === 5 ? <AvisoAnimo /> : <AvisoNivel nivel={nivel} />;
}

function AvisoNivel({ nivel }: { nivel: number }) {
  return nivel === 4 ? <AvisoRato /> : <AvisoSilla nivel={nivel} />;
}

function AvisoSilla({ nivel }: { nivel: number }) {
  useOcultar(DURA[nivel] ?? 0);
  const { data: h } = usar<Hoy>("get_today");
  const [titulo, texto] = h?.stayed ? ["No te has levantado", "Dijiste que sí, pero sigues en la silla. Venga, despacio y al menos 5 minutos."] : TEXTOS[nivel];
  const medir = nivel === 0;
  // De noche solo se avisa por la tensión.
  const que = medir && horaLogica() >= 14 ? "La tensión, sentado y tranquilo. Te voy guiando." : texto;
  const fin = (si: boolean) => (medir ? invoke("open_measure", { go: si }) : invoke("answer_alert", { stand: si }));
  return (
    <div className={`aviso n${nivel || 1}`}>
      <Cerrar titulo={medir ? "Ahora no" : "En 10 minutos"} onClick={() => fin(false)} />
      <Figura id={medir ? "tension" : "silla"} />
      <div>
        <h1>{titulo}</h1>
        <p>{que}</p>
        <div className="fila">
          <button className="go" onClick={() => fin(true)}>{medir ? "Vamos" : "Me levanto"}</button>
          <button className="go b" onClick={() => fin(false)}>{medir ? "Ahora no" : "En 10 minutos"}</button>
        </div>
      </div>
    </div>
  );
}

type Conseguido = { id: string; icon: string; title: string; desc: string };

/** Logro conseguido, con sus campanitas (suenan desde el programa). Se va solo; en la ventana sigue su aviso. */
function AvisoLogro() {
  const cerrar = (open: boolean) => void invoke("goal_alert_close", { open });
  useOcultar(15, () => cerrar(false));
  const { data: l } = usar<Conseguido[]>("goal_alert");
  if (!l?.length) return null;
  const uno = l.length === 1 ? l[0] : null;
  return (
    <div className="aviso n6">
      <Cerrar titulo="Cerrar" onClick={() => cerrar(false)} />
      <span className="icono-logro" aria-hidden>{uno ? uno.icon : "🏅"}</span>
      <div>
        <h1>{uno ? "¡Logro conseguido!" : `¡${l.length} logros conseguidos!`}</h1>
        <p><b>{uno ? uno.title : l.slice(0, 3).map((x) => `${x.icon} ${x.title}`).join(" · ")}{l.length > 3 && ` y ${l.length - 3} más`}</b></p>
        {uno?.desc && <p className="soft">{uno.desc}</p>}
        <div className="fila">
          <button className="go" onClick={() => cerrar(true)}>Ver</button>
        </div>
      </div>
    </div>
  );
}

/** Alguien me anima. Se va solo; en Hoy sigue hasta que se cierre o se devuelva. */
function AvisoAnimo() {
  useOcultar(15, () => void invoke("cheer_hide"));
  const { data: users } = usar<User[]>("get_users");
  const yo = users?.[0]?.id;
  const [a, setA] = useState<Animado>();
  useEffect(() => {
    if (yo !== undefined) void invoke<{ cheered: Animado[] }>("get_share", { userId: yo }).then((d) => setA(d.cheered[0]));
  }, [yo]);
  // Andando por libre no se mira la pantalla: se dice. En una sesión guiada lo dice ella.
  useEffect(() => {
    if (yo === undefined) return;
    let l: Locutor | undefined;
    void Promise.all([invoke<Cinta>("get_treadmill", { userId: yo }), invoke<AjustesVoz>("get_voice")]).then(([c, voz]) => {
      if (!c.walk?.speed || c.guide?.state === "going") return;
      l = new Locutor(voz);
      l.decir({ clave: "cinta-te-animan", prioridad: 2 });
    });
    return () => l?.cierra();
  }, [yo]);
  if (!a) return null;
  return (
    <div className="aviso n5">
      {/* La X lo da por visto y cierra la ventana: sale de Hoy también. */}
      <Cerrar titulo="Cerrar" onClick={() => void invoke("cheer_seen")} />
      <Avatar icono={cara(a)} color="var(--cardio)" />
      <div>
        <h1>{a.name} te anima 👏</h1>
        <p className="soft">{hace(a.at)}</p>
        <div className="fila">
          <button className="go" onClick={() => invoke("cheer", { to: a.id })}>Devolvérselo</button>
        </div>
      </div>
    </div>
  );
}

/** Toca ejercicio: el rato que sigue, con «Vamos», «Más tarde» y «Hoy no». */
function AvisoRato() {
  const { data: users } = usar<User[]>("get_users");
  const yo = users?.[0]?.id;
  const [a, setA] = useState<Agenda | null>();
  const [mas, setMas] = useState(false);
  const [msg, setMsg] = useState("");
  useEffect(() => {
    if (yo !== undefined) void invoke<Agenda | null>("get_agenda", { userId: yo }).then(setA);
  }, [yo]);
  const r = a?.slots.find((x) => !x.done && !x.skip);
  if (!a || !r) return null;
  const haz = (what: string, at?: number) => invoke("agenda_do", { userId: yo, what, id: r.id, at }).catch((e) => setMsg(String(e)));
  const falta = r.at - ahoraMin();
  const cinta = r.id === "cinta";
  const otra = (m: number) => Math.ceil((ahoraMin() + m) / 15) * 15;
  return (
    <div className="aviso n4">
      <Cerrar titulo="Cerrar" onClick={() => void invoke("open_measure", { go: false })} />
      <Figura id={cinta ? "cinta" : r.left[0]?.exercise ?? "sentadilla"} />
      <div>
        <h1>{falta > 0 ? `En ${falta} min: ${r.name.toLowerCase()}` : `Toca: ${r.name.toLowerCase()}`}</h1>
        <p>{cinta ? (llevado(r) > 0 ? `${llevas(r)}: te quedan ${cuanto(r, quedaCardio(r))}.` : `${cuanto(r)} de cinta.`) : `${r.names.slice(0, 3).join(", ")}${r.names.length > 3 ? ` y ${r.names.length - 3} más` : ""}. Unos ${r.minutes} min.`}</p>
        {mas ? (
          <div className="fila">
            {[30, 60, 120].map((m) => <button key={m} className="go b" onClick={() => haz("later", otra(m))}>{m < 60 ? `${m} min` : `${m / 60} h`}</button>)}
            <button className="go b rojo" onClick={() => haz("skip")} title="Gasta el comodín de la semana, o rompe la racha">Hoy no</button>
          </div>
        ) : (
          <div className="fila">
            <button className="go" onClick={() => invoke("agenda_do", { userId: yo, what: "go", id: r.id }).then(() => invoke("open_measure", { go: true, view: cinta ? "cinta" : "entrenar" }))}>Vamos</button>
            <button className="go b" onClick={() => setMas(true)}>Más tarde</button>
          </div>
        )}
        {msg && <p className="error">{msg}</p>}
        <p className="soft">A las {hora(r.at)}</p>
      </div>
    </div>
  );
}
