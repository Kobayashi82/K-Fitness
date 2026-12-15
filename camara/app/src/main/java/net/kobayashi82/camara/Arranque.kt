package net.kobayashi82.camara

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Notification
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build

/**
 * Al encender el móvil, o al actualizar la app, sigue como estaba. Desde Android 11 un servicio que arranca solo no puede
 * usar la cámara: ahí se pide abrir la app una vez.
 */
class Arranque : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        if (i.action != Intent.ACTION_BOOT_COMPLETED && i.action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        if (!c.getSharedPreferences("camara", Context.MODE_PRIVATE).getBoolean("encendido", false)) return
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
            Servicio.arranca(c)
            return
        }
        val n = c.getSystemService(NotificationManager::class.java)
        n.createNotificationChannel(NotificationChannel("abrir", "Volver a abrir", NotificationManager.IMPORTANCE_DEFAULT))
        n.notify(2, Notification.Builder(c, "abrir").setSmallIcon(android.R.drawable.ic_menu_camera).setAutoCancel(true)
            .setContentTitle("Toca para que la cámara vuelva a funcionar").setContentText("Android lo pide cada vez que se reinicia el móvil.")
            .setContentIntent(PendingIntent.getActivity(c, 0, Intent(c, Principal::class.java), PendingIntent.FLAG_IMMUTABLE)).build())
    }
}
