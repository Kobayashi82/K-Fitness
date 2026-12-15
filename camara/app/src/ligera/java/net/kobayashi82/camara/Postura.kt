package net.kobayashi82.camara

import android.content.Context
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy

/** En un aparato viejo no se calcula nada: solo se manda la imagen, y la postura la saca el PC. */
class Postura(@Suppress("unused") private val contexto: Context, private val gpu: Boolean, @Suppress("unused") private val calcula: Boolean, private val alVer: (Pose) -> Unit) : ImageAnalysis.Analyzer {
    override fun analyze(p: ImageProxy) {
        val imagen = p.derecha()
        val ahora = reloj()
        val hace = p.hace(ahora)
        alVer(Pose(emptyList(), imagen.width, imagen.height, hace / 1e6f, 0f, imagen, gpu, ahora - hace))
    }

    fun cierra() {}
}
