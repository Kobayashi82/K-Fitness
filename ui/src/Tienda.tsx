import { useEffect, useState } from "react";
import { frase, invoke, type Monedero, type OfertaPremio, type Tienda as TiendaT, type User, usar, type Vale } from "./api";
import { Accion } from "./platos";
import { avisaMonedas, DibujoPremio, Moneda } from "./premio";

/** «14 de diciembre», de una fecha «2026-12-14». */
const fechaCorta = (iso: string) => new Date(`${iso}T12:00`).toLocaleDateString("es", { day: "numeric", month: "long" });

const COMIDAS: Record<string, string> = { desayuno: "el desayuno", comida: "la comida", merienda: "la merienda", cena: "la cena" };
/** «la cena del 17 de diciembre», de «2026-12-17|cena». */
const reservaDe = (r: string) => {
  const [dia, comida] = r.split("|");
  return `${COMIDAS[comida] ?? comida} del ${fechaCorta(dia)}`;
};

const GRUPOS: Record<string, string> = { salado: "Salado", bolleria: "Bollería y postres", dulces: "Dulces", helados: "Helados y batidos", bebidas: "Bebidas" };

/** En la cabecera, junto al logo: los puntos. Al tocarlos, a la tienda. */
export function Monedas({ user, ver }: { user: User; ver: () => void }) {
  const { data: w, pedir } = usar<Monedero>("get_wallet", { userId: user.id }, 5 * 60000);
  useEffect(() => {
    window.addEventListener("monedas", pedir);
    return () => window.removeEventListener("monedas", pedir);
  }, [pedir]);
  if (!w) return null;
  return (
    <button className={`monedas ${w.points < 0 ? "negativo" : ""}`} title={`${w.points.toLocaleString("es")} puntos: ve a la tienda`} aria-label={`${w.points} puntos. Ir a la tienda`} onClick={ver}>
      <Moneda /><span className="num">{w.points.toLocaleString("es")}</span>
    </button>
  );
}

