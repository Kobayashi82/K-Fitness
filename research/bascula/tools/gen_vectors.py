"""
Genera casos de prueba con el oráculo (la librería original emulada) para validar el port a Rust.

  uv run --with unicorn --with pyelftools python gen_vectors.py [n] [salida.json]

Cada caso: entradas (altura, edad, sexo, peso, r50, r500) y lo que devuelve la librería con method 4,
sin modo atleta ni ajuste de proteína (lo que usa la app Goodvibes con la Goodvibes Life +).
"""
import json
import random
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from oracle import DEFAULT_LIB, Lib, run  # noqa: E402

N = int(sys.argv[1]) if len(sys.argv) > 1 else 5000
OUT = Path(sys.argv[2]) if len(sys.argv) > 2 else Path(__file__).resolve().parents[3] / 'core' / 'tests' / 'vectors_method4.json'

lib = Lib(DEFAULT_LIB)
rng = random.Random(82)


def case():
    r = rng.random()
    h = round(rng.uniform(140, 205), rng.choice([0, 0, 1]))
    age = rng.randint(10, 90)
    sex = rng.randint(0, 1)
    w = round(rng.uniform(35, 160), 2)
    r50 = rng.randint(300, 900)
    r500 = r50 - rng.randint(-20, 120)
    if r < 0.04:   # sin impedancia
        r50, r500 = 0, 0
    elif r < 0.07:  # fuera de rango / extremos
        h = rng.choice([30.0, 40.0, 239.5, 250.0])
        age = rng.choice([0, 2, 3, 80, 81, 120])
        r50 = rng.choice([50, 100, 1500, 2000])
        r500 = rng.choice([0, 40, 1600])
        w = rng.choice([5.0, 20.0, 200.0, 249.0])
    return h, age, sex, w, r50, r500


cases = [(167.0, 44, 1, 63.40, 551, 508), (167.0, 44, 1, 65.20, 557, 508)]
while len(cases) < N:
    cases.append(case())

out = []
for h, age, sex, w, r50, r500 in cases:
    p = run(lib, 4, float(h), age, sex, float(w), r50, r500)
    raw = bytes(lib.uc.mem_read(p, 0x70))
    d = struct.unpack('<13d', raw[:0x68])
    bmr = struct.unpack('<i', raw[0x38:0x3c])[0]
    body_age = struct.unpack('<i', raw[0x68:0x6c])[0]
    out.append({
        'in': {'height': h, 'age': age, 'sex': sex, 'weight': w, 'r50': r50, 'r500': r500},
        'out': {
            'weight': d[0], 'bmi': d[1], 'fat': d[2], 'lbm': d[3], 'subfat': d[4], 'visfat': d[5],
            'water': d[6], 'bmr': bmr, 'muscle': d[8], 'muscle_mass': d[9], 'bone': d[10],
            'protein': d[11], 'score': d[12], 'body_age': body_age,
        },
    })

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(out, indent=0), encoding='utf-8')
print(f'{len(out)} casos -> {OUT}')
