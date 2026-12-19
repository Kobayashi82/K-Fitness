import { invoke as tauri } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { diaCorto, enVentana, fechaHora, frase, invoke, num, type User, usar } from "./api";
import { useRecuerda } from "./recuerda";
import { useAtras } from "./atras";
import Grafica from "./Grafica";

type Par = [number, number];
type Datos = {
  name: string; age: number; sex: string; height: number; from: string; to: string; made: number;
  tension: { sessions: { ts: number; sys: number; dia: number; pulse: number | null; n: number }[]; mean: Par | null; morning: Par | null; evening: Par | null; level: "normal" | "borderline" | "high" | null; readings: number; pulse: number | null };
  weight: { days: [string, number][]; first: number | null; last: number | null; change: number | null; bmi: number | null; waist: [string, number][]; waistRatio: number | null };
  exercise: { weeks: { monday: string; days: number; minutes: number; km: number; strength: number }[]; activeDays: number; minutes: number };
  food: { logged: number; kcal: number | null; protein: number | null; targetKcal: number; targetProtein: number };
  sitting: { days: number; hours: number | null; longest: number };
};

const PERIODOS: [number, string][] = [[14, "2 semanas"], [28, "4 semanas"], [90, "3 meses"]];
const PARTES = [["tension", "Tensión arterial"], ["peso", "Peso y cintura"], ["ejercicio", "Ejercicio"], ["comida", "Comida"], ["silla", "Tiempo sentado"]] as const;
type Parte = (typeof PARTES)[number][0];
const NIVEL = { normal: "dentro de lo normal para tomas en casa (menos de 130/80)", borderline: "algo por encima de lo ideal (entre 130/80 y 135/85)", high: "alta para tomas en casa (135/85 o más)" };
const ts = (d: string) => new Date(`${d}T12:00`).getTime() / 1000;

/** El informe para el médico: se elige qué incluir y sale una hoja para imprimir o guardar como PDF. */
export default function Informe({ user }: { user: User }) {
  const [paso, setPaso] = useState(0);
  const [dias, setDias] = useRecuerda("informe-dias", 28);
  const [partes, setPartes] = useRecuerda<Parte[]>("informe-partes", ["tension", "peso", "ejercicio"], Array.isArray);
  const [notas, setNotas] = useState<string>();
  const [nombre, setNombre] = useState<string>();
  const { data: nombreGuardado } = usar<string>("get_report_name");
  useEffect(() => {
    if (nombreGuardado !== undefined && nombre === undefined) setNombre(nombreGuardado);
  }, [nombreGuardado]);
  const [datos, setDatos] = useState<Datos>();
  const [error, setError] = useState("");
  const { data: guardadas } = usar<string>("get_report_notes");
  useEffect(() => {
    if (guardadas !== undefined && notas === undefined) setNotas(guardadas);
  }, [guardadas]);
  useAtras(paso > 0, () => setPaso(paso - 1));
  const generar = () => {
    setError("");
    // El nombre se guarda antes: la hoja (y el PDF) lo leen de ahí.
    Promise.all([invoke("set_report_notes", { text: notas ?? "" }), invoke("set_report_name", { name: nombre ?? "" })])
      .then(() => invoke<Datos>("get_report", { userId: user.id, days: dias })).then((d) => (setDatos(d), setPaso(1)), (e) => setError(String(e)));
  };
  const cambia = (p: Parte) => setPartes(partes.includes(p) ? partes.filter((x) => x !== p) : [...partes, p]);

  if (paso === 1 && datos) return <Hoja d={datos} partes={partes} notas={notas ?? ""} dias={dias} volver={() => setPaso(0)} />;
  return (
    <div className="asistente-informe">
      <h1>Informe para el médico</h1>
      <p className="soft baja">Sale una hoja para imprimir o guardar como PDF.</p>
      <div className="bloque">
        <h2>Tu nombre en el informe</h2>
        <p className="soft">El de verdad, con apellidos. Vacío, sale el de tu perfil ({user.name}). Se guarda para la próxima vez.</p>
        <input className="nombre-informe" value={nombre ?? ""} maxLength={100} onChange={(e) => setNombre(e.target.value)} placeholder={user.name} aria-label="Tu nombre en el informe" />
        <h2>¿De cuánto tiempo?</h2>
        <div className="opciones">{PERIODOS.map(([d, t]) => <button key={d} aria-pressed={dias === d} onClick={() => setDias(d)}>{t}</button>)}</div>
        <h2>¿Qué incluyo?</h2>
        <div className="opciones marcar">{PARTES.map(([k, t]) => (
          <button key={k} role="checkbox" aria-checked={partes.includes(k)} onClick={() => cambia(k)}>
            <svg viewBox="0 0 24 24" aria-hidden><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>{t}
          </button>
        ))}</div>
        <h2>¿Algo que quieras contarle?</h2>
        <p className="soft">Síntomas (mareos, dolor de cabeza…), medicación que tomas o dudas. Sale al final de la hoja. Se guarda para la próxima vez.</p>
        <textarea rows={7} value={notas ?? ""} maxLength={3000} onChange={(e) => setNotas(e.target.value)} placeholder="Opcional" aria-label="Notas para el médico" />
        {error && <p className="error" role="alert">{error}</p>}
        <div className="fila"><button className="go" disabled={!partes.length} onClick={generar}>Hacer el informe</button></div>
      </div>
    </div>
  );
}

