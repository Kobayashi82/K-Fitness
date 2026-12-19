"""Graba con Libra las frases de las sesiones (ui/src/voz-guion.json).

    python scripts/voz.py muestras                    unas frases con varias voces, estilos y efectos, y una página
                                                      para escucharlas y compararlas
    python scripts/voz.py muestras --voces maya,omar --estilos cheerful,warm
    python scripts/voz.py grabar Maya --voz maya --estilo cheerful --efecto cercana
                                                      el guion entero: queda como voz «Maya» en Ajustes
    python scripts/voz.py faltan                      lo que falte en las voces ya grabadas: frases nuevas y los pueblos de
                                                      las rutas. Lo lanza también el programa al añadir una ruta
    ... --simular                                     dice lo que haría, sin cargar nada

Usa el Libra de K-Lab con el trabajo de voz de Radio Slop, y pide turno de la gráfica. Lo ya grabado se salta, así que se puede cortar y seguir.
"""
import argparse
import html
import json
import os
import shutil
import socket
import sqlite3
import subprocess
import sys
import time
import unicodedata
import urllib.request
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
RADIO = Path(os.environ.get("RADIO_SLOP", "E:/K-Lab/Audio/Radio Slop"))
PYTHON = RADIO / ".venv/Scripts/python.exe"
VOZ = "http://127.0.0.1:8082"  # el servicio de voz de K-Lab, donde está Libra
LIBRA = RADIO / "radio/trabajos/libra.py"
TURNOS = RADIO / "radio"  # su cliente de turnos de la gráfica: los da K-Lab
DATOS = Path(os.environ.get("KFITNESS_DATA") or Path(os.environ["LOCALAPPDATA"]) / "com.kobayashi82.kfitness")

VOCES = ["nina", "sofia", "aliya", "maya", "omar", "jon", "bob", "sam"]
ESTILOS = ["warm", "cheerful", "excited", "sad", "frightened", "calm", "serious", "wry", "tender", "whispering", "dramatic", "documentary"]
# Cómo suena cada efecto, para ffmpeg. Todas acaban al mismo volumen.
EFECTOS = {
    "natural": "",
    "cercana": "highpass=f=80,equalizer=f=180:t=q:w=1:g=3,equalizer=f=3500:t=q:w=1:g=2,acompressor=threshold=-20dB:ratio=3:attack=5:release=80,",
    "pabellon": "highpass=f=150,aecho=0.85:0.7:60|110|190:0.28|0.2|0.12,",
    "megafonia": "highpass=f=450,lowpass=f=3400,acompressor=threshold=-24dB:ratio=6,aecho=0.9:0.6:45|95:0.25|0.15,",
    "radio": "highpass=f=250,lowpass=f=5200,acompressor=threshold=-22dB:ratio=5:attack=3:release=60,",
}
NORMAL = "loudnorm=I=-17:TP=-1.5:LRA=7"
PRUEBA = ["ejercicio:sentadilla", "ya", "quedan-3", "serie-hecha", "animo", "incorporarse"]
NUMEROS = ["Uno", "Dos", "Tres", "Cuatro", "Cinco", "Seis", "Siete", "Ocho", "Nueve", "Diez", "Once", "Doce", "Trece", "Catorce", "Quince",
           "Dieciséis", "Diecisiete", "Dieciocho", "Diecinueve", "Veinte", "Veintiuno", "Veintidós", "Veintitrés", "Veinticuatro",
           "Veinticinco", "Veintiséis", "Veintisiete", "Veintiocho", "Veintinueve", "Treinta"]


def guion():
    g = json.loads((RAIZ / "ui/src/voz-guion.json").read_text(encoding="utf8"))
    return g | {f"numero:{i}": [f"{n}."] for i, n in enumerate(NUMEROS, 1)}


def clave_lugar(nombre):
    """Igual que `claveLugar` en ui/src/voz-logica.ts."""
    s = unicodedata.normalize("NFD", nombre.lower())
    return "-".join("".join(c if c.isascii() and c.isalnum() else " " for c in s if not unicodedata.combining(c)).split())[:40].strip("-")


def frases_lugar(nombre, v):
    """Igual que `frasesLugar` en ui/src/voz-logica.ts."""
    dicho = v["nombres"].get(nombre, nombre)
    de = lambda t: t.replace("{}", dicho).replace(" a el ", " al ").replace(" de el ", " del ")
    return {f"{c}:{clave_lugar(nombre)}": [de(t) for t in l] for c, l in v["frases"].items()}


