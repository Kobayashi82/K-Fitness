package net.kobayashi82.camara

import android.content.Context
import android.graphics.Bitmap
import android.os.SystemClock
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import java.io.IOException
import java.net.Inet4Address
import java.net.NetworkInterface
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import kotlin.concurrent.thread

const val PUERTO = 7120
private val ORDENES = setOf("/lado", "/motor", "/gira", "/gira-solo")
private val POR_NUMERO = Regex("host: (localhost|[0-9.]+):$PUERTO")

/**
 * Lo que ve la cámara, en una página para el PC. La puede abrir cualquiera de la red local, sin contraseña (decisión del
 * usuario), y nadie de fuera: con datos móviles, el teléfono puede tener una dirección pública.
 */
class Ventana(private val contexto: Context, private val ordena: (String) -> Unit) {
    @Volatile var cifras = ""
    /** Quien quiere solo la imagen, para calcular la postura en el PC: cuántas por segundo pide cada uno. */
    private val crudos = ConcurrentHashMap<Socket, Int>()
    /** Cuándo se mandó algo por última vez a cada uno. */
    private val ritmo = ConcurrentHashMap<Socket, Long>()
    /** Se ha ido el último, y se ha ido bien: ya no hace falta la cámara. */
    @Volatile var despedida = false

    fun crudos() = crudos.size
    fun fps() = crudos.values.maxOrNull()

    /** Si la wifi se cae sin avisar, el envío se queda colgado: a los 10 segundos se da por perdido. */
    fun vigila() {
        val ahora = SystemClock.elapsedRealtime()
        for ((c, t) in ritmo) if (ahora - t > 10_000) { Log.i(TAG, "conexión perdida"); ritmo.remove(c); try { c.close() } catch (_: IOException) {} }
    }
    /** Lo que gasta la batería, en mA (en negativo si se descarga), y su voltaje. */
    @Volatile var gasto = 0 to 0

    /** La batería: cuánta queda, en %, y a qué temperatura está. */
    @Volatile var carga = 0
    @Volatile var grados = 0.0

    /** El giro está puesto a mano. */
    @Volatile var giroFijo = false

    /** Páginas abiertas ahora. */
    @Volatile var mirando = 0
        private set
    private var puerta: ServerSocket? = null
    private val quien = Executors.newFixedThreadPool(4)
    private val cerrojo = Object()
    private var ultima: Pair<Pose, Boolean>? = null
    private var numero = 0L

    fun llega(p: Pose, espejo: Boolean) = synchronized(cerrojo) {
        ultima = p to espejo
        numero++
        cerrojo.notifyAll()
    }

    fun abre() {
        thread(name = "ventana") {
            try {
                val s = ServerSocket(PUERTO, 8).also { puerta = it }
                while (true) {
                    val c = s.accept()
                    if (!deCasa(c.inetAddress)) {
                        c.close()
                        continue
                    }
                    quien.execute { try { c.use(::atiende) } catch (_: IOException) {} }
                }
            } catch (e: Exception) {
                Log.i(TAG, "ventana cerrada: ${e.message}")
            }
        }
    }

    /** La dirección de la página; `null` sin wifi. */
    fun direccion(): String? = NetworkInterface.getNetworkInterfaces().toList()
        .filter { it.isUp && it.name.startsWith("wlan") }
        .flatMap { it.inetAddresses.toList() }
        .firstOrNull { it is Inet4Address && it.isSiteLocalAddress }
        ?.let { "http://${it.hostAddress}:$PUERTO" }

    fun cierra() {
        puerta?.close()
        quien.shutdownNow()
    }

