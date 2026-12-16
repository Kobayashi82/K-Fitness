import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Con el programa abierto, la web de desarrollo usa sus datos.
const programa = "http://127.0.0.1:7110";
export default defineConfig({ plugins: [react()], clearScreen: false, server: { port: 1421, strictPort: true, proxy: { "/api": programa, "/voz": programa, "/mapa/": programa } } });
