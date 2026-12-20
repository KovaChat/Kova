package dev.alessiodam.kova.device.calls

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import androidx.annotation.RequiresApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

enum class RouteKind { BLUETOOTH, WIRED, EARPIECE, SPEAKER }

data class AudioRoute(val kind: RouteKind, val name: String)

data class AudioRouting(val routes: List<AudioRoute>, val chosen: RouteKind?)

class AudioRoutes(context: Context, private val interrupted: (Boolean) -> Unit) {
    private val manager = context.getSystemService(AudioManager::class.java)
    private val handler = Handler(Looper.getMainLooper())
    private val current = MutableStateFlow(AudioRouting(emptyList(), null))
    private var wished: RouteKind? = null
    private var running = false
    val routing = current.asStateFlow()

    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
        .setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_VOICE_COMMUNICATION)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                .build(),
        )
        .setOnAudioFocusChangeListener(::focusChanged, handler)
        .build()

    private val devices = object : AudioDeviceCallback() {
        override fun onAudioDevicesAdded(added: Array<out AudioDeviceInfo>) {
            if (added.any { routeKind(it.type)?.isHeadset == true }) wished = null
            apply()
        }

        override fun onAudioDevicesRemoved(removed: Array<out AudioDeviceInfo>) = apply()
    }

    fun start(loud: Boolean) {
        if (running) return
        running = true
        wished = if (loud) RouteKind.SPEAKER.takeIf { headset() == null } else null
        manager.mode = AudioManager.MODE_IN_COMMUNICATION
        manager.requestAudioFocus(focus)
        manager.registerAudioDeviceCallback(devices, handler)
        apply()
    }

    fun stop() {
        if (!running) return
        running = false
        manager.unregisterAudioDeviceCallback(devices)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            manager.clearCommunicationDevice()
        } else {
            useOldRoute(RouteKind.EARPIECE)
        }
        manager.abandonAudioFocusRequest(focus)
        manager.mode = AudioManager.MODE_NORMAL
        current.value = AudioRouting(emptyList(), null)
    }

    fun choose(kind: RouteKind) {
        wished = kind
        apply()
    }

    private fun focusChanged(change: Int) {
        when (change) {
            AudioManager.AUDIOFOCUS_GAIN -> interrupted(false)
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> interrupted(true)
        }
    }

    private fun headset() = available().keys.firstOrNull { it.isHeadset }

    private fun apply() {
        if (!running) return
        val available = available()
        val kind = wished?.takeIf(available::containsKey)
            ?: headset()
            ?: RouteKind.EARPIECE.takeIf(available::containsKey)
            ?: RouteKind.SPEAKER
        val device = available[kind]
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            if (device != null && manager.communicationDevice?.id != device.id) use(device)
        } else {
            useOldRoute(kind)
        }
        val routes = available.map { (kind, device) ->
            AudioRoute(kind, device.productName.toString())
        }
        current.value = AudioRouting(routes, kind)
    }

    private fun available(): Map<RouteKind, AudioDeviceInfo> {
        val devices = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            manager.availableCommunicationDevices
        } else {
            manager.getDevices(AudioManager.GET_DEVICES_OUTPUTS).toList()
        }
        return devices
            .mapNotNull { device -> routeKind(device.type)?.let { it to device } }
            .distinctBy { it.first }
            .sortedBy { it.first }
            .toMap()
    }

    @RequiresApi(Build.VERSION_CODES.S)
    private fun use(device: AudioDeviceInfo) {
        manager.setCommunicationDevice(device)
    }

    @Suppress("DEPRECATION")
    private fun useOldRoute(kind: RouteKind) {
        manager.isSpeakerphoneOn = kind == RouteKind.SPEAKER
        val bluetooth = kind == RouteKind.BLUETOOTH
        if (manager.isBluetoothScoOn != bluetooth) {
            if (bluetooth) manager.startBluetoothSco() else manager.stopBluetoothSco()
            manager.isBluetoothScoOn = bluetooth
        }
    }
}

private val RouteKind.isHeadset get() = this == RouteKind.BLUETOOTH || this == RouteKind.WIRED

private fun routeKind(type: Int): RouteKind? = when (type) {
    AudioDeviceInfo.TYPE_BLUETOOTH_SCO,
    AudioDeviceInfo.TYPE_BLE_HEADSET,
    AudioDeviceInfo.TYPE_HEARING_AID,
    -> RouteKind.BLUETOOTH
    AudioDeviceInfo.TYPE_WIRED_HEADSET,
    AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
    AudioDeviceInfo.TYPE_USB_HEADSET,
    -> RouteKind.WIRED
    AudioDeviceInfo.TYPE_BUILTIN_EARPIECE -> RouteKind.EARPIECE
    AudioDeviceInfo.TYPE_BUILTIN_SPEAKER -> RouteKind.SPEAKER
    else -> null
}
