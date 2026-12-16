"""Prepara el cuerpo del muñeco: ui/src/figura/cuerpo.bin (malla, huesos y pesos).

Parte de la malla base de MakeHuman (CC0, makehumancommunity.org) y le da forma de maniquí: cara lisa, pelo corto, camiseta y
pantalón ceñidos, zapatillas y, aparte, los pies descalzos. Solo hace falta si se cambia el cuerpo:

  pip install numpy scipy trimesh embreex fast-simplification scikit-image
  python scripts/cuerpo.py [carpeta donde guardar lo que baja de MakeHuman, unos 4 MB]

Ejes: x hacia delante, y hacia arriba, z hacia su derecha. En metros, con el suelo en y=0 (la suela de las zapatillas).
"""
import json
import struct
import sys
import tempfile
import urllib.request
from pathlib import Path

import fast_simplification
import numpy as np
import scipy.ndimage as nd
import scipy.sparse as sp
import trimesh
from skimage import measure

RAIZ = Path(__file__).resolve().parent.parent
BAJADO = Path(sys.argv[1] if len(sys.argv) > 1 else tempfile.gettempdir() + "/makehuman")
URL = "https://raw.githubusercontent.com/makehumancommunity/makehuman/master/makehuman/data/"
SUELA = 0.016


def archivo(ruta):
    BAJADO.mkdir(parents=True, exist_ok=True)
    f = BAJADO / Path(ruta).name
    if not f.exists():
        urllib.request.urlretrieve(URL + ruta, f)
    return f


# ---------- Malla base y proporciones ----------
V, caras, grupo, g = [], [], [], ""
for l in archivo("3dobjs/base.obj").read_text().splitlines():
    if l.startswith("v "):
        V.append([float(x) for x in l.split()[1:4]])
    elif l.startswith("g "):
        g = l.split()[1]
    elif l.startswith("f "):
        caras.append([int(x.split("/")[0]) - 1 for x in l.split()[1:]])
        grupo.append(g)
V = np.array(V)
for nombre, k in {"caucasian-male-young": 1, "universal-male-young-maxmuscle-averageweight": 0.55, "universal-male-young-averagemuscle-averageweight": 0.45,
                  "proportions/male-young-maxmuscle-averageweight-idealproportions": 0.4}.items():
    for l in archivo(f"targets/macrodetails/{nombre}.target").read_text().splitlines():
        if l.strip() and l[0] != "#":
            i, *d = l.split()
            V[int(i)] += k * np.array(d, float)
V = np.stack([V[:, 2], V[:, 1], -V[:, 0]], 1) / 10
cuerpo = {i for c, g in zip(caras, grupo) if g == "body" for i in c}
V[:, 1] += SUELA - V[sorted(cuerpo), 1].min()
F = np.array([t for c, g in zip(caras, grupo) if g == "body" for t in ((c[0], c[1], c[2]), (c[0], c[2], c[3]))])

# ---------- Huesos ----------
esq = json.loads(archivo("rigs/default.mhskel").read_text())
pesos = json.loads(archivo("rigs/default_weights.mhw").read_text())["weights"]
J = {k: V[v].mean(0) for k, v in esq["joints"].items()}
cab = lambda b: J[b + "____head"]
cola = lambda b: J[b + "____tail"]
DEDOS = ("indice", "medio", "anular", "menique")
# nombre, padre, dónde empieza, huesos de MakeHuman que se le suman. Los pares, con «D» (derecha, z+) e «I» (izquierda).
HUESOS = [("cadera", None, (cab("upperleg01.R") + cab("upperleg01.L")) / 2, ["root", "pelvis.L", "pelvis.R"]), ("lumbar", "cadera", cab("spine04") * [1, 0, 1] + cab("spine05") * [0, 0.5, 0] + cab("spine04") * [0, 0.5, 0], ["spine05", "spine04"]),
          ("dorsal", "lumbar", cab("spine02"), ["spine03", "spine02"]), ("pecho", "dorsal", cab("spine01"), ["spine01", "breast.L", "breast.R"]),
          ("cuello", "pecho", cab("neck01"), ["neck01", "neck02"]), ("cabeza", "cuello", cab("head") * [0.6, 1, 1], ["neck03", "head"])]
