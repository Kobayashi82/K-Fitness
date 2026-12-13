import type { CSSProperties, ReactNode } from "react";
import { type Comida, diaDe, type Hoy, invoke, type Item, num, type Peso, type Plan, rato, type Semana, type Tarea, type Tension, type User, usar } from "./api";
import Figura from "./Figura";
import type { Vista } from "./Menu";
import { Primero } from "./Plan";

// Provisional: «Hoy» con otras disposiciones (formas.ts).
export type PropsHoy = { user: User; ver: (v: Vista) => void; entrenar: (i: Item[]) => void; caminar: () => void; asistente: () => void };

const COMIDAS: [string, string, number][] = [["desayuno", "Desayuno", 13], ["comida", "Comida", 17], ["merienda", "Merienda", 20], ["cena", "Cena", 24]];
const cuanto = (t: Tarea) => (t.item ? `${t.item.sets} × ${t.item.amount}${t.reps ? "" : " s"}` : `${t.minutes} min`);
const figura = (t: Tarea) => (t.item ? t.kind : "cinta");

function useDia({ user, ver, entrenar, caminar }: PropsHoy) {
  const { data: plan } = usar<Plan | null>("get_plan", { userId: user.id }, 30000);
  const { data: h, pedir } = usar<Hoy>("get_today", undefined, 5000);
  const { data: t } = usar<Tension>("get_pressure", { userId: user.id }, 30000);
  const { data: pesos } = usar<Peso[]>("get_weights", { userId: user.id }, 30000);
  const { data: menu } = usar<Semana>("get_menu", { userId: user.id, offset: 0 }, 60000);
  if (!h || !t || !pesos || !menu || plan === undefined) return null;
  const hora = new Date().getHours();
  const hoy = plan?.days.find((d) => d.date === plan.today);
  // Si hoy no hay nada, se enseña lo del siguiente día con ejercicio.
  const proximo = plan?.days.find((d) => d.date > plan.today && d.tasks.length);
  const tareas = hoy?.tasks ?? [];
  const faltan = tareas.filter((x) => !x.done);
  const items = faltan.filter((x) => x.item).map((x) => x.item!);
  const comidas = COMIDAS.flatMap(([id, nombre, hasta]) => {
    const c = menu.meals.find((m) => m.day === menu.today && m.meal === id);
    return c ? [{ c, nombre, pasada: hora >= hasta }] : [];
  });
  const ultimo = pesos.at(-1);
  const pesado = !!ultimo && new Date(ultimo.timestamp * 1000).toDateString() === new Date().toDateString();
  const medir = t.due > 0 || !pesado;
  const empezar = () => (items.length ? entrenar(items) : caminar());
  const levanta = () => void invoke("answer_alert", { stand: true }).then(pedir);
  const parte = h.limit ? Math.min(1, h.seated / h.limit) : 0;
  const sigue = comidas.find((x) => !x.pasada && !x.c.done);

  type Ahora = { fig: string; sobre: string; titulo: string; texto: string; boton?: [string, () => void] };
  const ahora: Ahora =
    h.present && parte >= 1 ? { fig: "silla", sobre: `Llevas ${rato(h.seated)} sentado`, titulo: "Toca levantarse", texto: "Un par de minutos, despacio.", boton: ["Me levanto", levanta] }
    : medir && hora < 12 ? { fig: t.due > 0 ? "tension" : "peso", sobre: "Antes de desayunar", titulo: t.due > 0 ? "Tensión y peso" : "El peso", texto: "Es un momento, y te voy guiando.", boton: ["Medirme", () => ver("medirme")] }
    : faltan.length ? { fig: figura(faltan[0]), sobre: faltan.length < tareas.length ? `${tareas.length - faltan.length} de ${tareas.length} hechos` : "Hoy toca", titulo: hoy!.title, texto: faltan.map((x) => x.name).slice(0, 3).join(", ") + (faltan.length > 3 ? ` y ${faltan.length - 3} más` : ""), boton: [items.length ? (faltan.length < tareas.length ? "Seguir" : "Empezar") : "Caminar", empezar] }
    : { fig: "andar", sobre: tareas.length ? "Todo hecho" : "Hoy, descanso", titulo: tareas.length ? "Muy bien" : "Un paseo, si te apetece", texto: proximo ? `${diaDe(proximo.date)}: ${proximo.title.toLowerCase()}.` : "" };
  return { plan, h, t, hora, hoy, proximo, tareas, faltan, comidas, sigue, ultimo, pesado, medir, empezar, levanta, parte, ahora };
}

