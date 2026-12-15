package net.kobayashi82.camara

import android.Manifest
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.graphics.Color
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CaptureRequest
import android.hardware.camera2.CaptureResult
import android.hardware.camera2.TotalCaptureResult
import android.net.wifi.WifiManager
import android.os.BatteryManager
import android.os.Bundle
import android.os.PowerManager
import android.util.Log
import android.util.Range
import android.util.Size
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.OptIn
import androidx.camera.camera2.interop.Camera2Interop
import androidx.camera.camera2.interop.ExperimentalCamera2Interop
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.AspectRatioStrategy
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import java.util.concurrent.Executors

/** La cámara con el esqueleto encima y lo que cuesta calcularlo. */
class Principal : ComponentActivity() {
    private val hilo = Executors.newSingleThreadExecutor()
    private lateinit var vista: PreviewView
    private lateinit var esqueleto: Esqueleto
    private lateinit var cifras: TextView
    private lateinit var lado: Button
    private lateinit var motor: Button
    private var postura: Postura? = null
    private val ventana = Ventana(this) { orden -> runOnUiThread { if (orden == "lado") delantera = !delantera else gpu = !gpu; arranca() } }
    private var delantera = false
    private var gpu = true

    // Lo que ha pasado desde la última vez que se enseñaron las cifras.
    private var poses = 0
    private var conAlguien = 0
    private var retraso = 0f
    private var calculo = 0f
    private var desde = 0L

    /** Sin esto, la wifi entra en ahorro y cada envío espera unos 100 ms. */
    private val wifi by lazy { applicationContext.getSystemService(WifiManager::class.java).createWifiLock(WifiManager.WIFI_MODE_FULL_LOW_LATENCY, TAG).apply { setReferenceCounted(false) } }

    private val envio = Envio()

    // Para medir: cuántas por segundo, sin los retoques de la cámara y sin enseñarla en el móvil.
    private var porSegundo = 30
    private var crudo = false
    private var pantalla = true
    private var entrega = 0f
    @Volatile private var exposicion = ""

    private val permiso = registerForActivityResult(ActivityResultContracts.RequestPermission()) { si ->
        if (si) arranca() else cifras.text = "Sin permiso para la cámara no puedo ver nada. Dáselo en los ajustes de la app."
    }

