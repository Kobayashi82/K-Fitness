"""Los mapas de las rutas para verlos sin internet -> bin/mapas/{satelite,topografico,calles}.mbtiles

    python scripts/mapas.py --cuenta      # cuántas imágenes son, sin bajar nada
    python scripts/mapas.py [satelite …]  # baja lo que falte; se puede cortar y seguir

Del Instituto Geográfico Nacional, sin clave ni condiciones: satélite y calles CC BY 4.0 scne.es, topográfico CC BY 4.0
ign.es. De cada ruta, el recuadro entero con poco detalle, y con mucho, solo una franja a los lados del camino.
"""
import json
import math
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from relieve_mapa import RAIZ, zona

VISTAS = {"satelite": ("pnoa-ma", "OI.OrthoimageCoverage"), "topografico": ("mapa-raster", "MTN"), "calles": ("ign-base", "IGNBaseTodo")}
FRANJA = {11: 20, 12: 10, 13: 6, 14: 4, 15: 2, 16: 1, 17: 0.7}  # km a cada lado, en cada nivel
CERCA = {"alpujarra", "granada", "costa", "mulhacen"}  # las de casa, hasta el 17; las demás, hasta el 16 (igual que FINO en ui/src/Mapa.tsx)
TANDA = 150


def xy(la, lo, z):
    n = 2**z
    return (lo + 180) / 360 * n, (1 - math.asinh(math.tan(math.radians(la))) / math.pi) / 2 * n


def imagenes(id, r):
    s, o, n, e, _ = zona(r)
    hay = set()
    # El recuadro, hasta que en él quepan unas 16 a lo ancho: el doble de lo que se ve de una vez.
    z = 7
    while True:
        (x0, y0), (x1, y1) = xy(n, o, z), xy(s, e, z)
        hay |= {(z, x, y) for x in range(int(x0), int(x1) + 1) for y in range(int(y0), int(y1) + 1)}
        if x1 - x0 > 9:
            break
        z += 1
    pts = [p for l in r["legs"] for p in l]
    for z, km in FRANJA.items():
        if z == 17 and id not in CERCA:
            continue
        for a, b in zip(pts, pts[1:]):
            (ax, ay), (bx, by) = xy(*a, z), xy(*b, z)
            m = km * 1000 / (40075017 * math.cos(math.radians(a[0])) / 2**z)
            for i in range(pasos := int(max(abs(ax - bx), abs(ay - by)) * 4) + 1):
                x, y = ax + (bx - ax) * i / pasos, ay + (by - ay) * i / pasos
                hay |= {(z, i, j) for i in range(int(x - m), int(x + m) + 1) for j in range(int(y - m), int(y + m) + 1)}
    return hay


def baja(vista, todas):
    capa, nombre = VISTAS[vista]
    sitio = RAIZ / "bin" / "mapas"
    sitio.mkdir(parents=True, exist_ok=True)
    db = sqlite3.connect(sitio / f"{vista}.mbtiles")
    db.executescript("""CREATE TABLE IF NOT EXISTS metadata(name TEXT PRIMARY KEY, value TEXT);
        CREATE TABLE IF NOT EXISTS tiles(zoom_level INTEGER, tile_column INTEGER, tile_row INTEGER, tile_data BLOB, PRIMARY KEY(zoom_level, tile_column, tile_row));""")
    db.executemany("INSERT OR REPLACE INTO metadata VALUES(?,?)", [("name", vista), ("format", "jpg"), ("attribution", "CC BY 4.0 " + ("ign.es" if vista == "topografico" else "scne.es"))])
    # En MBTiles las filas se cuentan desde abajo.
    tengo = {(z, x, 2**z - 1 - y) for z, x, y in db.execute("SELECT zoom_level, tile_column, tile_row FROM tiles")}
    faltan = sorted(todas - tengo)
    print(f"{vista}: {len(tengo & todas)} ya están, faltan {len(faltan)}", flush=True)
    peso, malas, t0 = 0, 0, time.time()
    for i in range(0, len(faltan), TANDA):
        with tempfile.TemporaryDirectory() as tmp:
            tanda = faltan[i : i + TANDA]
            conf = "".join(
                f'url = "https://www.ign.es/wmts/{capa}?layer={nombre}&style=default&tilematrixset=GoogleMapsCompatible&Service=WMTS&Request=GetTile&Version=1.0.0&Format=image/jpeg&TileMatrix={z}&TileCol={x}&TileRow={y}"\noutput = "{Path(tmp).as_posix()}/{z}_{x}_{y}"\n'
                for z, x, y in tanda
            )
            r = subprocess.run(["curl", "-sS", "--fail", "--parallel", "--parallel-max", "3", "--retry", "3", "--max-time", "60", "-w", "%{http_code}\\n", "-K", "-"], input=conf, capture_output=True, text=True)
            if {"403", "429"} & set(r.stdout.split()):
                sys.exit("El IGN ha dicho que no: se para aquí. " + r.stderr[-300:])
            for z, x, y in tanda:
                f = Path(tmp, f"{z}_{x}_{y}")
                d = f.read_bytes() if f.exists() else b""
                if d[:2] == b"\xff\xd8" and d[-2:] == b"\xff\xd9":
                    db.execute("INSERT OR REPLACE INTO tiles VALUES(?,?,?,?)", (z, x, 2**z - 1 - y, d))
                    peso += len(d)
                else:
                    malas += 1
            db.commit()
        if malas > 300:
            sys.exit(f"Demasiados fallos. {r.stderr[-300:]}")
        print(f"{vista}: {min(i + TANDA, len(faltan))} de {len(faltan)}, {peso / 1e6:.0f} MB, {malas} fallos, {time.time() - t0:.0f} s", flush=True)
    db.close()


if __name__ == "__main__":
    rutas = json.loads((RAIZ / "scripts/routes-geo.json").read_text("utf-8"))
    todas = set()
    for id, r in rutas.items():
        s = imagenes(id, r)
        todas |= s
        if "--cuenta" in sys.argv:
            print(id, len(s), {z: sum(t[0] == z for t in s) for z in range(7, 18)})
    print(len(todas), "imágenes por vista", flush=True)
    if "--cuenta" not in sys.argv:
        for v in sys.argv[1:] or VISTAS:
            baja(v, todas)
