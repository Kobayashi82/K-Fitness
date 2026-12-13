// Deja abrir la web sin conexión con el PC, para la lista de la compra en la tienda. Siempre se intenta la red antes;
// la copia solo se usa si no contesta. Lo que pide Authelia (redirecciones) no se guarda.
const CAJA = "k-fitness-1";

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));
self.addEventListener("fetch", (e) => {
  const u = new URL(e.request.url);
  if (e.request.method !== "GET" || u.origin !== location.origin) return;
  const clave = e.request.mode === "navigate" ? "/" : e.request;
  e.respondWith(
    (async () => {
      const caja = await caches.open(CAJA);
      try {
        const r = await fetch(e.request, { signal: AbortSignal.timeout(6000) });
        if (r.ok && !r.redirected && r.type === "basic") await caja.put(clave, r.clone());
        // El VPS contesta con un error si el PC está apagado.
        if (r.status >= 500) return (await caja.match(clave)) ?? r;
        return r;
      } catch (err) {
        const copia = await caja.match(clave);
        if (copia) return copia;
        throw err;
      }
    })(),
  );
});
