package net.kobayashi82.camara

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.hardware.camera2.CaptureRequest
import android.net.wifi.WifiManager
import android.os.BatteryManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import android.util.Range
import android.util.Size
import android.view.OrientationEventListener
import android.view.Surface
import androidx.annotation.OptIn
import androidx.camera.camera2.interop.Camera2Interop
import androidx.camera.camera2.interop.ExperimentalCamera2Interop
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.FocusMeteringAction
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.core.SurfaceOrientedMeteringPointFactory
import androidx.camera.core.resolutionselector.AspectRatioStrategy
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import androidx.core.content.edit
import androidx.lifecycle.LifecycleService
import org.json.JSONObject
import java.util.Locale
import java.util.UUID
import java.util.concurrent.Executors

/**
 * Espera con la pantalla y la cámara apagadas. Enciende la cámara mientras alguien pida los puntos (Envio), tenga abierta
 * la página (Ventana) o esté la app en pantalla, y la apaga a los pocos segundos.
 */
class Servicio : LifecycleService() {
    private val mano = Handler(Looper.getMainLooper())
    private val hilo = Executors.newSingleThreadExecutor()
    private val envio = Envio(::soy)
    private val ventana = Ventana(this) { orden -> mano.post { cambia(orden) } }
    private val ajustes by lazy { getSharedPreferences("camara", MODE_PRIVATE) }
    private val latido = Runnable { mira() }
    private lateinit var despierto: PowerManager.WakeLock
    private lateinit var wifi: List<WifiManager.WifiLock>

    private var camaras: ProcessCameraProvider? = null
    private var analisis: ImageAnalysis? = null
    private var postura: Postura? = null
    private var giro = Surface.ROTATION_0
    private var oido = false
    private var puesto: Puesto? = null
    private var pedido = 0L
    private var ultima = 0L

    /** Cómo está puesta la cámara: si cambia algo, se vuelve a abrir. */
    private data class Puesto(val delantera: Boolean, val gpu: Boolean, val fps: Int, val calcula: Boolean, val pantalla: Preview.SurfaceProvider?)

    // Lo que ha pasado desde la última vez que se sacaron las cifras.
    private var poses = 0
    private var conAlguien = 0
    private var retraso = 0f
    private var calculo = 0f
    private var desde = 0L

