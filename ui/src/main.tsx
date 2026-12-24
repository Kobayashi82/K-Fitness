import { createRoot } from "react-dom/client";
import App from "./App";
import Aviso from "./Aviso";
import Fallo, { apunta } from "./Fallo";
import { InformePdf } from "./Informe";
import { enVentana } from "./api";
import { consejos } from "./consejo";
import { teclado } from "./teclado";
import { vigilarAyudas } from "./ayudas";
import { soloNumeros } from "./numeros";
import { Sonando } from "./Despertador";
import { ponTema, temaGuardado } from "./temas";
import "./styles.css";
import "./temas.css";
import "./bloques.css";

ponTema(temaGuardado());
consejos();
teclado();
vigilarAyudas();
soloNumeros();
// El menú del botón derecho es el del navegador (recargar, imprimir…): en el programa no pinta nada.
if (enVentana) addEventListener("contextmenu", (e) => e.preventDefault());

// Los fallos de fuera de una pantalla (un clic, un temporizador) no la quitan, pero también se apuntan.
addEventListener("error", (e) => e.error && apunta(e.error));

const aviso = location.hash.match(/^#aviso-([0-6])$/);
const informe = location.hash.match(/^#informe-pdf=(.*)$/);
createRoot(document.getElementById("root")!).render(<Fallo>{aviso ? <Aviso nivel={+aviso[1]} /> : informe ? <InformePdf pedido={informe[1]} /> : location.hash === "#despertador" ? <Sonando /> : <App />}</Fallo>);
if (!enVentana) navigator.serviceWorker?.register("/sw.js").catch(() => {});
