import { useState } from "react";
import { Accion, Falta } from "./platos";
import { type Aprovecha, caduca, type Comida, cualComida, frase, isoDia, type Opcion, type Sobra, type User, usar } from "./api";

const fuerte = (meal: string) => ["comida", "cena"].includes(meal);
const masDias = (day: string, n: number) => isoDia(new Date(new Date(`${day}T12:00`).getTime() + n * 86400000));
const y = (l: string[]) => (l.length > 1 ? `${l.slice(0, -1).join(", ")} y ${l.at(-1)}` : l[0] ?? "");

/** Unas sobras pueden ir en esa comida: una comida o cena de después de la suya, como mucho tres días más tarde. */
export function sobraVale(s: Sobra, m: Comida) {
  const [day, meal] = s.key.split("|");
  return fuerte(m.meal) && m.day <= masDias(day, 3) && (m.day > day || (m.day === day && meal === "comida" && m.meal === "cena"));
}

/** Un plato que se puede elegir: lo que lleva, lo que gasta y lo que faltaría. */
export function Plato({ o, gasta, abierto, onClick }: { o: Opcion; gasta?: string[]; abierto?: boolean; onClick: () => void }) {
  return (
    <button type="button" className="opcion-plato" aria-expanded={abierto} onClick={onClick}>
      <b>{o.name}</b>
      {gasta && gasta.length > 0 && <small className="gasta">Gasta {y(gasta.map((g) => g.toLowerCase()))}</small>}
      <small>{o.kcal} kcal · {o.protein} g prot. · {o.minutes} min</small>
      {o.missing.length ? <Falta l={o.missing} donde="abajo" /> : <small className="lo-hay">Lo tienes todo</small>}
    </button>
  );
}

/** «Cambiar por otra»: los platos que mejor van en esa comida, para elegir uno. */
export function Opciones({ user, c, pon }: { user: User; c: Comida; pon: (recipe: string) => void }) {
  const [cuantas, setCuantas] = useState(6);
  const { data } = usar<Opcion[]>("get_options", { userId: user.id, day: c.day, meal: c.meal });
  if (!data) return null;
  return (
    <div className="opciones-receta">
      <p className="soft">Elige otra. Primero, las que mejor van con el día y con lo que hay en casa; lo que has comido esta semana no sale.</p>
      <div className="lista-platos">{data.slice(0, cuantas).map((o) => <Plato key={o.id} o={o} onClick={() => pon(o.id)} />)}</div>
      {data.length > cuantas && <button className="enlace" onClick={() => setCuantas(cuantas + 6)}>Ver más</button>}
    </div>
  );
}

/** «¿Para qué comida?»: las comidas en las que puede ir, cada una con lo que había. */
export function ParaCual({ l, today, pon }: { l: Comida[]; today: string; pon: (m: Comida) => void }) {
  return (
    <div className="opciones-receta para-cual">
      <p className="soft">{l.length ? "¿Para qué comida?" : "No queda ninguna comida libre a tiempo."}</p>
      {l.map((m) => <button key={m.day + m.meal} className="go b" onClick={() => pon(m)}>{frase(cualComida(m.day, m.meal, today)).slice(0, -1)}<small>En vez de {(m.custom?.name ?? m.name).toLowerCase()}</small></button>)}
    </div>
  );
}

