import { type FormEvent, type KeyboardEvent, useEffect, useRef, useState } from "react";
import { frase, invoke, type User, usar } from "./api";

type Msg = { role: "user" | "assistant"; text: string; ts: number };
type Job = { id: number; state: "working" | "done" | "error"; step: string; text: string };

const IDEAS = ["¿Qué tal voy esta semana?", "¿Qué ceno hoy con lo que tengo en casa?", "¿Cómo voy de tensión y de peso?", "Hoy no me apetece nada: ¿qué hago?"];

/** Hablar con Qwen4, que conoce los datos de K-Fitness. Solo aconseja. */
export default function Coach({ user }: { user: User }) {
  const { data, pedir } = usar<{ messages: Msg[]; job: Job | null }>("get_chat");
  const [job, setJob] = useState<Job | null>(null);
  const [texto, setTexto] = useState("");
  const [error, setError] = useState("");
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
    void invoke<number>("chat_ask", { userId: user.id, text: t }).then((id) => {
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
        <div><h1>Coach</h1><p className="soft baja">Qwen4, el modelo de tu PC. Conoce tus datos de K-Fitness y te aconseja, pero no cambia nada. No es tu médico. Cada día empieza una conversación nueva.</p></div>
      </div>
      {mensajes.length === 0 && !job && (
        <div className="ideas">{IDEAS.map((i) => <button key={i} className="go b" onClick={() => enviar(i)}>{i}</button>)}</div>
      )}
      <div className="mensajes">
        {mensajes.map((m) => <p key={`${m.ts}${m.role}`} className={`msg ${m.role === "user" ? "yo" : "el"}`}>{m.text}</p>)}
        {job && <p className="msg el" aria-live="polite">{job.text || <span className="soft">{job.step}…</span>}</p>}
        <div ref={fin} />
      </div>
      {error && <p className="error" role="alert">{frase(error)}</p>}
      <form className="escribir" onSubmit={alEnviar}>
        <textarea rows={2} value={texto} maxLength={2000} placeholder="Pregúntale lo que quieras" aria-label="Tu pregunta" onChange={(e) => setTexto(e.target.value)} onKeyDown={tecla} />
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
