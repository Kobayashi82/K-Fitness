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
from PIL import Image

RAIZ = Path(__file__).resolve().parent.parent
IGN = "https://servicios.idee.es/wcs-inspire/mdt?service=WCS&request=GetCoverage&version=2.0.1&coverageId=Elevacion4258_25&format=image/tiff"
ANCHO = 2400  # píxeles
TROZO = 0.12  # grados que se piden de una vez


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


def terreno(a, b, c, d):
    filas = []
    for i in range(math.ceil((c - a) / TROZO)):
        hi, fila = c - i * TROZO, []
        lo = max(a, hi - TROZO)
        for j in range(math.ceil((d - b) / TROZO)):
            iz = b + j * TROZO
            de = min(d, iz + TROZO)
            q = urllib.request.Request(f"{IGN}&subset=Lat({lo:.6f},{hi:.6f})&subset=Long({iz:.6f},{de:.6f})", headers={"User-Agent": "rutas-relieve/1.0"})
            with urllib.request.urlopen(q, timeout=90) as x:
                g = Image.open(io.BytesIO(x.read())).convert("F")
            w, h = round((de - iz) / TROZO * 480), round((hi - lo) / TROZO * 480)
            fila.append(np.array(g.resize((w, h), Image.BICUBIC)))
            time.sleep(0.3)
        filas.append(np.hstack(fila))
    return np.vstack(filas).clip(0, 3600)


def sombras(h, m):
    """`m`, metros por píxel."""
    gy, gx = np.gradient(h, m)
    pend, cara = np.arctan(1.5 * np.hypot(gx, gy)), np.arctan2(gy, -gx)

    def sol(az, alto):
        z, a = math.radians(90 - alto), math.radians(360 - az + 90)
        return math.cos(z) * np.cos(pend) + math.sin(z) * np.sin(pend) * np.cos(a - cara)

    d = 0.62 * (sol(315, 42) - math.sin(math.radians(42))) + 0.2 * (sol(270, 50) - math.sin(math.radians(50))) + 0.18 * (sol(0, 50) - math.sin(math.radians(50)))
    lo, hi = np.percentile(h, 1), np.percentile(h, 99.5)
    alto = ((h - lo) / (hi - lo)).clip(0, 1)
    v = d * 0.95 + (alto - 0.45) * 0.2  # cuanto más alto, más claro
    grad = np.hypot(gx, gy) * m + 1e-3
    for cada, fuerza in ((100, 0.05), (500, 0.1)):
        lejos = np.abs(h / cada - np.round(h / cada)) * cada / grad  # píxeles hasta la curva de nivel
        v = v + fuerza * (1.2 - lejos).clip(0, 1) * (grad > 0.2)
    return (127.5 + 127.5 * np.where(v < 0, v.clip(-0.62, 0), (v * 0.75).clip(0, 0.42))).round().astype(np.uint8)


rutas = {r["id"]: r for r in json.loads((RAIZ / "core/src/rutas.json").read_text(encoding="utf8"))}
sitios = RAIZ / "ui/src/mapas.json"
todos = json.loads(sitios.read_text(encoding="utf8")) if sitios.exists() else {}
for ruta in sys.argv[1:]:
    a, b, c, d, k = zona(rutas[ruta])
    h = terreno(a, b, c, d)
    alto = round(ANCHO * (c - a) / ((d - b) * k))
    h = np.array(Image.fromarray(h.astype(np.float32)).resize((ANCHO, alto), Image.BICUBIC))
    destino = RAIZ / f"ui/public/mapas/{ruta}.webp"
    destino.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(sombras(h, (c - a) * 111200 / alto), "L").convert("RGB").save(destino, quality=62, method=6)
    todos[ruta] = [round(v, 5) for v in (a, b, c, d)]
    print(ruta, f"{ANCHO}x{alto}", f"{destino.stat().st_size / 1024:.0f} KB", f"{h.min():.0f}-{h.max():.0f} m", todos[ruta], flush=True)
sitios.write_text(json.dumps(todos, indent=1) + "\n", encoding="utf8", newline="\n")