/** Lo que conviene gastar: las sobras de otras comidas y, aparte, lo que caduca pronto con platos que lo aprovechan. */
export function Aprovechar({ a, comidas, today, poner, sobra, tirar, acabar }: {
  a: Aprovecha; comidas: Comida[]; today: string; poner: (m: Comida, recipe: string) => void;
  sobra: (s: Sobra, m: Comida) => void; tirar: (s: Sobra) => void; acabar: (item: string) => void;
}) {
  /** Lo abierto: unas sobras («s:…») o un plato («p:…»), para decir en qué comida van. */
  const [abierto, abre] = useState<string>();
  const [elegido, elige] = useState<string>();
  const [todas, setTodas] = useState(false);
  const toca = (k: string) => abre(abierto === k ? undefined : k);
  const libres = comidas.filter((m) => !m.done && !m.leftover_of && !m.custom && !m.skipped && m.portions === 1);
  const item = a.soon.find((s) => s.item === elegido);
  // Sin elegir nada, los platos que gastan lo que aún no tiene quien lo gaste.
  const buscan = item ? [item] : a.soon.filter((s) => !s.by);
  const ideas = a.ideas.filter((o) => o.uses.some((u) => buscan.some((s) => s.item === u)));
  const paraPlato = (o: Opcion) => {
    const hasta = masDias(today, Math.max(1, Math.min(...a.soon.filter((s) => o.uses.includes(s.item)).map((s) => s.left))));
    return libres.filter((m) => m.day <= hasta && m.id !== o.id && (m.meal === o.meal || (fuerte(m.meal) && fuerte(o.meal))));
  };
  const paraSobra = (s: Sobra) => libres.filter((m) => sobraVale(s, m)).slice(0, 4);
  if (!a.leftovers.length && !a.soon.length) return null;
  return (
    <div className="bloque gastar">
      {a.leftovers.length > 0 && (
        <section>
          <h2>Sobras</h2>
          {a.leftovers.map((s) => {
            const [day, meal] = s.key.split("|"), k = `s:${s.key}`;
            return (
              <div key={s.key}>
                <div className="fila-sobra">
                  <button className="opcion-plato" aria-expanded={abierto === k} onClick={() => toca(k)}>
                    <b>{s.name}</b>
                    <small>De {cualComida(day, meal, today)} · {s.portions === 1 ? "1 ración" : `${s.portions} raciones`}{s.kcal !== null && ` · ${s.kcal} kcal`}{s.protein !== null && ` · ${s.protein} g prot.`}</small>
                    <small className={s.left <= 1 ? "corre" : ""}>{s.left === 0 ? "Cómelas hoy" : s.left === 1 ? "Aguantan hasta mañana" : `Aguantan ${s.left} días más`}</small>
                  </button>
                  <Accion ico="papelera" className="borrar-fila" titulo="Ya no queda" texto="Comido por tu cuenta o tirado" donde="izquierda" onClick={() => tirar(s)} />
                </div>
                {abierto === k && <ParaCual l={paraSobra(s)} today={today} pon={(m) => (abre(undefined), sobra(s, m))} />}
              </div>
            );
          })}
        </section>
      )}
      {a.soon.length > 0 && (
        <section>
          <h2>Caduca pronto</h2>
          <div className="caducan">{a.soon.map((s) => (
            <button key={s.item} className={`chip-caduca ${s.by ? "resuelto" : ""}`} aria-pressed={elegido === s.item} onClick={() => (elige(elegido === s.item ? undefined : s.item), abre(undefined), setTodas(false))}>
              <b>{s.by && "✓ "}{s.name}</b><small className={s.left <= 0 && !s.by ? "corre" : ""}>{caduca(s.left)}</small>
            </button>
          ))}</div>
          {item && (
            <div className="sobre-item">
              <p className="soft">{item.by ? `Lo gasta ${cualComida(item.by[0], item.by[1], today)}.` : "Aún no lo gasta ninguna comida."}</p>
              <button className="enlace" onClick={() => (elige(undefined), acabar(item.item))}>Ya no queda</button>
            </div>
          )}
          {!buscan.length ? <p className="soft">Ya lo gastan las comidas que tienes puestas.</p>
            : !ideas.length ? <p className="soft">No hay platos nuevos que lo gasten.</p>
            : <>
              {!item && <p className="soft">Platos que lo aprovechan:</p>}
              <div className="lista-platos">{ideas.slice(0, todas ? 9 : 3).map((o) => (
                <Plato key={o.id} o={o} abierto={abierto === `p:${o.id}`} gasta={a.soon.filter((s) => o.uses.includes(s.item)).map((s) => s.name)} onClick={() => toca(`p:${o.id}`)} />
              ))}</div>
              {ideas.filter((o) => abierto === `p:${o.id}`).map((o) => <ParaCual key={o.id} l={paraPlato(o)} today={today} pon={(m) => (abre(undefined), elige(undefined), poner(m, o.id))} />)}
              {ideas.length > 3 && <button className="enlace" onClick={() => (setTodas(!todas), abre(undefined))}>{todas ? "Ver menos" : "Ver más platos"}</button>}
            </>}
        </section>
      )}
    </div>
  );
}
