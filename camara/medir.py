"""Recibe los puntos de K-Cámara por UDP y mide el retraso hasta el PC: python medir.py <ip del móvil> [segundos] [30 o 60 por segundo]"""
import json, socket, sys, time

ip, dura = sys.argv[1], float(sys.argv[2]) if len(sys.argv) > 2 else 10
fps = int(sys.argv[3]) if len(sys.argv) > 3 else 30
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
s.settimeout(0.2)
fin = time.perf_counter() + dura
saluda, mejor, desfase, idas = 0, 1 << 62, 0, []
poses = []
empieza = time.perf_counter()
primera = None
while time.perf_counter() < fin:
    if time.perf_counter() > saluda:
        s.sendto(json.dumps({"hola": time.perf_counter_ns(), "fps": fps}).encode(), (ip, 7120))
        saluda = time.perf_counter() + 0.25
    try:
        d = json.loads(s.recv(4096))
    except (TimeoutError, ConnectionResetError):
        continue
    ya = time.perf_counter_ns()
    if "yo" in d:
        ida = ya - d["hola"]
        idas.append(ida / 1e6)
        # La hora del móvil es la de mitad del viaje más corto.
        if ida < mejor:
            mejor, desfase = ida, d["yo"] - (d["hola"] + ya) // 2
    else:
        primera = primera or time.perf_counter() - empieza
        poses.append((d["n"], d["captura"], d["salida"], ya, len(d["puntos"])))
if not poses or not idas:
    sys.exit("no llega nada: ¿está K-Cámara abierta?")
medio = lambda l, q=0.5: sorted(l)[int(len(l) * q)]
movil = [(b - a) / 1e6 for _, a, b, _, _ in poses]
wifi = [(y + desfase - b) / 1e6 for _, _, b, y, _ in poses]
todo = [(y + desfase - a) / 1e6 for _, a, _, y, _ in poses]
perdidas = poses[-1][0] - poses[0][0] + 1 - len(poses)
print(f"{len(poses) / (poses[-1][3] - poses[0][3]) * 1e9:.0f}/s, perdidas {perdidas}, con alguien {sum(p[4] > 0 for p in poses)}/{len(poses)} | "
      f"móvil {medio(movil):.0f} ms | wifi {medio(wifi):.0f} (p95 {medio(wifi, .95):.0f}) ms | total {medio(todo):.0f} (p95 {medio(todo, .95):.0f}) ms | ida y vuelta mínima {mejor / 1e6:.1f} ms | primera a los {primera:.1f} s")