const Silla = ({ h, parte, levanta }: { h: Hoy; parte: number; levanta: () => void }) => (
  <div className={`f-silla ${parte >= 1 ? "ya" : ""}`}>
    <p><b>{h.present ? `${rato(h.seated)} sentado` : "Fuera de la silla"}</b><span className="soft">{h.paused ? "Avisos en pausa" : h.present ? (parte >= 1 ? "Toca levantarse" : `Aviso en ${rato(h.limit - h.seated + 59)}`) : `Hoy, ${rato(h.total)}`}</span></p>
    <i><b style={{ width: `${parte * 100}%` }} /></i>
    {h.present && <button className="go b chico" onClick={levanta}>Me levanto</button>}
  </div>
);
const tarea = (p: PropsHoy, t: Tarea) => () => (t.item ? p.entrenar([t.item]) : p.caminar());

/** El muñeco en grande con lo que toca ahora, y lo demás en una hoja debajo. */
export function Escena(p: PropsHoy) {
  const d = useDia(p);
  if (!d) return null;
  const { ahora: a, t } = d;
  const tareas = d.tareas.length ? d.tareas : (d.proximo?.tasks ?? []);
  return (
    <div className="f-escena">
      <section className="f-telon">
        <Figura key={a.fig} id={a.fig} />
        <div><p>{a.sobre}</p><h1>{a.titulo}</h1><p>{a.texto}</p>{a.boton && <button className="go" onClick={a.boton[1]}>{a.boton[0]}</button>}</div>
      </section>
      <section className="f-hoja">
        {!d.plan && <Primero empezar={p.asistente} />}
        <Silla h={d.h} parte={d.parte} levanta={d.levanta} />
        {tareas.length > 0 && <><h2>{d.tareas.length ? "Ejercicios de hoy" : `Para el ${diaDe(d.proximo!.date).toLowerCase()}`}</h2>
          <div className="f-tira">{tareas.map((x) => <button key={x.kind} className={x.done ? "lista" : ""} onClick={d.tareas.length ? tarea(p, x) : () => p.ver("entrenar")}><Figura id={figura(x)} /><b>{x.name}</b><span className="soft">{x.done ? "Hecho" : cuanto(x)}</span></button>)}</div></>}
        <h2>Hoy comes</h2>
        <div className="f-lista">{d.comidas.map(({ c, nombre, pasada }) => <button key={c.meal} className={pasada || c.done ? "pasa" : ""} onClick={() => p.ver("comer")}><span className="soft">{nombre}</span><b>{c.name}</b></button>)}</div>
        <div className="f-dos">
          <button onClick={() => p.ver("peso")}><span className="soft">Peso</span><b className="num">{d.ultimo ? `${num(d.ultimo.weight)} kg` : "Sin datos"}</b></button>
          <button onClick={() => p.ver("tension")}><span className="soft">Tensión</span><b className="num">{t.mean ? t.mean.join("/") : "Sin datos"}</b></button>
        </div>
      </section>
    </div>
  );
}

