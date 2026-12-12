import { invoke } from "./api";
import Figura from "./Figura";

const TEXTOS = [
  ["Toca medirse", "La tensión, y por la mañana también el peso. Te voy guiando."],
  ["Llevas un buen rato sentado", "Levántate un par de minutos, despacio."],
  ["Sigues en la silla", "Da una vuelta por casa o bebe un vaso de agua. Levántate despacio."],
  ["Venga, arriba", "Camina 5 minutos. Apoya los pies, espera un momento y levántate despacio."],
];

/** Ventana pequeña de aviso. Nivel 0: medirse; de 1 a 3: levantarse. */
export default function Aviso({ nivel }: { nivel: number }) {
  const [titulo, texto] = TEXTOS[nivel];
  const medir = nivel === 0;
  const fin = (si: boolean) => (medir ? invoke("open_measure", { go: si }) : invoke("answer_alert", { stand: si }));
  return (
    <div className={`aviso n${nivel || 1}`}>
      <Figura id={medir ? "tension" : "silla"} />
      <div>
        <h1>{titulo}</h1>
        <p>{texto}</p>
        <div className="fila">
          <button className="go" onClick={() => fin(true)}>{medir ? "Vamos" : "Me levanto"}</button>
          <button className="go b" onClick={() => fin(false)}>{medir ? "Ahora no" : "En 10 minutos"}</button>
        </div>
      </div>
    </div>
  );
}
