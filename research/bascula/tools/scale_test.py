# /// script
# requires-python = ">=3.10"
# dependencies = ["bleak>=0.22"]
# ///
"""
Prueba: leer la báscula Rowenta Goodvibes (SEB-Scale, protocolo QN/Yolanda) desde el PC.

  uv run scale_test.py [ruta_log]

Busca «SEB-Scale», se conecta, le envía unidad (kg) y hora, y muestra en directo
cada trama que llega por FFF1, con el peso y la impedancia decodificados.
"""
import asyncio
import sys
import time
from datetime import datetime
from pathlib import Path

from bleak import BleakClient, BleakScanner

NAME = "seb-scale"
NOTIFY = "0000fff1-0000-1000-8000-00805f9b34fb"
WRITE = "0000fff2-0000-1000-8000-00805f9b34fb"
QN_EPOCH = 946702800  # 2000-01-01, época que usan las básculas QN

LOG = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).with_name("scale_log.txt")


def log(msg: str) -> None:
    line = f"{datetime.now():%H:%M:%S.%f}"[:-3] + "  " + msg
    print(line, flush=True)
    with LOG.open("a", encoding="utf-8") as f:
        f.write(line + "\n")


def hexs(b: bytes) -> str:
    return " ".join(f"{x:02X}" for x in b)


def cs(frame: list[int]) -> list[int]:
    return frame + [sum(frame) & 0xFF]


def qn_time() -> list[int]:
    t = int(time.time()) - QN_EPOCH
    return list(t.to_bytes(4, "little"))


class Scale:
    def __init__(self, client: BleakClient):
        self.c = client
        self.proto = 0xFF
        self.factor = 100
        self.tries = 0
        self.last_cfg = 0.0
        self.last_frame = b""
        self.repeats = 0
        self.acked = False

    async def send(self, frame: list[int], what: str) -> None:
        data = bytes(frame)
        resp = self.tries % 2 == 1  # alterna: sin confirmación / con confirmación
        log(f"→ {what:<10} {hexs(data)}  ({'con' if resp else 'sin'} confirmación)")
        try:
            await self.c.write_gatt_char(WRITE, data, response=resp)
        except Exception as e:
            log(f"   error al escribir: {e}")

    async def on_frame(self, data: bytes) -> None:
        if len(data) < 3:
            log(f"← (corta)    {hexs(data)}")
            return
        op = data[0]
        if data == self.last_frame:
            self.repeats += 1
        else:
            if self.repeats:
                log(f"   (repetida {self.repeats} veces más)")
            self.repeats = 0
            self.last_frame = data
            ok = (sum(data[:-1]) & 0xFF) == data[-1]
            log(f"← 0x{op:02X} {'ok' if ok else 'CS MAL'}  {hexs(data)}")

        if op == 0x12:
            self.proto = data[2]
            self.factor = 100 if len(data) > 10 and data[10] == 1 else 10
            # Si sigue mandando 0x12, la config no ha entrado: reintentar cada 2 s
            if time.monotonic() - self.last_cfg > 2 and self.tries < 8:
                self.last_cfg = time.monotonic()
                log(f"   intento {self.tries + 1}: protocolo=0x{self.proto:02X} factor {self.factor}")
                await self.send(cs([0x13, 0x09, self.proto, 0x01, 0x10, 0, 0, 0, 0]), "config kg")
                await self.send([0x02] + qn_time(), "hora")
                self.tries += 1

        elif op == 0x14:
            await self.send(cs([0x20, 0x08, self.proto] + qn_time()), "hora(0x20)")

        elif op == 0x10 and len(data) >= 10:
            # Dos formatos conocidos; se muestran los dos para ver cuál cuadra
            a_w = int.from_bytes(data[3:5], "big")
            a_st = data[5]
            a_r1 = int.from_bytes(data[6:8], "big")
            a_r2 = int.from_bytes(data[8:10], "big")
            log(f"   A (original): peso={a_w / 100:.2f}|{a_w / 10:.1f}  estable={a_st}  r1={a_r1}  r2={a_r2}")
            if len(data) >= 11:
                b_w = int.from_bytes(data[5:7], "big")
                b_st = data[4]
                b_r1 = int.from_bytes(data[7:9], "big")
                b_r2 = int.from_bytes(data[9:11], "big")
                log(f"   B (ES-30M):   peso={b_w / 100:.2f}|{b_w / 10:.1f}  estado={b_st}  r1={b_r1}  r2={b_r2}")
                if self.proto == 0xFF and b_st == 0x02 and not self.acked:
                    self.acked = True
                    await self.send(cs([0x1F, 0x05, self.proto, 0x10]), "ack estable")

        elif op == 0x21:
            await self.send(cs([0xA0, 0x0D, 0x04, 0xFE, 0, 0, 0, 0, 0, 0, 0, 0]), "A0 #1")
            await self.send(cs([0xA0, 0x0D, 0x02, 0x01, 0x00, 0x08, 0x00, 0x21, 0x06, 0xB8, 0x04, 0x02]), "A0 #2")
            await self.send(cs([0x22, 0x06, self.proto, 0x00, 0x03]), "consulta")


async def main() -> None:
    log("=" * 60)
    log("Buscando SEB-Scale… súbete a la báscula para despertarla (60 s)")
    dev = await BleakScanner.find_device_by_filter(
        lambda d, ad: (d.name or ad.local_name or "").lower().startswith(NAME), timeout=60
    )
    if not dev:
        log("No la he encontrado. ¿Estaba despierta? ¿El móvil conectado a ella?")
        return
    log(f"Encontrada: {dev.address}. Conectando…")

    async with BleakClient(dev, winrt={"use_cached_services": False}) as client:
        log("Conectada. Servicios encontrados:")
        for s in client.services:
            log(f"   {s.uuid}")
            for ch in s.characteristics:
                log(f"      {ch.uuid}  {','.join(ch.properties)}")
        if not client.services.get_characteristic(NOTIFY):
            log("FFF1 no aparece: no puedo seguir.")
            return
        log("Escuchando FFF1 (Ctrl+C para salir; se cierra sola tras 3 min)")
        scale = Scale(client)
        queue: asyncio.Queue[bytes] = asyncio.Queue()
        await client.start_notify(NOTIFY, lambda _c, d: queue.put_nowait(bytes(d)))
        end = time.monotonic() + 180
        while client.is_connected and time.monotonic() < end:
            try:
                data = await asyncio.wait_for(queue.get(), timeout=1)
            except asyncio.TimeoutError:
                continue
            await scale.on_frame(data)
        log("Desconectada." if not client.is_connected else "Fin del tiempo.")


if __name__ == "__main__":
    try:
        asyncio.run(main())
    except KeyboardInterrupt:
        log("Cancelado.")
