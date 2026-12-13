import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { enVentana, fechaCorta, type Hoy, invoke, type Item, num, type Peso, type Plan, rato, type Tension, type User, usar } from "./api";
import Ajustes, { Perfil } from "./Ajustes";
import Asistente from "./Asistente";
import Comer from "./Comer";
import Compra from "./Compra";
import Dia from "./Dia";
import Figura from "./Figura";
import Entrenar from "./Entrenar";
import Historial, { Pestanas } from "./Historial";
import Medirme from "./Medirme";
import { Hoy as HoyToca, Primero } from "./Plan";
import Ruta from "./Ruta";

const VISTAS = { hoy: "Hoy", entrenar: "Entrenar", ejercicios: "Ejercicios", ruta: "Ruta", comer: "Comer", compra: "Compra", medirme: "Medirme", historial: "Historial", ajustes: "Ajustes" };
type Menu = keyof typeof VISTAS;
/** «dia» es el resumen de la mañana: sale solo al empezar el día. */
type Vista = Menu | "dia" | "tension" | "peso";
/** Páginas que no están en el menú, y a qué parte pertenecen. */
const DENTRO: Record<string, Menu> = { dia: "hoy", tension: "historial", peso: "historial" };

const deLaRuta = (): Vista => {
  const h = location.hash.slice(1);
  return h in VISTAS || h in DENTRO ? (h as Vista) : "hoy";
};

export default function App() {
  const [vista, setVista] = useState<Vista>(deLaRuta);
  const [asiste, setAsiste] = useState(false);
  const [empieza, setEmpieza] = useState<Item[]>();
  // Cada pantalla es un paso del historial, para que «atrás» vuelva a la anterior, también dentro de KobaNet.
  const ver = (v: Vista, items?: Item[]) => {
    if (v !== deLaRuta()) history.pushState(null, "", `#${v}`);
    setEmpieza(items);
    setAsiste(false);
    setVista(v);
    scrollTo(0, 0);
  };
  useEffect(() => {
    const alVolver = () => setVista(deLaRuta());
    addEventListener("popstate", alVolver);
    return () => removeEventListener("popstate", alVolver);
  }, []);
  const users = usar<User[]>("get_users");
  useEffect(() => {
    if (!enVentana) return;
    const u = listen<Vista>("go", (e) => ver(e.payload));
    return () => void u.then((f) => f());
  }, []);
  // Sin conexión con el PC, la compra sigue funcionando con lo guardado.
  // En el móvil el menú no cabe entero: que se vea dónde estoy.
  useEffect(() => {
    document.querySelector("nav .on")?.scrollIntoView({ block: "nearest", inline: "center" });
  }, [vista, !users.data]);
  if (users.error && !users.data && !enVentana) return <main><Compra menu={users.pedir} /></main>;
  if (users.error) return <main><h1>No se han podido leer los datos</h1><p>{users.error}</p></main>;
  if (!users.data) return null;
  const user = users.data[0];
  if (!user)
    return (
      <main>
        <h1>Vamos a empezar</h1>
        <p className="soft baja">Con esto calculo el resto. Se queda en este ordenador.</p>
        <Perfil alGuardar={users.pedir} />
      </main>
    );
  const entreno = { user, caminar: () => ver("ruta"), asistente: () => setAsiste(true), verEjercicios: () => ver("ejercicios"), verHistorial: () => ver("historial") };
  return (
    <>
      <header>
        <strong>K-Fitness</strong>
        <nav>
          {(Object.keys(VISTAS) as Menu[]).map((v) => (
            <button key={v} className={v === (DENTRO[vista] ?? vista) ? "on" : ""} onClick={() => ver(v)}>{VISTAS[v]}</button>
          ))}
        </nav>
      </header>
      <main>
        {asiste ? <Asistente user={user} cerrar={() => setAsiste(false)} /> : <>
        {vista === "hoy" && <Inicio user={user} ver={ver} entrenar={(i) => ver("entrenar", i)} caminar={() => ver("ruta")} asistente={() => setAsiste(true)} />}
        {vista === "dia" && <Dia user={user} medir={() => ver("medirme")} comer={() => ver("comer")} entrenar={() => ver("entrenar")} />}
        {vista === "entrenar" && <Entrenar key={user.id} {...entreno} primero={empieza} />}
        {vista === "ejercicios" && <Entrenar key={`e${user.id}`} {...entreno} catalogo />}
        {vista === "ruta" && <Ruta key={user.id} user={user} ajustes={() => ver("ajustes")} />}
        {vista === "comer" && <Comer key={user.id} user={user} comprar={() => ver("compra")} />}
        {vista === "compra" && <Compra menu={() => ver("comer")} />}
        {(vista === "medirme" || vista === "tension" || vista === "peso") && <Medirme key={vista + user.id} user={user} solo={vista === "medirme" ? undefined : vista} ver={ver} />}
        {vista === "historial" && <><Pestanas en="historial" ver={ver} /><Historial key={user.id} user={user} /></>}
        {vista === "ajustes" && (
          <Ajustes user={user} alGuardar={users.pedir} />
        )}
        </>}
      </main>
    </>
  );
}

