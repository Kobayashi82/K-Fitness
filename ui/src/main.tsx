import { createRoot } from "react-dom/client";
import App from "./App";
import Aviso from "./Aviso";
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

const aviso = location.hash.match(/^#aviso-([0-5])$/);
const informe = location.hash.match(/^#informe-pdf=(.*)$/);
createRoot(document.getElementById("root")!).render(aviso ? <Aviso nivel={+aviso[1]} /> : informe ? <InformePdf pedido={informe[1]} /> : location.hash === "#despertador" ? <Sonando /> : <App />);
if (!enVentana) navigator.serviceWorker?.register("/sw.js").catch(() => {});
