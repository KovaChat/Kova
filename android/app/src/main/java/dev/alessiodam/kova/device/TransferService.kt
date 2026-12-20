package dev.alessiodam.kova.device

import android.app.Notification
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import dev.alessiodam.kova.R
import dev.alessiodam.kova.device.notifications.TRANSFERS
import dev.alessiodam.kova.device.notifications.opening

private const val TRANSFER = 3
private const val TEXT = "text"

class TransferService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val text = intent?.getStringExtra(TEXT)
        if (text == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        try {
            val type = ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC
            ServiceCompat.startForeground(this, TRANSFER, notification(text), type)
        } catch (_: IllegalStateException) {
            stopSelf()
        }
        return START_NOT_STICKY
    }

    override fun onTimeout(startId: Int, fgsType: Int) = stopSelf()

    private fun notification(text: String): Notification =
        NotificationCompat.Builder(this, TRANSFERS)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle("Direct file transfer")
            .setContentText(text)
            .setContentIntent(opening(this, null))
            .setCategory(NotificationCompat.CATEGORY_PROGRESS)
            .setOngoing(true)
            .setShowWhen(false)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .build()

    companion object {
        fun show(context: Context, text: String?): Boolean {
            val intent = Intent(context, TransferService::class.java)
            if (text == null) {
                context.stopService(intent)
                return true
            }
            return try {
                context.startService(intent.putExtra(TEXT, text)) != null
            } catch (_: IllegalStateException) {
                false
            }
        }
    }
}