const VUELTA = "M500 558H310A248 248 0 0 1 310 62H690A248 248 0 0 1 690 558H500";

function Inicio({ user, ver, entrenar, caminar, asistente }: { user: User; ver: (v: Vista) => void; entrenar: (i: Item[]) => void; caminar: () => void; asistente: () => void }) {
  const { data: plan } = usar<Plan | null>("get_plan", { userId: user.id }, 30000);
  const { data: h, pedir } = usar<Hoy>("get_today", undefined, 5000);
  const { data: t } = usar<Tension>("get_pressure", { userId: user.id }, 30000);
  const { data: pesos } = usar<Peso[]>("get_weights", { userId: user.id }, 30000);
  if (!h || !t || !pesos || plan === undefined) return null;
  const falta = h.limit - h.seated;
  const ultimo = pesos.at(-1);
  const pesadoHoy = ultimo && new Date(ultimo.timestamp * 1000).toDateString() === new Date().toDateString();
  return (
    <>
      {plan ? <HoyToca plan={plan} empezar={entrenar} caminar={caminar} /> : <Primero empezar={asistente} />}
      <div className="hoy">
        <div className="pista">
          <svg viewBox="0 0 1000 620" role="img" aria-label={`Llevas ${rato(h.seated)} sentado, de ${rato(h.limit)}`}>
            <g fill="none" stroke="#f5f1e4" strokeWidth="3">
              <rect x="10" y="10" width="980" height="600" rx="300" /><rect x="88" y="88" width="824" height="444" rx="222" />
            </g>
            <rect x="62" y="62" width="876" height="496" rx="248" fill="none" stroke="#103639" strokeWidth="44" />
            <path d={VUELTA} fill="none" stroke={falta <= 0 ? "#ff8350" : "#f8cc4a"} strokeWidth="44" pathLength="100"
              strokeDasharray={`${Math.min(100, (h.seated / h.limit) * 100)} 100`} />
            <path d="M500 532v78" stroke="#f5f1e4" strokeWidth="9" />
          </svg>
          <Silla h={h} pedir={pedir} />
        </div>
        <div className="datos">
          <div><p>Hoy en la silla</p><p className="num">{rato(h.total)}</p></div>
          <div><p>El rato más largo</p><p className="num">{rato(h.longest)}</p></div>
          <div><p>Te has levantado</p><p className="num">{h.stands} {h.stands === 1 ? "vez" : "veces"}</p></div>
        </div>
      </div>
      <p className="soft nota">Si dejas el PC 5 minutos, cuento que te has levantado sin que hagas nada. El botón es para cuando te levantas menos rato.</p>
      <div className="pie">
        <button onClick={() => ver("tension")}>
          <Figura id="tension" />
          <span>
            <span>Tensión</span>
            <b className="num azul">{t.mean ? `${t.mean[0]}/${t.mean[1]}` : "Sin datos"}</b>
            <span className="soft">{t.due > 0 ? "Pendiente de tomártela" : "Media de los últimos días"}</span>
          </span>
        </button>
        <button onClick={() => ver("peso")}>
          <Figura id="peso" />
          <span>
            <span>Peso</span>
            <b className="num azul">{ultimo ? `${num(ultimo.weight)} kg` : "Sin datos"}</b>
            <span className="soft">{pesadoHoy ? "De hoy" : ultimo ? `Del ${fechaCorta(ultimo.timestamp)}` : "Mejor por la mañana"}</span>
          </span>
        </button>
      </div>
    </>
  );
}

/** Cómo estoy en la silla: trabajando hasta que diga que me levanto, y vacía si no hay nadie. */
function Silla({ h, pedir }: { h: Hoy; pedir: () => void }) {
  const [desde, setDesde] = useState<number>();
  const [anda, setAnda] = useState(false);
  useEffect(() => {
    if (desde === undefined) return;
    const a = setTimeout(() => setAnda(true), 2100);
    const b = setTimeout(() => (setDesde(undefined), setAnda(false)), 60000);
    return () => (clearTimeout(a), clearTimeout(b));
  }, [desde]);
  const falta = h.limit - h.seated;
  const voy = () => invoke("answer_alert", { stand: true }).then(() => (setDesde(performance.now()), pedir()));
  if (desde !== undefined)
    return (
      <div className="campo">
        {anda ? <Figura id="andar" /> : <Figura id="levanta" t={() => Math.min(0.999, (performance.now() - desde) / 1900)} />}
        <div><h1>Muy bien</h1><p>Muévete un par de minutos. La cuenta vuelve a cero.</p></div>
      </div>
    );
  return (
    <div className="campo">
      <Figura id={h.present ? "sentado" : "vacio"} />
      {h.present ? (
        <div>
          <p className="soft">Sentado sin levantarte</p>
          <h1>{rato(h.seated)}</h1>
          <p>{h.paused ? "Avisos en pausa hasta mañana" : falta > 0 ? `Te aviso en ${rato(falta + 59)}` : "Toca levantarse"}</p>
          <button className="go" onClick={voy}>Me levanto</button>
        </div>
      ) : (
        <div><h1>Libre</h1><p>No hay nadie en el PC. La cuenta empieza cuando vuelvas.</p></div>
      )}
    </div>
  );
}
