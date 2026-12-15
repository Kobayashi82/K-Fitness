package net.kobayashi82.camara

import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import android.net.Uri
import android.util.Log
import androidx.core.content.FileProvider
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread

/**
 * Baja de K-Fitness la versión nueva y la instala. Android solo la acepta si lleva la misma firma que esta, así que nadie
 * de la red puede colar otra. En un Xiaomi, y siempre hasta Android 11, hay que aceptarla en la pantalla.
 */
object Actualiza {
    private const val MAXIMO = 300L shl 20
    private val bajando = AtomicBoolean()
    const val CANAL = "actualizar"

    /** MIUI rechaza las instalaciones por sesión («Permission Denied»): ahí, el instalador de siempre. */
    private val porSesion = Build.VERSION.SDK_INT >= 31 && !Build.MANUFACTURER.equals("Xiaomi", true)

    fun desde(c: Context, pc: String) {
        if (!bajando.compareAndSet(false, true)) return
        thread(name = "actualiza") {
            val instala = c.packageManager.packageInstaller
            var sesion = -1
            try {
                val con = URL("http://$pc:7110/camara/${if (BuildConfig.FLAVOR == "ligera") "K-Camara-ligera.apk" else "K-Camara.apk"}").openConnection() as HttpURLConnection
                con.connectTimeout = 5000
                con.readTimeout = 15000
                check(con.responseCode == 200) { "K-Fitness no la tiene (${con.responseCode})" }
                val total = con.contentLength.toLong()
                check(total in 1..MAXIMO) { "tamaño raro: $total" }
                if (!porSesion) {
                    // Antes de Android 7, el instalador solo sabe leer de la memoria común.
                    val f = File((if (desde(24)) File(c.cacheDir, "nueva") else c.externalCacheDir!!).apply { mkdirs() }, "K-Camara.apk")
                    con.inputStream.use { e -> f.outputStream().use { e.copyTo(it, 64 * 1024) } }
                    check(f.length() == total) { "se ha cortado la descarga" }
                    val abre = Intent(Intent.ACTION_VIEW).setDataAndType(if (desde(24)) FileProvider.getUriForFile(c, "${c.packageName}.nueva", f) else Uri.fromFile(f), "application/vnd.android.package-archive")
                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
                    ofrece(c, abre)
                    return@thread
                }
                val p = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
                    setAppPackageName(c.packageName)
                    if (Build.VERSION.SDK_INT >= 31) setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
                }
                sesion = instala.createSession(p)
                instala.openSession(sesion).use { s ->
                    s.openWrite("app", 0, total).use { d -> con.inputStream.use { it.copyTo(d, 64 * 1024) }; s.fsync(d) }
                    val flags = PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
                    s.commit(PendingIntent.getBroadcast(c, 3, Intent(c, Respuesta::class.java), flags).intentSender)
                }
            } catch (e: Exception) {
                Log.e(TAG, "actualizar", e)
                if (sesion >= 0) try { instala.abandonSession(sesion) } catch (_: Exception) {}
                avisa(c, "No se pudo actualizar", e.message ?: "", null)
            } finally {
                bajando.set(false)
            }
        }
    }

    private fun ofrece(c: Context, abre: Intent) {
        avisa(c, "Hay una versión nueva", "Toca para instalarla.", abre)
        // Con la app a la vista, sale sola; si no, queda el aviso.
        if (Servicio.pantalla != null) try { c.startActivity(abre) } catch (e: Exception) { Log.w(TAG, "instalar", e) }
    }

    fun avisa(c: Context, titulo: String, texto: String, toca: Intent?) {
        val n = c.getSystemService(NotificationManager::class.java)
        Servicio.canal(c, CANAL, "Actualizar", 4)
        n.notify(3, Servicio.aviso(c, CANAL).setSmallIcon(android.R.drawable.stat_sys_download_done).setAutoCancel(true)
            .setContentTitle(titulo).setContentText(texto)
            .apply { if (toca != null) setContentIntent(PendingIntent.getActivity(c, 4, toca, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)) }
            .build())
    }

    /** Lo que dice Android de la instalación. */
    class Respuesta : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) {
            val que = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
            if (que == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                @Suppress("DEPRECATION")
                val pide = i.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)?.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK) ?: return
                ofrece(c, pide)
            } else if (que != PackageInstaller.STATUS_SUCCESS) {
                avisa(c, "No se pudo actualizar", i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: "", null)
            }
        }
    }
}
