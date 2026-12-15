package net.kobayashi82.camara

import android.graphics.Bitmap
import android.graphics.Matrix
import android.os.Build
import android.os.SystemClock
import androidx.camera.core.ImageProxy

const val TAG = "KCamara"

/** Un punto del cuerpo, de 0 a 1 sobre la imagen, y lo que se ve. */
class Punto(val x: Float, val y: Float, val visto: Float)

/**
 * Los 33 puntos de una imagen (vacío si no hay nadie o no se calculan), con el tamaño de la imagen ya derecha. `captura`,
 * en nanosegundos del reloj del móvil.
 */
class Pose(val puntos: List<Punto>, val ancho: Int, val alto: Int, val retrasoMs: Float, val calculoMs: Float, val imagen: Bitmap?, val gpu: Boolean, val captura: Long)

/** La imagen derecha. Cierra el original: hasta entonces la cámara no da otra. */
fun ImageProxy.derecha(): Bitmap = use {
    val b = it.toBitmap()
    val giro = it.imageInfo.rotationDegrees
    if (giro == 0) b else Bitmap.createBitmap(b, 0, 0, b.width, b.height, Matrix().apply { postRotate(giro.toFloat()) }, false)
}

/** Cuánto hace que se captó, en ns. La hora viene en uno de los dos relojes, según el móvil: es la más reciente que no sea del futuro. */
fun ImageProxy.hace(ahora: Long): Long = listOf(ahora, System.nanoTime()).map { it - imageInfo.timestamp }.filter { it >= 0 }.minOrNull() ?: 0

/** Para lo que cambia según la versión de Android. */
fun desde(sdk: Int) = Build.VERSION.SDK_INT >= sdk

fun reloj() = SystemClock.elapsedRealtimeNanos()
