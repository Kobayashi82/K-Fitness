// Proxy de pruebas: solo lecturas (get_*) hacia la app; toda escritura se bloquea. Añade gente inventada a get_route.
// node proxy.mjs [n personas extra]
import http from "node:http";

const EXTRA = Number(process.argv[2] ?? 3);
const FAKE = [
  ["f-ana", "Ana", "🐢", 3.4, "alpujarra", 14.2, 6200],
  ["f-luis", "Luis", "🐐", 0.6, "alpujarra", 4.1, 0],
  ["f-mar", "Mar", "🦊", 7.9, "alpujarra", 21.7, 11800],
  ["f-pep", "Pep", "🐻", 12.0, "caminito", 2.3, 900],
  ["f-eva", "Eva", "🚴", 1.9, "alpujarra", 8.8, 3100],
];
const send = (res, code, body) => { res.writeHead(code, { "Content-Type": "application/json" }); res.end(body); };
http.createServer((req, res) => {
  let body = [];
  req.on("data", (c) => body.push(c));
  req.on("end", () => {
    const cmd = req.url.startsWith("/api/") ? req.url.slice(5).split("?")[0] : "";
    if (cmd && !cmd.startsWith("get_")) return send(res, 200, ["new_goals", "list_users"].includes(cmd) ? "[]" : "null");
    const up = http.request({ host: "127.0.0.1", port: 7110, path: req.url, method: req.method, headers: req.headers }, (r) => {
      if (cmd !== "get_route") { res.writeHead(r.statusCode, r.headers); return r.pipe(res); }
      const parts = [];
      r.on("data", (c) => parts.push(c));
      r.on("end", () => {
        const d = JSON.parse(Buffer.concat(parts));
        const base = d.friends[0];
        if (base) for (const [id, name, icon, km, route, week, steps] of FAKE.slice(0, EXTRA)) {
          d.friends.push({ ...base, id, name, icon, photo: null, km, route, routeName: route === "alpujarra" ? "La Alpujarra" : "El Caminito del Rey", routes: { [route]: km }, weekKm: week, lastWeekKm: week * 0.8, famKm: km * 3, todaySteps: steps, fromLanjaron: id === "f-ana" });
        }
        const s = JSON.stringify(d);
        res.writeHead(200, { "Content-Type": "application/json", "Content-Length": Buffer.byteLength(s) });
        res.end(s);
      });
    });
    up.on("error", () => send(res, 502, '"sin programa"'));
    up.end(Buffer.concat(body));
  });
}).listen(7310, () => console.log("proxy 7310"));
