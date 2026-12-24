import { Component, type ReactNode } from "react";
import { invoke } from "./api";

/** Lo que ha fallado, al registro del PC (`kfitness.log`). */
export const apunta = (e: unknown, donde = "") => void invoke("ui_error", { text: `${donde || location.hash || "#hoy"} ${e instanceof Error ? `${e.message} ${e.stack ?? ""}` : String(e)}` }).catch(() => {});

/** Si una pantalla se rompe, se dice y se puede seguir con las demás: sin esto, la ventana entera se quedaba vacía.
 * `paso`: al cambiar (se elige otra pantalla), se vuelve a probar. */
export default class Fallo extends Component<{ children: ReactNode; paso?: string; inicio?: () => void }, { error?: unknown }> {
  state: { error?: unknown } = {};
  static getDerivedStateFromError = (error: unknown) => ({ error });
  componentDidCatch(error: unknown) {
    apunta(error);
  }
  componentDidUpdate(antes: { paso?: string }) {
    if (antes.paso !== this.props.paso && this.state.error !== undefined) this.setState({ error: undefined });
  }
  render() {
    if (this.state.error === undefined) return this.props.children;
    const { inicio } = this.props;
    return (
      <div className="texto" role="alert">
        <h1>Esta pantalla ha fallado</h1>
        <p>Tus datos están bien. Prueba otra vez; el fallo queda apuntado para poder arreglarlo.</p>
        <div className="fila">
          <button className="go" onClick={() => this.setState({ error: undefined })}>Probar otra vez</button>
          {inicio && <button className="go b" onClick={inicio}>Ir a Hoy</button>}
        </div>
      </div>
    );
  }
}
