#!/usr/bin/env python3
"""k-despertador: enciende el PC unos minutos antes de la hora del despertador de K-Fitness.

Corre en la Raspberry. Mientras el PC está encendido le pregunta a K-Fitness la hora y la guarda, para saberla cuando
esté apagado. Solo enciende: lo demás (música, saber si es la primera vez del día) lo decide K-Fitness.

Solo la biblioteca estándar. Usa los datos del PC de /etc/k-wake.env (PC_MAC, PC_LAN_IP, BROADCAST), los de k-wake.
Con --estado enseña lo que sabe y cuándo será el próximo encendido; con --prueba pasa sus pruebas.
"""

import json
import os
import socket
import sys
import tempfile
import time
import urllib.request
from datetime import datetime, timedelta
from pathlib import Path

PORT = 7110
# Antes de la hora, en minutos: para que le dé tiempo a arrancar, y otra vez por si el primer aviso se perdió. Con 4
# arrancaba demasiado pronto y, como suena en cuanto arranca, despertaba antes de la hora.
LEADS = (2, 1)


def env(key, default=""):
    return os.environ.get(key, default).strip().strip('"').strip()


STATE = Path(env("STATE_DIRECTORY", "/var/lib/k-despertador")) / "alarma.json"


def fetch(ip):
    """La alarma según K-Fitness, o None si el PC no contesta."""
    req = urllib.request.Request(f"http://{ip}:{PORT}/api/get_alarm", b"{}", {"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=3) as r:
            a = json.loads(r.read(10_000))
    except (OSError, ValueError):
        return None
    return clean(a)


def away(t):
    """Los días de viaje, de salida y de vuelta (o None si no se sabe), como AAAA-MM-DD."""
    return [t["from"], t.get("until")] if t and not t.get("ended") else None


def clean(a):
    try:
        alarm = {"enabled": a["enabled"] is True, "minute": int(a["minute"]), "days": [d is True for d in a["days"]], "skip": a.get("skip"), "away": away(a.get("away"))}
    except (AttributeError, KeyError, TypeError, ValueError):
        return None
    return alarm if 0 <= alarm["minute"] < 1440 and len(alarm["days"]) == 7 else None


def load():
    try:
        a = json.loads(STATE.read_text())
        trip = a.pop("away", None)  # ya limpio
        return {**clean(a), "away": trip}
    except (OSError, TypeError, ValueError):
        return None


def save(alarm):
    tmp = STATE.with_suffix(".tmp")
    tmp.write_text(json.dumps(alarm))
    tmp.replace(STATE)


def travelling(alarm, day):
    """De viaje. El día de salida aún se despierta en casa; el de vuelta ya no."""
    trip, d = alarm.get("away"), day.isoformat()
    return bool(trip) and trip[0] < d and (trip[1] is None or d <= trip[1])


def rings(alarm, day):
    return not travelling(alarm, day) and alarm["enabled"] and alarm["days"][day.weekday()] and alarm["skip"] != day.isoformat()


def due(alarm, now):
    """¿Toca enviar el encendido en este minuto?"""
    for lead in LEADS:
        at = now + timedelta(minutes=lead)
        if at.hour * 60 + at.minute == alarm["minute"] and rings(alarm, at.date()):
            return True
    return False


def wake():
    mac = bytes.fromhex("".join(c for c in env("PC_MAC") if c not in ":-. "))
    packet = b"\xff" * 6 + mac * 16
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
        for address in env("BROADCAST", "255.255.255.255").replace(",", " ").split():
            for port in (9, 7):
                for _ in range(3):
                    try:
                        s.sendto(packet, (address, port))
                    except OSError as err:
                        print(f"{address}:{port}: {err}", flush=True)


def main():
    alarm, last = load(), None
    while True:
        now = datetime.now()
        minute = now.strftime("%Y-%m-%d %H:%M")
        if minute != last:
            last = minute
            # Con el PC encendido el paquete no hace nada; suspendido, lo despierta.
            if alarm and due(alarm, now):
                print(f"despertador a las {alarm['minute'] // 60}:{alarm['minute'] % 60:02}: enciendo el PC", flush=True)
                wake()
            new = fetch(env("PC_LAN_IP"))
            if new and new != alarm:
                alarm = new
                save(alarm)
                print(f"alarma nueva: {alarm}", flush=True)
        time.sleep(5)


def status():
    alarm = load()
    if not alarm:
        return print("Todavía no sé la hora: K-Fitness no ha contestado nunca.")
    print(json.dumps(alarm))
    for d in range(8):
        day = datetime.now().replace(hour=0, minute=0, second=0, microsecond=0) + timedelta(days=d)
        at = day + timedelta(minutes=alarm["minute"])
        if at > datetime.now() and rings(alarm, day.date()):
            return print("Próximo despertador:", at.strftime("%d/%m %H:%M"))
    print("No hay ningún despertador en los próximos días.")


def test():
    a = {"enabled": True, "minute": 600, "days": [True] * 7, "skip": None}
    t = datetime(2027, 3, 1, 9, 58)  # lunes
    assert due(a, t) and due(a, t + timedelta(minutes=1)) and not due(a, t - timedelta(minutes=2)) and not due(a, t + timedelta(minutes=2))
    assert not due({**a, "enabled": False}, t) and not due({**a, "skip": "2027-03-01"}, t)
    assert not due({**a, "days": [False] + [True] * 6}, t) and due({**a, "skip": "2027-03-02"}, t)
    assert due({**a, "minute": 1}, datetime(2027, 3, 1, 23, 59)), "pasada la medianoche"
    assert clean({"enabled": True, "minute": 9999, "days": [True] * 7}) is None and clean({}) is None and clean(None) is None
    trip = clean({**a, "away": {"from": "2027-03-01", "until": None, "ended": None}})
    assert due(trip, t) and not due(trip, t + timedelta(days=1)) and not due(trip, t + timedelta(days=90)), "de viaje"
    trip = clean({**a, "away": {"from": "2027-02-20", "until": "2027-03-01", "ended": None}})
    assert not due(trip, t) and due(trip, t + timedelta(days=1)), "ya ha vuelto"
    global STATE
    with tempfile.TemporaryDirectory() as d:
        STATE = Path(d) / "a.json"
        save(trip)
        assert load() == trip
        save(a)
        assert load() == {**a, "away": None}, "lo guardado antes de haber viajes"
    print("bien")


if __name__ == "__main__":
    {"--estado": status, "--prueba": test}.get(sys.argv[1] if len(sys.argv) > 1 else "", main)()
