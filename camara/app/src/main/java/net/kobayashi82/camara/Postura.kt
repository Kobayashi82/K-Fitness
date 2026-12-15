package net.kobayashi82.camara

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Matrix
import android.os.SystemClock
import android.util.Log
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import com.google.mediapipe.framework.image.BitmapImageBuilder
import com.google.mediapipe.tasks.components.containers.NormalizedLandmark
import com.google.mediapipe.tasks.core.BaseOptions
import com.google.mediapipe.tasks.core.Delegate
import com.google.mediapipe.tasks.vision.core.RunningMode
import com.google.mediapipe.tasks.vision.poselandmarker.PoseLandmarker
import java.util.concurrent.ConcurrentHashMap

const val TAG = "KCamara"

/** Los 33 puntos de una imagen (vacío si no hay nadie), con el tamaño de la imagen ya derecha. */
class Pose(val puntos: List<NormalizedLandmark>, val ancho: Int, val alto: Int, val retrasoMs: Float, val calculoMs: Float, val imagen: Bitmap?, val gpu: Boolean, val captura: Long, val entregaMs: Float)

/** `entrega`: lo que tarda la cámara en dar la imagen desde que la capta, en ms. */
private class Entrada(val calculo: Long, val captura: Long, val entrega: Float, val foto: Bitmap)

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
                alVer(Pose(r.landmarks().firstOrNull() ?: emptyList(), imagen.width, imagen.height, (ahora - (e?.captura ?: ahora)) / 1e6f, (ahora - (e?.calculo ?: ahora)) / 1e6f, e?.foto, gpu, e?.captura ?: ahora, e?.entrega ?: 0f))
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
        val llega = SystemClock.elapsedRealtimeNanos()
        val imagen = p.use {
            val b = it.toBitmap()
            val giro = it.imageInfo.rotationDegrees
            if (giro == 0) b else Bitmap.createBitmap(b, 0, 0, b.width, b.height, Matrix().apply { postRotate(giro.toFloat()) }, false)
        }
        val ahora = SystemClock.elapsedRealtimeNanos()
        // La hora de la captura viene en uno de los dos relojes, según el móvil: es la más reciente que no sea del futuro.
        val hace = listOf(ahora, System.nanoTime()).map { it - p.imageInfo.timestamp }.filter { it >= 0 }.minOrNull() ?: 0
        val t = (ahora - hace) / 1_000_000
        if (t <= ultimo) return
        ultimo = t
        if (d == null) {
            alVer(Pose(emptyList(), imagen.width, imagen.height, hace / 1e6f, 0f, imagen, gpu, ahora - hace, 0f))
            return
        }
        entradas[t] = Entrada(ahora, ahora - hace, (llega - ahora + hace) / 1e6f, imagen)
        d.detectAsync(BitmapImageBuilder(imagen).build(), t)
    }

    fun cierra() {
        detector?.close()
        detector = null
    }
}
