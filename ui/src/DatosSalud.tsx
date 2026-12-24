import type { CSSProperties, ReactNode } from "react";
import { type Cintura, diaDe, hora, isoDia, num, type Peso, type Tension, type User, logica } from "./api";
import { queDia } from "./toca";

/** Verde, amarillo o rojo: una pastilla que se lee igual sobre cualquier fondo de tarjeta. */
type Nivel = "bien" | "ojo" | "mal";
const Semaforo = ({ n, children }: { n: Nivel; children: ReactNode }) => <small className={`semaforo s-${n}`}>{children}</small>;

/** IMC: hasta 25, normal; hasta 30, sobrepeso; desde 30, obesidad. */
const nivelImc = (imc: number): Nivel => (imc < 25 ? "bien" : imc < 30 ? "ojo" : "mal");
/** Grasa corporal por sexo y edad (Gallagher et al., 2000): sana, alta, muy alta. */
function nivelGrasa(fat: number, u: User): Nivel {
  const edad = (Date.now() - new Date(u.birthDate).getTime()) / (365.25 * 86400000);
  const hombre = u.sex === "male";
  const [alta, muy] = edad < 40 ? (hombre ? [20, 25] : [33, 39]) : edad < 60 ? (hombre ? [22, 28] : [34, 40]) : hombre ? [25, 30] : [36, 42];
  return fat < alta ? "bien" : fat < muy ? "ojo" : "mal";
}
const NIVEL_C: Record<string, Nivel> = { normal: "bien", borderline: "ojo", high: "mal" };

/** Lo que dicen las tarjetas de Peso, Tensión y Cintura: las mismas en Hoy y en Salud → Resumen. */
const DIA = 86400;
const mismoDia = (ts: number) => logica(ts * 1000).toDateString() === logica().toDateString();

/** «hoy», «ayer» o el día de la semana. */
const cuando = (ts: number) => {
  const d = Math.round((logica().setHours(0, 0, 0, 0) - logica(ts * 1000).setHours(0, 0, 0, 0)) / (DIA * 1000));
  return d === 0 ? "hoy" : d === 1 ? "ayer" : d < 7 ? diaDe(isoDia(logica(ts * 1000))).toLowerCase() : `hace ${d} días`;
};

type Barra = { v: number; dia: string; titulo: string };
/** Barritas de las últimas medidas, con el día debajo. La escala empieza `margen` por debajo de la más baja, para que
 * una diferencia pequeña se vea pequeña. */
function Barras({ b, margen }: { b: Barra[]; margen: number }) {
  if (b.length < 3) return null;
  const lo = Math.min(...b.map((x) => x.v)) - margen, hi = Math.max(...b.map((x) => x.v));
  return (
    <span className="barritas">
      {b.map((x, i) => <span key={i} title={x.titulo}><i style={{ "--h": (x.v - lo) / (hi - lo) } as CSSProperties} /><small>{x.dia}</small></span>)}
    </span>
  );
}
const letra = (ts: number) => String(new Date(ts * 1000).getDate());
const fecha = (ts: number) => { const d = new Date(ts * 1000); return `${diaDe(isoDia(d)).toLowerCase()} ${d.getDate()}`; };

