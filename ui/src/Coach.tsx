import { type FormEvent, type KeyboardEvent, useEffect, useRef, useState } from "react";
import { frase, invoke, type User, usar } from "./api";
import { Accion } from "./platos";

type Msg = { role: "user" | "assistant"; text: string; ts: number; about?: string };
/** Lo que se pregunta: una comida del menú (`day` y `meal`) o una receta de la lista (`recipe`). Viene de su ficha. */
type Sobre = { name: string } & ({ day: string; meal: string } | { recipe: string });
/** Abre el coach para preguntar por ella. */
export const preguntarPor = (s: Sobre, abrir: () => void) => (sessionStorage.setItem("coach-comida", JSON.stringify(s)), abrir());
type Job = { id: number; state: "working" | "done" | "error"; step: string; text: string };

/** El coach: un robot. `piensa`, con la antena encendida y los ojos moviéndose. */
export function Robot({ className = "", piensa }: { className?: string; piensa?: boolean }) {
  return (
    <svg className={`robot ${piensa ? "piensa" : ""} ${className}`} viewBox="0 0 64 64" aria-hidden>
      <path className="r-palo" d="M32 6v9" />
      <circle className="r-luz" cx="32" cy="6" r="4" />
      <rect className="r-oreja" x="4" y="28" width="7" height="14" rx="3" />
      <rect className="r-oreja" x="53" y="28" width="7" height="14" rx="3" />
      <rect className="r-cabeza" x="9" y="15" width="46" height="40" rx="13" />
      <rect className="r-cara" x="15" y="23" width="34" height="18" rx="9" />
      <g className="r-ojos"><circle cx="25" cy="32" r="4" /><circle cx="39" cy="32" r="4" /></g>
      <path className="r-boca" d="M26 47.5h12" />
    </svg>
  );
}

/** Hablar con Qwen4, que conoce los datos de K-Fitness. Solo aconseja. */
export default function Coach({ user }: { user: User }) {
  const { data, pedir } = usar<{ messages: Msg[]; job: Job | null }>("get_chat");
  const [job, setJob] = useState<Job | null>(null);
  const [texto, setTexto] = useState("");
  const [error, setError] = useState("");
  const [sobre, setSobre] = useState<Sobre | undefined>(() => {
    const s = sessionStorage.getItem("coach-comida");
    sessionStorage.removeItem("coach-comida");
    return s ? JSON.parse(s) : undefined;
  });
  const fin = useRef<HTMLDivElement>(null);
  // Si al abrir ya estaba contestando (desde otro sitio, o se salió de la pantalla), se sigue.
  useEffect(() => {
    if (data?.job && !job) setJob(data.job);
  }, [data]);
  useEffect(() => {
    if (job?.state !== "working") return;
    const t = setInterval(() => void invoke<Job>("chat_result", { id: job.id }).then((j) => {
      if (j.state === "working") return setJob(j);
      setJob(null);
      if (j.state === "error") setError(j.step);
      void pedir();
    }, (e) => (setJob(null), setError(String(e)))), 500);
    return () => clearInterval(t);
  }, [job?.id, job?.state]);
  const mensajes = data?.messages ?? [];
  useEffect(() => {
    fin.current?.scrollIntoView({ block: "end", behavior: "smooth" });
  }, [mensajes.length, job?.text.length, !!job]);
  if (!data) return null;

  const enviar = (t: string) => {
    if (!t.trim() || job) return;
    setError("");
    void invoke<number>("chat_ask", { userId: user.id, text: t, about: sobre ? ("recipe" in sobre ? { recipe: sobre.recipe } : { day: sobre.day, meal: sobre.meal }) : null }).then((id) => {
      setTexto("");
      setJob({ id, state: "working", step: "Preparando", text: "" });
      void pedir();
    }, (e) => setError(String(e)));
  };
  const alEnviar = (e: FormEvent) => (e.preventDefault(), enviar(texto));
  // Intro envía; con mayúsculas, salta de línea.
  const tecla = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey) (e.preventDefault(), enviar(texto));
  };
  return (
    <div className="charla">
      <div className="cab">
        <Robot className="grande" piensa={!!job} />
        <div><h1>Coach</h1><p className="soft baja">El modelo de tu PC. Conoce tus datos de K-Fitness y te aconseja, pero no cambia nada. No es tu médico. Cada día empieza una conversación nueva.</p></div>
      </div>
      <div className="mensajes">
        {mensajes.map((m) => m.role === "user" ? <p key={`${m.ts}u`} className="msg yo">{m.about && <small>Sobre {m.about}</small>}{m.text}</p> : <div key={`${m.ts}a`} className="con-robot"><Robot /><p className="msg el">{m.text}</p></div>)}
        {job && <div className="con-robot"><Robot piensa /><p className="msg el" aria-live="polite">{job.text || <span className="soft">{job.step}…</span>}</p></div>}
        <div ref={fin} />
      </div>
      {error && <p className="error" role="alert">{frase(error)}</p>}
      {sobre && <p className="sobre-comida"><span>Sobre: <b>{sobre.name}</b></span><Accion ico="cerrar" className="mini" titulo="Quitarla" texto="Preguntar por otra cosa" donde="arriba-dcha" onClick={() => setSobre(undefined)} /></p>}
      <form className="escribir" onSubmit={alEnviar}>
        <textarea rows={2} autoFocus={!!sobre} value={texto} maxLength={2000} placeholder={!sobre ? "Pregúntale lo que quieras" : "recipe" in sobre ? "Pregúntale por esta receta" : "Pregúntale por esta comida"} aria-label="Tu pregunta" onChange={(e) => setTexto(e.target.value)} onKeyDown={tecla} />
        <button className="go" disabled={!!job || !texto.trim()}>Enviar</button>
      </form>
      {mensajes.length > 0 && !job && <Nueva si={() => void invoke("chat_clear").then(pedir)} />}
    </div>
  );
}

/** Borrar la conversación y empezar otra, en dos toques. */
function Nueva({ si }: { si: () => void }) {
  const [seguro, setSeguro] = useState(false);
  useEffect(() => {
    if (!seguro) return;
    const t = setTimeout(() => setSeguro(false), 4000);
    return () => clearTimeout(t);
  }, [seguro]);
  return <p className="nueva"><button className={`enlace dentro ${seguro ? "seguro" : ""}`} onClick={() => (seguro ? si() : setSeguro(true))}>{seguro ? "¿Seguro? Se borra esta conversación" : "Empezar de nuevo"}</button></p>;
}