    override fun onCreate(estado: Bundle?) {
        super.onCreate(estado)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowInsetsControllerCompat(window, window.decorView).apply {
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            hide(WindowInsetsCompat.Type.systemBars())
        }
        // Para medir por cable: adb shell am start -n …/.Principal --ez gpu false --ez delantera true
        gpu = intent.getBooleanExtra("gpu", true)
        delantera = intent.getBooleanExtra("delantera", false)
        porSegundo = intent.getIntExtra("fps", porSegundo)
        crudo = intent.getBooleanExtra("crudo", crudo)
        pantalla = intent.getBooleanExtra("pantalla", pantalla)
        vista = PreviewView(this).apply { scaleType = PreviewView.ScaleType.FIT_CENTER }
        esqueleto = Esqueleto(this)
        val m = (16 * resources.displayMetrics.density).toInt()
        cifras = TextView(this).apply { textSize = 18f; setTextColor(Color.WHITE); setBackgroundColor(0xA0000000.toInt()); setPadding(m, m / 2, m, m / 2); text = "Abriendo la cámara…" }
        lado = Button(this).apply { setOnClickListener { delantera = !delantera; arranca() } }
        motor = Button(this).apply { setOnClickListener { gpu = !gpu; arranca() } }
        setContentView(FrameLayout(this).apply {
            setBackgroundColor(Color.BLACK)
            addView(vista, MATCH_PARENT, MATCH_PARENT)
            addView(esqueleto, MATCH_PARENT, MATCH_PARENT)
            addView(cifras, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.TOP or Gravity.START).apply { setMargins(m, m * 2, m, 0) })
            addView(LinearLayout(context).apply { addView(lado); addView(motor) }, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply { bottomMargin = m * 2 })
        })
        ventana.abre()
        envio.abre()
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) arranca() else permiso.launch(Manifest.permission.CAMERA)
    }

    override fun onStart() {
        super.onStart()
        wifi.acquire()
    }

    override fun onStop() {
        super.onStop()
        wifi.release()
    }

    private fun arranca() {
        lado.text = if (delantera) "Usar la trasera" else "Usar la delantera"
        motor.text = if (gpu) "Calcular con la CPU" else "Calcular con la GPU"
        val futuro = ProcessCameraProvider.getInstance(this)
        futuro.addListener({
            val camaras = futuro.get()
            camaras.unbindAll()
            postura?.let { p -> hilo.execute { p.cierra() } }
            desde = 0
            val tamano = ResolutionSelector.Builder()
                .setAspectRatioStrategy(AspectRatioStrategy.RATIO_4_3_FALLBACK_AUTO_STRATEGY)
                .setResolutionStrategy(ResolutionStrategy(Size(640, 480), ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER))
                .build()
            val previa = Preview.Builder().setResolutionSelector(tamano).build().apply { surfaceProvider = vista.surfaceProvider }
            val espejo = delantera
            val p = Postura(applicationContext, gpu) { pose -> envio.llega(pose); ventana.llega(pose, espejo); runOnUiThread { llega(pose, espejo) } }
            postura = p
            val analisis = ImageAnalysis.Builder().also(::ajusta)
                .setResolutionSelector(tamano)
                .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_RGBA_8888)
                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                .build().apply { setAnalyzer(hilo, p) }
            try {
                camaras.bindToLifecycle(this, if (delantera) CameraSelector.DEFAULT_FRONT_CAMERA else CameraSelector.DEFAULT_BACK_CAMERA, *(if (pantalla) arrayOf(previa, analisis) else arrayOf(analisis)))
            } catch (e: Exception) {
                Log.e(TAG, "cámara", e)
                cifras.text = "No se pudo abrir la cámara: ${e.message}"
            }
        }, ContextCompat.getMainExecutor(this))
    }

    @OptIn(ExperimentalCamera2Interop::class)
    private fun ajusta(b: ImageAnalysis.Builder) {
        val x = Camera2Interop.Extender(b)
        x.setCaptureRequestOption(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, Range(porSegundo, porSegundo))
        if (crudo) {
            x.setCaptureRequestOption(CaptureRequest.NOISE_REDUCTION_MODE, CaptureRequest.NOISE_REDUCTION_MODE_OFF)
            x.setCaptureRequestOption(CaptureRequest.EDGE_MODE, CaptureRequest.EDGE_MODE_OFF)
            x.setCaptureRequestOption(CaptureRequest.CONTROL_VIDEO_STABILIZATION_MODE, CaptureRequest.CONTROL_VIDEO_STABILIZATION_MODE_OFF)
            x.setCaptureRequestOption(CaptureRequest.LENS_OPTICAL_STABILIZATION_MODE, CaptureRequest.LENS_OPTICAL_STABILIZATION_MODE_OFF)
        }
        x.setSessionCaptureCallback(object : CameraCaptureSession.CaptureCallback() {
            override fun onCaptureCompleted(s: CameraCaptureSession, q: CaptureRequest, r: TotalCaptureResult) {
                exposicion = "%.1fms/iso%d/cada%.1fms".format(java.util.Locale.ROOT, (r[CaptureResult.SENSOR_EXPOSURE_TIME] ?: 0) / 1e6, r[CaptureResult.SENSOR_SENSITIVITY] ?: 0, (r[CaptureResult.SENSOR_FRAME_DURATION] ?: 0) / 1e6)
            }
        })
        val m = getSystemService(CameraManager::class.java)
        for (id in m.cameraIdList) m.getCameraCharacteristics(id).let { Log.i(TAG, "cámara $id lado=${it[CameraCharacteristics.LENS_FACING]} fps=${it[CameraCharacteristics.CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES]?.joinToString()} reloj=${it[CameraCharacteristics.SENSOR_INFO_TIMESTAMP_SOURCE]}") }
    }

    private fun llega(p: Pose, espejo: Boolean) {
        if (isDestroyed) return
        esqueleto.pinta(p, espejo)
        val ahora = System.nanoTime()
        if (desde == 0L) {
            poses = 0; conAlguien = 0; retraso = 0f; calculo = 0f; entrega = 0f; desde = ahora
            return
        }
        poses++
        if (p.puntos.isNotEmpty()) conAlguien++
        retraso += p.retrasoMs
        calculo += p.calculoMs
        entrega += p.entregaMs
        val s = (ahora - desde) / 1e9f
        if (s < 1) return
        val bateria = registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val grados = (bateria?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) ?: 0) / 10f
        val termico = getSystemService(PowerManager::class.java).currentThermalStatus
        val con = if (postura?.gpu == true) "GPU" else "CPU"
        cifras.text = "%.0f imágenes por segundo\nRetraso: %.0f ms\nCálculo: %.0f ms con la %s\nBatería: %.1f °C%s%s".format(
            poses / s, retraso / poses, calculo / poses, con, grados,
            if (termico > 0) ", calentándose ($termico)" else "", if (conAlguien == 0) "\nNo veo a nadie" else "",
        )
        ventana.cifras = cifras.text.toString()
        cifras.append("\nPara verlo en el PC: ${ventana.direccion() ?: "conecta la wifi"}")
        Log.i(TAG, "fps=%.1f retraso=%.0f entrega=%.0f calculo=%.0f expo=%s con=%s bateria=%.1f termico=%d veo=%d/%d imagen=%dx%d".format(java.util.Locale.ROOT, poses / s, retraso / poses, entrega / poses, calculo / poses, exposicion, con, grados, termico, conAlguien, poses, p.ancho, p.alto))
        poses = 0; conAlguien = 0; retraso = 0f; calculo = 0f; entrega = 0f; desde = ahora
    }

    override fun onDestroy() {
        super.onDestroy()
        ventana.cierra()
        envio.cierra()
        postura?.let { p -> hilo.execute { p.cierra() } }
        hilo.shutdown()
    }
}
