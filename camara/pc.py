"""Prueba: el móvil manda la imagen y la postura la calcula el PC.  pc.py <host:puerto del vídeo> <ip wifi, para la hora> [segundos] [crudo|video]"""
import json, socket, struct, sys, threading, time
import cv2, mediapipe as mp, numpy as np, psutil

(donde, puerto), ip = sys.argv[1].split(":"), sys.argv[2]
dura = float(sys.argv[3]) if len(sys.argv) > 3 else 15
ruta = sys.argv[4] if len(sys.argv) > 4 else "crudo"

# La hora del móvil, con el viaje más corto de muchos.
u = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
u.settimeout(0.3)
mejor, desfase = 1 << 62, 0
for _ in range(40):
    u.sendto(json.dumps({"hola": time.perf_counter_ns(), "hora": 1}).encode(), (ip, 7120))
    try:
        d = json.loads(u.recv(2048))
    except TimeoutError:
        continue
    ya = time.perf_counter_ns()
    if ya - d["hola"] < mejor:
        mejor, desfase = ya - d["hola"], d["yo"] - (d["hola"] + ya) // 2
    time.sleep(0.02)

T = mp.tasks
modelo = "app/src/completa/assets/pose.task"
det = T.vision.PoseLandmarker.create_from_options(T.vision.PoseLandmarkerOptions(
    base_options=T.BaseOptions(model_asset_buffer=open(modelo, "rb").read()), running_mode=T.vision.RunningMode.VIDEO))
s = socket.create_connection((donde, int(puerto)), 5)
s.settimeout(10)
s.sendall(f"GET /{ruta} HTTP/1.1\r\nHost: 127.0.0.1:7120\r\n\r\n".encode())
f = s.makefile("rb", buffering=1 << 18)
while f.readline().strip():
    pass
ultima, hay, acaba = [None], threading.Event(), [False]
bytes_, llegan = [0], [0]

def recibe():
    try:
        while not acaba[0]:
            j = json.loads(f.read(struct.unpack(">I", f.read(4))[0]))
            foto = f.read(struct.unpack(">I", f.read(4))[0])
            ultima[0] = (j, foto, time.perf_counter_ns())
            bytes_[0] += len(foto)
            llegan[0] += 1
            hay.set()
    except Exception as e:
        print("corte:", e)
    acaba[0] = True
    hay.set()

threading.Thread(target=recibe, daemon=True).start()
yo = psutil.Process()
movil, red, calculo, todo, mA, mV, veo, t0, cpu0 = [], [], [], [], [], [], 0, None, 0
while not acaba[0]:
    hay.wait()
    hay.clear()
    if not ultima[0]:
        continue
    j, foto, llega = ultima[0]
    a = time.perf_counter_ns()
    img = cv2.cvtColor(cv2.imdecode(np.frombuffer(foto, np.uint8), 1), cv2.COLOR_BGR2RGB)
    r = det.detect_for_video(mp.Image(image_format=mp.ImageFormat.SRGB, data=img), a // 1_000_000)
    b = time.perf_counter_ns()
    if t0 is None:
        # Los primeros dos segundos no cuentan.
        t0 = b + 2_000_000_000
    if b < t0:
        c = yo.cpu_times(); cpu0 = c.user + c.system; bytes_[0] = llegan[0] = 0
        continue
    veo += bool(r.pose_landmarks)
    movil.append((j["salida"] - j["captura"]) / 1e6)
    red.append((llega + desfase - j["salida"]) / 1e6)
    calculo.append((b - a) / 1e6)
    todo.append((b + desfase - j["captura"]) / 1e6)
    mA.append(j["mA"]); mV.append(j["mV"])
    if b - t0 > dura * 1e9:
        break
acaba[0] = True
seg = (b - t0) / 1e9
c = yo.cpu_times()
m = lambda l, q=0.5: sorted(l)[int(len(l) * q)]
print(f"{len(todo) / seg:.0f}/s (llegan {llegan[0] / seg:.0f}, {bytes_[0] / seg / 1e6:.1f} MB/s), con alguien {veo}/{len(todo)} | móvil {m(movil):.0f} | red {m(red):.0f} (p95 {m(red, .95):.0f}) | "
      f"cálculo en el PC {m(calculo):.0f} | TOTAL {m(todo):.0f} (p95 {m(todo, .95):.0f}) ms | CPU del PC {(c.user + c.system - cpu0) / seg * 100:.0f} % de un núcleo | batería {sum(mA) / len(mA):.0f} mA a {sum(mV) / len(mV) / 1000:.2f} V")
