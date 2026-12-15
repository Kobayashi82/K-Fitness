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
 * `{"hola":<su hora>}` al puerto 7120 cada par de segundos; se le contesta con la hora del móvil, para cuadrar relojes.
 */
class Envio {
    private val quien = ConcurrentHashMap<SocketAddress, Long>()
    private var puerta: DatagramSocket? = null
    private var n = 0L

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
                    val hola = try { JSONObject(String(p.data, 0, p.length)).getLong("hola") } catch (_: Exception) { continue }
                    quien[p.socketAddress] = yo + 6_000_000_000
                    manda("""{"hola":$hola,"yo":$yo}""", p.socketAddress)
                }
            } catch (e: Exception) {
                Log.i(TAG, "envío cerrado: ${e.message}")
            }
        }
    }

    /** `captura` y `salida`, en nanosegundos del reloj del móvil. */
    fun llega(p: Pose) {
        val ahora = SystemClock.elapsedRealtimeNanos()
        quien.values.removeAll { it < ahora }
        if (quien.isEmpty()) return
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
