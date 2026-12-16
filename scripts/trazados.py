"""Trazados de las rutas -> scripts/routes-geo.json, el mismo archivo para K-Fitness y Weight Tracker, y core/src/rutas.json.

    python scripts/trazados.py routes-geo.json     el de Weight Tracker, para las rutas que no son de los Caminos

Los cinco Caminos salen del trazado oficial: Instituto Geográfico Nacional y Federación Española de Asociaciones de Amigos
del Camino de Santiago, CC BY 4.0 ign.es. Los de antes iban a ratos por carretera, a unos 400 m de media del camino
(2026-12-16). Las demás rutas, © OpenStreetMap. Después, `alturas.py alturas` y `alturas.py pueblos`.
Las paradas y sus kilómetros no se tocan: de ellos depende lo andado.
"""
import heapq
import json
import math
import sys
import urllib.request
from collections import defaultdict
from pathlib import Path

import numpy as np

RAIZ = Path(__file__).resolve().parent.parent
RUTAS = RAIZ / "core/src/rutas.json"
SALIDA = Path(__file__).with_name("routes-geo.json")
IGN = "https://www.ign.es/wms-inspire/camino-santiago?service=WFS&version=2.0.0&request=GetFeature&outputFormat=application/json&srsName=EPSG:4326&typeNames="
# Cada ruta: capa, camino y etapas (sin las variantes).
CAMINOS = {
    "frances": [("camino_frances", "ES01c", None)],
    "portugues": [("caminos_galicia", "ES02a", ("01a", "02a", "03a", "04a", "05a", "06a"))],
    "ingles": [("caminos_galicia", "ES06a", ("01a", "02a", "03a", "04a", "05a", "06a"))],
    "finisterre": [("caminos_galicia", "ES07a", ("01a", "02a", "03a", "04a"))],
    "mozarabe": [("caminos_andaluces", "ES10c", None), ("caminos_andaluces", "ES10e", ("13a", "14a", "14b", "15a", "16a"))],
}
FINO = 8  # metros que se puede apartar el dibujo al quitar puntos
APP = 20  # en K-Fitness, que pide el trazado cada pocos segundos, menos puntos: en su mapa no se nota


def metros(a, b):
    return math.hypot((b[0] - a[0]) * 111200, (b[1] - a[1]) * 111200 * math.cos(math.radians(a[0])))


def lejos(pts, p):
    return np.hypot((pts[:, 0] - p[0]) * 111200, (pts[:, 1] - p[1]) * 111200 * math.cos(math.radians(p[0])))


def red(etapas):
    """Las líneas de las etapas, unidas donde casi se tocan."""
    g, puntas = defaultdict(dict), []
    for e in etapas:
        for linea in e["geometry"]["coordinates"]:
            q = [(round(c[1], 6), round(c[0], 6)) for c in linea]
            for a, b in zip(q, q[1:]):
                if a != b:
                    g[a][b] = g[b][a] = metros(a, b)
            puntas += [q[0], q[-1]]
    nodos = [n for n in g]
    pts = np.array(nodos)
    for p in puntas:
        d = lejos(pts, p)
        for i in np.where(d < 60)[0]:
            if nodos[i] != p:
                g[p][nodos[i]] = g[nodos[i]][p] = max(0.1, float(d[i]) * 1.5)
    return g, nodos, pts


def camino(g, a, b):
    """El más corto por la red."""
    hasta, previo, cola = {a: 0}, {}, [(0, a)]
    while cola:
        d, n = heapq.heappop(cola)
        if n == b:
            break
        if d > hasta[n]:
            continue
        for m, w in g[n].items():
            if d + w < hasta.get(m, 1e18):
                hasta[m], previo[m] = d + w, n
                heapq.heappush(cola, (d + w, m))
    out = [b]
    while out[-1] != a:
        out.append(previo[out[-1]])
    return out[::-1]


def simple(l, fino=FINO):
    """Quita los puntos que no cambian el dibujo en más de `fino` metros."""
    k = math.cos(math.radians(l[0][0]))
    xy = np.array([((p[1] - l[0][1]) * 111200 * k, (p[0] - l[0][0]) * 111200) for p in l])
    quedan, pila = {0, len(l) - 1}, [(0, len(l) - 1)]
    while pila:
        a, b = pila.pop()
        if b - a < 2:
            continue
        v, w = xy[b] - xy[a], xy[a + 1 : b] - xy[a]
        n = float(v @ v)
        t = np.clip(w @ v / n, 0, 1) if n else np.zeros(len(w))
        d = np.hypot(*(w - t[:, None] * v).T)
        i = int(d.argmax())
        if d[i] > fino:
            quedan.add(a + 1 + i)
            pila += [(a, a + 1 + i), (a + 1 + i, b)]
    return [[round(l[i][0], 5), round(l[i][1], 5)] for i in sorted(quedan)]


geo = json.loads(Path(sys.argv[1]).read_text(encoding="utf8"))
rutas = json.loads(RUTAS.read_text(encoding="utf8"))
capas = {}
for r in rutas:
    v = geo[r["id"]]
    if r["id"] == "mulhacen" and metros(v["legs"][-1][-1], v["stops"][-1]) > 100:
        v["legs"][-1].append(v["stops"][-1])  # se quedaba a 740 m de la cima
    if r["id"] in CAMINOS:
        etapas = []
        for capa, cual, que in CAMINOS[r["id"]]:
            if capa not in capas:
                with urllib.request.urlopen(urllib.request.Request(IGN + capa, headers={"User-Agent": "rutas-relieve/1.0"}), timeout=90) as x:
                    capas[capa] = json.load(x)["features"]
            etapas += [e for e in capas[capa] if e["properties"]["id_camino"] == cual and (que is None or e["properties"]["id_etapa"] in que)]
        g, nodos, pts = red(etapas)
        # La parada, donde el camino pasa más cerca.
        paradas = [nodos[int(lejos(pts, s).argmin())] for s in v["stops"]]
        v["legs"] = [simple(camino(g, a, b)) for a, b in zip(paradas, paradas[1:])]
        v["stops"] = [l[0] for l in v["legs"]] + [v["legs"][-1][-1]]
    v["legKm"] = [round(sum(metros(a, b) for a, b in zip(l, l[1:])) / 1000, 2) for l in v["legs"]]
    r["legs"] = [simple(l, APP) for l in v["legs"]]
    print(r["id"], sum(map(len, v["legs"])), "puntos;", ", ".join(f"{r['stops'][i + 1][1] - r['stops'][i][1]:.1f}={k:.1f}" for i, k in enumerate(v["legKm"])), flush=True)
SALIDA.write_text("{\n" + ",\n".join(f'"{k}":{json.dumps(v, separators=(",", ":"))}' for k, v in geo.items()) + "\n}\n", encoding="utf8", newline="\n")
RUTAS.write_text("[\n" + ",\n".join(json.dumps(r, ensure_ascii=False, separators=(",", ":")) for r in rutas) + "\n]\n", encoding="utf8", newline="\n")
