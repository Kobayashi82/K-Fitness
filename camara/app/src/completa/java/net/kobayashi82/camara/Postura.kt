package net.kobayashi82.camara

import android.content.Context
import android.graphics.Bitmap
import android.os.SystemClock
import android.util.Log
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import com.google.mediapipe.framework.image.BitmapImageBuilder
import com.google.mediapipe.tasks.core.BaseOptions
import com.google.mediapipe.tasks.core.Delegate
import com.google.mediapipe.tasks.vision.core.RunningMode
import com.google.mediapipe.tasks.vision.poselandmarker.PoseLandmarker
import java.util.concurrent.ConcurrentHashMap

private class Entrada(val calculo: Long, val captura: Long, val foto: Bitmap)

/** Busca la postura en lo que llega de la cámara. Se crea, se usa y se cierra en el hilo de análisis: la GPU lo exige. */
class Postura(private val contexto: Context, private val conGpu: Boolean, private val calcula: Boolean, private val alVer: (Pose) -> Unit) : ImageAnalysis.Analyzer {
    private var detector: PoseLandmarker? = null
    private val entradas = ConcurrentHashMap<Long, Entrada>()
    private var ultimo = 0L

    /** Con qué calcula de verdad: si la GPU no vale en este móvil, la CPU. */
    @Volatile var gpu = conGpu
        private set

    private fun crea(conGpu: Boolean): PoseLandmarker {
        val base = BaseOptions.builder().setModelAssetPath("pose.task").setDelegate(if (conGpu) Delegate.GPU else Delegate.CPU).build()
        val opciones = PoseLandmarker.PoseLandmarkerOptions.builder()
            .setBaseOptions(base)
            .setRunningMode(RunningMode.LIVE_STREAM)
            .setNumPoses(1)
            .setResultListener { r, imagen ->
                val t = r.timestampMs()
                val ahora = SystemClock.elapsedRealtimeNanos()
                val e = entradas.remove(t)
                // Las que el detector se ha saltado por ir con retraso.
                entradas.keys.removeAll { it < t }
                alVer(Pose(r.landmarks().firstOrNull()?.map { Punto(it.x(), it.y(), it.visibility().orElse(1f)) } ?: emptyList(), imagen.width, imagen.height, (ahora - (e?.captura ?: ahora)) / 1e6f, (ahora - (e?.calculo ?: ahora)) / 1e6f, e?.foto, gpu, e?.captura ?: ahora))
            }
            .setErrorListener { Log.e(TAG, "detector", it) }
            .build()
        return PoseLandmarker.createFromOptions(contexto, opciones)
    }

    override fun analyze(p: ImageProxy) {
        val d = if (!calcula) null else detector ?: try {
            crea(conGpu)
        } catch (e: RuntimeException) {
            if (!conGpu) throw e
            Log.w(TAG, "sin GPU, sigo con la CPU", e)
            gpu = false
            crea(false)
        }.also { detector = it }
        val imagen = p.derecha()
        val ahora = SystemClock.elapsedRealtimeNanos()
        val hace = p.hace(ahora)
        val t = (ahora - hace) / 1_000_000
        if (t <= ultimo) return
        ultimo = t
        if (d == null) {
            alVer(Pose(emptyList(), imagen.width, imagen.height, hace / 1e6f, 0f, imagen, gpu, ahora - hace))
            return
        }
        entradas[t] = Entrada(ahora, ahora - hace, imagen)
        d.detectAsync(BitmapImageBuilder(imagen).build(), t)
    }

    fun cierra() {
        detector?.close()
        detector = null
    }
}
