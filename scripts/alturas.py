"""Alturas y pueblos de las rutas (core/src/rutas.json) -> core/src/relieve.json. Se hace una vez; la app no usa internet.

    python scripts/alturas.py alturas routes-geo.json     las alturas, por el trazado sin simplificar de Weight Tracker
    python scripts/alturas.py pueblos ES.zip              los pueblos por los que se pasa

ES.zip son los lugares de España de GeoNames: https://download.geonames.org/export/dump/ES.zip (3 MB).
Alturas: modelo del terreno de 25 m del Instituto Geográfico Nacional, CC BY 4.0 scne.es. Lugares: GeoNames, CC BY 4.0.
Antes eran de EU-DEM: 4 a 9 m de error medio en las rutas de Granada, frente a las del IGN (2026-12-16).
Las paradas de rutas.json no se tocan: las comparte Weight Tracker.
"""
import io
import json
import math
import sys
import time
import urllib.request
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image

CORE = Path(__file__).resolve().parent.parent / "core/src"
CERCA = 500  # metros del camino a los que se da un pueblo por pasado
PUEBLOS = ("PPLC", "PPLA", "PPLA2", "PPLA3", "PPL", "PPLL")


# Estos salieron antes de © OpenStreetMap, más completos.
DE_OSM = {
    "alpujarra": [("Las Cañadillas", 14.4), ("Atalbéitar", 31.1), ("Los Llanos", 35.4), ("Las Balsas", 39.1), ("El Tejarillo", 41.8)],
    "granada": [("El Tejar", 3.4), ("Talará", 12.3), ("Acequias", 14.6), ("Marchena", 20.9), ("El Puntal", 28.4), ("El Jurado", 32.2), ("Villa de Otura", 36.0), ("Armilla", 42.9)],
    "costa": [("Las Barreras", 6.2), ("Órgiva", 7.8), ("Barranco del Muerto", 13.5), ("Los Hoyos", 20.3), ("Bernardilla", 34.9)],
}
REPETIDOS = {"Puertomarín"}  # otra forma de escribir una parada


def metros(a, b):
    return math.hypot((b[0] - a[0]) * 111200, (b[1] - a[1]) * 111200 * math.cos(math.radians(a[0])))


def con_km(r):
    """Cada punto del trazado con su kilómetro, repartido entre paradas como en el mapa."""
    out = []
    for i, leg in enumerate(r["legs"]):
        de, al = r["stops"][i][1], r["stops"][i + 1][1]
        d = [0.0]
        for a, b in zip(leg, leg[1:]):
            d.append(d[-1] + metros(a, b))
        out += [(de + (al - de) * x / (d[-1] or 1), p) for x, p in list(zip(d, leg))[1 if i else 0 :]]
    return out


IGN = "https://servicios.idee.es/wcs-inspire/mdt?service=WCS&request=GetCoverage&version=2.0.1&coverageId=Elevacion4258_25&format=image/tiff"


def trozo(pts):
    """Altura en cada punto de un trozo corto del camino, entre las cuatro casillas de alrededor."""
    m = 0.003
    a, b = min(p[0] for p in pts) - m, max(p[0] for p in pts) + m
    c, d = min(p[1] for p in pts) - m, max(p[1] for p in pts) + m
    q = urllib.request.Request(f"{IGN}&subset=Lat({a:.5f},{b:.5f})&subset=Long({c:.5f},{d:.5f})", headers={"User-Agent": "rutas-relieve/1.0"})
    with urllib.request.urlopen(q, timeout=60) as x:
        g = np.array(Image.open(io.BytesIO(x.read()))).astype(float)
    time.sleep(0.4)
    h, w = g.shape
    out = []
    for la, lo in pts:
        y = min(max((b - la) / (b - a) * h - 0.5, 0), h - 1.001)
        x = min(max((lo - c) / (d - c) * w - 0.5, 0), w - 1.001)
        i, j = int(y), int(x)
        out.append(float((g[i, j] * (1 - x + j) + g[i, j + 1] * (x - j)) * (1 - y + i) + (g[i + 1, j] * (1 - x + j) + g[i + 1, j + 1] * (x - j)) * (y - i)))
    return [max(0, v) for v in out]  # sin dato: el mar