for m, s in (("D", "R"), ("I", "L")):
    b = lambda n: f"{n}.{s}"
    HUESOS += [(n + m, p + (m if p not in ("pecho", "cadera") else ""), o, [b(x) for x in q]) for n, p, o, q in (
        ("hombro", "pecho", cab(b("clavicle")), ["clavicle", "shoulder01"]),
        ("brazo0", "hombro", cab(b("upperarm01")), ["upperarm01"]), ("brazo", "hombro", cab(b("upperarm01")), ["upperarm02"]),
        ("ante0", "brazo", cab(b("lowerarm01")), ["lowerarm01"]), ("ante", "brazo", cab(b("lowerarm01")), ["lowerarm02"]),
        ("mano", "ante", cab(b("wrist")), ["wrist"] + [f"metacarpal{i}" for i in (1, 2, 3, 4)]),
        *((f"{d}{j}", f"{d}{j - 1}" if j > 1 else "mano", cab(b(f"finger{i}-{j}")), [f"finger{i}-{j}"]) for i, d in enumerate(DEDOS, 2) for j in (1, 2, 3)),
        ("pulgar1", "mano", cab(b("finger1-1")), ["finger1-1"]), ("pulgar2", "pulgar1", cab(b("finger1-2")), ["finger1-2", "finger1-3"]),
        ("muslo0", "cadera", cab(b("upperleg01")), ["upperleg01"]), ("muslo", "cadera", cab(b("upperleg01")), ["upperleg02"]),
        ("pierna", "muslo", cab(b("lowerleg01")), ["lowerleg01", "lowerleg02"]), ("pie", "pierna", cab(b("foot")), ["foot"]),
        ("puntera", "pie", cab(b("toe2-1")) * [1, 1, 0] + cab(b("foot")) * [0, 0, 1], [f"toe{i}-{j}" for i in range(1, 6) for j in (1, 2, 3)]))]
nombres = [h[0] for h in HUESOS]
W = np.zeros((len(V), len(HUESOS)))
for k, (_, _, _, q) in enumerate(HUESOS):
    for x in q:
        for i, w in pesos.get(x, []):
            W[i, k] += w
# Cara, ojos y lengua: todo cabeza.
W[:, nombres.index("cabeza")] += np.maximum(0, 1 - W.sum(1)) * (V[:, 1] > 1.4)
W /= np.maximum(W.sum(1, keepdims=True), 1e-9)


# ---------- Herramientas ----------
def compacta(v, f, *otros):
    u, i = np.unique(f, return_inverse=True)
    return v[u], i.reshape(-1, 3), *[o[u] for o in otros]


def normales(v, f):
    n = np.zeros_like(v)
    c = np.cross(v[f[:, 1]] - v[f[:, 0]], v[f[:, 2]] - v[f[:, 0]])
    for k in range(3):
        np.add.at(n, f[:, k], c)
    return n / (np.linalg.norm(n, axis=1, keepdims=True) + 1e-12)


def media(n, f):
    """Matriz que cambia cada punto por la media de sus vecinos."""
    e = np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]])
    a = sp.coo_matrix((np.ones(len(e) * 2), (np.r_[e[:, 0], e[:, 1]], np.r_[e[:, 1], e[:, 0]])), (n, n)).tocsr()
    a.data[:] = 1
    return sp.diags(1 / np.maximum(np.asarray(a.sum(1)).ravel(), 1)) @ a


def alisa(v, f, donde, veces, encoge=False):
    """Suaviza donde vale 1; sin `encoge`, devuelve el volumen que se pierde (Taubin)."""
    m, v, k = media(len(v), f), v.copy(), donde[:, None]
    for _ in range(veces):
        v += (m @ v - v) * k * 0.55
        if not encoge:
            v -= (m @ v - v) * k * 0.57
    return v