/** El día de arriba abajo, con la marca de por dónde va. */
export function Jornada(p: PropsHoy) {
  const d = useDia(p);
  if (!d) return null;
  const { t } = d;
  const comida = (id: string) => d.comidas.filter((x) => x.c.meal === id).map(({ c, nombre, pasada }) => ({ id, hecho: c.done, pasa: pasada, titulo: nombre, cuerpo: <p>{c.name}. <span className="soft">{c.minutes} min</span></p>, va: ["Ver la receta", () => p.ver("comer")] as [string, () => void] }));
  type Paso = { id: string; hecho: boolean; pasa: boolean; titulo: string; cuerpo: ReactNode; va?: [string, () => void] };
  const pasos: Paso[] = [
    { id: "medir", hecho: !d.medir, pasa: false, titulo: d.medir ? (t.due > 0 ? "Tensión y peso" : "Pesarte") : "Medidas tomadas", cuerpo: <p className="soft">{d.ultimo ? `Último peso, ${num(d.ultimo.weight)} kg.` : "Aún no hay datos."}{t.mean && ` Tensión media, ${t.mean.join("/")}.`}</p>, va: d.medir ? ["Medirme", () => p.ver("medirme")] : undefined },
    ...comida("desayuno"),
    { id: "ejercicio", hecho: d.tareas.length > 0 && !d.faltan.length, pasa: !!d.plan && !d.tareas.length, titulo: !d.plan ? "Prepara tu plan" : d.tareas.length ? d.hoy!.title : "Descanso",
      cuerpo: d.tareas.length ? <ul className="f-cosas">{d.tareas.map((x) => <li key={x.kind}><button className={x.done ? "lista" : ""} onClick={tarea(p, x)}><Figura id={figura(x)} /><b>{x.name}</b><span className="soft">{x.done ? "Hecho" : cuanto(x)}</span></button></li>)}</ul> : <p className="soft">{!d.plan ? "Unas preguntas y unas pruebas cortas." : d.proximo ? `${diaDe(d.proximo.date)}: ${d.proximo.title.toLowerCase()}.` : "Si te apetece, un paseo."}</p>,
      va: !d.plan ? ["Empezar", p.asistente] : d.faltan.length ? ["Empezar", d.empezar] : undefined },
    ...comida("comida"), ...comida("merienda"), ...comida("cena"),
  ];
  const ya = pasos.findIndex((x) => !x.hecho && !x.pasa);
  return (
    <div className="f-jornada">
      <div className="f-cab"><h1>{new Date().toLocaleDateString("es", { weekday: "long", day: "numeric", month: "long" })}</h1><Silla h={d.h} parte={d.parte} levanta={d.levanta} /></div>
      <ol>
        {pasos.map((x, i) => (
          <li key={x.id} className={`${x.id} ${x.hecho ? "hecho" : i === ya ? "ya" : x.pasa ? "pasa" : ""}`}>
            <div><h2>{x.titulo}</h2>{x.cuerpo}</div>
            {x.va && <button className={i === ya ? "go" : "enlace"} onClick={x.va[1]}>{x.va[0]}</button>}
          </li>
        ))}
      </ol>
    </div>
  );
}

/** Un mosaico: cada bloque, de un color y con una sola cosa. */
export function Marcador(p: PropsHoy) {
  const d = useDia(p);
  if (!d) return null;
  const { ahora: a, h, t, sigue } = d;
  const plato = (c: Comida) => c.name;
  return (
    <div className="f-marcador">
      {!d.plan && <Primero empezar={p.asistente} />}
      <button className="b-ahora" onClick={a.boton ? a.boton[1] : () => p.ver("entrenar")}>
        <span><small>{a.sobre}</small><strong>{a.titulo}</strong><small>{a.texto}</small>{a.boton && <em>{a.boton[0]}</em>}</span><Figura key={a.fig} id={a.fig} />
      </button>
      <button className="b-silla" onClick={d.levanta} disabled={!h.present} style={{ "--p": `${d.parte * 100}%` } as CSSProperties}><small>{h.present ? "Sentado" : "En la silla, hoy"}</small><strong className="num">{Math.floor((h.present ? h.seated : h.total) / 60)}<i> min</i></strong><small>{h.present ? "Pulsa si te levantas" : `${h.stands} ${h.stands === 1 ? "vez" : "veces"} en pie`}</small></button>
      <button className="b-peso" onClick={() => p.ver("peso")}><small>Peso</small><strong className="num">{d.ultimo ? num(d.ultimo.weight) : "–"}<i> kg</i></strong><small>{d.pesado ? "De hoy" : "Hoy sin pesar"}</small></button>
      {sigue && <button className="b-comida" onClick={() => p.ver("comer")}><small>{sigue.nombre}</small><strong>{plato(sigue.c)}</strong><small>{sigue.c.minutes} min, {sigue.c.kcal} kcal</small></button>}
      <button className="b-tension" onClick={() => p.ver("tension")}><small>Tensión</small><strong className="num">{t.mean ? t.mean.join("/") : "–"}</strong><small>{t.due > 0 ? "Pendiente" : "Media"}</small></button>
      <button className="b-semana" onClick={() => p.ver("entrenar")}><small>Semana {d.plan?.number ?? 1}</small><span>{d.plan?.days.map((x) => <i key={x.date} className={`${x.date === d.plan!.today ? "eshoy" : ""} ${x.tasks.length && x.tasks.every((y) => y.done) ? "si" : x.tasks.length ? "" : "no"}`}>{diaDe(x.date)[0]}</i>)}</span><small>{d.proximo ? `${diaDe(d.proximo.date)}: ${d.proximo.title.toLowerCase()}` : "Última sesión de la semana"}</small></button>
    </div>
  );
}