/** Progreso → Tienda: los puntos, los vales y lo que se puede comprar esta semana. */
export default function Tienda({ user }: { user: User }) {
  const { data: w, pedir: pedirW } = usar<Monedero>("get_wallet", { userId: user.id });
  const { data: s, pedir: pedirS } = usar<TiendaT>("get_shop", { userId: user.id });
  const [fallo, setFallo] = useState("");
  const [todo, setTodo] = useState(false);
  if (!w || !s) return null;
  const hecho = (p: Promise<unknown>) => p.then(() => (setFallo(""), pedirW(), pedirS(), avisaMonedas()), (e) => setFallo(frase(String(e))));
  const lleno = w.held.length >= w.max_held;
  const tarjeta = (o: OfertaPremio, chica = false) => {
    const no = o.left <= 0 ? "Agotado hasta el lunes" : lleno ? `Ya tienes ${w.max_held} vales: gasta o rompe uno` : w.points < o.price ? `Te faltan ${o.price - Math.max(0, w.points)} puntos` : "";
    return (
      <div key={o.item.id} className={`premio ${chica ? "chica" : ""} ${o.left <= 0 ? "agotado" : ""}`}>
        {o.was && <span className="oferta">−{Math.round(((1 - o.price / o.was) * 100) / 5) * 5} %</span>}
        {o.item.rare && <span className="raro">Raro</span>}
        <DibujoPremio p={o.item} />
        <b>{o.item.name}</b>
        <small className="soft">{o.item.portion} · {o.item.kcal} kcal</small>
        <span className="precio"><Moneda />{o.price}{o.was && <s>{o.was}</s>}</span>
        <small className="quedan">{o.left <= 0 ? "Agotado" : o.left === 1 ? "Queda 1" : `Quedan ${o.left}`}</small>
        <span className="fila acciones-vale">
          <Comprar no={no} que={`un vale de ${o.item.name.toLowerCase()}`} si={() => void hecho(invoke("reward_buy", { userId: user.id, item: o.item.id }))} />
          <Accion ico="nogusta" titulo="No me interesa" texto="No vuelve a salir en la tienda. Se puede deshacer abajo" donde="arriba" onClick={() => void hecho(invoke("reward_hide", { userId: user.id, item: o.item.id, on: true }))} />
        </span>
      </div>
    );
  };
  const movs = todo ? w.moves : w.moves.slice(0, 12);
  return (
    <>
      <div className="cab">
        <div>
          <h1>Tienda</h1>
          <p className="soft baja">Ganas puntos al moverte y con los logros. Un día sin hacer resta el doble de lo que habría dado, salvo que lo pague un comodín o estés enfermo.</p>
        </div>
        <div className={`saldo ${w.points < 0 ? "negativo" : ""}`}><Moneda /><b className="num">{w.points.toLocaleString("es")}</b><small>puntos</small></div>
      </div>
      {fallo && <p className="error" role="alert">{fallo}</p>}
      <h2 className="sep">Tus vales <span className="soft">{w.held.length} de {w.max_held}</span></h2>
      {w.held.length === 0 ? <p className="soft">No tienes ningún vale. Cómpralo en el escaparate y apúntalo cuando te lo comas.</p> : (
        <div className="premios vales">
          {w.held.map((v: Vale) => (
            <div key={v.id} className="premio vale">
              <DibujoPremio p={v.item} />
              <b>{v.item.name}</b>
              <small className="soft">{v.item.portion} · {v.item.kcal} kcal</small>
              <small className="soft">Comprado el {fechaCorta(v.day)}</small>
              {v.reserved && <small className="reservado">Guardado para {reservaDe(v.reserved)}</small>}
              <span className="fila acciones-vale">
                {!v.reserved && <Accion ico="comido" principal titulo="Me lo como" texto="Lo apunta en lo que has comido hoy, como picoteo" donde="arriba" onClick={() => void hecho(invoke("reward_eat", { userId: user.id, id: v.id }))} />}
                <Romper si={() => void hecho(invoke("reward_smash", { userId: user.id, id: v.id }))} />
              </span>
            </div>
          ))}
        </div>
      )}
      <h2 className="sep">Comodines <span className="soft">{s.jokers.held} de {s.jokers.max} guardados</span></h2>
      {(() => {
        const j = s.jokers;
        const no = j.held >= j.max ? `Ya tienes ${j.max} guardados` : w.points < j.price ? `Te faltan ${j.price - Math.max(0, w.points)} puntos` : "";
        return (
          <div className="bloque comodin-tienda">
            <b className="comodin" aria-hidden>★</b>
            <div>
              <b>Comodín de reserva</b>
              <small className="soft">Si un día no haces lo que toca y ya gastaste el de la semana, salva la racha. Se guarda sin caducar y se gasta solo. Cada uno que tengas guardado hace más caro el siguiente.</small>
            </div>
            <span className="precio"><Moneda />{j.price.toLocaleString("es")}</span>
            <Comprar no={no} que="un comodín de reserva" si={() => void hecho(invoke("joker_buy", { userId: user.id }))} />
          </div>
        );
      })()}
      <h2 className="sep">{s.seasons.length ? `Escaparate de ${s.seasons.join(" y ")}` : "Escaparate"} <span className="soft">cambia el lunes {fechaCorta(s.next)}</span></h2>
      <div className="premios">{s.window.map((o) => tarjeta(o))}</div>
      <h2 className="sep">Siempre a la venta</h2>
      <div className="premios chicos">{s.always.map((o) => tarjeta(o, true))}</div>
      {s.hidden.length > 0 && (
        <p className="fila no-interesan"><span className="soft">No te interesan:</span>
          {s.hidden.map((p) => <button key={p.id} className="go chico b" title="Que vuelva a salir en la tienda" onClick={() => void hecho(invoke("reward_hide", { userId: user.id, item: p.id, on: false }))}>{p.name} <span aria-hidden>↩</span></button>)}
        </p>
      )}
      <p className="soft">Lo que compras sale más a menudo, y cada época trae lo suyo.</p>
      <h2 className="sep">De dónde salen tus puntos</h2>
      <table className="movimientos">
        <tbody>
          {movs.map((m, i) => (
            <tr key={i}><td className="soft">{fechaCorta(m.day)}</td><td>{m.what}</td><td className={`num ${m.points < 0 ? "resta" : "suma"}`}>{m.points > 0 ? "+" : ""}{m.points.toLocaleString("es")}</td></tr>
          ))}
        </tbody>
      </table>
      {w.moves.length > 12 && <button className="enlace" onClick={() => setTodo(!todo)}>{todo ? "Ver menos" : "Ver todo"}</button>}
      <p className="soft nota-premios">Hay {Object.keys(GRUPOS).length} tipos de premios: {Object.values(GRUPOS).join(", ").toLowerCase()}. Lo que cuesta va según sus calorías.</p>
    </>
  );
}

/** Comprar, en dos toques, para no hacerlo sin querer: el primero lo marca y el segundo compra. Se deshace a los 4 s. */
function Comprar({ no, que, si }: { no: string; que: string; si: () => void }) {
  const [seguro, setSeguro] = useState(false);
  useEffect(() => {
    if (!seguro) return;
    const t = setTimeout(() => setSeguro(false), 4000);
    return () => clearTimeout(t);
  }, [seguro]);
  if (no) return <Accion ico="cesta" principal disabled titulo="No puedes comprarlo" texto={no} donde="arriba" onClick={() => {}} />;
  return seguro
    ? <Accion ico="cesta" principal pulsado className="comprar-seguro" titulo="¿Seguro? Toca otra vez" texto={`Para comprar ${que}`} donde="arriba" onClick={() => (setSeguro(false), si())} />
    : <Accion ico="cesta" principal titulo="Comprar" texto={`${que[0].toUpperCase()}${que.slice(1)}: toca dos veces`} donde="arriba" onClick={() => setSeguro(true)} />;
}

/** Romper un vale, en dos toques: los puntos no vuelven. */
function Romper({ si }: { si: () => void }) {
  const [seguro, setSeguro] = useState(false);
  useEffect(() => {
    if (!seguro) return;
    const t = setTimeout(() => setSeguro(false), 4000);
    return () => clearTimeout(t);
  }, [seguro]);
  return seguro
    ? <Accion ico="romper" rojo pulsado titulo="¿Seguro? Toca otra vez" texto="Se rompe el vale y los puntos no vuelven" donde="arriba" onClick={si} />
    : <Accion ico="romper" titulo="Romper el vale" texto="Para comprar otra cosa. Los puntos no vuelven" donde="arriba" onClick={() => setSeguro(true)} />;
}
