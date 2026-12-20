package dev.alessiodam.kova.device.calls

import android.Manifest.permission.RECORD_AUDIO
import android.app.KeyguardManager
import android.content.Intent
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.lifecycle.lifecycleScope
import dev.alessiodam.kova.core.IncomingCall
import dev.alessiodam.kova.device.kova
import dev.alessiodam.kova.device.notifications.Place
import dev.alessiodam.kova.device.notifications.opening
import dev.alessiodam.kova.state.LocalAvatars
import dev.alessiodam.kova.state.LocalPreferences
import dev.alessiodam.kova.theme.KovaTheme
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

class IncomingCallActivity : ComponentActivity() {
    private var unlocking = false
    private val askMicrophone = registerForActivityResult(RequestPermission()) { answer() }

    override fun onCreate(savedInstanceState: Bundle?) {
        val bars = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
        enableEdgeToEdge(bars, bars)
        super.onCreate(savedInstanceState)
        setShowWhenLocked(true)
        setTurnScreenOn(true)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        if (savedInstanceState == null) act(intent)
        lifecycleScope.launch {
            kova.incomingCall.first { it == null }
            if (!unlocking) finish()
        }
        setContent {
            val call by kova.incomingCall.collectAsState()
            KovaTheme(kova.type) {
                CompositionLocalProvider(
                    LocalAvatars provides kova.avatars,
                    LocalPreferences provides kova.preferences,
                ) {
                    call?.let {
                        IncomingCallScreen(it, ::decline) { askMicrophone.launch(RECORD_AUDIO) }
                    }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        act(intent)
    }

    private fun act(intent: Intent) {
        if (intent.action == ANSWER) askMicrophone.launch(RECORD_AUDIO)
    }

    private fun decline() = kova.withClient { it.declineCall() }

    private fun answer() {
        val call: IncomingCall = kova.incomingCall.value ?: return finish()
        kova.withClient { it.answerCall() }
        val room = opening(this, Place(call.roomId, null))
        val keyguard = getSystemService(KeyguardManager::class.java)
        if (!keyguard.isKeyguardLocked) {
            room.send()
            return
        }
        unlocking = true
        keyguard.requestDismissKeyguard(
            this,
            object : KeyguardManager.KeyguardDismissCallback() {
                override fun onDismissSucceeded() {
                    room.send()
                    finish()
                }

                override fun onDismissCancelled() = finish()

                override fun onDismissError() = finish()
            },
        )
    }

    companion object {
        const val ANSWER = "dev.alessiodam.kova.ANSWER_CALL"
    }
}