def claridad(v, n, f, rayos=96, lejos=0.16):
    """Cuánta luz del ambiente llega a cada punto, de 0 a 1."""
    r = trimesh.ray.ray_pyembree.RayMeshIntersector(trimesh.Trimesh(v, f, process=False))
    k = np.arange(rayos) + 0.5
    z, a = 1 - 2 * k / rayos, np.pi * (1 + 5**0.5) * k
    d = np.stack([np.sqrt(1 - z * z) * np.cos(a), np.sqrt(1 - z * z) * np.sin(a), z], 1)
    total, libre = np.zeros(len(v)), np.zeros(len(v))
    for x in d:
        c = n @ x
        s = np.where(c > 0.05)[0]
        o = v[s] + n[s] * 0.002
        loc, q, _ = r.intersects_location(o, np.tile(x, (len(s), 1)), multiple_hits=False)
        luz = np.ones(len(s))
        luz[q] = np.clip(np.linalg.norm(loc - o[q], axis=1) / lejos, 0, 1) ** 0.7
        total[s] += c[s]
        libre[s] += c[s] * luz
    return libre / np.maximum(total, 1e-9)


def suave(a, b, x):
    k = np.clip((x - a) / (b - a), 0, 1)
    return k * k * (3 - 2 * k)


# ---------- Cabeza de maniquí: fuera la boca y las cuencas por dentro, y la cara lisa ----------
v, f, w = compacta(V, F, W)
c = v[f].mean(1)
nf = np.cross(v[f[:, 1]] - v[f[:, 0]], v[f[:, 2]] - v[f[:, 0]])
nf /= np.linalg.norm(nf, axis=1, keepdims=True) + 1e-12
cara = c[:, 1] > J["neck02____head"][1]
rayo = trimesh.ray.ray_pyembree.RayMeshIntersector(trimesh.Trimesh(v, f, process=False))
rng = np.random.default_rng(1)
ve = np.zeros(len(f))
for _ in range(60):
    d = nf + rng.normal(size=nf.shape) * 0.9
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    d[(d * nf).sum(1) < 0] *= -1
    ve += ~rayo.intersects_any(c + nf * 1e-4, d)
escondida = cara & (ve < 5) & (c[:, 0] > 0.06) & (np.abs(c[:, 2]) < 0.065)
f = f[~escondida]
# Solo el trozo grande, y los agujeros que quedan (boca y ojos) se cierran con un abanico.
partes = trimesh.graph.connected_components(trimesh.Trimesh(v, f, process=False).edges_unique, min_len=3)
gordo = np.zeros(len(v), bool)
gordo[max(partes, key=len)] = True
f = f[gordo[f].all(1)]
v, f, w = compacta(v, f, w)
e = np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]])
clave = {(a, b) for a, b in e}
sigue = {b: a for a, b in clave if (b, a) not in clave}
while sigue:
    ini, x = next(iter(sigue.items()))
    anillo = [ini]
    del sigue[ini]
    while x != ini and x in sigue:
        anillo.append(x)
        x = sigue.pop(x)
    v, w = np.vstack([v, v[anillo].mean(0)]), np.vstack([w, w[anillo].mean(0)])
    k = len(v) - 1
    f = np.vstack([f, [[anillo[i], anillo[(i + 1) % len(anillo)], k] for i in range(len(anillo))]])