def lugares():
    """Lo que se dice en cada pueblo: primero los de la ruta elegida y las hechas en el programa."""
    v = json.loads((RAIZ / "ui/src/voz-lugares.json").read_text(encoding="utf8"))
    rutas = json.loads((RAIZ / "core/src/rutas.json").read_text(encoding="utf8"))
    relieve = json.loads((RAIZ / "core/src/relieve.json").read_text(encoding="utf8"))
    actual, hechas = [], []
    if (DATOS / "kfitness.db").exists():
        db = sqlite3.connect(f"{(DATOS / 'kfitness.db').as_uri()}?mode=ro", uri=True)
        actual = [r[0] for r in db.execute("SELECT value FROM texts WHERE key LIKE 'route:%'")]
        hechas = [r for x in db.execute("SELECT value FROM texts WHERE key='made-routes'") for r in json.loads(x[0]) if not r.get("hidden")]
        db.close()
    g = {}
    for r in sorted(hechas + rutas, key=lambda r: r["id"] not in actual):
        for nombre, km in r["stops"] + r.get("places", relieve.get(r["id"], {}).get("places", [])):
            # «Lanjarón · km 1.4» no es un sitio.
            if km > 0 and " · km " not in nombre and clave_lugar(nombre):
                g |= frases_lugar(nombre, v)
    return g


def archivo(clave, i):
    """Igual que `archivo` en ui/src/voz-logica.ts."""
    return f"{clave.replace(':', '_')}-{i + 1}"


def trabajo(salida, texto, voz, estilo):
    return {"salida": str(salida), "idioma": "es", "tomas": 3, "rango": 1.1, "turnos": [{"voz": voz, "estilo": estilo, "texto": texto}]}


def grabar(trabajos, carpeta):
    """Los WAV que falten, con Libra y en su turno de GPU."""
    faltan = [t for t in trabajos if not Path(t["salida"]).with_suffix(".json").exists()]
    if not faltan:
        return
    sys.path.append(str(TURNOS))
    from gpuswap_cliente import turno
    lista = carpeta / "trabajos.json"
    lista.write_text(json.dumps(faltan, ensure_ascii=False), encoding="utf8")
    alto = lista.with_suffix(".alto")
    alto.unlink(missing_ok=True)
    print(f"{len(faltan)} frases. Esperando turno de la GPU…", flush=True)
    with turno("k-fitness", ["voz"], prioridad="fondo", segundos=20 + 6 * len(faltan)) as t:
        p = subprocess.Popen([PYTHON, LIBRA, VOZ, lista])
        while p.poll() is None:
            if t.esperar_cancelacion(0.5):
                # Alguien necesita la gráfica: se corta ya, y al repetir sigue por donde iba.
                alto.touch()
                p.kill()
                p.wait()
                alto.unlink(missing_ok=True)
                raise RuntimeError("K-Lab ha pedido la gráfica. Vuelve a lanzarlo para seguir.")
    if p.returncode not in (0, 2):
        raise RuntimeError(f"Libra ha fallado ({p.returncode})")


def mp3(wav, destino, efecto):
    destino.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(wav), "-af", EFECTOS[efecto] + NORMAL, "-ar", "44100", "-ac", "1", "-b:a", "96k", str(destino)], check=True)