    private val orientacion by lazy {
        object : OrientationEventListener(this) {
            override fun onOrientationChanged(g: Int) {
                if (g == ORIENTATION_UNKNOWN) return
                if (!oido) { oido = true; Log.i(TAG, "el sensor de giro dice $g") }
                if (fijo()) return
                val nuevo = when (g) { in 60..120 -> Surface.ROTATION_270; in 150..210 -> Surface.ROTATION_180; in 240..300 -> Surface.ROTATION_90; in 0..30, in 330..359 -> Surface.ROTATION_0; else -> return }
                if (nuevo == giro) return
                giro = nuevo
                analisis?.targetRotation = nuevo
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        vivo = this
        canal(this, CANAL, "Cámara", 2)
        try {
            ServiceCompat.startForeground(this, 1, aviso("En espera"), ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA)
        } catch (e: Exception) {
            Log.e(TAG, "no se pudo quedar en marcha", e)
            stopSelf()
            return
        }
        // Dormido no oiría al PC. Un móvil fijo está siempre enchufado.
        despierto = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "$TAG:espera").apply { acquire() }
        // El primero solo vale con la pantalla encendida; el otro, también apagada.
        @Suppress("DEPRECATION")
        wifi = listOfNotNull(if (desde(29)) WifiManager.WIFI_MODE_FULL_LOW_LATENCY else null, WifiManager.WIFI_MODE_FULL_HIGH_PERF).map { applicationContext.getSystemService(WifiManager::class.java).createWifiLock(it, "$TAG$it").apply { setReferenceCounted(false) } }
        if (fijo()) giro = ajustes.getInt("giro", 0)
        ventana.giroFijo = fijo()
        ventana.abre()
        envio.abre()
        ajustes.edit { putBoolean("encendido", true) }
        val futuro = ProcessCameraProvider.getInstance(this)
        futuro.addListener({ camaras = futuro.get(); mira() }, ContextCompat.getMainExecutor(this))
    }

    override fun onStartCommand(i: Intent?, flags: Int, id: Int): Int {
        super.onStartCommand(i, flags, id)
        if (i?.action != APAGAR) return START_STICKY
        ajustes.edit { putBoolean("encendido", false) }
        alApagar?.invoke()
        stopSelf()
        return START_NOT_STICKY
    }

    /** Lo que se contesta a quien busca cámaras. El identificador es siempre el mismo, aunque cambie la dirección. */
    private fun soy(): JSONObject {
        val id = ajustes.getString("id", null) ?: UUID.randomUUID().toString().also { ajustes.edit(commit = true) { putString("id", it) } }
        return JSONObject().put("soy", "K-Camara").put("id", id).put("modelo", Build.MODEL).put("carga", ventana.carga).put("grados", ventana.grados).put("version", BuildConfig.VERSION_CODE)
    }

    private fun fps() = maxOf(ventana.fps() ?: 0, if (envio.alguien() || ventana.mirando > 0 || pantalla != null) envio.fps() else 0).let { if (it == 0) 30 else it }

    /** Puesto a mano desde el PC: el sensor no siempre avisa con la pantalla apagada. */
    private fun fijo() = ajustes.getInt("giro", -1) >= 0

    private fun cambia(orden: String) {
        if (orden == "gira" || orden == "gira-solo") {
            // Las rotaciones de Android van de 0 a 3, en cuartos de vuelta.
            if (orden == "gira") giro = (giro + 3) % 4
            ajustes.edit { putInt("giro", if (orden == "gira") giro else -1) }
            ventana.giroFijo = fijo()
            Log.i(TAG, "giro $giro, ${if (fijo()) "fijo" else "automático"}")
            analisis?.targetRotation = giro
            return
        }
        val clave = if (orden == "lado") "delantera" else "cpu"
        ajustes.edit { putBoolean(clave, !ajustes.getBoolean(clave, false)) }
        if (puesto != null) abre()
    }

    /** La postura se calcula aquí si alguien quiere los puntos; para quien solo quiere la imagen, no. */
    private fun calcula() = pantalla != null || ventana.mirando > 0 || envio.alguien()

    /** Cada medio segundo: ¿hace falta la cámara? */
    private fun mira() {
        mano.removeCallbacks(latido)
        mano.postDelayed(latido, 500)
        val ahora = SystemClock.elapsedRealtime()
        ventana.vigila()
        val calcula = calcula()
        if (calcula || ventana.crudos() > 0) pedido = ahora
        else if (ventana.despedida) pedido = 0
        ventana.despedida = false
        getSystemService(BatteryManager::class.java).let { b ->
            val estado = registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
            val mv = estado?.getIntExtra(BatteryManager.EXTRA_VOLTAGE, 0) ?: 0
            ventana.carga = estado?.getIntExtra(BatteryManager.EXTRA_LEVEL, 0) ?: 0
            ventana.grados = (estado?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) ?: 0) / 10.0
            ventana.gasto = b.getIntProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW) / 1000 to mv
            envio.gasto = ventana.gasto
        }
        val hace = pedido > 0 && ahora - pedido < 10_000
        if (!hace) { if (puesto != null) cierra() }
        else if (puesto?.let { (it.fps == fps() && it.calcula == calcula || !calcula && ventana.crudos() == 0) && it.pantalla === pantalla } != true) abre()
        else if (ahora - ultima > 12_000) { Log.w(TAG, "no llegan imágenes: vuelvo a abrir la cámara"); abre() }
    }

    private fun abre() {
        val c = camaras ?: return
        val p = Puesto(ajustes.getBoolean("delantera", false), !ajustes.getBoolean("cpu", false), fps(), calcula() || ventana.crudos() == 0, pantalla)
        Log.i(TAG, "abro la cámara: ${p.fps} por segundo, ${if (!p.calcula) "sin calcular" else if (p.gpu) "GPU" else "CPU"}, ${if (p.pantalla != null) "con" else "sin"} pantalla")
        c.unbindAll()
        postura?.let { x -> hilo.execute { x.cierra() } }
        puesto = p
        ultima = SystemClock.elapsedRealtime()
        desde = 0
        wifi.forEach { it.acquire() }
        if (orientacion.canDetectOrientation()) orientacion.enable()
        val tamano = ResolutionSelector.Builder()
            .setAspectRatioStrategy(AspectRatioStrategy.RATIO_4_3_FALLBACK_AUTO_STRATEGY)
            .setResolutionStrategy(ResolutionStrategy(Size(640, 480), ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER))
            .build()
        val x = Postura(applicationContext, p.gpu, p.calcula) { pose -> envio.llega(pose); ventana.llega(pose, p.delantera); mano.post { if (puesto === p) llega(pose, p.delantera) } }
        postura = x
        val a = ImageAnalysis.Builder().also { ajusta(it, p.fps) }
            .setResolutionSelector(tamano)
            .setTargetRotation(giro)
            .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_RGBA_8888)
            .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
            .build().apply { setAnalyzer(hilo, x) }
        analisis = a
        val usos = listOfNotNull(a, p.pantalla?.let { s -> Preview.Builder().setResolutionSelector(tamano).build().apply { surfaceProvider = s } })
        try {
            val camara = c.bindToLifecycle(this, if (p.delantera) CameraSelector.DEFAULT_FRONT_CAMERA else CameraSelector.DEFAULT_BACK_CAMERA, *usos.toTypedArray())
            mano.postDelayed({ enfoca(camara, p, 5) }, 1500)
            camara.cameraInfo.cameraState.observe(this) { e -> e.error?.let { Log.w(TAG, "cámara: ${e.type}, error ${it.code}") } }
            avisa("Cámara en marcha")
        } catch (e: Exception) {
            Log.e(TAG, "cámara", e)
            avisa("No se pudo abrir la cámara")
        }
    }

    /**
     * Enfoca al centro y se queda ahí: el móvil está fijo. Sola, la cámara de algunos se queda desenfocada al abrirse y ya no lo
     * corrige (Cubot KingKong Mini). Si no lo consigue, vuelve a como estaba y lo intenta otra vez.
     */
    private fun enfoca(camara: Camera, p: Puesto, quedan: Int) {
        if (puesto !== p || quedan == 0) return
        val accion = FocusMeteringAction.Builder(SurfaceOrientedMeteringPointFactory(1f, 1f).createPoint(0.5f, 0.5f), FocusMeteringAction.FLAG_AF).disableAutoCancel().build()
        if (!camara.cameraInfo.isFocusMeteringSupported(accion)) return
        val futuro = camara.cameraControl.startFocusAndMetering(accion)
        futuro.addListener({
            val bien = try { futuro.get().isFocusSuccessful } catch (e: Exception) { false }
            Log.i(TAG, "enfoque: ${if (bien) "hecho" else "no ha podido"}")
            if (!bien && puesto === p) {
                camara.cameraControl.cancelFocusAndMetering()
                mano.postDelayed({ enfoca(camara, p, quedan - 1) }, 3000)
            }
        }, { r -> mano.post(r) })
    }

    private fun cierra() {
        Log.i(TAG, "nadie la pide: apago la cámara")
        camaras?.unbindAll()
        postura?.let { x -> hilo.execute { x.cierra() } }
        postura = null
        analisis = null
        puesto = null
        orientacion.disable()
        wifi.forEach { it.release() }
        avisa("En espera")
    }

    @OptIn(ExperimentalCamera2Interop::class)
    private fun ajusta(b: ImageAnalysis.Builder, fps: Int) {
        Camera2Interop.Extender(b).setCaptureRequestOption(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, Range(fps, fps))
    }

    private fun llega(p: Pose, espejo: Boolean) {
        ultima = SystemClock.elapsedRealtime()
        val ahora = System.nanoTime()
        if (desde == 0L) {
            poses = 0; conAlguien = 0; retraso = 0f; calculo = 0f; desde = ahora
            return
        }
        poses++
        if (p.puntos.isNotEmpty()) conAlguien++
        retraso += p.retrasoMs
        calculo += p.calculoMs
        val s = (ahora - desde) / 1e9f
        if (s >= 1) {
            val grados = (registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) ?: 0) / 10f
            val termico = if (desde(29)) getSystemService(PowerManager::class.java).currentThermalStatus else 0
            val con = if (p.gpu) "GPU" else "CPU"
            ventana.cifras = "%.0f imágenes por segundo\nRetraso: %.0f ms\nCálculo: %.0f ms con la %s\nBatería: %.1f °C%s%s".format(
                poses / s, retraso / poses, calculo / poses, con, grados,
                if (termico > 0) ", calentándose ($termico)" else "", if (conAlguien == 0) "\nNo veo a nadie" else "",
            )
            Log.i(TAG, "fps=%.1f retraso=%.0f calculo=%.0f con=%s bateria=%.1f termico=%d veo=%d/%d imagen=%dx%d".format(Locale.ROOT, poses / s, retraso / poses, calculo / poses, con, grados, termico, conAlguien, poses, p.ancho, p.alto))
            poses = 0; conAlguien = 0; retraso = 0f; calculo = 0f; desde = ahora
        }
        alVer?.invoke(p, espejo, ventana.cifras)
    }

    fun direccion() = ventana.direccion()

    private fun avisa(t: String) = getSystemService(NotificationManager::class.java).notify(1, aviso(t))

    private fun aviso(t: String): Notification = aviso(this, CANAL)
        .setSmallIcon(android.R.drawable.ic_menu_camera)
        .setContentTitle(t)
        .setOngoing(true)
        .setContentIntent(PendingIntent.getActivity(this, 0, Intent(this, Principal::class.java), PendingIntent.FLAG_IMMUTABLE))
        .addAction(Notification.Action.Builder(android.R.drawable.ic_menu_close_clear_cancel, "Apagar", PendingIntent.getService(this, 1, Intent(this, Servicio::class.java).setAction(APAGAR), PendingIntent.FLAG_IMMUTABLE)).build())
        .build()

    override fun onDestroy() {
        vivo = null
        mano.removeCallbacksAndMessages(null)
        if (puesto != null) cierra()
        getSystemService(NotificationManager::class.java).cancel(1)
        ventana.cierra()
        envio.cierra()
        hilo.shutdown()
        if (::despierto.isInitialized) despierto.release()
        super.onDestroy()
    }

    companion object {
        private const val CANAL = "camara"
        const val APAGAR = "apagar"

        // La pantalla de la app, mientras se ve. Todo en el hilo principal.
        var vivo: Servicio? = null
            private set
        var pantalla: Preview.SurfaceProvider? = null
        var alVer: ((Pose, Boolean, String) -> Unit)? = null
        var alApagar: (() -> Unit)? = null

        fun arranca(c: Context) = ContextCompat.startForegroundService(c, Intent(c, Servicio::class.java))

        /** Desde Android 8, cada aviso va en un canal. `importa`, de 1 a 4. */
        fun canal(c: Context, id: String, nombre: String, importa: Int) {
            if (desde(26)) c.getSystemService(NotificationManager::class.java).createNotificationChannel(NotificationChannel(id, nombre, importa))
        }

        @Suppress("DEPRECATION")
        fun aviso(c: Context, canal: String): Notification.Builder = if (desde(26)) Notification.Builder(c, canal) else Notification.Builder(c)
    }
}
