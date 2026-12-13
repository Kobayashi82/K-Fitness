import { useState } from "react";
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
      <h2 className="sep">Voz en las sesiones</h2>
      {v.voces.length === 0 && <p className="soft nota">Aún no hay ninguna voz grabada. Mientras, las indicaciones salen escritas.</p>}
      <div className="ajustes">
        {v.voces.length > 0 && (
          <div><h2>Voz</h2><span className="fila">
            <select aria-label="Voz" value={v.voz} onChange={(e) => guarda({ voz: e.target.value })}><option value="">Sin voz</option>{v.voces.map((x) => <option key={x}>{x}</option>)}{v.voces.length > 1 && <option value={AL_AZAR}>Al azar en cada sesión</option>}</select>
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
