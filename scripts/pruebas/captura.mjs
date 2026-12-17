// node scripts/pruebas/captura.mjs <url> <salida.png> <ancho> [js antes de capturar]: captura de página entera con Chrome sin ventana.
import { spawn } from "node:child_process";
import { writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [url, out, width = "1280", pre = ""] = process.argv.slice(2);
const port = 9333 + Math.floor(Math.random() * 500);
const prof = mkdtempSync(join(tmpdir(), "kf-shot-"));
const chrome = spawn("C:/Program Files/Google/Chrome/Application/chrome.exe", ["--headless=new", `--remote-debugging-port=${port}`, `--user-data-dir=${prof}`, "--hide-scrollbars", "about:blank"], { stdio: "ignore" });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let tabs;
for (let i = 0; i < 50; i++) {
  try { tabs = await (await fetch(`http://127.0.0.1:${port}/json`)).json(); break; } catch { await sleep(200); }
}
const ws = new WebSocket(tabs.find((t) => t.type === "page").webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener("open", r));
let id = 0; const wait = new Map();
ws.addEventListener("message", (e) => { const m = JSON.parse(e.data); if (m.method === "Runtime.exceptionThrown") console.error("EXC", JSON.stringify(m.params.exceptionDetails).slice(0, 600)); if (m.method === "Runtime.consoleAPICalled" && m.params.type === "error") console.error("CONSOLE", JSON.stringify(m.params.args).slice(0, 400)); if (m.id && wait.has(m.id)) { wait.get(m.id)(m); wait.delete(m.id); } });
const cmd = (method, params = {}) => new Promise((r) => { const i = ++id; wait.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
const w = Number(width), mobile = w < 600;
await cmd("Emulation.setDeviceMetricsOverride", { width: w, height: 900, deviceScaleFactor: mobile ? 2 : 1, mobile });
await cmd("Page.enable");
await cmd("Runtime.enable");
await cmd("Page.navigate", { url });
await sleep(3500);
if (pre) { const r = await cmd("Runtime.evaluate", { expression: pre, awaitPromise: true }); if (r.result?.exceptionDetails) console.error(JSON.stringify(r.result.exceptionDetails)); await sleep(2500); }
const alto = (await cmd("Runtime.evaluate", { expression: "Math.ceil(document.documentElement.scrollHeight)", returnByValue: true })).result.result.value; const result = { value: alto };
await cmd("Emulation.setDeviceMetricsOverride", { width: w, height: Math.min(result.value, 9000), deviceScaleFactor: mobile ? 2 : 1, mobile });
await sleep(800);
const shot = await cmd("Page.captureScreenshot", { format: "png", captureBeyondViewport: true, clip: { x: 0, y: 0, width: w, height: Math.min(result.value, 9000), scale: 1 } });
if (!shot.result) { console.error(JSON.stringify(shot).slice(0, 300)); process.exit(1); }
writeFileSync(out, Buffer.from(shot.result.data, "base64"));
chrome.kill();
process.exit(0);
