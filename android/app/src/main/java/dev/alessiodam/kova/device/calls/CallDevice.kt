package dev.alessiodam.kova.device.calls

import android.Manifest.permission.RECORD_AUDIO
import android.annotation.SuppressLint
import android.app.ForegroundServiceStartNotAllowedException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.os.Build
import android.os.PowerManager
import android.util.Size
import dev.alessiodam.kova.core.CallState
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.ShareAudio
import dev.alessiodam.kova.core.ShareFrameRate
import dev.alessiodam.kova.core.ShareResolution
import dev.alessiodam.kova.core.ShareSettings
import java.util.concurrent.Executors
import kotlin.math.abs
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

private const val NEAR_EAR = "kova:near-ear"
private const val CLOCK_TOLERANCE_MS = 1000L
private val CameraSize = Size(1280, 720)
private val PhoneScreen = ShareSettings(
    source = null,
    resolution = ShareResolution.P720,
    frameRate = ShareFrameRate.FPS30,
    audio = ShareAudio.Off,
    hardwareEncoding = false,
)

class CallDevice(
    private val context: Context,
    private val client: ClientInterface,
    scope: CoroutineScope,
) {
    private val sound = CallSound(context)
    private val soundThread = Executors.newSingleThreadExecutor()
    private val camera = CameraSender(context) { client.setCamera(false) }
    private val screen = ScreenSender(context) { client.setScreenShare(null) }
    private val routes = AudioRoutes(context, ::interrupted)
    private val front = MutableStateFlow(true)
    private var shown: RunningCall? = null
    private var deafened = false
    private var deafenedHere = false

    @SuppressLint("WakelockTimeout")
    private val nearEar = context.getSystemService(PowerManager::class.java)
        .newWakeLock(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK, NEAR_EAR)
        .apply { setReferenceCounted(false) }

    val routing = routes.routing
    val frontCamera = front.asStateFlow()

    init {
        scope.launch { routes.routing.collect { watchEar() } }
    }

    fun update(state: CallState?, title: String) {
        val before = shown
        if (state == null) {
            if (before != null) end()
            return
        }
        deafened = state.deafened
        val connectedAt = state.connectedAt?.let { System.currentTimeMillis() - it.toLong() }
        val call = RunningCall(
            roomId = state.roomId,
            title = title,
            muted = state.muted,
            camera = state.camera,
            screen = state.screenShare != null,
            connectedAt = steady(before?.connectedAt, connectedAt),
        )
        if (call == before) return
        shown = call
        showService(call)
        if (before == null) {
            routes.start(loud = state.camera)
            startSound()
        }
        if (call.camera != (before?.camera == true)) {
            if (call.camera) camera.start(front.value, CameraSize) else camera.stop()
            watchEar()
        }
        if (!call.screen && before?.screen == true) screen.stop()
    }

    fun shareScreen(consent: Intent, soundWanted: Boolean) {
        val withSound = soundWanted &&
            context.checkSelfPermission(RECORD_AUDIO) == PERMISSION_GRANTED
        screen.allow(consent, withSound)
        val audio = if (withSound) ShareAudio.System else ShareAudio.Off
        client.setScreenShare(PhoneScreen.copy(audio = audio))
    }

    fun startScreen() = screen.start()

    fun microphoneAllowed() {
        if (shown == null) return
        startSound()
        shown?.let(::showService)
    }

    fun chooseRoute(kind: RouteKind) = routes.choose(kind)

    fun flipCamera() {
        front.value = !front.value
        if (shown?.camera == true) camera.start(front.value, CameraSize)
    }

    private fun startSound() = soundThread.execute(sound::start)

    private fun showService(call: RunningCall) {
        try {
            CallService.show(context, call)
        } catch (problem: IllegalStateException) {
            val refused = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
                problem is ForegroundServiceStartNotAllowedException
            if (!refused) throw problem
        }
    }

    private fun end() {
        shown = null
        deafenedHere = false
        camera.stop()
        screen.stop()
        soundThread.execute(sound::stop)
        routes.stop()
        watchEar()
        CallService.stop(context)
    }

    @SuppressLint("WakelockTimeout")
    private fun watchEar() {
        val near = shown?.camera == false &&
            routes.routing.value.chosen == RouteKind.EARPIECE
        if (near) nearEar.acquire() else if (nearEar.isHeld) nearEar.release()
    }

    private fun interrupted(lost: Boolean) {
        if (lost && !deafened) {
            deafenedHere = true
            client.setDeafened(true)
        } else if (!lost && deafenedHere) {
            deafenedHere = false
            client.setDeafened(false)
        }
    }
}

private fun steady(before: Long?, now: Long?): Long? =
    if (before != null && now != null && abs(before - now) < CLOCK_TOLERANCE_MS) before else now
