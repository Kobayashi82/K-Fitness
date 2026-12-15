package net.kobayashi82.camara

import android.Manifest
import android.annotation.SuppressLint
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.view.PreviewView
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

/** Lo que ve la cámara, con el esqueleto encima. Quien trabaja es el servicio: esto se puede cerrar. */
class Principal : ComponentActivity() {
    private lateinit var vista: PreviewView
    private lateinit var esqueleto: Esqueleto
    private lateinit var cifras: TextView
    private lateinit var ahorro: Button
    private var visible = false

    private val permiso = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        if (puede()) arranca() else cifras.text = "Sin permiso para la cámara no puedo ver nada. Dáselo en los ajustes de la app."
    }

    private fun puede() = ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED

    override fun onCreate(estado: Bundle?) {
        super.onCreate(estado)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowInsetsControllerCompat(window, window.decorView).apply {
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            hide(WindowInsetsCompat.Type.systemBars())
        }
        vista = PreviewView(this).apply { scaleType = PreviewView.ScaleType.FIT_CENTER }
        esqueleto = Esqueleto(this)
        val m = (16 * resources.displayMetrics.density).toInt()
        cifras = TextView(this).apply { textSize = 18f; setTextColor(Color.WHITE); setBackgroundColor(0xA0000000.toInt()); setPadding(m, m / 2, m, m / 2); text = "Abriendo la cámara…" }
        ahorro = Button(this).apply { text = "Quitar el ahorro de batería"; setOnClickListener { sinAhorro() } }
        val apagar = Button(this).apply { text = "Apagar"; setOnClickListener { startService(Intent(context, Servicio::class.java).setAction(Servicio.APAGAR)) } }
        setContentView(FrameLayout(this).apply {
            setBackgroundColor(Color.BLACK)
            addView(vista, MATCH_PARENT, MATCH_PARENT)
            addView(esqueleto, MATCH_PARENT, MATCH_PARENT)
            addView(cifras, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.TOP or Gravity.START).apply { setMargins(m, m * 2, m, 0) })
            addView(LinearLayout(context).apply { addView(ahorro); addView(apagar) }, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply { bottomMargin = m * 2 })
        })
        if (!puede()) permiso.launch(if (Build.VERSION.SDK_INT >= 33) arrayOf(Manifest.permission.CAMERA, Manifest.permission.POST_NOTIFICATIONS) else arrayOf(Manifest.permission.CAMERA))
    }

    override fun onStart() {
        super.onStart()
        visible = true
        ahorro.visibility = if (getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(packageName)) View.GONE else View.VISIBLE
        if (puede()) arranca()
    }

    private fun arranca() {
        if (!visible) return
        Servicio.arranca(this)
        Servicio.pantalla = vista.surfaceProvider
        Servicio.alApagar = { finish() }
        Servicio.alVer = { p, espejo, t ->
            esqueleto.pinta(p, espejo)
            cifras.text = "$t\nPara verlo en el PC: ${Servicio.vivo?.direccion() ?: "conecta la wifi"}"
        }
    }

    override fun onStop() {
        super.onStop()
        visible = false
        Servicio.pantalla = null
        Servicio.alVer = null
        Servicio.alApagar = null
    }

    @SuppressLint("BatteryLife")
    private fun sinAhorro() = startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:$packageName")))
}
