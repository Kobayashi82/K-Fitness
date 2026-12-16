"""El relieve de fondo del mapa de una ruta -> ui/public/mapas/<ruta>.webp y su sitio en ui/src/mapas.json.

    python scripts/relieve_mapa.py alpujarra

Luces y sombras del modelo del terreno de 25 m del Instituto Geográfico Nacional, CC BY 4.0 scne.es. La imagen va en
grises: se mezcla con el color del tema (`mix-blend-mode: hard-light`), y el gris medio lo deja igual.
"""
import io
import json
import math
import sys
import time
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

RAIZ = Path(__file__).resolve().parent.parent
IGN = "https://servicios.idee.es/wcs-inspire/mdt?service=WCS&request=GetCoverage&version=2.0.1&coverageId=Elevacion4258_25&format=image/tiff"
ANCHO = 2400  # píxeles
LADO = 500  # píxeles de cada trozo que se pide


def zona(r):
    """Lo que se ve con el mapa entero, en el PC y en el móvil (igual que `plano` en ui/src/Mapa.tsx), y algo más."""
    pts = [p for l in r["legs"] for p in l]
    la, lo = [p[0] for p in pts], [p[1] for p in pts]
    k = math.cos((min(la) + max(la)) / 2 * math.pi / 180)
    x0, x1, y0, y1 = min(lo) * k, max(lo) * k, min(la), max(la)
    cajas = []
    for alto in (560, 900):
        s = min(840 / (x1 - x0), (alto - 160) / (y1 - y0))
        h = max(380, (y1 - y0) * s + 160)
        mx, my = (1000 / s - (x1 - x0)) / 2, (h / s - (y1 - y0)) / 2
        cajas.append((y0 - my, (x0 - mx) / k, y1 + my, (x1 + mx) / k))
    a, b, c, d = (f(x[i] for x in cajas) for i, f in enumerate((min, min, max, max)))
    # A los lados sobra: si la ventana es baja, se ve más ancho.
    return a - (c - a) * 0.04, b - (d - b) * 0.3, c + (c - a) * 0.04, d + (d - b) * 0.3, k


