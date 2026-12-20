package dev.alessiodam.kova.device.calls

import android.Manifest.permission.CAMERA
import android.Manifest.permission.RECORD_AUDIO
import android.app.Notification
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.Person
import androidx.core.app.ServiceCompat
import dev.alessiodam.kova.R
import dev.alessiodam.kova.device.kova
import dev.alessiodam.kova.device.notifications.Place
import dev.alessiodam.kova.device.notifications.RUNNING_CALL
import dev.alessiodam.kova.device.notifications.opening

private const val CALL = 2
private const val ROOM = "room"
private const val TITLE = "title"
private const val MUTED = "muted"
private const val CAMERA_ON = "camera"
private const val SCREEN_ON = "screen"
private const val CONNECTED_AT = "connected-at"

data class RunningCall(
    val roomId: String,
    val title: String,
    val muted: Boolean,
    val camera: Boolean,
    val screen: Boolean,
    val connectedAt: Long?,
)

class CallService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val call = intent?.let(::callIn)
        if (call == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        val types = types(call)
        if (call.screen) {
            try {
                run(call, types or ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION)
            } catch (_: SecurityException) {
                run(call, types)
            }
            kova.startScreen()
        } else {
            run(call, types)
        }
        return START_NOT_STICKY
    }

    private fun run(call: RunningCall, types: Int) =
        ServiceCompat.startForeground(this, CALL, notification(call), types)

    private fun types(call: RunningCall): Int {
        var types = ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            if (may(RECORD_AUDIO)) types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
            if (call.camera && may(CAMERA)) {
                types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA
            }
        }
        return types
    }

    private fun may(permission: String) = checkSelfPermission(permission) == PERMISSION_GRANTED

    private fun notification(call: RunningCall): Notification {
        val person = Person.Builder().setName(call.title).setImportant(true).build()
        val hangUp = pending(this, CallAction.HANG_UP)
        val (label, action) = if (call.muted) {
            "Unmute" to CallAction.UNMUTE
        } else {
            "Mute" to CallAction.MUTE
        }
        return NotificationCompat.Builder(this, RUNNING_CALL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(call.title)
            .setContentText(status(call))
            .setStyle(NotificationCompat.CallStyle.forOngoingCall(person, hangUp))
            .addAction(0, label, pending(this, action))
            .setContentIntent(opening(this, Place(call.roomId, null)))
            .setCategory(NotificationCompat.CATEGORY_CALL)
            .setOngoing(true)
            .setUsesChronometer(call.connectedAt != null)
            .setShowWhen(call.connectedAt != null)
            .setWhen(call.connectedAt ?: 0)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .build()
    }

    companion object {
        fun show(context: Context, call: RunningCall) {
            val intent = Intent(context, CallService::class.java)
                .putExtra(ROOM, call.roomId)
                .putExtra(TITLE, call.title)
                .putExtra(MUTED, call.muted)
                .putExtra(CAMERA_ON, call.camera)
                .putExtra(SCREEN_ON, call.screen)
                .putExtra(CONNECTED_AT, call.connectedAt ?: 0)
            context.startForegroundService(intent)
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, CallService::class.java))
        }
    }
}

private fun status(call: RunningCall) = when {
    call.connectedAt == null -> "Connecting"
    call.screen -> "You share your screen"
    else -> "In a call"
}

private fun callIn(intent: Intent): RunningCall? {
    val roomId = intent.getStringExtra(ROOM) ?: return null
    return RunningCall(
        roomId = roomId,
        title = intent.getStringExtra(TITLE).orEmpty(),
        muted = intent.getBooleanExtra(MUTED, false),
        camera = intent.getBooleanExtra(CAMERA_ON, false),
        screen = intent.getBooleanExtra(SCREEN_ON, false),
        connectedAt = intent.getLongExtra(CONNECTED_AT, 0).takeIf { it > 0 },
    )
}
