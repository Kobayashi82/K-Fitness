package net.kobayashi82.camara

import android.os.SystemClock
import android.util.Log
import org.json.JSONObject
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.SocketAddress
import java.util.Locale
import java.util.concurrent.ConcurrentHashMap
import kotlin.concurrent.thread

fun deCasa(a: InetAddress) = a.isLoopbackAddress || a.isSiteLocalAddress

/**
 * Manda los puntos del cuerpo por UDP, sin vídeo, a quien los pida desde la red local. Para recibirlos, el PC manda
 * `{"hola":<su hora>}` al puerto 7120 cada par de segundos (con `"fps":60` si necesita menos retraso); se le contesta
 * con la hora del móvil, para cuadrar relojes. Pedirlos enciende la cámara.
 */
class Envio(private val soy: () -> JSONObject) {
    private val quien = ConcurrentHashMap<SocketAddress, Pair<Long, Int>>()
    private var puerta: DatagramSocket? = null
    private var n = 0L

    /** Lo que gasta la batería, en mA, y su voltaje. */
    @Volatile var gasto = 0 to 0

    fun abre() {
        thread(name = "envio") {
            try {
                val s = DatagramSocket(PUERTO).also { puerta = it }
                val p = DatagramPacket(ByteArray(512), 512)
                while (true) {
                    p.length = 512
                    s.receive(p)
                    val yo = SystemClock.elapsedRealtimeNanos()
                    if (!deCasa(p.address)) continue
                    val pide = try { JSONObject(String(p.data, 0, p.length)) } catch (_: Exception) { continue }
                    // Un programa del PC busca cámaras por la red.
                    if (pide.has("busca")) { manda(soy().toString(), p.socketAddress); continue }
                    if (!pide.has("hola")) continue
                    val hola = pide.optLong("hola")
                    // Con "hora", solo quiere saber qué hora es aquí.
                    if (!pide.has("hora")) quien[p.socketAddress] = yo + 6_000_000_000 to if (pide.optInt("fps", 30) > 30) 60 else 30
                    manda("""{"hola":$hola,"yo":$yo,"mA":${gasto.first},"mV":${gasto.second}}""", p.socketAddress)
                }
            } catch (e: Exception) {
                Log.i(TAG, "envío cerrado: ${e.message}")
            }
        }
    }

    fun alguien(): Boolean {
        val ahora = SystemClock.elapsedRealtimeNanos()
        quien.values.removeAll { it.first < ahora }
        return quien.isNotEmpty()
    }

    /** Las imágenes por segundo del que más pide. */
    fun fps() = quien.values.maxOfOrNull { it.second } ?: 30

    /** `captura` y `salida`, en nanosegundos del reloj del móvil. */
    fun llega(p: Pose) {
        val ahora = SystemClock.elapsedRealtimeNanos()
        if (!alguien()) return
        val puntos = p.puntos.joinToString(",") { "[%.4f,%.4f,%.2f]".format(Locale.ROOT, it.x(), it.y(), it.visibility().orElse(1f)) }
        val t = """{"type":"pose","n":${n++},"captura":${p.captura},"salida":$ahora,"ancho":${p.ancho},"alto":${p.alto},"puntos":[$puntos]}"""
        for (a in quien.keys) manda(t, a)
    }

    private fun manda(t: String, a: SocketAddress) {
        val b = t.toByteArray()
        try { puerta?.send(DatagramPacket(b, b.size, a)) } catch (e: Exception) { Log.w(TAG, "envío: ${e.message}") }
    }

    fun cierra() = puerta?.close()
}