centro, ojos = cab("head"), cab("eye.L")
# La cara se mira desde dentro de la cabeza, como un mapa de lo lejos que queda la piel en cada dirección. Ese mapa se
# desenfoca (mucho en ojos y boca, poco en la nariz) y los puntos van a donde diga.
desde = np.array([0.03, 1.605, 0])
gr = np.radians(np.arange(-110, 111)), np.radians(np.arange(-70, 61))
A, E = np.meshgrid(*gr, indexing="ij")
D = np.stack([np.cos(E) * np.cos(A), np.sin(E), np.cos(E) * np.sin(A)], -1).reshape(-1, 3)
loc, q, _ = trimesh.ray.ray_pyembree.RayMeshIntersector(trimesh.Trimesh(v, f, process=False)).intersects_location(desde + D * 0.4, -D, multiple_hits=False)
R = np.full(len(D), np.nan)
R[q] = np.linalg.norm(loc - desde, axis=1)
R = R.reshape(A.shape)
R = np.where(np.isnan(R), np.nanmedian(R), R)
R = (R + R[::-1]) / 2
mapa = lambda s: nd.gaussian_filter(R, s, mode="nearest")
grado = lambda y, x: np.degrees(np.arctan2(y, x))
nariz_a, nariz_e = np.degrees(A), np.degrees(E) - grado(ojos[1] - 0.034 - desde[1], 0.13)
cerca = np.exp(-((nariz_a / 9.5) ** 2) - np.where(nariz_e > 0, nariz_e / 15, nariz_e / 8) ** 2)
fuerte = np.exp(-(((np.degrees(E) - grado(ojos[1] - desde[1], 0.11)) / 9) ** 2) - ((np.abs(nariz_a) - 18) / 15) ** 2) + np.exp(-(((np.degrees(E) - grado(ojos[1] - 0.078 - desde[1], 0.11)) / 9) ** 2) - (nariz_a / 26) ** 2)
lisa = mapa(5.5) * (1 - np.clip(fuerte, 0, 1)) + mapa(9) * np.clip(fuerte, 0, 1)
lisa = lisa * (1 - np.clip(cerca, 0, 1)) + mapa(2.4) * np.clip(cerca, 0, 1)
d = v - desde
az, el = np.arctan2(d[:, 2], d[:, 0]), np.arctan2(d[:, 1], np.hypot(d[:, 0], d[:, 2]))
r = nd.map_coordinates(nd.gaussian_filter(lisa, 0.8), [np.degrees(az) + 110, np.degrees(el) + 70], order=1, mode="nearest")
k = suave(72, 52, np.abs(np.degrees(az))) * suave(-58, -40, np.degrees(el)) * suave(58, 48, np.degrees(el)) * (v[:, 1] > 1.47) * (np.linalg.norm(d, axis=1) < 0.2)
v = v + (desde + d / np.linalg.norm(d, axis=1, keepdims=True) * r[:, None] - v) * k[:, None]
# La mandíbula y el borde del mapa, sin escalón.
v = alisa(v, f, suave(1.47, 1.51, v[:, 1]) * suave(1.60, 1.55, v[:, 1]) * suave(0.0, 0.03, v[:, 0]) * 0.8, 4)

# ---------- Más fina, para que las curvas salgan redondas ----------
gruesa = (v, f, w)
v, f = trimesh.remesh.subdivide_loop(v, f, iterations=1)

# Los párpados y los labios quedan doblados sobre sí mismos: fuera lo que mira hacia dentro.
nf = np.cross(v[f[:, 1]] - v[f[:, 0]], v[f[:, 2]] - v[f[:, 0]])
d = v - desde
enla = (np.abs(np.degrees(np.arctan2(d[:, 2], d[:, 0]))) < 58) & (np.abs(np.degrees(np.arctan2(d[:, 1], np.hypot(d[:, 0], d[:, 2])))) < 45) & (np.linalg.norm(d, axis=1) < 0.2)
f = f[~(enla[f].all(1) & ((nf * (v[f].mean(1) - desde)).sum(1) < 0.35 * np.linalg.norm(nf, axis=1) * np.linalg.norm(v[f].mean(1) - desde, axis=1)))]
v, f = compacta(v, f)


def hereda(v, de):
    """Los pesos de otra malla en los puntos de esta."""
    q, _, t = trimesh.proximity.closest_point(trimesh.Trimesh(de[0], de[1], process=False), v)
    b = trimesh.triangles.points_to_barycentric(de[0][de[1][t]], q)
    return (de[2][de[1][t]] * np.clip(b, 0, 1)[:, :, None]).sum(1)


w = hereda(v, gruesa)
# Pesos algo más repartidos en las articulaciones: doblan mejor.
m = media(len(v), f)
for _ in range(6):
    w = w * 0.5 + (m @ w) * 0.5
# Alrededor de la axila, mucho más: con el brazo arriba, la piel del costado se estira en vez de hacer un pliegue.
axila = np.array([0.0, 1.33, 0.165])
k = np.exp(-(((np.stack([v[:, 0], v[:, 1], np.abs(v[:, 2])], 1) - axila) / [0.16, 0.13, 0.085]) ** 2).sum(1))[:, None]
for _ in range(45):
    w = w * (1 - 0.6 * k) + (m @ w) * 0.6 * k