def muestras(a):
    carpeta = DATOS / "voz-muestras"
    g = guion()
    combina = [(v, e) for v in a.voces for e in a.estilos]
    trabajos = [trabajo(carpeta / "wav" / f"{v}-{e}-{archivo(c, 0)}.wav", g[c][0], v, e) for v, e in combina for c in PRUEBA]
    print(f"{len(combina)} combinaciones de voz y estilo, {len(a.efectos)} efectos: {len(trabajos)} frases que grabar y {len(combina) * len(a.efectos)} audios para comparar.")
    if a.simular:
        return
    (carpeta / "wav").mkdir(parents=True, exist_ok=True)
    grabar(trabajos, carpeta)
    filas = []
    for v, e in combina:
        celdas = []
        for f in a.efectos:
            # Las seis frases seguidas, en un solo audio: se compara mejor.
            wavs = [w for c in PRUEBA if (w := carpeta / "wav" / f"{v}-{e}-{archivo(c, 0)}.wav").exists()]
            if not wavs:
                continue
            union = carpeta / "wav" / f"{v}-{e}.txt"
            union.write_text("".join(f"file '{w.name}'\n" for w in wavs), encoding="utf8")
            junto = carpeta / "wav" / f"{v}-{e}-junto.wav"
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", str(union), "-c", "copy", str(junto)], check=True)
            salida = carpeta / f"{v}-{e}-{f}.mp3"
            mp3(junto, salida, f)
            orden = f"python scripts/voz.py grabar {v.capitalize()} --voz {v} --estilo {e} --efecto {f}"
            celdas.append(f'<td><audio controls preload="none" src="{salida.name}"></audio><code>{html.escape(orden)}</code></td>')
        filas.append(f"<tr><th>{v}<br><small>{e}</small></th>{''.join(celdas)}</tr>")
    pagina = carpeta / "muestras.html"
    pagina.write_text(f"""<!doctype html><html lang="es"><meta charset="utf-8"><title>Voces de K-Fitness</title>
<style>body{{margin:0;padding:30px 40px;background:#17494d;color:#f5f1e4;font:18px/1.4 Bahnschrift,system-ui,sans-serif}}h1{{font-size:52px;font-stretch:75%;margin:0 0 6px}}
table{{border-collapse:collapse;margin-top:26px}}th,td{{border-top:3px solid #f5f1e455;padding:14px 22px 14px 0;text-align:left;vertical-align:top}}th{{font-size:23px}}small{{color:#b4cdc9;font-size:16px}}
audio{{display:block;width:290px}}code{{display:block;max-width:290px;margin-top:8px;font-size:12px;color:#b4cdc9;user-select:all}}</style>
<h1>Voces de K-Fitness</h1><p>{html.escape(" ".join(g[c][0] for c in PRUEBA))}</p>
<table><tr><th></th>{''.join(f'<th>{f}</th>' for f in a.efectos)}</tr>{''.join(filas)}</table>
<script>addEventListener("play",e=>document.querySelectorAll("audio").forEach(x=>x!==e.target&&x.pause()),true)</script></html>""", encoding="utf8")
    print(f"Para escucharlas: {pagina}")
    os.startfile(pagina)


def completa(a):
    destino = DATOS / "voz" / a.nombre
    obra = DATOS / "voz-obra" / f"{a.voz}-{a.estilo}"
    frases = [(archivo(c, i), t) for c, l in (guion() | lugares()).items() for i, t in enumerate(l)]
    print(f"«{a.nombre}»: {len(frases)} frases con {a.voz}, {a.estilo}, efecto {a.efecto}, en {destino}")
    if a.simular:
        return
    obra.mkdir(parents=True, exist_ok=True)
    grabar([trabajo(obra / f"{n}.wav", t, a.voz, a.estilo) for n, t in frases], obra)
    if sin := [n for n, _ in frases if not (obra / f"{n}.json").exists()]:
        sys.exit(f"Han fallado {len(sin)} frases. Vuelve a lanzarlo para seguir.")
    # Se prepara aparte y se cambia de golpe: una voz a medias no llega a usarse.
    nueva = destino.with_name(f".{a.nombre}.nueva")
    shutil.rmtree(nueva, ignore_errors=True)
    for n, _ in frases:
        mp3(obra / f"{n}.wav", nueva / f"{n}.mp3", a.efecto)
    (nueva / "voz.json").write_text(json.dumps({"voz": a.voz, "estilo": a.estilo, "efecto": a.efecto}), encoding="utf8")
    if destino.exists():
        shutil.rmtree(destino)
    nueva.rename(destino)
    print("Lista. Elígela en K-Fitness, en Ajustes.")


def como(carpeta):
    """Con qué se grabó una voz. Las de antes no lo tienen apuntado: se saca de sus WAV, sin efectos."""
    f = carpeta / "voz.json"
    if f.exists():
        return json.loads(f.read_text(encoding="utf8"))
    obra = next((DATOS / "voz-obra").glob(f"{carpeta.name.lower()}-*"), None)
    return obra and {"voz": obra.name.split("-")[0], "estilo": obra.name.split("-")[1], "efecto": "natural"}


def viva(url):
    try:
        urllib.request.urlopen(url, timeout=3).close()
        return True
    except OSError:
        return False


