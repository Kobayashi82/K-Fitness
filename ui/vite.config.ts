import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Con el programa abierto, la web de desarrollo usa sus datos. KFITNESS_API: otro, como un proxy de pruebas.
const programa = process.env.KFITNESS_API ?? "http://127.0.0.1:7110";
export default defineConfig({ plugins: [react()], clearScreen: false, server: { port: 1421, strictPort: true, proxy: { "/api": programa, "/voz": programa, "/mapa/": programa } } });
