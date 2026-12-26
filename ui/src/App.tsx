import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { type Cinta, enVentana, invoke, type Item, type Logro, type User, usar } from "./api";
import Ajustes, { Perfil } from "./Ajustes";
import Asistente from "./Asistente";
import SesionCinta from "./SesionCinta";
import Coach from "./Coach";
import Informe from "./Informe";
import Comer, { ComerDia } from "./Comer";
import Compra, { EnCasaVista } from "./Compra";
import Dia from "./Dia";
import Entrenar from "./Entrenar";
import Estirar from "./Estirar";
import Fallo from "./Fallo";
import Gente from "./Gente";
import Historial, { HechoHoy } from "./Historial";
import Inicio from "./Inicio";
import Medirme from "./Medirme";
import { Cabecera, esVista, Pestanas, type Vista } from "./Menu";
import Recetas from "./Recetas";
import Progreso, { Nuevos } from "./Progreso";
import Tienda, { Monedas } from "./Tienda";
import Ruta from "./Ruta";

const deLaRuta = (): Vista => {
  const h = location.hash.slice(1);
  return esVista(h) ? h : "hoy";
};

export default function App() {
  const [vista, setVista] = useState<Vista>(deLaRuta);
  const [asiste, setAsiste] = useState(false);
  const [empieza, setEmpieza] = useState<Item[]>();
  // El apartado de Ajustes que se abre, cuando se llega desde otra pantalla.
  const [grupo, setGrupo] = useState<string>();
  // Cada vez que se elige una pantalla, aunque sea la misma (salir de una guía de medirse tocando su pestaña).
  const [vez, setVez] = useState(0);
  // Cada pantalla es un paso del historial, para que «atrás» vuelva a la anterior, también dentro de KobaNet.
  const ver = (v: Vista, items?: Item[], apartado?: string) => {
    if (v !== deLaRuta()) history.pushState(null, "", `#${v}`);
    setEmpieza(items);
    setGrupo(apartado);
    setAsiste(false);
    setVez((n) => n + 1);
    setVista(v);
    scrollTo(0, 0);
  };
  useEffect(() => {
    const alVolver = () => setVista(deLaRuta());
    addEventListener("popstate", alVolver);
    return () => removeEventListener("popstate", alVolver);
  }, []);
  useEffect(() => {
    const abre = () => ver("estirar");
    addEventListener("estirar", abre);
    return () => removeEventListener("estirar", abre);
  }, []);
  const users = usar<User[]>("get_users");
  useEffect(() => {
    if (!enVentana) return;
    const u = listen<Vista>("go", (e) => ver(e.payload));
    return () => void u.then((f) => f());
  }, []);
  useEffect(() => {
    if (!enVentana) return;
    const tecla = (e: KeyboardEvent) => {
      if (e.key !== "F11" || e.repeat) return;
      e.preventDefault();
      void invoke("toggle_fullscreen");
    };
    addEventListener("keydown", tecla);
    return () => removeEventListener("keydown", tecla);
  }, []);
  const yo = users.data?.[0]?.id;
  useEffect(() => {
    // Con una sesión de cinta en marcha, la ventana se abre por ella.
    if (yo !== undefined) void invoke<Cinta>("get_treadmill", { userId: yo }).then((c) => c.guide && !["paused", "parked", "done"].includes(c.guide.state) && ver("cinta"), () => {});
  }, [yo]);
  // Sin plan todavía (recién estrenado), el asistente sale solo. Si se deja para otro momento, no insiste hasta la próxima vez.
  useEffect(() => {
    if (yo === undefined || sessionStorage.getItem("asistente-luego")) return;
    void invoke<object | null>("get_plan", { userId: yo }).then((p) => p === null && deLaRuta() === "hoy" && setAsiste(true), () => {});
  }, [yo]);
  const [nuevos, setNuevos] = useState<Logro[]>([]);
  useEffect(() => {
    if (yo === undefined) return;
    const mira = () => void invoke<Logro[]>("new_goals", { userId: yo }).then(setNuevos, () => {});
    mira();
    addEventListener("apuntado", mira);
    // Los hay que llegan solos (un ánimo recibido, algo de los dos) o desde otra ventana, como el aviso de un ánimo.
    addEventListener("focus", mira);
    const cada = setInterval(mira, 60000);
    return () => (removeEventListener("apuntado", mira), removeEventListener("focus", mira), clearInterval(cada));
  }, [yo, vista]);
  // Los que acabo de ver en el aviso: al abrir Logros salen los primeros.
  const [recien, setRecien] = useState<string[]>([]);
  useEffect(() => {
    if (vista !== "logros") setRecien([]);
  }, [vista]);
  const vistos = () => {
    void invoke("seen_goals", { userId: yo, ids: nuevos.map((l) => l.id) });
    setNuevos([]);
  };
  // Sin conexión con el PC, la compra sigue funcionando con lo guardado.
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
  const entreno = { user, caminar: () => ver("cinta"), asistente: () => setAsiste(true), verEjercicios: () => ver("ejercicios"), verHistorial: () => ver("historial") };
  return (
    <>
      <Cabecera vista={vista} ver={ver} monedas={<Monedas user={user} ver={() => ver("tienda")} />} />
      {!asiste && <Pestanas vista={vista} ver={ver} />}
      <main>
        <Nuevos l={nuevos} ver={() => (vistos(), ver("logros"), setRecien(nuevos.map((l) => l.id)))} cerrar={vistos} />
        <Fallo paso={`${vista}${vez}${asiste}`} inicio={() => ver("hoy")}>
        {asiste ? <Asistente user={user} cerrar={() => (sessionStorage.setItem("asistente-luego", "1"), setAsiste(false))} /> : <>
        {vista === "hoy" && <Inicio user={user} ver={ver} entrenar={(i) => ver("entrenar", i)} caminar={() => ver("cinta")} asistente={() => setAsiste(true)} />}
        {vista === "dia" && <Dia user={user} medir={() => ver("medirse")} comer={() => ver("comer")} entrenar={() => ver("entrenar")} />}
        {vista === "cinta" && <SesionCinta key={user.id} user={user} ver={ver} />}
        {vista === "estirar" && <Estirar key={`es${vez}`} user={user} salir={() => ver("hoy")} />}
        {vista === "entrenar" && <Entrenar key={user.id} {...entreno} primero={empieza} />}
        {vista === "ejercicios" && <Entrenar key={`e${user.id}`} {...entreno} catalogo />}
        {vista === "ruta" && <Ruta key={user.id} user={user} ver={ver} />}
        {vista === "gente" && <Gente key={user.id} user={user} ver={ver} ajustes={() => ver("ajustes", undefined, "compartir")} />}
        {vista === "comer" && <ComerDia key={`h${user.id}`} user={user} cual={0} coach={() => ver("coach")} />}
        {vista === "manana" && <ComerDia key={`m${user.id}`} user={user} cual={1} coach={() => ver("coach")} />}
        {vista === "semana" && <Comer key={user.id} user={user} coach={() => ver("coach")} />}
        {vista === "recetas" && <Recetas key={user.id} user={user} coach={() => ver("coach")} />}
        {vista === "compra" && <Compra user={user} menu={() => ver("semana")} />}
        {vista === "encasa" && <EnCasaVista />}
        {(vista === "medirme" || vista === "tension" || vista === "peso" || vista === "cintura") && <Medirme key={vista + user.id + vez} user={user} solo={vista === "medirme" ? undefined : vista} />}
        {(vista === "pesarme" || vista === "tomarme" || vista === "medircintura" || vista === "medirse") && <Medirme key={vista + user.id + vez} user={user} empezar={vista === "medirse" ? "toca" : vista === "pesarme" ? "peso" : vista === "tomarme" ? "tension" : "cintura"} />}
        {(vista === "progreso" || vista === "logros") && <Progreso key={user.id} user={user} logros={vista === "logros"} recien={recien} />}
        {vista === "tienda" && <Tienda key={user.id} user={user} />}
        {vista === "hechohoy" && <HechoHoy key={user.id} user={user} plan={() => ver("entrenar")} />}
        {vista === "historial" && <Historial key={user.id} user={user} />}
        {vista === "coach" && <Coach key={user.id} user={user} />}
        {vista === "informe" && <Informe key={user.id} user={user} />}
        {vista === "ajustes" && (
          <Ajustes key={grupo} user={user} alGuardar={users.pedir} grupo={grupo} />
        )}
        </>}
        </Fallo>
      </main>
    </>
  );
}
