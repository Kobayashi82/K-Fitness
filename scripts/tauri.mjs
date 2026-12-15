// `npm run tauri …` desde la raíz: lanza la CLI de Tauri y, tras un `build`, deja el ejecutable en `bin`.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const cli = createRequire(join(root, "ui", "package.json")).resolve("@tauri-apps/cli/tauri.js");
const args = process.argv.slice(2);
// Los modelos que buscan personas y sacan los puntos (26 MB, Apache 2.0) no están en el repo: se bajan la primera vez y van dentro del ejecutable.
const modelos = { "puntos.onnx": ["https://huggingface.co/opencv/pose_estimation_mediapipe/resolve/main/pose_estimation_mediapipe_2023mar.onnx", "9d89c599319a18fb7d2e28451a883476164543182bafca5f09eb2cf767ed2f3f"], "alguien.onnx": ["https://github.com/Megvii-BaseDetection/YOLOX/releases/download/0.1.1rc0/yolox_tiny.onnx", "427cc366d34e27ff7a03e2899b5e3671425c262ea2291f88bb942bc1cc70b0f7"] };
for (const [nombre, [url, suma]] of Object.entries(modelos)) {
  const destino = join(root, "pose", "modelos", nombre);
  if (existsSync(destino)) continue;
  console.log(`Bajando ${nombre}…`);
  const r = await fetch(url);
  const datos = Buffer.from(await r.arrayBuffer());
  if (createHash("sha256").update(datos).digest("hex") !== suma) throw new Error(`${nombre} no es el que se esperaba (${r.status})`);
  mkdirSync(dirname(destino), { recursive: true });
  writeFileSync(destino, datos);
}
const { status } = spawnSync(process.execPath, [cli, ...args], { stdio: "inherit", cwd: join(root, "app") });
if (status !== 0) process.exit(status ?? 1);
if (args[0] === "build") {
  const profile = args.includes("--debug") ? "debug" : "release";
  mkdirSync(join(root, "bin"), { recursive: true });
  // La app de los móviles, si está compilada (`gradlew assembleRelease` en `camara`): K-Fitness la ofrece en Ajustes → Cámaras.
  // La ligera, para los viejos o de 32 bits, solo manda la imagen.
  for (const [tipo, nombre] of [["completa", "K-Camara"], ["ligera", "K-Camara-ligera"]]) {
    const apk = join(root, "camara", "app", "build", "outputs", "apk", tipo, "release");
    if (!existsSync(join(apk, "output-metadata.json"))) continue;
    const { versionCode, versionName, outputFile } = JSON.parse(readFileSync(join(apk, "output-metadata.json"), "utf8")).elements[0];
    copyFileSync(join(apk, outputFile), join(root, "bin", `${nombre}.apk`));
    if (tipo === "completa") writeFileSync(join(root, "bin", "K-Camara.json"), JSON.stringify({ versionCode, versionName }));
  }
  copyFileSync(join(root, "target", profile, "K-Fitness.exe"), join(root, "bin", "K-Fitness.exe"));
  console.log("Copiado a bin/K-Fitness.exe");
}
