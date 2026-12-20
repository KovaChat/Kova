package dev.alessiodam.kova

import android.app.PictureInPictureParams
import android.content.Intent
import android.content.pm.PackageManager.FEATURE_PICTURE_IN_PICTURE
import android.os.Bundle
import android.util.Rational
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.compositionContext
import androidx.compose.ui.platform.createLifecycleAwareWindowRecomposer
import dev.alessiodam.kova.device.notifications.placeIn
import dev.alessiodam.kova.theme.KovaTheme
import dev.alessiodam.kova.ui.MotionScale

private const val LOGIN_SCHEME = "com.github.alessiodam.kova"
private val SmallShape = Rational(3, 4)

class MainActivity : ComponentActivity() {
    private val kova get() = application as KovaApplication

    override fun onCreate(savedInstanceState: Bundle?) {
        val bars = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
        enableEdgeToEdge(bars, bars)
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) {
            take(intent)
        }
        addOnPictureInPictureModeChangedListener { kova.state?.call?.small = it.isInPictureInPictureMode }
        val motion = MotionScale { kova.preferences.now.animations }
        window.decorView.compositionContext =
            window.decorView.createLifecycleAwareWindowRecomposer(motion, lifecycle)
        setContent {
            KovaTheme(kova.type) {
                var choosingLook by rememberSaveable { mutableStateOf(false) }
                when {
                    kova.preferences.crashReports == null -> ConsentScreen(kova::openInBrowser) {
                        kova.answerCrashReports(it)
                        choosingLook = true
                    }
                    choosingLook -> LookScreen(kova.preferences) { choosingLook = false }
                    else -> AppScreen(kova.state, kova.device, kova.startProblem)
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        take(intent)
    }

    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        val call = kova.state?.call ?: return
        val video = call.state?.let { it.videos.isNotEmpty() && it.screenShare == null } == true
        if (call.open && video && packageManager.hasSystemFeature(FEATURE_PICTURE_IN_PICTURE)) {
            enterPictureInPictureMode(
                PictureInPictureParams.Builder().setAspectRatio(SmallShape).build(),
            )
        }
    }

    override fun onStart() {
        super.onStart()
        kova.shown()
    }

    override fun onStop() {
        kova.hidden()
        super.onStop()
    }

    private fun take(intent: Intent) {
        placeIn(intent)?.let(kova::openRoom)
        val address = intent.data ?: return
        if (intent.action == Intent.ACTION_VIEW && address.scheme == LOGIN_SCHEME) {
            kova.browserReturned(address.toString())
        }
    }
}