# ---------- Ropa y pelo: la superficie, un poco hacia fuera ----------
# Las mismas medidas las usa el sombreador para pintar cada cosa (ui/src/figura/sombreadores.ts).
hom, codo, cad, rod = cab("upperarm01.R"), cab("lowerarm01.R"), cab("upperleg01.R"), cab("lowerleg01.R")
lado = lambda v: np.stack([v[:, 0], v[:, 1], np.abs(v[:, 2])], 1)
en = lambda v, a, b: ((lado(v) - a) @ (b - a)) / ((b - a) @ (b - a))
brazo, muslo = w[:, [nombres.index(n + m) for n in ("brazo0", "brazo", "ante0", "ante", "mano", *(f"{d}{j}" for d in DEDOS for j in (1, 2, 3)), "pulgar1", "pulgar2") for m in "DI"]].sum(1), w[:, [nombres.index(n + m) for n in ("muslo0", "muslo", "pierna") for m in "DI"]].sum(1)
MANGA, PERNERA, CINTURA = 0.60, 0.56, cad[1] + 0.085
escote = np.array([0.027, 1.492, 0])


def d_camiseta(v):
    """Distancia al borde de la camiseta, positiva por dentro."""
    q = lado(v)
    manga = np.maximum((MANGA - en(v, hom, codo)) * np.linalg.norm(codo - hom), 0.2 - q[:, 2])
    r = q - escote
    r[:, 1] = np.minimum(r[:, 1], 0) / 0.62
    cuello = np.sqrt(((r / [1.08, 1, 1]) ** 2).sum(1)) - 0.092
    return np.minimum(np.minimum(manga, cuello), q[:, 1] - CINTURA)


def d_pantalon(v):
    return np.minimum((PERNERA - en(v, cad, rod)) * np.linalg.norm(rod - cad), CINTURA - v[:, 1])


oreja = np.array([0.028, ojos[1] - 0.012, 0.078])


def d_pelo(v):
    """Nacimiento del pelo: frente, patilla, por encima de la oreja y nuca."""
    q = lado(v)
    ang = q[:, 0] - centro[0]
    alto = np.interp(ang, [-0.14, -0.075, -0.045, -0.02, 0.0, 0.018, 0.034, 0.048, 0.062, 0.09, 0.14],
                     np.array([-0.052, -0.052, -0.036, 0.016, 0.022, 0.004, -0.004, 0.028, 0.052, 0.060, 0.060]) + ojos[1])
    return (q[:, 1] - alto + 0.10 * np.maximum(0, 0.03 - q[:, 2]) * (ang > 0.05)) * 0.8


# Manos sin uñas.
v = alisa(v, f, w[:, [nombres.index(n + m) for n in (*(f"{d}3" for d in DEDOS), "pulgar2") for m in "DI"]].sum(1), 30)
n = normales(v, f)
torso = np.clip(1 - brazo, 0, 1)
tela = np.clip(suave(-0.01, 0.05, d_camiseta(v)) + suave(-0.01, 0.05, d_pantalon(v)), 0, 1) * (v[:, 1] < 1.49)
v = alisa(v, f, tela * 0.9, 10)
v = alisa(v, f, tela * suave(0.95, 0.9, v[:, 1]) * suave(0.10, 0.05, np.abs(v[:, 2])) * suave(0.02, -0.02, v[:, 0]), 14, True)
n = normales(v, f)
sube = np.zeros(len(v))
sube += 0.006 * suave(-0.012, 0.008, d_camiseta(v)) * (v[:, 1] < 1.51)
dp = d_pantalon(v)
sube = np.maximum(sube, (0.006 + 0.006 * suave(0.12, 0.0, dp) * suave(0.2, 0.5, en(v, cad, rod))) * suave(-0.014, 0.008, dp) * (muslo + (v[:, 1] > cad[1] - 0.1) > 0.3))
q = lado(v)
dpelo = d_pelo(v)
es_pelo = (q[:, 1] > 1.45) & (q[:, 0] - centro[0] < 0.2)
enoreja = np.exp(-(((q - oreja) / [0.026, 0.036, 0.018]) ** 2).sum(1))
mata = 0.007 + 0.032 * suave(ojos[1] + 0.05, ojos[1] + 0.12, q[:, 1]) * (0.55 + 0.45 * suave(-0.08, 0.09, q[:, 0] - centro[0])) + 0.006 * suave(0.02, -0.07, q[:, 0] - centro[0])
pelo = es_pelo * mata * suave(-0.001, 0.016, dpelo) * (1 - np.clip(enoreja * 2.2, 0, 1))
dir_pelo = n + np.array([0.15, 0.35, 0])
dir_pelo /= np.linalg.norm(dir_pelo, axis=1, keepdims=True)
v = v + n * sube[:, None] + dir_pelo * pelo[:, None]
v = alisa(v, f, es_pelo * suave(0.004, 0.02, dpelo) * (1 - np.clip(enoreja * 2.2, 0, 1)), 8)
completa = (v, f, w)

