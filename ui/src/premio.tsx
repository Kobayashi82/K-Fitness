import type { Premio } from "./api";

/** Para que la cabecera vuelva a pedir los puntos al comprar, comer o romper un vale. */
export const avisaMonedas = () => window.dispatchEvent(new Event("monedas"));

/** La moneda de los puntos. */
export const Moneda = ({ className = "" }: { className?: string }) => (
  <svg className={`moneda ${className}`} viewBox="0 0 24 24" aria-hidden><circle cx="12" cy="12" r="9.5" /><circle cx="12" cy="12" r="6" /><path d="M12 8.6v6.8" /></svg>
);

export const DibujoPremio = ({ p, className = "" }: { p: Premio; className?: string }) => <img className={`dibujo-premio ${className}`} src={`/premios/${p.id}.svg`} alt="" draggable={false} />;