/** Último peso, cómo va respecto a hace una semana y las últimas pesadas (la última de cada día). `c`: con la línea de la cintura. */
export function DatosPeso({ pesos, c, user }: { pesos: Peso[]; c?: Cintura; user: User }) {
  const ultimo = pesos.at(-1);
  const porDia = [...new Map(pesos.map((p) => [isoDia(new Date(p.timestamp * 1000)), p])).values()].slice(-10);
  // Hace una semana; si aún no hay tanto, la primera pesada de otro día.
  const semana = ultimo && [...pesos].reverse().find((p) => p.timestamp <= ultimo.timestamp - 6 * DIA);
  const antes = semana ?? (porDia.length > 1 ? porDia[0] : undefined);
  const dif = ultimo && antes ? Math.round((ultimo.weight - antes.weight) * 100) / 100 : null;
  const grasa = ultimo?.composition?.fat;
  const imc = ultimo && user.heightCm > 0 ? ultimo.weight / (user.heightCm / 100) ** 2 : 0;
  return (
    <>
      <small>Peso</small>
      <strong className="num">{ultimo ? num(ultimo.weight, 2) : "–"}<i> kg</i></strong>
      <small>{!ultimo ? "Aún no te has pesado" : mismoDia(ultimo.timestamp) ? "De hoy" : `Hoy sin pesar (último, ${cuando(ultimo.timestamp)})`}</small>
      {dif !== null && <small>{dif === 0 ? (semana ? "Igual que hace una semana" : "Sin cambios") : `${dif > 0 ? "+" : "−"}${num(Math.abs(dif), 2)} kg ${semana ? "en una semana" : `desde ${cuando(antes!.timestamp) === "ayer" ? "ayer" : `el ${cuando(antes!.timestamp)}`}`}`}</small>}
      {(imc > 0 || !!grasa) && <span className="semaforos">
        {imc > 0 && <Semaforo n={nivelImc(imc)}>IMC {num(Math.round(imc * 10) / 10)}</Semaforo>}
        {!!grasa && <Semaforo n={nivelGrasa(grasa, user)}>Grasa {num(Math.round(grasa * 10) / 10)} %</Semaforo>}
        {c && !c.due && c.list.length > 0 && c.level && <Semaforo n={NIVEL_C[c.level]}>Cintura {num(c.list.at(-1)!.cm)} cm</Semaforo>}
      </span>}
      {c && (c.due ? <small className="toca-cintura">Esta semana toca medir la cintura</small> : c.list.length > 0 && !c.level && <small>Cintura {num(c.list.at(-1)!.cm)} cm</small>)}
      <Barras margen={2} b={porDia.map((p) => ({ v: p.weight, dia: letra(p.timestamp), titulo: `${fecha(p.timestamp)}: ${num(p.weight, 2)} kg` }))} />
    </>
  );
}

const NIVEL = { normal: "Normal", borderline: "Un poco alta", high: "Alta" };

/** Media de la semana, la última toma y lo que toca. */
export function DatosTension({ t }: { t: Tension }) {
  // Las tomas seguidas cuentan como una, con su media.
  const u = t.sessions.at(-1);
  const ult = t.sessions.slice(-10);
  return (
    <>
      <small>Tensión</small>
      <strong className="num">{t.mean ? t.mean.join("/") : "–"}</strong>
      {t.level && <span className="semaforos"><Semaforo n={NIVEL_C[t.level]}>{NIVEL[t.level]}</Semaforo></span>}
      <small>{u ? `Última: ${u.systolic}/${u.diastolic}${u.pulse ? `, pulso ${u.pulse}` : ""} (${cuando(u.ts)})` : "Aún no te la has tomado"}</small>
      <small>{t.due > 0 ? `Ahora toca: ${t.due === 1 ? "1 toma" : `${t.due} tomas`}` : `La próxima, ${queDia(t.next)}`}</small>
      <Barras margen={20} b={ult.map((r) => ({ v: r.systolic, dia: letra(r.ts), titulo: `${fecha(r.ts)}, ${hora(new Date(r.ts * 1000).getHours() * 60 + new Date(r.ts * 1000).getMinutes())}: ${r.systolic}/${r.diastolic}` }))} />
    </>
  );
}

const NIVEL_CINTURA = { normal: "Menos de la mitad de tu altura", borderline: "Más de la mitad de tu altura", high: "Bastante más de la mitad de tu altura" };

/** La última medida, cuánto ha cambiado desde la primera y lo que toca. */
export function DatosCintura({ c }: { c: Cintura }) {
  const u = c.list.at(-1);
  const primera = c.list[0];
  const dif = u && primera && u !== primera ? Math.round((u.cm - primera.cm) * 10) / 10 : null;
  return (
    <>
      <small>Cintura</small>
      <strong className="num">{u ? num(u.cm) : "–"}{u && <i> cm</i>}</strong>
      {c.level && <span className="semaforos"><Semaforo n={NIVEL_C[c.level]}>{NIVEL_CINTURA[c.level]}</Semaforo></span>}
      {!u ? <small>Aún no te la has medido</small> : <small>{dif === null ? `Medida ${cuando(u.ts)}` : dif === 0 ? "Igual que la primera" : `${dif > 0 ? "+" : "−"}${num(Math.abs(dif))} cm desde la primera`}</small>}
      <small>{c.due || !u ? "Esta semana toca medirla" : `La próxima, ${queDia(isoDia(new Date(logica(u.ts * 1000).getTime() + 7 * DIA * 1000)))}`}</small>
      <Barras margen={3} b={c.list.slice(-10).map((x) => ({ v: x.cm, dia: letra(x.ts), titulo: `${fecha(x.ts)}: ${num(x.cm)} cm` }))} />
    </>
  );
}