def perfil(pts, largo):
    """(kilómetro, altura) cada 50 m, y solo los puntos que hacen falta para no desviarse más de 2 m."""
    ks = [k / 20 for k in range(int(largo * 20) + 1)]
    if largo - ks[-1] > 0.001:
        ks.append(largo)
    km = [k for k, _ in pts]
    xy = list(zip(np.interp(ks, km, [p[0] for _, p in pts]), np.interp(ks, km, [p[1] for _, p in pts])))
    h, i = [], 0
    while i < len(xy):
        j = i + 1
        while j < len(xy) and all(max(p[e] for p in xy[i : j + 1]) - min(p[e] for p in xy[i : j + 1]) < 0.09 for e in (0, 1)):
            j += 1
        h += trozo(xy[i:j])
        i = j
    quedan, pila = {0, len(ks) - 1}, [(0, len(ks) - 1)]
    while pila:
        a, b = pila.pop()
        lejos, n = max(((abs(h[n] - (h[a] + (h[b] - h[a]) * (ks[n] - ks[a]) / (ks[b] - ks[a]))), n) for n in range(a + 1, b)), default=(0, 0))
        if lejos > 2:
            quedan.add(n)
            pila += [(a, n), (n, b)]
    return [[ks[n], round(h[n])] for n in sorted(quedan)]


def cerca(p, pts):
    """Metros hasta el camino, y el kilómetro en que se pasa más cerca."""
    k = math.cos(math.radians(p[0]))
    xy = lambda q: ((q[1] - p[1]) * 111200 * k, (q[0] - p[0]) * 111200)
    mejor = (1e9, 0)
    for (ka, a), (kb, b) in zip(pts, pts[1:]):
        (ax, ay), (bx, by) = xy(a), xy(b)
        l = (bx - ax) ** 2 + (by - ay) ** 2
        t = max(0, min(1, -(ax * (bx - ax) + ay * (by - ay)) / l)) if l else 0
        mejor = min(mejor, (math.hypot(ax + t * (bx - ax), ay + t * (by - ay)), ka + t * (kb - ka)))
    return mejor


def pueblos(r, pts):
    la, lo = [p[0] for _, p in pts], [p[1] for _, p in pts]
    cand = []
    for nombre, lat, lon, clase, gente in LUGARES:
        if not (min(la) - 0.01 < lat < max(la) + 0.01 and min(lo) - 0.01 < lon < max(lo) + 0.01):
            continue
        # Un pueblo se da por pasado desde más lejos que un cortijo o un paraje.
        if nombre in REPETIDOS:
            continue
        o = 0 if clase.startswith("PPLA") or gente > 0 else 1 if clase in PUEBLOS else 2
        d, km = cerca((lat, lon), pts)
        if d <= (800 if o == 0 else CERCA if o == 1 else 250):
            cand.append((o, -gente, d, nombre, km))
    # Primero los más grandes, sin amontonarlos ni repetir las paradas.
    sitios = [(s[0], s[1]) for s in r["stops"]]
    out = []
    for o, _, _, nombre, km in sorted(cand):
        # Los parajes, solo donde no hay nada en un buen trecho.
        if all(abs(km - k) >= (1.5 if o <= 1 else 2.5) and nombre.lower() not in n.lower() and n.lower() not in nombre.lower() for n, k in sitios):
            sitios.append((nombre, km))
            out.append([nombre, round(km, 1)])
    return sorted(out, key=lambda x: x[1])


SALIDA = CORE / "relieve.json"
que, archivo = sys.argv[1:]
LUGARES = []
if que == "pueblos":
    with zipfile.ZipFile(archivo) as z, z.open("ES.txt") as f:
        for linea in f:
            c = linea.decode("utf8").rstrip("\n").split("\t")
            # Poblaciones, cortijos, puertos, ermitas y parajes.
            if c[6] == "P" or c[7] in ("FRM", "FRMT", "PASS", "CH", "MSTY", "LCTY", "HSE", "HSEC", "RUIN", "CSTL", "BDG"):
                LUGARES.append((c[1], float(c[4]), float(c[5]), c[7], int(c[14] or 0)))
GEO = json.loads(Path(archivo).read_text(encoding="utf8")) if que == "alturas" else {}
res = json.loads(SALIDA.read_text(encoding="utf8"))
for r in json.loads((CORE / "rutas.json").read_text(encoding="utf8")):
    v = res.setdefault(r["id"], {"heights": [], "places": []})
    if que == "alturas":
        v["heights"] = perfil(con_km({"legs": GEO[r["id"]]["legs"], "stops": r["stops"]}), r["stops"][-1][1])
        h = [x for _, x in v["heights"]]
        print(r["id"], f"{min(h)}-{max(h)} m, {len(h)} puntos", flush=True)
    else:
        v["places"] = DE_OSM.get(r["id"]) or pueblos(r, con_km(r))
        paradas = sorted([s[1] for s in r["stops"]] + [k for _, k in v["places"]])
        print(r["id"], f"tramo más largo, {max(b - a for a, b in zip(paradas, paradas[1:])):.1f} km; {len(v['places'])}:", ", ".join(f"{n} {k}" for n, k in v["places"]), flush=True)
    SALIDA.write_text("{\n" + ",\n".join(f'"{k}":{json.dumps(v, ensure_ascii=False, separators=(",", ":"))}' for k, v in res.items()) + "\n}\n", encoding="utf8", newline="\n")