def faltan(a):
    """Completa las voces ya grabadas, en tandas: cada una queda puesta al acabarla, y si algo se corta se sigue luego."""
    cerrojo = socket.socket()
    try:
        cerrojo.bind(("127.0.0.1", 7119))
    except OSError:
        sys.exit("Ya se están grabando.")
    TANDA = 60
    for intento in range(1 if a.auto else 360):
        todas = [(archivo(c, i), t) for c, l in (guion() | lugares()).items() for i, t in enumerate(l)]
        voces = [(d, c) for d in sorted((DATOS / "voz").iterdir()) if d.is_dir() and not d.name.startswith(".") and (c := como(d))]
        pendientes = [(d, c, n, t) for d, c in voces for n, t in todas if not (d / f"{n}.mp3").exists()]
        # Lo primero de cada voz antes que lo último de una.
        orden = {n: i for i, (n, _) in enumerate(todas)}
        pendientes.sort(key=lambda x: orden[x[2]] // (TANDA // max(1, len(voces))))
        print(f"Faltan {len(pendientes)} audios en {len(voces)} voces.", flush=True)
        if a.simular or not pendientes:
            return
        try:
            for k in range(0, len(pendientes), TANDA):
                # Cerrado, se espera: quizá lo estén actualizando.
                if not viva("http://127.0.0.1:8095/estado"):
                    raise RuntimeError("K-Lab está cerrado")
                tanda = pendientes[k:k + TANDA]
                obra = lambda c: DATOS / "voz-obra" / f"{c['voz']}-{c['estilo']}"
                grabar([trabajo(obra(c) / f"{n}.wav", t, c["voz"], c["estilo"]) for _, c, n, t in tanda], obra(tanda[0][1]))
                for d, c, n, _ in tanda:
                    if (obra(c) / f"{n}.json").exists():
                        # Aparte y de golpe: el programa puede estar leyendo la carpeta.
                        mp3(obra(c) / f"{n}.wav", d.parent / f".{d.name}.tmp.mp3", c["efecto"])
                        os.replace(d.parent / f".{d.name}.tmp.mp3", d / f"{n}.mp3")
                for d, c in voces:
                    (d / "voz.json").write_text(json.dumps(c), encoding="utf8")
                print(f"{time.strftime('%H:%M:%S')}  {min(k + TANDA, len(pendientes))} de {len(pendientes)}", flush=True)
        except Exception as e:
            print(f"Se ha cortado: {e}", flush=True)
        if not a.auto:
            time.sleep(20)


def lista(permitidas):
    def leer(s):
        v = s.split(",")
        if mal := [x for x in v if x not in permitidas]:
            raise argparse.ArgumentTypeError(f"no conozco {', '.join(mal)}. Hay: {', '.join(permitidas)}")
        return v
    return leer


def main():
    sys.stdout.reconfigure(encoding="utf8")
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    q = p.add_subparsers(dest="orden", required=True)
    m = q.add_parser("muestras")
    m.add_argument("--voces", type=lista(VOCES), default=VOCES)
    m.add_argument("--estilos", type=lista(ESTILOS), default=["warm", "cheerful"])
    m.add_argument("--efectos", type=lista(list(EFECTOS)), default=list(EFECTOS))
    g = q.add_parser("grabar")
    g.add_argument("nombre")
    g.add_argument("--voz", choices=VOCES, required=True)
    g.add_argument("--estilo", choices=ESTILOS, default="warm")
    g.add_argument("--efecto", choices=list(EFECTOS), default="natural")
    f = q.add_parser("faltan")
    f.add_argument("--auto", action="store_true", help="lanzado por el programa: una sola vuelta, y nada si K-Lab está cerrado")
    for x in (m, g, f):
        x.add_argument("--simular", action="store_true")
    a = p.parse_args()
    if a.orden == "grabar" and not (a.nombre.replace(" ", "").isalnum() and len(a.nombre) <= 30):
        p.error("el nombre, solo con letras, números y espacios")
    if falta := [x for x in (PYTHON, LIBRA, TURNOS / "gpuswap_cliente.py") if not x.exists()]:
        sys.exit(f"Falta: {', '.join(map(str, falta))}")
    {"muestras": muestras, "faltan": faltan, "grabar": completa}[a.orden](a)


if __name__ == "__main__":
    main()
