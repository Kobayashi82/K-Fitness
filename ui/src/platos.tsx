import { type FormEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { Buscar, Elegir } from "./Combo";
import { piezaDe } from "./Picoteo";
import { type Alimento, type Bocado, type Calculo, type Comida, type Comido, type DeCasa, frase, haceDe, invoke, isoDia, type Monedero, type Nutri, type Premio, premioDe, type User, usar, type Vale } from "./api";
import { avisaMonedas, DibujoPremio, Moneda } from "./premio";

export const NOMBRES: Record<string, string> = { desayuno: "Desayuno", comida: "Comida", merienda: "Merienda", cena: "Cena", picoteo: "Picoteo" };

/** Lo que se come en una comida del menú: la receta o, si se ha cambiado, la otra cosa. */
export const plato = (c: Comida) => (c.custom
  ? { name: c.custom.name, kcal: c.custom.kcal, protein: c.custom.protein, fiber: c.custom.fiber, otra: true }
  : { name: c.name, kcal: c.kcal as number | null, protein: c.protein as number | null, fiber: c.fiber as number | null, otra: false });

/** «520 kcal · 28 g de proteína · 9 g de fibra», con lo que se sepa. `corto`: «28 g prot.». */
export function cifras(n: { kcal: number | null; protein: number | null; fiber: number | null }, corto = false) {
  const g = (v: number) => Math.round(v);
  return [
    n.kcal !== null && `${n.kcal.toLocaleString("es")} kcal`,
    n.protein !== null && (corto ? `${g(n.protein)} g prot.` : `${g(n.protein)} g de proteína`),
    n.fiber !== null && (corto ? `${g(n.fiber)} g fibra` : `${g(n.fiber)} g de fibra`),
  ].filter(Boolean).join(" · ");
}

/** «He comido esto»: la receta del menú (con lo que lleva) o la otra cosa que se puso en su lugar. */
export function comer(user: User, c: Comida, minutesAgo = 0) {
  if (c.custom) {
    const { name, ...n } = c.custom;
    return invoke("eat", { userId: user.id, meal: c.meal, name, ...n, planned: false, minutesAgo });
  }
  return invoke("eat", { userId: user.id, meal: c.meal, name: c.name, kcal: c.kcal, planned: true, minutesAgo })
    .then(() => (c.done ? null : invoke("menu_cook", { userId: user.id, day: c.day, meal: c.meal, on: true })));
}

/** Iconos de las acciones de una comida. */
export const ICONOS: Record<string, ReactNode> = {
  // Un plato con una marca: comido.
  comido: <><circle cx="12" cy="12" r="9" /><path d="M7.8 12.3l2.9 2.9 5.6-6" /></>,
  // Dos flechas que se cruzan: otra cosa en su lugar.
  otra: <path d="M4 7.5h13M13.5 4l3.5 3.5-3.5 3.5M20 16.5H7M10.5 13L7 16.5l3.5 3.5" />,
  // Saltar: hacia delante, a la siguiente.
  saltar: <path d="M5 6l7 6-7 6zM13 6l7 6-7 6zM20.5 5.5v13" />,
  // Volver atrás.
  volver: <path d="M4.5 9.5h10a5 5 0 0 1 0 10H9M8 5.5L4 9.5l4 4" />,
  // Una flecha a la izquierda: volver a lo de antes.
  atras: <path d="M19 12H5M11 6l-6 6 6 6" />,
  // Un carrito: a la cesta.
  cesta: <><path d="M3 4.5h2.5l2.2 10.5h10.3l2-7.5H6.6" /><circle cx="9" cy="19" r="1.4" /><circle cx="17" cy="19" r="1.4" /></>,
  // El carrito tachado: no comprar.
  nocomprar: <><path d="M3 4.5h2.5l2.2 10.5h10.3l2-7.5H6.6" /><circle cx="9" cy="19" r="1.4" /><circle cx="17" cy="19" r="1.4" /><path d="M3 3l18 18" /></>,
  // Dos flechas que se cruzan en curva: otra receta.
  cambiar: <path d="M4 7.5h13M13.5 4l3.5 3.5-3.5 3.5M20 16.5H7M10.5 13L7 16.5l3.5 3.5" />,
  // Dos flechas, una arriba y otra abajo: la comida por la cena.
  intercambiar: <path d="M8 20V4.5M4 8.5l4-4 4 4M16 4v15.5M12 15.5l4 4 4-4" />,
  // «x2»: hacer el doble.
  doble: <text x="12" y="16.5" textAnchor="middle" fontSize="12" fontWeight="700" fill="currentColor" stroke="none">x2</text>,
  // Una fiambrera: ha sobrado, para otro día.
  sobras: <path d="M3.5 8.500h17M5 8.500V6.500a1.500 1.500 0 0 1 1.500-1.500h11A1.500 1.500 0 0 1 19 6.500v2M5 8.500l1 9A2 2 0 0 0 8 19.500h8a2 2 0 0 0 2-2l1-9M10 12.500h4" />,
  // Pulgar hacia abajo: no me gusta.
  nogusta: <path d="M7 4h9.500a2 2 0 0 1 2 1.700l1 6.500a2 2 0 0 1-2 2.300H13l.800 3.700a1.700 1.700 0 0 1-3 1.300L7 13.500zM7 4H4v9.500h3" />,
  // Una cruz: cerrar o quitar.
  cerrar: <path d="M6 6l12 12M18 6L6 18" />,
  // Una casa: ya lo tengo.
  casa: <path d="M4 11l8-6.5 8 6.5M6.5 9.5V19.5h11V9.5M10 19.5v-5h4v5" />,
  // Una marca: guardar.
  vale: <path d="M5 12.5l4.5 4.5L19 7.5" />,
  // Una papelera: ya no queda.
  papelera: <path d="M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 13h9l1-13M10.5 11v5.5M13.5 11v5.5" />,
  // Menos y más.
  menos: <path d="M6 12h12" />,
  mas: <path d="M6 12h12M12 6v12" />,
  // Empezar.
  empezar: <path d="M8 5.5v13l10.5-6.5z" />,
  // Un vale partido en dos: romperlo.
  romper: <path d="M2 5.5h20V10a2 2 0 0 0 0 4v4.5H2V14a2 2 0 0 0 0-4zM12.6 5.5l-2.4 4.3 3.4 2.2-3.4 2.2 2.4 4.3" />,
  // Un reloj: luego, aún no.
  luego: <><circle cx="12" cy="12" r="8.5" /><path d="M12 7.5V12l3 2" /></>,
  // Un vale: gastarlo.
  ticket: <><path d="M2 5.5h20V10a2 2 0 0 0 0 4v4.5H2V14a2 2 0 0 0 0-4z" /><path d="M15 6v2.5M15 10.8v2.4M15 15.5V18" /></>,
  // Tres mandos: ajustar las cantidades.
  ajustar: <><path d="M4 7h8M17 7h3M4 12h2M11 12h9M4 17h9M18 17h2" /><circle cx="14.500" cy="7" r="2.300" /><circle cx="8.500" cy="12" r="2.300" /><circle cx="15.500" cy="17" r="2.300" /></>,
  // El robot del coach: preguntarle.
  coach: <><rect x="4.500" y="8" width="15" height="11.500" rx="3.500" /><path d="M12 8V4.500M9.500 16h5M2 12.500v3M22 12.500v3" /><circle cx="12" cy="3.500" r=".8" /><path d="M9.300 12.300v.1M14.700 12.300v.1" /></>,
  // Una varita con chispas: que lo calcule el modelo.
  calcular: <path d="M4 20L14 10M15.5 3v3M14 4.5h3M19.5 8v3M18 9.5h3M10.5 4v2M9.5 5h2M12.5 11.5l-1-1" />,
  // Hoy no: un círculo tachado.
  no: <><circle cx="12" cy="12" r="8.5" /><path d="M6 18L18 6" /></>,
  // Una flecha a una bandeja: bajarlo.
  descargar: <path d="M12 4v11M7 10.5l5 5 5-5M4.5 19.5h15" />,
  // Alguien que se inclina con un brazo por encima: estirar.
  estirar: <><circle cx="15.5" cy="6" r="2" /><path d="M8 21v-6.5c0-3.500 1.500-5 4.500-6M8 14.500L6 21M11 10c-1-3 .5-6 4-7.500M10.500 12l3.500 2.500" /></>,
  // Una marca: guardar o dar por bueno.
  listo: <path d="M5 12.5l4.5 4.5L19 7.5" />,
  // Un lápiz: cambiarlo.
  lapiz: <path d="M4.5 19.5l1-4.3L16 4.7a1.9 1.9 0 0 1 2.7 0l.6.6a1.9 1.9 0 0 1 0 2.7L8.8 18.5zM14 6.7l3.3 3.3" />,
  // Dos flechas en círculo: volver a pedirlo.
  refrescar: <path d="M19.5 10A8 8 0 0 0 5.2 7.500M4.500 4v4h4M4.500 14a8 8 0 0 0 14.300 2.500M19.500 20v-4h-4" />,
  subir: <path d="M12 19V5M6 11l6-6 6 6" />,
  // Una cámara: verla.
  camara: <><path d="M3.5 8.5a2 2 0 0 1 2-2h2.300l1.700-2.200h5l1.700 2.200h2.300a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" /><circle cx="12" cy="13" r="3.600" /></>,
  // Un cuadrado: parar del todo.
  parar: <rect x="6.5" y="6.5" width="11" height="11" rx="1.500" />,
  // Hacia abajo: quitarlo de en medio.
  ocultar: <path d="M6 9.5l6 6 6-6" />,
  // Tres rayas y una flecha: ordenar.
  ordenar: <path d="M4 6h9M4 12h7M4 18h5M17.5 5v14M14.5 16l3 3 3-3" />,
  bajar: <path d="M12 5v14M6 13l6 6 6-6" />,
  // Una persona con una flecha: ver todo lo suyo.
  ficha: <><circle cx="9" cy="8" r="3.5" /><path d="M3 19.5c0-3.3 2.7-5.5 6-5.5s6 2.2 6 5.5M15.5 6.5h5.5M18.5 3.5l3 3-3 3" /></>,
  // Un camino con dos paradas: cambiar de ruta.
  ruta: <><circle cx="6" cy="18" r="2.5" /><circle cx="18" cy="6" r="2.5" /><path d="M8.5 18H15a3.5 3.5 0 0 0 0-7H9a3.5 3.5 0 0 1 0-7h6.5" /></>,
  // Tres personas: todos.
  grafica: <path d="M3.5 19.5h17M4.5 15.5l4.5-5 3.5 3 6.5-7.5" />,
  todos: <><circle cx="12" cy="7.5" r="3" /><circle cx="5.5" cy="10" r="2.3" /><circle cx="18.5" cy="10" r="2.3" /><path d="M7 20c0-3 2.2-5 5-5s5 2 5 5M1.5 19c0-2.3 1.700-3.800 4-3.800M22.5 19c0-2.300-1.700-3.800-4-3.800" /></>,
};

/** Ayuda de dos líneas (qué es, y un poco más) que sale al pasar el ratón o al enfocar. `donde`: hacia dónde se abre. */
export type Donde = "arriba" | "arriba-dcha" | "abajo" | "abajo-dcha" | "izquierda";
export function Ayuda({ titulo, texto, donde = "arriba" }: { titulo: string; texto?: string; donde?: Donde }) {
  return <span className={`ayuda ${donde}`} aria-hidden><b>{titulo}</b>{texto && <span>{texto}</span>}</span>;
}

/** Un «?» pequeño con su burbuja: para las explicaciones que no hace falta leer siempre. Al tocarlo en el móvil, también se abre. */
export function Info({ titulo, texto, donde = "arriba" }: { titulo: string; texto?: string; donde?: Donde }) {
  return (
    <button type="button" className="info con-ayuda" aria-label={texto ? `${titulo}. ${texto}` : titulo}>
      <svg viewBox="0 0 24 24" aria-hidden><circle cx="12" cy="12" r="9" /><path d="M9.6 9.4a2.5 2.5 0 1 1 3.4 2.3c-.6.3-1 .8-1 1.5v.6M12 16.8v.2" /></svg>
      <Ayuda titulo={titulo} texto={texto} donde={donde} />
    </button>
  );
}

/** Un botón de icono con su texto de ayuda (al pasar el ratón y para los lectores de pantalla). */
export function Accion({ ico, titulo, texto, onClick, principal, pulsado, rojo, donde, className = "", sinAyuda, disabled, radio }: {
  ico: keyof typeof ICONOS; titulo: string; texto?: string; onClick: () => void; principal?: boolean; pulsado?: boolean; rojo?: boolean; donde?: Donde; className?: string; sinAyuda?: boolean; disabled?: boolean;
  /** Una opción de un grupo: `pulsado` es la elegida. */
  radio?: boolean;
}) {
  return (
    <button type="button" className={`accion ${sinAyuda ? "" : "con-ayuda"} ${principal ? "principal" : ""} ${rojo ? "aviso-rojo" : ""} ${ico === "cerrar" && !radio && !className.includes("mini") ? "x-cerrar" : ""} ${className}`} aria-label={texto ? `${titulo}. ${texto}` : titulo}
      role={radio ? "radio" : undefined} aria-checked={radio ? !!pulsado : undefined} aria-pressed={radio ? undefined : pulsado} disabled={disabled} onClick={onClick}>
      <svg viewBox="0 0 24 24" aria-hidden>{ICONOS[ico]}</svg>
      {!sinAyuda && <Ayuda titulo={titulo} texto={texto} donde={donde} />}
    </button>
  );
}

/** Los botones de una sesión, que se mira de lejos: icono redondo grande y una palabra debajo. */
export function BotonSes({ ico, texto, onClick, rojo }: { ico: keyof typeof ICONOS; texto: string; onClick: () => void; rojo?: boolean }) {
  return (
    <button type="button" className={`boton-ses ${rojo ? "seguro" : ""}`} onClick={onClick}>
      <span><svg viewBox="0 0 24 24" aria-hidden>{ICONOS[ico]}</svg></span><small>{texto}</small>
    </button>
  );
}

/** Para cuántos días es la lista de la compra (se elige en la Cesta; cada aparato el suyo). */
export const diasCompra = () => {
  const n = +(localStorage.getItem("compra-dias") ?? "3");
  return [2, 3, 7].includes(n) ? n : 3;
};
/** Si lo de esta comida ya entra solo en la lista de la compra, por caer en sus días. */
export const enLista = (day: string, today: string) =>
  day <= isoDia(new Date(new Date(`${today}T12:00`).getTime() + (diasCompra() - 1) * 86400000));

/** «Falta: a, b y 3 más», en pequeño; con ayuda solo si no cabe todo. */
export function Falta({ l, donde }: { l: string[]; donde?: Donde }) {
  if (!l.length) return null;
  const x = l.map((s) => s.toLowerCase());
  const corta = x.length > 2;
  const texto = corta ? `${x.slice(0, 2).join(", ")} y ${x.length - 2} más` : x.length === 2 ? `${x[0]} y ${x[1]}` : x[0];
  return (
    <span className={`falta-texto ${corta ? "con-ayuda" : ""}`} aria-label={`Falta: ${x.join(", ")}`}>
      Falta: {texto}
      {corta && <Ayuda titulo={`Faltan ${x.length} cosas en casa`} texto={x.join(", ")} donde={donde} />}
    </span>
  );
}

/** El carrito de una comida: si ya entra en la lista por sus días, sirve para no comprarla; si no, para añadirla. */
export function AccionCompra({ m, today, cambiar, donde }: { m: Comida; today: string; cambiar: (cmd: string, on: boolean) => void; donde?: Donde }) {
  return enLista(m.day, today)
    ? <Accion ico="nocomprar" pulsado={m.nobuy} donde={donde} titulo={m.nobuy ? "No se compra" : "No comprar"} texto={m.nobuy ? "Toca para volver a comprar para ella" : "Ya entra en la lista; tócalo si no vas a hacerla"} onClick={() => cambiar("menu_nobuy", !m.nobuy)} />
    : <Accion ico="cesta" pulsado={m.chosen} donde={donde} titulo={m.chosen ? "Está en la cesta" : "A la cesta"} texto={m.chosen ? "Toca para quitarla" : "Su compra sale en la lista aunque quede lejos"} onClick={() => cambiar("menu_choose", !m.chosen)} />;
}

/** «1,5» → 1.5. */
const numero = (t: string) => +t.replace(",", ".") || 0;
/** Lo que se ha comido de una cosa, para apuntarlo: «2 huevos» o «120 g». */
const cantidad = (b: Bocado) => (b.unit && b.cuantas !== undefined ? `${b.cuantas} ${numero(b.cuantas) === 1 ? b.unit.one : b.unit.many}` : `${b.grams} g`);

/** Gramos de una ración al elegir un alimento de la lista: una pieza si se cuenta por piezas; si no, 100 g. */
function racion(f: Alimento) {
  if (f.id === "aceite") return 10;
  if (f.id === "leche" || f.id === "leche_entera") return 200;
  return f.pack && f.pack[0] <= 200 ? f.pack[0] : 100;
}

const CUANDO = [["0", "Ahora"], ["30", "Hace media hora"], ["60", "Hace una hora"], ["120", "Hace dos horas"], ["240", "Hace cuatro horas"]].map(([valor, texto]) => ({ valor, texto }));

const EN: Record<string, string> = { desayuno: "En el desayuno", comida: "En la comida", merienda: "En la merienda", cena: "En la cena" };
/** Cuándo se ha comido: a la hora de esa comida (lo primero) o hace un rato. Fuera del menú, las comidas que ya han pasado. */
const cuandos = (meal?: string) => [...(meal ? [meal] : Object.keys(EN).filter((m) => haceDe(m) > 0)).map((m) => ({ valor: m, texto: EN[m] })), ...CUANDO];

/** Lo que se apunta: para qué comida, qué, lo que lleva y, si ya se ha comido, hace cuántos minutos (`null`: aún no). */
export type Apunte = { meal: string; name: string; n: Nutri; hace: number | null; rewards?: Cobro[]; detail?: string } & DeCasa;
/** Un premio de la tienda en lo apuntado: con su vale (`voucher`) o pagado con puntos. */
export type Cobro = { item: string; voucher: number | null };

/**
 * Escribir o elegir lo que se come (con el cálculo del modelo del PC o la tabla) y lo que lleva.
 * `en`: en lugar de esa comida del menú (se elige si ya se ha comido o aún no). Sin él, algo más (se elige la comida).
 */
/** Lo que se dice mientras la IA calcula, y si falla o no entiende: igual en todas partes. */
export const Calculando = () => <p className="calculando"><i className="girando" aria-hidden />Calculando lo que lleva. Puede tardar unos segundos.</p>;
export const NO_CALCULA = "No se ha podido calcular ahora. Prueba otra vez en un momento, o elige los alimentos de la lista.";
export const NO_ENTIENDE = "No se ha entendido. Escríbelo de otra forma o elige los alimentos de la lista.";

/** Lo que ya está apuntado, para corregirlo. */
export type Corregir = { name: string; kcal: number | null; protein: number | null; carbs: number | null; fat: number | null; fiber: number | null; detail?: string | null } & DeCasa;

const total = (b: Bocado[], k: "kcal100" | "protein100" | "carbs100" | "fat100" | "fiber100") => b.reduce((t, x) => t + (x[k] * x.grams) / 100, 0);

/** Un alimento de la tabla con una ración, o con `grams`. Sale en piezas si se come así y son piezas enteras o medias. */
export function bocadoDe(f: Alimento, grams?: number): Bocado {
  const unit = piezaDe(f);
  const g = grams ?? (unit ? unit.grams : racion(f));
  const n = unit ? g / unit.grams : 0;
  const justas = n > 0 && Math.abs(n * 2 - Math.round(n * 2)) < 0.02;
  return { name: f.name.toLowerCase(), food: f.id, grams: g, kcal100: f.kcal, protein100: f.protein, carbs100: f.carbs, fat100: f.fat, fiber100: f.fiber, unit, cuantas: justas ? String(Math.round(n * 2) / 2).replace(".", ",") : undefined };
}

/** Lo que la IA entiende de un texto. `sigue`: si aún hace falta (sin cerrar el formulario). */
export async function calcularTexto(text: string, sigue: () => boolean): Promise<Calculo | undefined> {
  try {
    const id = await invoke<number>("food_guess", { text });
    for (;;) {
      await new Promise((r) => setTimeout(r, 1200));
      if (!sigue()) return;
      const r = await invoke<Calculo>("food_guess_result", { id });
      if (r.state === "working") continue;
      if (r.state !== "done") return r;
      // Lo que va por piezas sale en piezas.
      return { ...r, items: r.items.map((x) => (x.unit ? { ...x, cuantas: String(Math.round((x.grams / x.unit.grams) * 2) / 2 || 1).replace(".", ",") } : x)) };
    }
  } catch (e) {
    return { state: "error", error: String(e) };
  }
}

/** Los alimentos de algo, con su cantidad (en piezas o gramos) para corregirla y lo que lleva cada uno. `marca`: los que se señalan. */
export function TablaBocados({ l, pon, alQuitar, marca }: { l: Bocado[]; pon: (l: Bocado[]) => void; alQuitar?: (b: Bocado, quedan: Bocado[]) => void; marca?: (b: Bocado) => boolean }) {
  const cambia = (i: number, g: string) => pon(l.map((x, j) => (j === i ? { ...x, grams: Math.max(0, +g.replace(/\D/g, "")) } : x)));
  const cambiaPiezas = (i: number, t: string) => {
    const c = t.replace(/[^\d.,]/g, "").slice(0, 5);
    pon(l.map((x, j) => (j === i && x.unit ? { ...x, cuantas: c, grams: Math.round(numero(c) * x.unit.grams) } : x)));
  };
  /** Pasa de piezas a gramos o al revés, con lo mismo comido. */
  const otraMedida = (i: number) => pon(l.map((x, j) => (j !== i || !x.unit ? x : x.cuantas !== undefined
    ? { ...x, cuantas: undefined }
    : { ...x, cuantas: String(Math.round((x.grams / x.unit.grams) * 2) / 2 || 1).replace(".", ","), grams: Math.round((Math.round((x.grams / x.unit.grams) * 2) / 2 || 1) * x.unit.grams) })));
  const de = (b: Bocado[], k: "protein100" | "carbs100" | "fat100" | "fiber100") => `${Math.round(total(b, k))} g`;
  return (
    <table className="tabla-comida">
      <thead><tr><th>Alimento</th><th>Cantidad</th><th>kcal</th><th>Proteína</th><th>Hidratos</th><th>Fibra</th><th>Grasa</th><th /></tr></thead>
      <tbody>
        {l.map((b, i) => (
          <tr key={i} className={marca?.(b) ? "cambiado" : undefined}>
            <td>{b.name}</td>
            <td>{b.unit && b.cuantas !== undefined
              ? <span className="cuantas"><input className="mini" inputMode="decimal" value={b.cuantas} onChange={(e) => cambiaPiezas(i, e.target.value)} aria-label={`Cuántos: ${b.unit.many}`} />
                <button type="button" className="unidad" aria-label={`Ponerlo en gramos (ahora ${b.grams} g)`} onClick={() => otraMedida(i)}>{numero(b.cuantas) === 1 ? b.unit.one : b.unit.many}</button></span>
              : <span className="cuantas"><input className="mini" inputMode="numeric" value={b.grams || ""} onChange={(e) => cambia(i, e.target.value)} aria-label={`Gramos de ${b.name}`} />
                {b.unit ? <button type="button" className="unidad" aria-label={`Ponerlo en ${b.unit.many}`} onClick={() => otraMedida(i)}>g</button> : <span className="unidad">g</span>}</span>}</td>
            <td className="num">{Math.round((b.kcal100 * b.grams) / 100)}</td>
            <td className="num">{de([b], "protein100")}</td>
            <td className="num">{de([b], "carbs100")}</td>
            <td className="num">{de([b], "fiber100")}</td>
            <td className="num">{de([b], "fat100")}</td>
            <td><Accion ico="cerrar" className="mini" titulo="Quitar" donde="arriba-dcha" onClick={() => {
              const quedan = l.filter((_, j) => j !== i);
              pon(quedan);
              alQuitar?.(b, quedan);
            }} /></td>
          </tr>
        ))}
      </tbody>
      <tfoot>
        <tr><th>Total</th><td /><td className="num">{Math.round(total(l, "kcal100"))}</td><td className="num">{de(l, "protein100")}</td><td className="num">{de(l, "carbs100")}</td><td className="num">{de(l, "fiber100")}</td><td className="num">{de(l, "fat100")}</td><td /></tr>
      </tfoot>
    </table>
  );
}

export function OtraCosa({ user, en, pasada, meal: meal0 = "comida", sobras = [], foods, guardar, cancelar, className = "", antes }: {
  user: User; en?: Comida; pasada?: boolean; meal?: string; sobras?: Comido[]; foods: Alimento[]; guardar: (a: Apunte) => Promise<unknown>; cancelar: () => void; className?: string; antes?: Corregir;
}) {
  const { data: catalogo } = usar<{ item: Premio; price: number }[]>("get_rewards");
  const { data: monedero } = usar<Monedero>("get_wallet", { userId: user.id });
  // Lo elegido para cada premio: gastar su vale, pagarlo o nada.
  const [cobro, setCobro] = useState<Record<string, "vale" | "pagar" | "no">>({});
  // Los vales que se han añadido tocando su dibujo.
  const [vales, setVales] = useState<number[]>([]);
  const libres = antes ? [] : (monedero?.held ?? []).filter((v) => !v.reserved && !vales.includes(v.id));
  // Fuera del menú, siempre como picoteo: para cambiar una comida está «Comes algo distinto» en su tarjeta.
  const meal = en?.meal ?? meal0;
  // «name»: lo que se escribe de lo comido (lo que lee la IA); «titulo»: el nombre corto que se enseña, si se pone o lo propone la IA.
  const [name, setName] = useState(antes?.detail ?? antes?.name ?? "");
  const [titulo, setTitulo] = useState(antes?.detail ? antes.name : "");
  const [kcal, setKcal] = useState(antes?.kcal != null ? String(antes.kcal) : "");
  // Con «en», por defecto aún no comido (si su hora no ha pasado); elegir «Ya lo he comido» pide cuándo.
  const [hace, setHace] = useState<string | null>(en && !antes ? (pasada ? en.meal : null) : "0");
  const [calc, setCalc] = useState<Calculo>();
  const [bocados, setBocados] = useState<Bocado[]>([]);
  const [busca, setBusca] = useState("");
  const [aviso, setAviso] = useState("");
  // Comido fuera o de otro: no gasta lo de casa.
  const [fuera, setFuera] = useState(!!antes?.away);
  // De dónde salen los gramos sin calcular: unas sobras elegidas o lo que ya estaba apuntado.
  const [sobra, setSobra] = useState<Corregir | undefined>(antes);
  const [enviando, setEnviando] = useState(false);
  const vivo = useRef(true);
  useEffect(() => () => void (vivo.current = false), []);
  const pon = (b: Bocado[]) => (setBocados(b), setSobra(undefined), setKcal(b.length ? String(Math.round(total(b, "kcal100"))) : ""));
  const calcular = async () => {
    setCalc({ state: "working", step: "Preparando" });
    const r = await calcularTexto(name, () => vivo.current);
    if (!r) return;
    setCalc(r);
    if (r.state !== "done") return;
    // Lo que ya se había elegido de la lista se queda.
    pon([...bocados.filter((x) => x.food && !r.items.some((y) => y.food === x.food)), ...r.items]);
    if (r.title) setTitulo((t) => t.trim() || r.title!);
  };
  const elegir = (nombre: string) => {
    const f = foods.find((x) => x.name.toLowerCase() === nombre.trim().toLowerCase());
    if (!f) return setAviso("Elige uno de la lista.");
    setAviso("");
    setBusca("");
    pon([...bocados, bocadoDe(f)]);
  };
  // Lo que lleva: de lo calculado o elegido; de unas sobras, lo que se apuntó entonces; si no, solo las calorías escritas.
  const gramos = (k: "protein100" | "carbs100" | "fat100" | "fiber100", s: number | null | undefined) =>
    bocados.length ? Math.round(total(bocados, k) * 10) / 10 : sobra ? s ?? null : null;
  const n: Nutri = {
    kcal: kcal ? Math.round(+kcal.replace(",", ".")) : null,
    protein: gramos("protein100", sobra?.protein), carbs: gramos("carbs100", sobra?.carbs), fat: gramos("fat100", sobra?.fat), fiber: gramos("fiber100", sobra?.fiber),
  };
  // Lo que gasta de «En casa»: los alimentos de la tabla. Si solo se corrige el nombre, los de antes.
  const deCasa = bocados.length ? bocados.flatMap((b): [string, number][] => (b.food ? [[b.food, b.grams]] : [])) : antes && sobra === antes ? antes.items ?? [] : [];
  // Los premios de lo apuntado: lo que diga el cálculo o, escrito a mano, por sus palabras.
  const premios: Premio[] = [];
  if (!antes) for (const id of bocados.length ? bocados.map((b) => b.reward) : [premioDe(name, catalogo ?? [])?.id]) {
    const p = catalogo?.find((c) => c.item.id === id)?.item;
    if (p && !premios.includes(p)) premios.push(p);
  }
  const comido = hace !== null;
  const pendiente = comido && premios.some((p) => !cobro[p.id]);
  /** Tocar el dibujo de un vale: lo añade como un alimento más, con su ración, y lo paga con ese vale. */
  const usarVale = (v: Vale) => {
    const r = v.item;
    setVales([...vales, v.id]);
    setCobro({ ...cobro, [r.id]: "vale" });
    pon([...bocados, { name: r.name.toLowerCase(), food: null, grams: 100, kcal100: r.kcal, protein100: r.protein, carbs100: r.carbs, fat100: r.fat, fiber100: r.fiber, unit: { one: "ración", many: "raciones", grams: 100 }, cuantas: "1", reward: r.id }]);
  };
  const enviar = (e?: FormEvent) => {
    e?.preventDefault();
    if (enviando) return;
    if (pendiente) return setAviso("Di si gastas un vale o pagas los premios.");
    const escrito = name.trim() || bocados.map((b) => `${b.name} (${cantidad(b)})`).join(", ");
    const texto = escrito.charAt(0).toUpperCase() + escrito.slice(1);
    if (!texto) return setAviso("Escribe qué has comido.");
    setEnviando(true);
    const usados = new Set<number>();
    // Un vale de cada premio: primero los añadidos con su dibujo, luego cualquiera libre.
    const valeDe = (p: Premio) => {
      const v = monedero?.held.find((x) => x.item.id === p.id && vales.includes(x.id) && !usados.has(x.id)) ?? monedero?.held.find((x) => x.item.id === p.id && !x.reserved && !usados.has(x.id));
      if (v) usados.add(v.id);
      return v;
    };
    // Sin comer aún, solo cuentan los vales: se guardan para esa comida.
    const rewards: Cobro[] = premios.flatMap((p) => {
      if (cobro[p.id] === "no" || (!comido && cobro[p.id] !== "vale")) return [];
      const v = cobro[p.id] === "vale" ? valeDe(p) : undefined;
      return comido || v ? [{ item: p.id, voucher: v?.id ?? null }] : [];
    });
    const corto = titulo.trim();
    guardar({ meal, items: deCasa, away: fuera, name: (corto || texto).slice(0, 200), detail: corto && corto !== texto ? texto.slice(0, 300) : undefined, n, hace: hace === null ? null : hace in EN ? haceDe(hace) : +hace, rewards }).then(() => rewards.length && avisaMonedas()).catch((e) => setAviso(frase(String(e)))).finally(() => vivo.current && setEnviando(false));
  };
  // La lista de alimentos, solo si el cálculo no ha podido (la IA entiende cualquier cosa escrita).
  const conLista = calc?.state === "error" || (calc?.state === "done" && calc.items.length === 0);
  return (
    <form className={`otra-cosa ${className}`} onSubmit={enviar}>
      <Accion ico="cerrar" className="cerrar-form" titulo="Cerrar" onClick={cancelar} sinAyuda />
      <h2>{antes ? "Corregir lo apuntado" : en ? `En vez de ${en.name.toLowerCase()}` : "Algo fuera del menú"}</h2>
      {sobras.length > 0 && !antes && (
        <div className="fila sobras-ayer"><span className="soft">Sobras de ayer:</span>{sobras.map((x) => (
          <button type="button" key={x.id} className="go b" onClick={() => (setName(`Sobras: ${x.name}`), setKcal(String(x.kcal ?? "")), setBocados([]), setSobra(x), setCalc(undefined))}>{x.name}</button>
        ))}</div>
      )}
      {libres.length > 0 && (
        <div className="vales-otra"><span className="soft">Tus vales:</span>
          {libres.map((v) => <button key={v.id} type="button" className="vale-chip" title={`Añadir ${v.item.name.toLowerCase()} (${v.item.portion}) con su vale`} onClick={() => usarVale(v)}><DibujoPremio p={v.item} /><span>{v.item.name}<small>{v.item.kcal} kcal</small></span></button>)}
        </div>
      )}
      <label className="que-comido">{en && hace === null ? "Qué vas a comer" : "Qué has comido"}
        <span className="escribir-comida">
          <textarea autoFocus maxLength={300} rows={2} placeholder="2 huevos fritos y calabacín rebozado" value={name} onChange={(e) => (setName(e.target.value), setCalc(undefined))} />
          <Accion ico="calcular" titulo="Calcular lo que lleva" texto="Lo separa en alimentos con sus calorías, proteína y fibra" donde="arriba-dcha" disabled={!name.trim() || calc?.state === "working"} onClick={() => void calcular()} />
        </span>
      </label>
      <label className="nombre-comido">Nombre<input maxLength={80} value={titulo} placeholder="La IA lo propone al calcular" onChange={(e) => setTitulo(e.target.value)} /></label>
      {calc?.state === "working" && <Calculando />}
      {calc?.state === "error" && <p className="error">{NO_CALCULA}</p>}
      {calc?.state === "done" && calc.items.length === 0 && <p className="soft">{NO_ENTIENDE}</p>}
      {conLista && (
        <div className="fila elegir">
          <Buscar className="ancho" valor={busca} cambia={setBusca} alElegir={(v) => elegir(v)} placeholder="Elige de la lista" etiqueta="Alimento de la lista" opciones={[...foods].sort((a, b) => a.name.localeCompare(b.name)).map((f) => f.name)} />
          <Accion ico="mas" titulo="Añadir" texto="El alimento elegido de la lista" onClick={() => elegir(busca)} />
        </div>
      )}
      {bocados.length > 0 && (
        <TablaBocados l={bocados} pon={pon} alQuitar={(b, quedan) => {
          if (b.reward && !quedan.some((x) => x.reward === b.reward)) setVales(vales.filter((id) => monedero?.held.find((x) => x.id === id)?.item.id !== b.reward));
        }} />
      )}
      {!comido && premios.some((p) => cobro[p.id] === "vale") && <p className="soft">El vale se guarda para esta comida y se gasta cuando la apuntes como comida.</p>}
      {comido && premios.map((p) => {
        const vale = monedero?.held.some((x) => x.item.id === p.id && (!x.reserved || vales.includes(x.id)));
        const precio = catalogo?.find((c) => c.item.id === p.id)?.price ?? 0;
        return (
          <div key={p.id} className="premio-comido">
            <DibujoPremio p={p} />
            <span><b>{p.name}</b> es un premio de la tienda.<small className="soft">{vale ? "Tienes un vale." : `Tienes ${(monedero?.points ?? 0).toLocaleString("es")} puntos.`}</small></span>
            <div className="dos" role="radiogroup" aria-label={`${p.name}: cómo lo pagas`}>
              {vale && <Accion ico="ticket" radio pulsado={cobro[p.id] === "vale"} titulo="Usar el vale" donde="arriba" onClick={() => setCobro({ ...cobro, [p.id]: "vale" })} />}
              <button type="button" className="pagar" role="radio" aria-checked={cobro[p.id] === "pagar"} title={`Pagar ${precio} puntos`} onClick={() => setCobro({ ...cobro, [p.id]: "pagar" })}><Moneda />{precio}</button>
              <Accion ico="cerrar" radio pulsado={cobro[p.id] === "no"} titulo="No lo pago" texto="Se apunta sin gastar vale ni puntos" donde="arriba" onClick={() => setCobro({ ...cobro, [p.id]: "no" })} />
            </div>
          </div>
        );
      })}
      <label className="marca no-gastar"><input type="checkbox" checked={fuera} onChange={() => setFuera(!fuera)} />
        <span>No gastar lo de casa<small className="soft">{fuera ? "Comes fuera o en casa de otro." : deCasa.length ? "Se descuenta de «En casa» lo que tengas apuntado." : "Para descontarlo de «En casa», calcula antes lo que lleva."}</small></span></label>
      <div className="campos">
        {bocados.length === 0 && <label>Calorías<input inputMode="numeric" value={kcal} onChange={(e) => setKcal(e.target.value)} placeholder="Si las sabes" /></label>}
        {en && !pasada && !antes && (
          <Accion ico="comido" className="ya-o-no" pulsado={hace !== null} titulo={hace === null ? "Aún no lo has comido" : "Ya lo has comido"} texto={hace === null ? "Tócalo si ya te lo has comido" : "Tócalo si aún no"} onClick={() => setHace(hace === null ? "0" : null)} />
        )}
        {hace !== null && !antes && <label>Cuándo<Elegir etiqueta="Cuándo" valor={hace} cambia={setHace} opciones={cuandos(en?.meal)} /></label>}
        {antes
          ? <Accion ico="listo" principal className="enviar-otra" disabled={enviando} titulo="Guardar" sinAyuda onClick={() => enviar()} />
          : <Accion ico={en ? "otra" : "mas"} principal className="enviar-otra" disabled={enviando} titulo={en ? (hace === null ? "Cambiarla" : "Cambiarla y apuntarla") : "Añadir"} texto={en ? undefined : "Lo apunta en lo que has comido"} onClick={() => enviar()} />}
      </div>
      {aviso && <p className="error" role="alert">{aviso}</p>}
    </form>
  );
}