/** Lo elegido, para que el PC haga el PDF con lo mismo. */
type Pedido = { days: number; parts: Parte[]; notes: string };

/** La ventana oculta con que el PC hace el PDF: solo la hoja, y avisa cuando está pintada. */
export function InformePdf({ pedido }: { pedido: string }) {
  const [p] = useState<Pedido>(() => JSON.parse(decodeURIComponent(pedido)));
  // Papel: claro, sea cual sea el tema (con el oscuro, Chromium pinta de negro lo que queda fuera de la hoja).
  useEffect(() => {
    const r = document.documentElement;
    r.style.colorScheme = "light";
    r.style.background = document.body.style.background = "#fff";
  }, []);
  const { data: users } = usar<User[]>("get_users");
  const [d, setD] = useState<Datos>();
  useEffect(() => {
    if (users?.[0]) void invoke<Datos>("get_report", { userId: users[0].id, days: p.days }).then(setD);
  }, [users]);
  useEffect(() => {
    if (!d) return;
    // Que estén las fuentes y las gráficas antes de hacer el PDF.
    void document.fonts.ready.then(() => setTimeout(() => void tauri("report_ready"), 600));
  }, [d]);
  return <main className="solo-informe">{d && <Hoja d={d} partes={p.parts} notas={p.notes} dias={p.days} />}</main>;
}

