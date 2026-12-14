"""Alturas y pueblos de las rutas (core/src/rutas.json) -> core/src/relieve.json. Se hace una vez; la app no usa internet.

    python scripts/alturas.py ES.zip

ES.zip son los lugares de España de GeoNames: https://download.geonames.org/export/dump/ES.zip (3 MB).
Alturas: EU-DEM (Copernicus), por opentopodata.org. Lugares: GeoNames, CC BY 4.0.
Las paradas de rutas.json no se tocan: las comparte Weight Tracker.
"""
import json
import math
import sys
import time
import urllib.request
import zipfile
from pathlib import Path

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


def pide(url, datos=None):
    r = urllib.request.Request(url, data=datos, headers={"User-Agent": "rutas-relieve/1.0", "Content-Type": "application/json" if datos and datos[:1] == b"{" else "application/x-www-form-urlencoded"})
    with urllib.request.urlopen(r, timeout=45) as x:
        return json.load(x)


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


def alturas(puntos):
    out = []
    for i in range(0, len(puntos), 100):
        loc = "|".join(f"{p[0]:.6f},{p[1]:.6f}" for p in puntos[i : i + 100])
        r = pide("https://api.opentopodata.org/v1/eudem25m", json.dumps({"locations": loc, "interpolation": "bilinear"}).encode())
        out += [x["elevation"] or 0 for x in r["results"]]  # sin dato: el mar
        time.sleep(1.2)
    return out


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
LUGARES = []
with zipfile.ZipFile(sys.argv[1]) as z, z.open("ES.txt") as f:
    for linea in f:
        c = linea.decode("utf8").rstrip("\n").split("\t")
        # Poblaciones, cortijos, puertos, ermitas y parajes.
        if c[6] == "P" or c[7] in ("FRM", "FRMT", "PASS", "CH", "MSTY", "LCTY", "HSE", "HSEC", "RUIN", "CSTL", "BDG"):
            LUGARES.append((c[1], float(c[4]), float(c[5]), c[7], int(c[14] or 0)))
res = json.loads(SALIDA.read_text(encoding="utf8")) if SALIDA.exists() else {}
for r in json.loads((CORE / "rutas.json").read_text(encoding="utf8")):
    pts = con_km(r)
    # Las alturas ya bajadas no se vuelven a pedir: para repetirlas, borrar el archivo.
    h = [x for _, x in res[r["id"]]["heights"]] if r["id"] in res else alturas([p for _, p in pts])
    assert len(h) == len(pts) and all(x is not None for x in h), r["id"]
    sitios = DE_OSM.get(r["id"]) or pueblos(r, pts)
    res[r["id"]] = {"heights": [[round(k, 3), round(x)] for (k, _), x in zip(pts, h)], "places": sitios}
    SALIDA.write_text("{\n" + ",\n".join(f'"{k}":{json.dumps(v, ensure_ascii=False, separators=(",", ":"))}' for k, v in res.items()) + "\n}\n", encoding="utf8", newline="\n")
    paradas = sorted([s[1] for s in r["stops"]] + [k for _, k in sitios])
    print(r["id"], f"{min(h):.0f}-{max(h):.0f} m; tramo más largo, {max(b - a for a, b in zip(paradas, paradas[1:])):.1f} km; {len(sitios)}:", ", ".join(f"{n} {k}" for n, k in sitios), flush=True)
