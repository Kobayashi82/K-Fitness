import { useState } from "react";
import { Elegir } from "./Combo";
import { frase, invoke, usar } from "./api";
import { type AjustesVoz, Locutor } from "./locutor";
import { AL_AZAR } from "./voz-logica";

const NIVELES = ["Lo justo", "Normal", "Mucho"];

export default function Voz() {
  const { data: v, pedir } = usar<AjustesVoz>("get_voice");
  const [error, setError] = useState("");
  if (!v) return null;
  const guarda = (n: Partial<AjustesVoz>) => invoke("set_voice", { voice: { ...v, ...n } }).then(() => (setError(""), pedir()), (e) => setError(frase(String(e))));
  const prueba = () => {
    const l = new Locutor(v);
    l.decir({ clave: "animo", prioridad: 3 });
    setTimeout(() => l.cierra(), 6000);
  };
  return (
    <>
      {v.voces.length === 0 && <p className="soft nota">Aún no hay ninguna voz grabada. Mientras, las indicaciones salen escritas.</p>}
      <div className="ajustes">
        {v.voces.length > 0 && (
          <div><h2>Voz</h2><span className="fila">
            <Elegir etiqueta="Voz" valor={v.voz} cambia={(x) => guarda({ voz: x })} opciones={[{ valor: "", texto: "Sin voz" }, ...v.voces.map((x) => ({ valor: x, texto: x })), ...(v.voces.length > 1 ? [{ valor: AL_AZAR, texto: "Al azar" }] : [])]} />
            {v.voz && <button className="go b" onClick={prueba}>Escuchar</button>}</span></div>
        )}
        <div><h2>Cuánto te anima</h2><span className="filtros">{NIVELES.map((n, i) => <button key={n} aria-pressed={v.nivel === i} onClick={() => guarda({ nivel: i as 0 | 1 | 2 })}>{n}</button>)}</span></div>
        {v.voz && <div><h2>Contar en voz alta</h2><button className="go b" role="switch" aria-checked={v.contar} aria-label="Contar en voz alta" onClick={() => guarda({ contar: !v.contar })}>{v.contar ? "Sí" : "No"}</button></div>}
        {v.voz && <div><h2>Volumen de la voz</h2><input type="range" aria-label="Volumen de la voz" min="10" max="100" step="5" defaultValue={v.volumen} onPointerUp={(e) => guarda({ volumen: +e.currentTarget.value })} onKeyUp={(e) => guarda({ volumen: +e.currentTarget.value })} /></div>}
      </div>
      {error && <p className="error" role="alert">{error}</p>}
    </>
  );
}