function Hoja({ d, partes, notas, dias, volver }: { d: Datos; partes: Parte[]; notas: string; dias: number; volver?: () => void }) {
  const con = (p: Parte) => partes.includes(p);
  const [msg, setMsg] = useState("");
  const [haciendo, setHaciendo] = useState(false);
  const pedido = encodeURIComponent(JSON.stringify({ days: dias, parts: partes, notes: notas } satisfies Pedido));
  const guardar = () => {
    setHaciendo(true);
    setMsg("");
    invoke<string | null>("report_pdf", { spec: decodeURIComponent(pedido) }).then((p) => p && setMsg(`Guardado en ${p}`), (e) => setMsg(frase(String(e)))).finally(() => setHaciendo(false));
  };
  const t = d.tension;
  const w = d.weight;
  const f = d.food;
  return (
    <>
      {volver && <div className="fila no-imprimir">
        <button className="go b" onClick={volver}>Volver</button>
        {enVentana ? <button className="go" disabled={haciendo} onClick={guardar}>{haciendo ? "Haciendo el PDF…" : "Guardar en PDF"}</button> : <a className="go" href={`/informe.pdf?s=${pedido}`} download>Guardar en PDF</a>}
        <button className="enlace dentro" disabled={haciendo} onClick={() => (enVentana ? (setHaciendo(true), setMsg(""), invoke("report_print", { spec: decodeURIComponent(pedido) }).then(() => setMsg("Abierto en el programa de PDF: imprímelo desde ahí."), (e) => setMsg(frase(String(e)))).finally(() => setHaciendo(false))) : print())}>Imprimir</button>
        {msg && <span role="status">{msg}</span>}
      </div>}
      <article className="informe">
        <div className="cabeza">
          <h1>Informe de salud</h1>
          <p>{d.name}, {d.age} años, {d.sex === "female" ? "mujer" : "hombre"}, {d.height} cm.</p>
          <p>Del {diaCorto(d.from)} al {diaCorto(d.to)}. Datos tomados en casa y apuntados con K-Fitness; hecho el {fechaHora(d.made)}.</p>
        </div>

        {con("tension") && <section>
          <h2>Tensión arterial</h2>
          {!t.readings ? <p>No hay tomas en este periodo.</p> : <>
            <p>{t.readings === 1 ? "1 toma" : `${t.readings} tomas`} ({t.sessions.length === 1 ? "1 vez" : `${t.sessions.length} veces`}, normalmente dos tomas seguidas con un minuto entre ellas). Media{t.mean && `: ${t.mean[0]}/${t.mean[1]} mmHg`}{t.level && `, ${NIVEL[t.level]}`}.
              {t.morning && ` Por la mañana, ${t.morning[0]}/${t.morning[1]}.`}{t.evening && ` Por la noche, ${t.evening[0]}/${t.evening[1]}.`}{t.pulse && ` Pulso medio, ${t.pulse} lpm.`}</p>
            <Grafica titulo="Tensión" fijo={dias} series={[{ nombre: "Alta (SYS)", color: "#b3261e", puntos: t.sessions.map((s) => ({ ts: s.ts, v: s.sys })) }, { nombre: "Baja (DIA)", color: "#1b6a9c", puntos: t.sessions.map((s) => ({ ts: s.ts, v: s.dia })) }]} limites={[{ v: 135, texto: "135" }, { v: 85, texto: "85" }]} />
            <table><thead><tr><th>Fecha y hora</th><th>Alta</th><th>Baja</th><th>Pulso</th></tr></thead>
              <tbody>{t.sessions.map((s) => <tr key={s.ts}><td>{fechaHora(s.ts)}{s.n > 1 && <small> (media de {s.n})</small>}</td><td>{s.sys}</td><td>{s.dia}</td><td>{s.pulse ?? ""}</td></tr>)}</tbody></table>
            <p className="nota">Media sin el primer día cuando hay tres o más, como recomienda la ESH para la medición en casa.</p>
          </>}
        </section>}

        {con("peso") && <section>
          <h2>Peso y cintura</h2>
          {w.last === null ? <p>No hay pesadas en este periodo.</p> : <>
            <p>De {num(w.first!, 2)} a {num(w.last, 2)} kg ({Math.abs(w.change!) < 0.005 ? "sin cambios" : `${w.change! < 0 ? "−" : "+"}${num(Math.abs(w.change!), 2)} kg`}). IMC al final: {num(w.bmi!)}.
              {w.waist.length > 0 && ` Cintura: ${w.waist.map(([, cm]) => `${num(cm)} cm`).join(", ")}; cintura/altura ${num(w.waistRatio!, 2)}.`}</p>
            <Grafica titulo="Peso" decimales={2} unidad="kg" fijo={dias} series={[{ nombre: "Peso (media de cada día)", color: "#1b6a9c", puntos: w.days.map(([dd, v]) => ({ ts: ts(dd), v })) }]} />
          </>}
        </section>}

        {con("ejercicio") && <section>
          <h2>Ejercicio</h2>
          {!d.exercise.weeks.length ? <p>No hay ejercicio apuntado en este periodo.</p> : <>
            <p>{d.exercise.activeDays} días con ejercicio, {d.exercise.minutes} minutos en total.</p>
            <table><thead><tr><th>Semana del</th><th>Días</th><th>Minutos</th><th>Km</th><th>Fuerza</th></tr></thead>
              <tbody>{d.exercise.weeks.map((x) => <tr key={x.monday}><td>{diaCorto(x.monday)}</td><td>{x.days}</td><td>{x.minutes}</td><td>{num(x.km)}</td><td>{x.strength}</td></tr>)}</tbody></table>
          </>}
        </section>}

        {con("comida") && <section>
          <h2>Comida</h2>
          {!f.logged ? <p>No hay comida apuntada en este periodo.</p> : <p>
            {f.logged} días con lo comido apuntado. De media, {f.kcal} kcal al día (referencia: {f.targetKcal}){f.protein !== null && ` y ${f.protein} g de proteína (referencia: ${f.targetProtein})`}.
            Es lo apuntado: puede faltar algo, como el café o lo que se picotea.</p>}
        </section>}

        {con("silla") && <section>
          <h2>Tiempo sentado</h2>
          {d.sitting.days ? <p>Medido en el ordenador {d.sitting.days} días: de media, {num(d.sitting.hours!)} horas sentado al día; el rato más largo sin levantarse, {d.sitting.longest} minutos.</p> : <p>Sin datos en este periodo.</p>}
        </section>}

        {notas.trim() && <section>
          <h2>Lo que quiero comentar</h2>
          <p className="notas">{notas.trim()}</p>
        </section>}
      </article>
    </>
  );
}
