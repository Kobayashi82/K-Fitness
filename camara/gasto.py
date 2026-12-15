"""Corriente de la batería en cada modo, por wifi: gasto.py <ip> [segundos por modo]. Con el móvil desenchufado."""
import json, socket, statistics as st, struct, sys, threading, time
ip, dura = sys.argv[1], float(sys.argv[2]) if len(sys.argv) > 2 else 60
u = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); u.settimeout(0.3)

def mide(nombre, pide, crudo=False):
    s, fin = None, [False]
    if crudo:
        s = socket.create_connection((ip, 7120), 5); s.settimeout(10)
        s.sendall(f"GET /crudo HTTP/1.1\r\nHost: {ip}:7120\r\n\r\n".encode())
        def traga():
            try:
                while s.recv(1 << 16): pass
            except OSError: pass
        threading.Thread(target=traga, daemon=True).start()
    mA, mV, n, t, sal = [], [], 0, time.time(), 0
    asienta = 12
    while time.time() - t < asienta + dura:
        if time.time() > sal:
            u.sendto(json.dumps({"hola": 1, **pide}).encode(), (ip, 7120)); sal = time.time() + 0.5
        try: d = json.loads(u.recv(4096))
        except (TimeoutError, ConnectionResetError): continue
        if time.time() - t < asienta: continue
        if "mA" in d: mA.append(d["mA"]); mV.append(d["mV"])
        else: n += 1
    if s: s.close()
    if not mA: print(nombre, "sin respuesta"); return
    i, v = st.mean(mA), st.mean(mV) / 1000
    print(f"{nombre}: {i:.0f} mA a {v:.2f} V = {abs(i) * v / 1000:.2f} W (entre {min(mA)} y {max(mA)}), {n / dura:.0f} poses/s", flush=True)

hora = {"hora": 1}
mide("en espera", hora)
time.sleep(1)
mide("calcula el móvil, 30/s", {})
time.sleep(12)
mide("calcula el PC, manda imagen", hora, crudo=True)
time.sleep(12)
mide("en espera otra vez", hora)