    private fun atiende(c: Socket) {
        c.soTimeout = 5000
        c.tcpNoDelay = true
        val e = c.getInputStream().bufferedReader()
        val pide = e.readLine()?.split(" ") ?: return
        val cabeceras = generateSequence { e.readLine()?.takeIf { it.isNotEmpty() } }.map { it.lowercase() }.toList()
        fun responde(estado: String, tipo: String, cuerpo: ByteArray, mas: String = "") {
            val s = c.getOutputStream()
            s.write("HTTP/1.1 $estado\r\nContent-Type: $tipo\r\nContent-Length: ${cuerpo.size}\r\nCache-Control: no-store\r\n${mas}Connection: close\r\n\r\n".toByteArray())
            s.write(cuerpo)
            s.flush()
        }
        // Que una página de internet abierta en el PC no pueda mirar ni mandar: se entra por número, no por nombre.
        val casa = cabeceras.any { POR_NUMERO.matches(it) }
        val (metodo, ruta) = pide.getOrElse(0) { "" } to pide.getOrElse(1) { "" }
        when {
            !casa -> responde("403 Forbidden", "text/plain", ByteArray(0))
            metodo == "GET" && ruta == "/" -> responde("200 OK", "text/html; charset=utf-8", contexto.assets.open("ventana.html").use { it.readBytes() })
            metodo == "GET" && ruta == "/video" -> {
                synchronized(cerrojo) { mirando++ }
                try { video(c) } finally { synchronized(cerrojo) { mirando-- } }
            }
            metodo == "GET" && ruta.substringBefore('?') == "/crudo" -> {
                crudos[c] = ruta.substringAfter("fps=", "30").toIntOrNull()?.coerceIn(10, 60) ?: 30
                // El PC no manda nada más: si cierra él, es que ha terminado.
                thread(name = "despedida") {
                    try {
                        c.soTimeout = 0
                        if (e.read() == -1) { crudos.remove(c); despedida = true; c.close() }
                    } catch (_: IOException) {}
                }
                try { video(c) } finally { crudos.remove(c) }
            }
            metodo == "POST" && ruta == "/actualiza" && "x-camara: 1" in cabeceras -> {
                c.inetAddress.hostAddress?.let { Actualiza.desde(contexto.applicationContext, it) }
                responde("204 No Content", "text/plain", ByteArray(0))
            }
            metodo == "POST" && ruta in ORDENES && "x-camara: 1" in cabeceras -> {
                ordena(ruta.drop(1))
                responde("204 No Content", "text/plain", ByteArray(0))
            }
            else -> responde("404 Not Found", "text/plain", ByteArray(0))
        }
    }

    /**
     * Las imágenes según salen, en una sola respuesta que no acaba: pedirlas de una en una por wifi las deja en 4 por
     * segundo. Cada una: largo de los datos (4 bytes), datos en JSON, largo de la foto (4 bytes) y foto en JPEG.
     */
    private fun video(c: Socket) {
        c.sendBufferSize = 128 * 1024
        val s = DataOutputStream(c.getOutputStream().buffered(64 * 1024))
        s.write("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n".toByteArray())
        s.flush()
        try { while (true) {
            ritmo[c] = SystemClock.elapsedRealtime()
            val (p, espejo) = siguiente() ?: return
            val foto = ByteArrayOutputStream().also { p.imagen?.compress(Bitmap.CompressFormat.JPEG, 70, it) }.toByteArray()
            val puntos = JSONArray()
            for (x in p.puntos) puntos.put(JSONArray().put(x.x().toDouble()).put(x.y().toDouble()).put(x.visibility().orElse(1f).toDouble()))
            val datos = JSONObject().put("puntos", puntos).put("espejo", espejo).put("gpu", p.gpu).put("cifras", cifras).put("captura", p.captura).put("salida", SystemClock.elapsedRealtimeNanos()).put("mA", gasto.first).put("mV", gasto.second).put("carga", carga).put("grados", grados).put("version", BuildConfig.VERSION_CODE).put("giroFijo", giroFijo).toString().toByteArray()
            s.writeInt(datos.size)
            s.write(datos)
            s.writeInt(foto.size)
            s.write(foto)
            s.flush()
        } } finally { ritmo.remove(c) }
    }

    /** Espera a la imagen siguiente; `null` si la cámara está parada. Cambiar de cámara o de motor tarda unos 3 s. */
    private fun siguiente(): Pair<Pose, Boolean>? = synchronized(cerrojo) {
        val n = numero
        val hasta = System.currentTimeMillis() + 6000
        while (numero == n) {
            val falta = hasta - System.currentTimeMillis()
            if (falta <= 0) return null
            cerrojo.wait(falta)
        }
        ultima
    }
}