# ---------- Zapatillas: el pie engordado, sin dedos, y la suela ----------
pie = v[:, 1] < 0.15


def zapatilla():
    paso = 0.0025
    v0, f0, _ = compacta(*completa[:2], w)
    der = (v0[:, 2] > 0) & (v0[:, 1] < 0.16)
    a, b = v0[der & (v0[:, 1] < 0.14)].min(0) - 0.03, v0[der & (v0[:, 1] < 0.14)].max(0) + 0.03
    a[1] = -0.02
    ejes = [np.arange(a[i], b[i], paso) for i in range(3)]
    p = np.stack(np.meshgrid(*ejes, indexing="ij"), -1)
    forma = p.shape[:3]
    dentro = trimesh.ray.ray_pyembree.RayMeshIntersector(trimesh.Trimesh(v0, f0, process=False)).contains_points(p.reshape(-1, 3)).reshape(forma)
    dist = lambda b: (nd.distance_transform_edt(~b) - nd.distance_transform_edt(b)) * paso
    # Cerrar los huecos entre los dedos: engordar mucho y adelgazar casi lo mismo.
    d = dist(dist(dentro) < 0.016) + 0.0085
    X, Y, Z = p[..., 0], p[..., 1], p[..., 2]
    d = nd.gaussian_filter(d, 2.2)
    planta = nd.gaussian_filter(dist(np.repeat((d < 0.0015)[:, (ejes[1] > 0.012) & (ejes[1] < 0.05), :].any(1)[:, None, :], forma[1], 1)), [2.5, 0, 2.5]) - 0.0025
    punta = 0.016 * suave(0.12, 0.215, X) ** 1.5 + 0.006 * suave(-0.02, -0.075, X)
    suela = np.maximum(planta, np.maximum(punta - Y, Y - 0.026 - 0.35 * punta))
    k = 0.006
    h = np.clip(0.5 + 0.5 * (suela - d) / k, 0, 1)
    d = suela * (1 - h) + d * h - k * h * (1 - h)
    # La boca de la zapatilla, más alta por detrás, y el hueco para la pierna.
    boca = Y - (0.088 + 0.012 * suave(0.0, -0.05, X - 0.02) - 0.1 * np.maximum(0, X - 0.055))
    d = np.maximum(d, boca)
    hueco = np.maximum(dist(dentro) - 0.0035, 0.066 - Y)
    d = np.maximum(nd.gaussian_filter(d, 0.8), -hueco)
    vz, fz, _, _ = measure.marching_cubes(nd.gaussian_filter(d, 0.6), 0, spacing=(paso,) * 3)
    vz += a
    t = trimesh.Trimesh(vz, fz[:, ::-1] if trimesh.Trimesh(vz, fz).volume < 0 else fz)
    t = max(t.split(only_watertight=False), key=lambda q: len(q.faces))
    return np.array(t.vertices), np.array(t.faces)


def pesos_pie(v):
    """Rígida hasta la bola del pie, y de ahí se dobla con la puntera."""
    o, w = cab("toe2-1.R")[0], np.zeros((len(v), len(HUESOS)))
    k = suave(o - 0.03, o + 0.022, v[:, 0])
    w[:, nombres.index("pieD")], w[:, nombres.index("punteraD")] = 1 - k, k
    return w


def espejo(v, f, w):
    """La misma pieza en el otro lado."""
    cambio = [nombres.index(n[:-1] + {"D": "I", "I": "D"}[n[-1]]) if n[-1] in "DI" and n[:-1] + "D" in nombres else i for i, n in enumerate(nombres)]
    return np.vstack([v, v * [1, 1, -1]]), np.vstack([f, f[:, ::-1] + len(v)]), np.vstack([w, w[:, cambio]])


def reduce(v, f, caras):
    v2, f2 = fast_simplification.simplify(v.astype(np.float32), f.astype(np.int32), target_count=caras, agg=4)
    v2, f2 = compacta(v2.astype(float), f2)
    return v2, f2


