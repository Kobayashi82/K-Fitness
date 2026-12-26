// node scripts/pruebas/contraste.mjs <tema> [ancho] [parte]: recorre las vistas, abre tarjetas, formularios y desplegables, y apunta textos e iconos con poco contraste.
// Entera tarda unos 4 minutos. Por partes (1 a 6, todas hacen falta), se pueden lanzar a la vez y tarda menos de uno.
// Antes: node scripts/pruebas/proxy.mjs y, en ui, KFITNESS_API=http://127.0.0.1:7310 npx vite --port 1431 (en http://localhost:1431). Con PRUEBA=1 comprueba que detecta un fallo puesto a propósito.
import { spawn } from "node:child_process";
import { mkdtempSync } from "node:fs"; import { tmpdir } from "node:os"; import { join } from "node:path";
const [tema = "piscina", ancho = "1280", parte = "0"] = process.argv.slice(2);
const port = 9600 + Math.floor(Math.random() * 5000);
const chrome = spawn("C:/Program Files/Google/Chrome/Application/chrome.exe", ["--headless=new", `--remote-debugging-port=${port}`, `--user-data-dir=${mkdtempSync(join(tmpdir(), "kf-a-"))}`, "about:blank"], { stdio: "ignore" });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let tabs; for (let i = 0; i < 100; i++) { try { tabs = await (await fetch(`http://127.0.0.1:${port}/json`)).json(); break; } catch { await sleep(200); } }
const ws = new WebSocket(tabs.find((t) => t.type === "page").webSocketDebuggerUrl); await new Promise((r) => ws.addEventListener("open", r));
let id = 0; const wait = new Map();
const errores = [];
ws.addEventListener("message", (e) => { const m = JSON.parse(e.data); if (m.method === "Runtime.exceptionThrown") errores.push(JSON.stringify(m.params.exceptionDetails).slice(0, 300)); if (m.id && wait.has(m.id)) { wait.get(m.id)(m); wait.delete(m.id); } });
const cmd = (method, params = {}) => new Promise((r) => { const i = ++id; wait.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
const w = +ancho;
await cmd("Emulation.setDeviceMetricsOverride", { width: w, height: 1000, deviceScaleFactor: 1, mobile: w < 600 });
await cmd("Runtime.enable");
// Lo que solo sale a ratos (logros nuevos), para revisarlo también: el proxy no los da.
await cmd("Page.enable");
await cmd("Page.addScriptToEvaluateOnNewDocument", { source: `(() => { const f = window.fetch; window.fetch = async (u, o) => String(u).endsWith("/api/new_goals")
  ? new Response(JSON.stringify([{ id: "prueba-1", title: "Logro de prueba", icon: "🏅", date: "2026-12-17" }, { id: "prueba-2", title: "Otro de prueba", icon: "🎯", date: "2026-12-17" }]), { headers: { "Content-Type": "application/json" } })
  : f(u, o); })()` });
const ev = async (expr) => (await cmd("Runtime.evaluate", { expression: expr, returnByValue: true, awaitPromise: true })).result.result?.value;

const AUDIT = `(() => {
  const P = (c) => { const m = c.match(/[\\d.]+(e-?\\d+)?/g); if (!m) return null; const k = c.startsWith("color(") ? 255 : 1; return { r: +m[0] * k, g: +m[1] * k, b: +m[2] * k, a: m[3] === undefined ? 1 : +m[3] }; };
  const L = (c) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b); };
  const mezcla = (arriba, abajo) => ({ r: arriba.r * arriba.a + abajo.r * (1 - arriba.a), g: arriba.g * arriba.a + abajo.g * (1 - arriba.a), b: arriba.b * arriba.a + abajo.b * (1 - arriba.a), a: 1 });
  const fondo = (el) => {
    const capas = [];
    for (let e = el; e; e = e.parentElement) {
      const s = getComputedStyle(e);
      if (s.backgroundImage !== "none" && !s.backgroundImage.startsWith("linear-gradient(rgba(0, 0, 0, 0)")) return null;
      const c = P(s.backgroundColor);
      if (c && c.a > 0) { capas.push(c); if (c.a >= 1) break; }
    }
    let c = { r: 255, g: 255, b: 255, a: 1 };
    for (const x of capas.reverse()) c = mezcla(x, c);
    return c;
  };
  const tenue = (el) => { for (let e = el; e; e = e.parentElement) { if (+getComputedStyle(e).opacity < 0.6 || e.disabled || e.getAttribute?.("aria-disabled") === "true") return true; } return false; };
  const out = [];
  const vistos = new Set();
  const mira = (el, color, que) => {
    const r = el.getBoundingClientRect();
    if (r.width < 2 || r.height < 2 || getComputedStyle(el).visibility === "hidden" || tenue(el)) return;
    const f = fondo(el), c = P(color);
    if (!f || !c || c.a < 0.3) return;
    const t = mezcla(c, f);
    const a = L(t), b = L(f);
    const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
    if (ratio < 2.2) {
      const k = (el.className?.baseVal ?? el.className) + que;
      if (vistos.has(k)) return; vistos.add(k);
      const ruta = []; for (let e = el; e && ruta.length < 4; e = e.parentElement) ruta.push(e.tagName.toLowerCase() + (typeof e.className === "string" && e.className ? "." + e.className.trim().split(/\\s+/).join(".") : ""));
      out.push(ratio.toFixed(2) + "  " + que.slice(0, 40) + "  <" + ruta.join(" < ") + ">  " + color + " sobre rgb(" + [f.r, f.g, f.b].map(Math.round) + ")");
    }
  };
  for (const el of document.querySelectorAll("body *")) {
    if (el.closest("header") || el.closest(".logo") || el.closest(".dibujo-premio,.premio-dibujo") || (el.tagName === "INPUT" && ["checkbox", "radio"].includes(el.type))) continue;
    if (el.closest("svg") && el.tagName !== "svg") continue;
    if (el.tagName === "svg") { const s = getComputedStyle(el); const st = s.stroke !== "none" ? s.stroke : s.fill; if (st && st !== "none" && el.closest("button")) mira(el, st, "[icono " + (el.closest("button").getAttribute("aria-label") ?? "") + "]"); continue; }
    if (el.tagName === "CANVAS") continue;
    const txt = [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent.trim()).join(" ").trim();
    if (txt) mira(el, getComputedStyle(el).color, txt);
    if ((el.tagName === "INPUT" || el.tagName === "TEXTAREA") && el.value) mira(el, getComputedStyle(el).color, "[campo] " + el.value);
  }
  return out;
})()`;

const informe = [];
const pasa = async (donde) => { const r = await ev(AUDIT); if (r?.length) informe.push("## " + donde, ...r); };
const ir = async (v) => { await cmd("Page.navigate", { url: `http://localhost:1431/#${v}` }); await sleep(3000); };
// Abre cada desplegable de la página, uno a uno.
const combos = async (donde) => {
  const n = await ev(`document.querySelectorAll(".combo-boton").length`);
  for (let i = 0; i < Math.min(n, 8); i++) {
    if (!(await ev(`(() => { const b = document.querySelectorAll(".combo-boton")[${i}]; if (!b || !b.getClientRects().length) return false; b.scrollIntoView({ block: "center" }); b.click(); return true; })()`))) continue;
    await sleep(250);
    await pasa(`${donde} · desplegable ${i + 1}`);
    await ev(`document.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }))`);
    await sleep(150);
  }
};

await ir("hoy");
await ev(`localStorage.setItem("tema", ${JSON.stringify(tema)})`);
const VISTAS = ["hoy", "entrenar", "hechohoy", "ejercicios", "historial", "cinta", "ruta", "gente", "progreso", "logros", "tienda", "comer", "semana", "compra", "encasa", "medirme", "peso", "tension", "cintura", "informe", "coach", "ajustes"];
if (process.env.PRUEBA) { await ir("hoy"); await ev(`document.querySelector("main").insertAdjacentHTML("afterbegin", '<p style="color:#111;background:#000">malo</p><div style="background:color-mix(in srgb, #5fe0d0 90%, #fff)"><b style="color:#eaf4ff">claro</b></div>')`); await pasa("PRUEBA"); console.log(informe.join("\n")); process.exit(0); }
// Las tres primeras partes se reparten las vistas; la cuarta es todo lo que se abre a mano.
for (const [k, v] of VISTAS.entries()) {
  if (parte !== "0" && k % 3 !== +parte - 1) continue;
  await ir(v);
  await pasa(v);
  await combos(v);
}
if (parte === "0" || parte === "4") {
// Mi plan: cada tarjeta de «Hacer otra cosa» abierta, con sus desplegables; y «Otra hora».
await ir("entrenar");
const tarjetas = await ev(`document.querySelectorAll(".actividad").length`);
for (let i = 0; i < tarjetas; i++) {
  await ev(`(() => { const a = document.querySelectorAll(".actividad")[${i}]; (a.querySelector("button") ?? a).click(); })()`);
  await sleep(700);
  await pasa(`entrenar · tarjeta ${i + 1}`);
  await combos(`entrenar · tarjeta ${i + 1}`);
  await ir("entrenar");
}
await ev(`[...document.querySelectorAll(".accion")].find((b) => b.getAttribute("aria-label")?.startsWith("Otra hora"))?.click()`); await sleep(400); await pasa("entrenar · otra hora");
// Comida: «Comes algo distinto» en la primera que se pueda, «Algo fuera del menú», y la receta abierta.
await ir("comer");
await ev(`[...document.querySelectorAll(".accion")].find((b) => b.getAttribute("aria-label")?.startsWith("Comes algo distinto"))?.click()`); await sleep(500); await pasa("comer · otra cosa"); await combos("comer · otra cosa");
// Lo mismo, cambiándole algo: la receta, las sobras o lo escrito a mano.
await ev(`document.querySelector(".cambiarle")?.click()`); await sleep(900); await ev(`document.querySelector(".tabla-comida [aria-label^=Quitar]")?.click()`); await sleep(300); await pasa("comer · el mismo plato con cambios");
await ir("comer");
await ev(`[...document.querySelectorAll(".accion")].find((b) => b.getAttribute("aria-label")?.startsWith("Corregirlo"))?.click()`); await sleep(700); await pasa("comer · corregir lo escrito");
await ir("comer");
await ev(`[...document.querySelectorAll("button")].find((b) => b.textContent.includes("Algo fuera del menú"))?.click()`); await sleep(500); await pasa("comer · fuera del menú"); await combos("comer · fuera del menú");
await ir("comer");
await ev(`document.querySelector(".comida-dia .nombre")?.click()`); await sleep(600); await pasa("comer · receta");
await ev(`[...document.querySelectorAll(".receta .accion")].find((b) => b.getAttribute("aria-label")?.startsWith("Ajustar"))?.click()`); await sleep(900);
await ev(`document.querySelector(".ajustar .tabla-comida [aria-label=Quitar]")?.click()`); await sleep(300); await pasa("comer · ajustar");
await ev(`[...document.querySelectorAll(".receta .accion")].find((b) => b.getAttribute("aria-label")?.startsWith("Preguntar al coach"))?.click()`); await sleep(900); await pasa("coach · sobre una comida");
// Hoy: el panel de la comida, cambiando por otra cosa.
await ir("hoy");
await ev(`[...document.querySelectorAll(".accion")].find((b) => b.getAttribute("aria-label")?.startsWith("Comes algo distinto") || b.getAttribute("aria-label")?.startsWith("Otra cosa"))?.click()`); await sleep(500); await pasa("hoy · otra cosa"); await combos("hoy · otra cosa");
await ev(`document.querySelector(".cambiarle")?.click()`); await sleep(900); await ev(`document.querySelector(".tabla-comida [aria-label^=Quitar]")?.click()`); await sleep(300); await pasa("hoy · el mismo plato con cambios");
// Ejercicios: una ficha abierta y el editor con dos ejercicios.
await ir("ejercicios");
await ev(`document.querySelector(".fichas button")?.click()`); await sleep(500); await pasa("ejercicios · ficha");
await ev(`[...document.querySelectorAll("button")].find((b) => b.textContent.includes("Crear una sesión"))?.click()`); await sleep(600);
await ev(`(async () => { const f = [...document.querySelectorAll(".editor .fichas button")]; f[0]?.click(); await new Promise((r) => setTimeout(r, 100)); f[16]?.click(); })()`); await sleep(500); await pasa("ejercicios · editor");
// Hoy, lo hecho: una tarjeta corrigiéndose.
await ir("hechohoy");
await ev(`document.querySelector(".cifra-hecho")?.click()`); await sleep(400); await pasa("hechohoy · corrigiendo");
// Historial: una fila corrigiéndose.
await ir("historial");
await ev(`document.querySelector(".hecho-fila .cantidad-compra")?.click()`); await sleep(400); await pasa("historial · corrigiendo");
}

if (parte === "0" || parte === "5") {
// Estiramientos: el catálogo, una ficha, la tanda propuesta, la sesión y el final. Y las agujetas, marcadas.
const boton = (t) => ev(`[...document.querySelectorAll("button")].find((b) => b.textContent.trim().startsWith(${JSON.stringify(t)}))?.click()`);
const estira = async (pasos) => { await ir("ejercicios"); await ev(`sessionStorage.setItem("estirar", ${JSON.stringify(JSON.stringify({ steps: pasos }))}); dispatchEvent(new Event("estirar"))`); await sleep(1200); };
await ir("ejercicios"); await boton("Estiramientos"); await sleep(900); await pasa("estiramientos");
await ev(`document.querySelector(".fichas button")?.click()`); await sleep(500); await pasa("estiramientos · ficha");
await estira([{ id: "est_gemelo", seconds: 20, soft: true }, { id: "est_gato", seconds: 30, soft: false }]);
await ev(`document.querySelectorAll(".estirar-fichas button")[1]?.click()`); await sleep(300); await pasa("estirar · propuestos, uno quitado");
await ev(`document.querySelectorAll(".estirar-fichas button")[1]?.click()`); await boton("Empezar"); await sleep(1000); await pasa("estirar · sesión");
await boton("Pausa"); await sleep(300); await pasa("estirar · pausa");
await boton("Terminar"); await sleep(500); await pasa("estirar · fin");
await ir("hoy"); await ev(`document.querySelector('.iconos-racha [aria-label^="Tengo agujetas"]')?.click()`); await sleep(300); await ev(`document.querySelectorAll(".zonas-agujetas button")[0]?.click()`); await sleep(200);
await ev(`(() => { const b = document.querySelectorAll(".zonas-agujetas button")[1]; b?.click(); })()`); await sleep(200); await ev(`document.querySelectorAll(".zonas-agujetas button")[1]?.click()`); await sleep(300); await pasa("hoy · agujetas");
}

if (parte === "0" || parte === "6") {
// Recetas: la lista, una abierta y el coach sobre ella. Y un premio de la tienda escrito como comida, en Comida y en el bloque de Hoy.
const accion = (t) => ev(`(() => { const b = [...document.querySelectorAll("button")].find((b) => b.getAttribute("aria-label")?.startsWith(${JSON.stringify(t)}) || b.textContent.trim().startsWith(${JSON.stringify(t)})); b?.click(); return !!b; })()`);
const premio = async (donde) => {
  await ev(`(() => { const t = document.querySelector(".escribir-comida textarea"); if (!t) return; Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set.call(t, "Galletas con pepitas"); t.dispatchEvent(new Event("input", { bubbles: true })); })()`); await sleep(400);
  if (!(await ev(`!!document.querySelector(".premio-comido")`))) return void informe.push(`## ${donde}`, "no ha salido el premio");
  await pasa(donde); await accion("No lo pago"); await sleep(200); await pasa(`${donde}, sin pagarlo`); await accion("Pagar") || await ev(`document.querySelector(".premio-comido .pagar").click()`); await sleep(200); await pasa(`${donde}, pagándolo`);
};
await ir("recetas"); await pasa("recetas");
await ev(`document.querySelector(".opcion-plato")?.click()`); await sleep(700); await pasa("recetas · abierta");
await accion("Preguntar al coach"); await sleep(900); await pasa("coach · sobre una receta");
await ir("comer"); await accion("Algo fuera del menú"); await sleep(500); await premio("comer · premio");
// A las 10:40 y sin nada comido, para que en Hoy haya una comida por delante sea la hora que sea.
await cmd("Page.addScriptToEvaluateOnNewDocument", { source: `(() => { const D = Date, h = new D(D.now() - 4 * 3600000); h.setHours(10, 40, 0, 0); const mas = h - D.now(); window.Date = class extends D { constructor(...a) { a.length ? super(...a) : super(D.now() + mas); } static now() { return D.now() + mas; } };
  const f = window.fetch; window.fetch = async (u, o) => String(u).endsWith("/api/get_eaten") ? new Response("[]", { headers: { "Content-Type": "application/json" } }) : f(u, o); })()` });
await cmd("Page.navigate", { url: "about:blank" }); await ir("hoy"); await accion("Comes algo distinto"); await sleep(500); await accion("Aún no lo has comido"); await sleep(200); await premio("hoy · premio");
}

console.log(informe.join("\n") || "sin avisos");
if (errores.length) console.log("ERRORES JS:\n" + errores.join("\n"));
chrome.kill(); process.exit(0);
