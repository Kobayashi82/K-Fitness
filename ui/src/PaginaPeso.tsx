import { useState } from "react";
import { diaCorto, fechaCorta, fechaHora, invoke, num, porDia, type Peso, type Tendencia, type User, usar } from "./api";
import Borrar from "./Borrar";
import { FilaCorregible } from "./Corregir";
import { tendencia } from "./Dia";
import Grafica from "./Grafica";
import { Info } from "./platos";
import { useVerMas } from "./VerMas";
import { GRUPOS, type Medida, NIVELES, nivelDe, persona, type Rango } from "./medidas";

const media = (l: { v: number }[]) => l.reduce((t, x) => t + x.v, 0) / l.length;
const con = (p?: Peso) => !!p?.composition && p.composition.fat > 0;

export default function PaginaPeso({ user, pesos, pesarme, recarga }: { user: User; pesos: Peso[]; pesarme: () => void; recarga: () => void }) {
  const [cual, setCual] = useState<number>();
  const [abierta, abrir] = useState<string>();
  const { data: tr } = usar<Tendencia>("get_trend", { userId: user.id });
  const [lista, mas] = useVerMas([...pesos].reverse());
  if (!pesos.length)
    return <><div className="cab con-boton"><h1>Peso</h1><button className="go" onClick={pesarme}>Pesarme</button></div><p className="baja">Aún no hay ninguna pesada.</p></>;

  const i = Math.max(0, cual === undefined ? pesos.length - 1 : pesos.findIndex((p) => p.id === cual));
  const p = pesos[i];
  const esUltima = i === pesos.length - 1;
  const ten = tendencia(pesos);
  const antes = pesos.slice(0, i).reverse();
  const quien = persona(user, p.timestamp);
  const fila = (m: Medida) => {
    const v = m.valor(p.composition!);
    // Cada medida se compara con la pesada anterior que también la tenga.
    const ref = antes.find((x) => (m.cuerpo ? con(x) : x.composition))?.composition;
    const d = ref ? v - m.valor(ref) : 0;
    const hay = Math.abs(d) >= 10 ** -m.decimales / 2;
    const r = m.rango?.(quien);
    const nivel = r && nivelDe(v, r);
    const uni = (n: number) => `${num(n, m.decimales)}${m.unidad && ` ${m.unidad}`}`;
    const ver = abierta === m.id;
    return (
      <div key={m.id} className="medida">
        <button aria-expanded={ver} onClick={() => abrir(ver ? undefined : m.id)}>
          <span>{m.nombre}</span>
          <span className={`cambio ${!hay || m.subirEsBueno === undefined ? "" : d > 0 === m.subirEsBueno ? "bien" : "mal"}`}>{hay && `${d > 0 ? "+" : "−"}${num(Math.abs(d), m.decimales)}`}</span>
          <b className="num">{num(v, m.decimales)}<small> {m.unidad}</small></b>
          <span className={`nivel ${nivel ?? ""}`}>{nivel && NIVELES[nivel]}</span>
        </button>
        {ver && (
          <div className="detalle">
            <p>{m.que}{r && nivel !== "normal" && ` Ahora, ${uni(nivel === "bajo" ? r.de - v : v - r.a)} ${nivel === "bajo" ? "por debajo" : "por encima"} de lo normal.`}</p>
            {r && <Barra v={v} r={r} decimales={m.decimales} />}
            <Grafica clave="medidas" porDias titulo={`Evolución: ${m.nombre}`} decimales={m.decimales} unidad={m.unidad} ayuda={{ titulo: "Un punto por día, con la media de sus pesadas", texto: "La báscula calcula esto con una corriente muy pequeña, y cambia con el agua, la hora, la comida o el ejercicio. Mira hacia dónde va en varias semanas, no de un día a otro." }}
              series={[{ nombre: m.nombre, color: "var(--peso)", puntos: porDia(pesos.filter((x) => (m.cuerpo ? con(x) : x.composition)).map((x) => ({ ts: x.timestamp, v: m.valor(x.composition!) })), media) }]} />
          </div>
        )}
      </div>
    );
  };
  return (
    <>
      <div className="cab con-boton">
        <div><h1>{num(p.weight, 2)} kg</h1>
          <p className="soft baja">{esUltima ? "Última pesada" : "Pesada"}, {fechaHora(p.timestamp)}. {esUltima && ten !== null && (Math.abs(ten) < 0.1 ? "Igual que la semana anterior, de media." : `${num(Math.abs(ten), 2)} kg ${ten < 0 ? "menos" : "más"} que la semana anterior, de media.`)}</p></div>
        <div className="fila">{!esUltima && <button className="go b" onClick={() => setCual(undefined)}>Ver la última</button>}<button className="go" onClick={pesarme}>Pesarme</button></div>
      </div>
      <Grafica porDias titulo="Evolución del peso" decimales={2} unidad="kg" series={[{ nombre: "Peso", color: "var(--peso)", media: true, puntos: porDia(pesos.map((x) => ({ ts: x.timestamp, v: x.weight })), media) }]}
        limites={tr?.goal != null ? [{ v: tr.goal, texto: num(tr.goal), color: "var(--comida)", siCabe: true }] : []}
        ayuda={{ titulo: "Cada punto es un día; la línea, la tendencia", texto: `Fíjate en la línea: el dato de un día sube y baja por el agua y la comida.${tr?.goal != null ? " La raya verde es tu peso objetivo, cuando ya estás cerca." : ""}` }} />
      {tr && <Rumbo t={tr} />}

      {!con(p) && <p className="ojo">En esta pesada solo hay peso. Para medir lo demás, súbete descalzo y con los pies secos sobre las placas de metal.</p>}
      {p.composition && GRUPOS.map((g) => {
        const l = g.medidas.filter((m) => con(p) || !m.cuerpo);
        return l.length > 0 && <section key={g.titulo} className="grupo"><h2>{g.titulo}{g === GRUPOS[0] && con(p) && <Info titulo="Pulsa una medida para ver su rango y su evolución" texto="Los rangos son orientativos, para adultos, y la báscula calcula aproximado: sirve sobre todo para ver cómo cambia." />}</h2>{l.map(fila)}</section>;
      })}

      <h2 className="sep">Todas las pesadas</h2>
      <div className="bloque">{lista.map((x) => (
        <FilaCorregible key={x.id} que={`la pesada del ${fechaCorta(x.timestamp)}`} campos={[{ etiqueta: "Kilos", unidad: "kg", valor: x.weight }]} guardar={([kg]) => invoke("fix_weight", { id: x.id, weight: kg }).then(recarga)}
          fila={(lapiz) => (
            <p className="linea con-borrar">
              <button className="enlace dentro" aria-current={x.id === p.id} onClick={() => (setCual(x.id), scrollTo({ top: 0, behavior: "smooth" }))}>{fechaHora(x.timestamp)}</button>
              <b>{num(x.weight, 2)} kg</b><span className="soft">{con(x) ? `${num(x.composition!.fat)} % de grasa` : ""}</span>
              <span className="iconos-de-fila">{lapiz}<Borrar icono que={`la pesada del ${fechaCorta(x.timestamp)}`} si={() => invoke("delete_weight", { id: x.id }).then(recarga)} /></span>
            </p>
          )} />
      ))}</div>{mas}
    </>
  );
}