zv, zf = zapatilla()
print("zapatilla", len(zf))
PARTES = ("cuerpo", "zapatillas", "pies")


def nivel(n_cuerpo, n_zapa, n_pies):
    """Una versión de la malla: lista de piezas, cada una con sus caras."""
    fuera = []
    v, f, w = completa
    inflada = v.copy()
    for m, s in (("D", 1), ("I", -1)):
        mano = suave(0, 1, w[:, [i for i, n in enumerate(nombres) if n.endswith(m) and n[:-2] in DEDOS or n in ("mano" + m, "pulgar1" + m, "pulgar2" + m)]].sum(1))
        inflada += (v - cab("wrist.R") * [1, 1, s]) * mano[:, None] * 1.3
    alto = v[f][:, :, 1]
    sin = f[(alto > 0.068).all(1)]
    con = f[(alto < 0.125).all(1)]
    # Los pies suben un poco por la pierna: se solapan con ella y no se ve el corte.
    for nombre, (a, b, cuantas, pes) in {"cuerpo": (*compacta(v, sin), n_cuerpo, None), "zapatillas": (zv, zf, n_zapa, 1), "pies": (*compacta(v, con), n_pies, None)}.items():
        if nombre == "cuerpo":
            # Con las manos infladas mientras se reduce, les tocan más caras: es donde antes se notan.
            x, y = reduce(compacta(inflada, sin)[0], b, cuantas)
            t = trimesh.Trimesh(inflada, f, process=False)
            c, _, k = trimesh.proximity.closest_point(t, x)
            g = np.clip(trimesh.triangles.points_to_barycentric(inflada[f[k]], c), 0, 1)[:, :, None]
            q = ((v[f[k]] * g).sum(1), y, (w[f[k]] * g).sum(1))
        else:
            if nombre == "pies":
                a, b = compacta(a, b[a[b][:, :, 2].mean(1) > 0])
            x, y = reduce(a, b, cuantas // 2)
            q = espejo(x, y, pesos_pie(x) if pes else hereda(x, completa))
        fuera.append((nombre, *q))
    return fuera


def empaqueta(piezas, grueso):
    dv, df, dw, dn, da, tramos, base = [], [], [], [], [], [], 0
    luz = None
    for nombre, v, f, w in piezas:
        n = normales(v, f)
        a = claridad(v, n, f)
        if nombre != "zapatillas":
            # La luz, sobre el cuerpo entero: en el borde de cada pieza no debe notarse el corte.
            t = completa
            if luz is None:
                luz = claridad(t[0], normales(t[0], t[1]), t[1])
            _, i = __import__("scipy.spatial", fromlist=["cKDTree"]).cKDTree(t[0]).query(v, k=4)
            a = luz[i].mean(1)
            # La cara, con la luz pareja: sin ojos ni boca, los huecos solo serían manchas.
            a = np.maximum(a, 0.9 * suave(1.50, 1.54, v[:, 1]) * suave(0.07, 0.10, v[:, 0]))
            n2 = normales(t[0], t[1])[i].mean(1)
            n = n2 / np.linalg.norm(n2, axis=1, keepdims=True)
            # Lo mismo en las yemas, por las uñas.
            for donde, k in ((w[:, [nombres.index(x) for x in [f"{d}3{m}" for d in DEDOS for m in "DI"] + ["pulgar2D", "pulgar2I"]]].sum(1) > 0.6, 45),):
                _, j = __import__("scipy.spatial", fromlist=["cKDTree"]).cKDTree(t[0]).query(v[donde], k=k)
                n[donde] = normales(v, f)[donde] * 0.4 + normales(t[0], t[1])[j].mean(1)
                n[donde] /= np.linalg.norm(n[donde], axis=1, keepdims=True)
            # En la cara, la media de más lejos: los restos de la boca no deben hacer sombra.
            boca = suave(1.50, 1.53, v[:, 1]) * suave(1.625, 1.605, v[:, 1]) * suave(0.07, 0.10, v[:, 0])
            _, j = __import__("scipy.spatial", fromlist=["cKDTree"]).cKDTree(t[0]).query(v[boca > 0], k=90)
            n3 = normales(t[0], t[1])[j].mean(1)
            k3 = boca[boca > 0][:, None]
            n[boca > 0] = n[boca > 0] * (1 - k3) + n3 / np.linalg.norm(n3, axis=1, keepdims=True) * k3
        tramos.append((sum(len(x) for x in df) * 3, len(f) * 3))
        dv.append(v), df.append(f + base), dw.append(w), dn.append(n), da.append(a)
        base += len(v)
    v, f, w, n, a = np.vstack(dv), np.vstack(df), np.vstack(dw), np.vstack(dn), np.concatenate(da)
    # Orden de caras y puntos que aprovecha la caché de la gráfica.
    i = np.argsort(-w, 1)[:, :4]
    p = np.take_along_axis(w, i, 1)
    p = np.round(p / p.sum(1, keepdims=True) * 255).astype(int)
    p[:, 0] += 255 - p.sum(1)
    i[p == 0] = 0
    b = bytearray()
    # Posición en décimas de milímetro; normal y claridad, en un byte cada una.
    reg = np.zeros(len(v), dtype=[("p", "<i2", 3), ("pad", "<i2"), ("n", "i1", 3), ("a", "u1"), ("i", "u1", 4), ("w", "u1", 4)])
    reg["p"], reg["n"], reg["a"], reg["i"], reg["w"] = np.round(v * 1e4), np.round(n * 127), np.round(np.clip(a, 0, 1) * 255), i, p
    b += reg.tobytes()
    ind = f.astype("<u2").tobytes()
    assert len(v) < 65536
    print(len(v), "puntos", len(f), "caras", tramos)
    return struct.pack("<II", len(v), len(f) * 3) + struct.pack("<6I", *[x for t in tramos for x in t]) + bytes(b) + ind + b"\0" * (len(ind) % 4)


bin_ = bytearray()
for k in ((17000, 1700, 1500), (5600, 500, 500)):
    bin_ += empaqueta(nivel(*k), 0)
(RAIZ / "ui/src/figura/cuerpo.bin").write_bytes(bin_)

# Los huesos, para el programa: nombre, padre y dónde empieza cada uno, y unos puntos de referencia.
ref = {"medio": cab("finger3-1.R"), "indice": cab("finger2-1.R"), "menique": cab("finger5-1.R"), "punta": cola("finger3-3.R"), "bola": [cab("toe2-1.R")[0], 0, cab("foot.R")[2]], "talon": [zv[:, 0].min() + 0.012, 0, cab("foot.R")[2]],
       "coronilla": [centro[0], completa[0][:, 1].max(), 0], "ojo": ojos * [1, 1, -1], "pulgar": cola("finger1-3.R"), "codo": codo}
r = lambda p: "[" + ",".join(f"{x:.4f}".rstrip("0").rstrip(".") if abs(x) > 5e-5 else "0" for x in p) + "]"
ts = ["// Generado por scripts/cuerpo.py: no editar a mano.", "/** Huesos: nombre, padre y dónde empieza cada uno en reposo. */", "export const HUESOS: [string, number, number[]][] = ["]
ts += [f'  ["{n}", {-1 if p is None else nombres.index(p)}, {r(o)}],' for n, p, o, _ in HUESOS]
ts += ["];", "/** Puntos de referencia en reposo (los de un lado, del derecho). */", "export const REF = {"] + [f"  {k}: {r(x)}," for k, x in ref.items()] + ["};", f"export const SUELA = {SUELA};", ""]
(RAIZ / "ui/src/figura").mkdir(exist_ok=True)
(RAIZ / "ui/src/figura/huesos.ts").write_text("\n".join(ts), encoding="utf8", newline="\n")
print("cuerpo.bin", len(bin_) // 1024, "KB;", "escote", r(escote), "cintura", round(CINTURA, 4), "ojos", r(ojos), "centro", r(centro), "hombro", r(hom), "codo", r(codo), "cadera", r(cad), "rodilla", r(rod))
if "--ver" in sys.argv:
    np.savez(BAJADO / "ver.npz", **{f"{a}_{k}": x for k, p in zip("ab", (nivel(17000, 1700, 1500), nivel(5600, 500, 500))) for n, v, f, _ in p for a, x in ((n + "v", v), (n + "f", f))})
