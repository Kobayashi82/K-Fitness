"""Deja K-Fitness como recién estrenado: sin historial, menú, plan, racha, puntos ni logros. Al abrirlo sale el asistente.

Se quedan el perfil, los ajustes, el despertador, las cámaras, la voz, las rutas hechas a mano, lo que no gusta, los botones
de picoteo y con quién se comparte. Antes hace una copia al lado de la base. Con el programa abierto no hace nada.

    python scripts/empezar-de-cero.py <kfitness.db> [--pesadas] [--en-casa] [--desde AAAA-MM-DD]

--pesadas: conserva las pesadas.  --en-casa: conserva la despensa y lo apuntado a mano en la cesta.
--desde: el día en que se empieza (la agenda y lo compartido: duelos, semanas y días de los demás). Sin él, hoy (el día
cambia a las 5:00: de madrugada aún es ayer). Para empezar el lunes desde el domingo por la noche, el lunes.
"""

import json
import sqlite3
import subprocess
import sys
from datetime import date, datetime, timedelta
from pathlib import Path

TABLAS = ["activities", "day_log", "eaten", "injuries", "menu", "pressure", "rewards", "sessions", "sitting", "soreness", "stretches", "trips", "waist"]
TEXTOS = ["agenda:%", "agenda-seen:%", "agenda-start:%", "belt-level:%", "burn-goal:%", "fitness:%", "goals-seen:%", "plan-start:%", "stretch-no:%",
          "treadmill-done:%", "weekly-seen:%", "rewards-hidden:%", "buy-fix", "chat", "guide", "guide-left", "sitting-now", "treadmill"]
# `day_started` se queda: sin ella, al reiniciar de noche daría los buenos días.
NUMEROS = ["measure_notified", "paused_until", "snooze_until"]


def main():
    db = Path(sys.argv[1])
    pesadas, en_casa = "--pesadas" in sys.argv, "--en-casa" in sys.argv
    if not db.is_file():
        sys.exit(f"no existe {db}")
    if "--prueba" not in sys.argv and "K-Fitness.exe" in subprocess.run(["tasklist"], capture_output=True, text=True, errors="replace").stdout:
        sys.exit("K-Fitness está abierto: ciérralo antes")
    copia = db.with_name(f"kfitness-antes-de-cero-{datetime.now():%Y-%m-%d-%H%M%S}.db")
    c = sqlite3.connect(db)
    with sqlite3.connect(copia) as otra:
        c.backup(otra)
    otra.close()
    print("copia:", copia)
    hay = {r[0] for r in c.execute("SELECT name FROM sqlite_master WHERE type='table'")}
    with c:
        for t in TABLAS + ([] if pesadas else ["measurements"]) + ([] if en_casa else ["pantry", "pantry_extra"]):
            if t in hay:
                print(f"{t}: {c.execute(f'DELETE FROM {t}').rowcount}")
        for k in TEXTOS + ([] if en_casa else ["buy-manual"]):
            c.execute("DELETE FROM texts WHERE key LIKE ?", [k])
        for k in NUMEROS:
            c.execute("DELETE FROM settings WHERE key=?", [k])
        # Lo compartido: los mismos grupos y la misma gente, pero los duelos, los caminos, los logros y los ánimos empiezan hoy.
        # En cada camino se queda el trazado, y lo andado por los dos hasta ahora deja de contar.
        hoy = sys.argv[sys.argv.index("--desde") + 1] if "--desde" in sys.argv else str((datetime.now() - timedelta(hours=5)).date())
        date.fromisoformat(hoy)
        for k, v in c.execute("SELECT key, value FROM texts WHERE key LIKE 'share-state:%'").fetchall():
            s = json.loads(v)
            for r in s.get("roads", {}).values():
                r.update(base_mine=0.0, base_theirs=r.get("last_theirs", 0.0), met=None, met_mine=0.0, met_theirs=0.0, back=None)
            # Los días que se guardan de los demás, tampoco: de ahí sale «Semana a semana».
            s["days"] = {k: {d: x for d, x in v.items() if d >= hoy} for k, v in s.get("days", {}).items()}
            s.update(sent=[], cheers=0, sent_total=0, duels={}, top={}, won={}, met=None, since=hoy)
            c.execute("UPDATE texts SET value=? WHERE key=?", [json.dumps(s, ensure_ascii=False), k])
        if "--desde" in sys.argv:
            for (u,) in c.execute("SELECT id FROM users").fetchall():
                c.execute("INSERT OR REPLACE INTO texts (key, value) VALUES (?, ?)", [f"agenda-start:{u}", hoy])
    c.execute("VACUUM")
    c.close()
    print("hecho")


main()