def terreno(a, b, c, d, k):
    """Alturas de la zona, ya reducidas a lo que hace falta: las rutas largas no necesitan 25 m."""
    fino = (d - b) * k / ANCHO  # grados de latitud por píxel de la imagen
    entero = fino * 111200 < 20
    # El servicio reduce quitando filas, sin suavizar: se pide al doble y se promedia aquí.
    paso = 25 / 111200 if entero else max(25 / 111200, fino / 2)
    alto, ancho = math.ceil((c - a) / paso / LADO), math.ceil((d - b) * k / paso / LADO)
    filas = []
    for i in range(alto):
        fila = []
        for j in range(ancho):
            ar, ab = c - (c - a) * i / alto, c - (c - a) * (i + 1) / alto
            iz, de = b + (d - b) * j / ancho, b + (d - b) * (j + 1) / ancho
            q = urllib.request.Request(f"{IGN}&subset=Lat({ab:.6f},{ar:.6f})&subset=Long({iz:.6f},{de:.6f})" + ("" if entero else f"&SCALESIZE=Long({LADO}),Lat({LADO})"), headers={"User-Agent": "rutas-relieve/1.0"})
            for intento in range(4):
                try:
                    with urllib.request.urlopen(q, timeout=90) as x:
                        g = np.array(Image.open(io.BytesIO(x.read()))).astype(np.float32)
                    break
                except OSError:
                    if intento == 3:
                        raise
                    time.sleep(5)
            fila.append(np.array(Image.fromarray(g).resize((LADO, LADO), Image.BICUBIC)) if entero else g)
            time.sleep(0.3)
        filas.append(np.hstack(fila))
    h = np.vstack(filas).clip(-1, 3600)
    return h if entero else np.array(Image.fromarray(h).resize((h.shape[1] // 2, h.shape[0] // 2), Image.BOX))


def portugal(h, a, b, c, d):
    """El IGN no tiene el terreno de Portugal, que saldría como mar: ese hueco, del Copernicus DEM GLO-90 (© DLR e.V. 2010-2014 y
    © Airbus Defence and Space GmbH 2014-2018, de COPERNICUS por la Unión Europea y la ESA)."""
    lat = c - (c - a) * (np.arange(h.shape[0]) + 0.5) / h.shape[0]
    lon = b + (d - b) * (np.arange(h.shape[1]) + 0.5) / h.shape[1]
    otro = np.zeros_like(h)
    for sur in range(math.floor(a), 42 + 1):
        for oeste in range(-9, math.floor(d) + 1):
            n = f"Copernicus_DSM_COG_30_N{sur}_00_W{-oeste:03}_00_DEM"
            with urllib.request.urlopen(f"https://copernicus-dem-90m.s3.amazonaws.com/{n}/{n}.tif", timeout=90) as x:
                g = np.array(Image.open(io.BytesIO(x.read())))
            i, j = np.where((lat >= sur) & (lat < sur + 1))[0], np.where((lon >= oeste) & (lon < oeste + 1))[0]
            fi, co = ((sur + 1 - lat[i]) * g.shape[0]).astype(int).clip(0, g.shape[0] - 1), ((lon[j] - oeste) * g.shape[1]).astype(int).clip(0, g.shape[1] - 1)
            otro[np.ix_(i, j)] = g[np.ix_(fi, co)]
    # El hueco y un poco más: el borde del IGN viene mezclado con él.
    hueco = np.array(Image.fromarray((h <= 0.3).astype(np.uint8)).filter(ImageFilter.MaxFilter(9))) > 0
    return np.where(hueco & (lat < 42.2)[:, None], otro, h)


def sombras(h, m):
    """`m`, metros por píxel."""
    mar = h <= 0.3
    gy, gx = np.gradient(h, m)
    pend, cara = np.arctan(1.5 * max(1, m / 11) ** 0.45 * np.hypot(gx, gy)), np.arctan2(gy, -gx)

    def sol(az, alto):
        z, a = math.radians(90 - alto), math.radians(360 - az + 90)
        return math.cos(z) * np.cos(pend) + math.sin(z) * np.sin(pend) * np.cos(a - cara)

    d = 0.62 * (sol(315, 42) - math.sin(math.radians(42))) + 0.2 * (sol(270, 50) - math.sin(math.radians(50))) + 0.18 * (sol(0, 50) - math.sin(math.radians(50)))
    lo, hi = np.percentile(h, 1), np.percentile(h, 99.5)
    alto = ((h - lo) / (hi - lo)).clip(0, 1)
    v = d * 0.95 + (alto - 0.45) * 0.2  # cuanto más alto, más claro
    grad = np.hypot(gx, gy) * m + 1e-3
    for cada, fuerza in ((100, 0.05 if m < 25 else 0), (500, 0.1 if m < 45 else 0)):
        lejos = np.abs(h / cada - np.round(h / cada)) * cada / grad  # píxeles hasta la curva de nivel
        v = v + fuerza * (1.2 - lejos).clip(0, 1) * (grad > 0.2)
    v = np.where(mar, -0.3, v)  # el mar, liso y más oscuro
    return (127.5 + 127.5 * np.where(v < 0, v.clip(-0.62, 0), (v * 0.75).clip(0, 0.42))).round().astype(np.uint8)


if __name__ == "__main__":
    rutas = {r["id"]: r for r in json.loads((RAIZ / "core/src/rutas.json").read_text(encoding="utf8"))}
    sitios = RAIZ / "ui/src/mapas.json"
    todos = json.loads(sitios.read_text(encoding="utf8")) if sitios.exists() else {}
    for ruta in sys.argv[1:]:
        a, b, c, d, k = zona(rutas[ruta])
        h = terreno(a, b, c, d, k)
        alto = round(ANCHO * (c - a) / ((d - b) * k))
        h = np.array(Image.fromarray(h.astype(np.float32)).resize((ANCHO, alto), Image.BICUBIC))
        if ruta == "portugues":
            h = portugal(h, a, b, c, d)
        destino = RAIZ / f"ui/public/mapas/{ruta}.webp"
        destino.parent.mkdir(parents=True, exist_ok=True)
        Image.fromarray(sombras(h, (c - a) * 111200 / alto), "L").convert("RGB").save(destino, quality=62, method=6)
        todos[ruta] = [round(v, 5) for v in (a, b, c, d)]
        print(ruta, f"{ANCHO}x{alto}", f"{destino.stat().st_size / 1024:.0f} KB", f"{h.min():.0f}-{h.max():.0f} m", todos[ruta], flush=True)
    sitios.write_text(json.dumps(todos, indent=1) + "\n", encoding="utf8", newline="\n")