/** Tramos de bajo a muy alto, con una marca donde estoy. */
function Barra({ v, r, decimales }: { v: number; r: Rango; decimales: number }) {
  const s = r.a - r.de;
  const min = Math.max(0, Math.min(r.de - s * 0.5, v - s * 0.1));
  const max = Math.max((r.mucho ?? r.a + s * 0.5) + s * 0.35, v + s * 0.1);
  const pc = (x: number) => ((x - min) / (max - min)) * 100;
  const cortes = [r.de, r.a, ...(r.mucho !== undefined ? [r.mucho] : [])];
  const tramos = [["bajo", min, r.de], ["normal", r.de, r.a], ["alto", r.a, r.mucho ?? max], ...(r.mucho !== undefined ? [["muyAlto", r.mucho, max]] : [])] as [keyof typeof NIVELES, number, number][];
  return (
    <div className="barra" role="img" aria-label={`Lo normal va de ${num(r.de, decimales)} a ${num(r.a, decimales)}`}>
      <div>{tramos.map(([n, de, a]) => <i key={n} className={n} style={{ left: `${pc(de)}%`, width: `${pc(a) - pc(de)}%` }} />)}<b style={{ left: `${pc(v)}%` }} /></div>
      <p>{cortes.map((x) => <span key={x} style={{ left: `${pc(x)}%` }}>{num(x, decimales)}</span>)}</p>
    </div>
  );
}

/** El ritmo de las últimas semanas, dónde estarás en 4 y cuándo llegarías al objetivo. */
function Rumbo({ t: { trend: t, goal } }: { t: Tendencia }) {
  if (!t) return <p className="soft nota">Con 2 semanas de pesadas (al menos 6 días) te diré a qué ritmo vas y hacia dónde.</p>;
  const kg = Math.abs(t.perWeek);
  const ritmo = kg < 0.1 ? "Tu peso se mantiene" : `${t.perWeek < 0 ? "Bajas" : "Subes"} ${num(kg)} kg a la semana`;
  return (
    <div className="bloque rumbo">
      <p><b>{ritmo}</b>, según las últimas 4 semanas. A este ritmo, dentro de 4 semanas rondarás los <b>{num(t.inFour)} kg</b>.
        {goal !== null && (t.eta ? ` Llegarías a tus ${num(goal)} kg hacia el ${diaCorto(t.eta)}.` : ` Así no te acercas a tus ${num(goal)} kg.`)}</p>
      {t.stalled && <p className="ojo">Tu media casi no se mueve desde hace 3 semanas. Pasa de vez en cuando; si sigue, mira el picoteo de la noche y suma un paseo corto al día.</p>}
      {t.fast && <p className="ojo">Bajas muy deprisa: más del 1 % de tu peso a la semana. Así se pierde también músculo; come algo más, sobre todo proteína.</p>}
      {t.early && kg > t.now * 0.01 && t.perWeek < 0 && <p className="soft nota">Las primeras semanas se pierde sobre todo agua, así que ahora bajas más deprisa de lo que seguirás bajando. El ritmo de verdad se ve pasado el mes y medio.</p>}
      {goal === null && <p className="soft nota">Si pones un peso objetivo en Ajustes → Perfil, te digo hacia cuándo llegarías.</p>}
    </div>
  );
}
