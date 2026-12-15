package net.kobayashi82.camara

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.view.View
import kotlin.math.min

/** El esqueleto, encima de la imagen. Izquierda en verde y derecha en amarillo; lo que no se ve bien, apagado. */
class Esqueleto(c: Context) : View(c) {
    private var pose: Pose? = null
    private var espejo = false
    private val d = resources.displayMetrics.density
    private val linea = Paint(Paint.ANTI_ALIAS_FLAG).apply { strokeWidth = 5 * d; strokeCap = Paint.Cap.ROUND }
    private val punto = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE }

    fun pinta(p: Pose, espejo: Boolean) {
        pose = p
        this.espejo = espejo
        invalidate()
    }

    override fun onDraw(c: Canvas) {
        val p = pose ?: return
        if (p.puntos.size < 33) return
        val k = min(width.toFloat() / p.ancho, height.toFloat() / p.alto)
        val (w, h) = p.ancho * k to p.alto * k
        val (x0, y0) = (width - w) / 2 to (height - h) / 2
        fun x(i: Int) = x0 + w * p.puntos[i].x().let { if (espejo) 1 - it else it }
        fun y(i: Int) = y0 + h * p.puntos[i].y()
        fun ve(i: Int) = p.puntos[i].visibility().orElse(1f)
        for ((a, b) in HUESOS) {
            linea.color = if (a % 2 != b % 2) Color.WHITE else if (a % 2 == 1) VERDE else AMARILLO
            linea.alpha = if (min(ve(a), ve(b)) > 0.5f) 255 else 70
            c.drawLine(x(a), y(a), x(b), y(b), linea)
        }
        for (i in ARTICULACIONES) {
            punto.alpha = if (ve(i) > 0.5f) 255 else 70
            c.drawCircle(x(i), y(i), 5 * d, punto)
        }
    }

    private companion object {
        val VERDE = Color.rgb(165, 220, 120)
        val AMARILLO = Color.rgb(248, 203, 74)
        // Impares, lado izquierdo del cuerpo; pares, derecho.
        val HUESOS = listOf(11 to 12, 23 to 24, 11 to 23, 12 to 24, 11 to 13, 13 to 15, 12 to 14, 14 to 16, 23 to 25, 25 to 27, 24 to 26, 26 to 28, 27 to 29, 29 to 31, 27 to 31, 28 to 30, 30 to 32, 28 to 32)
        val ARTICULACIONES = listOf(0) + (11..16) + (23..32)
    }
}
