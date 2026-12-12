import { createRoot } from "react-dom/client";
import App from "./App";
import Aviso from "./Aviso";
import "./styles.css";

const aviso = location.hash.match(/^#aviso-([0-3])$/);
createRoot(document.getElementById("root")!).render(aviso ? <Aviso nivel={+aviso[1]} /> : <App />);
