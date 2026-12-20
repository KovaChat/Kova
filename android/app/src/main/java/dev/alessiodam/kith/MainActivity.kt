package dev.alessiodam.kith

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
import dev.alessiodam.kith.device.notifications.placeIn
import dev.alessiodam.kith.theme.KithTheme
import dev.alessiodam.kith.ui.MotionScale

private const val LOGIN_SCHEME = "com.github.alessiodam.kith"
private val SmallShape = Rational(3, 4)

class MainActivity : ComponentActivity() {
    private val kith get() = application as KithApplication

    override fun onCreate(savedInstanceState: Bundle?) {
        val bars = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
        enableEdgeToEdge(bars, bars)
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) {
            take(intent)
        }
        addOnPictureInPictureModeChangedListener { kith.state?.call?.small = it.isInPictureInPictureMode }
        val motion = MotionScale { kith.preferences.now.animations }
        window.decorView.compositionContext =
            window.decorView.createLifecycleAwareWindowRecomposer(motion, lifecycle)
        setContent {
            KithTheme(kith.type) {
                var choosingLook by rememberSaveable { mutableStateOf(false) }
                when {
                    kith.preferences.crashReports == null -> ConsentScreen(kith::openInBrowser) {
                        kith.answerCrashReports(it)
                        choosingLook = true
                    }
                    choosingLook -> LookScreen(kith.preferences) { choosingLook = false }
                    else -> AppScreen(kith.state, kith.device, kith.startProblem)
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
        val call = kith.state?.call ?: return
        val video = call.state?.let { it.videos.isNotEmpty() && it.screenShare == null } == true
        if (call.open && video && packageManager.hasSystemFeature(FEATURE_PICTURE_IN_PICTURE)) {
            enterPictureInPictureMode(
                PictureInPictureParams.Builder().setAspectRatio(SmallShape).build(),
            )
        }
    }

    override fun onStart() {
        super.onStart()
        kith.shown()
    }

    override fun onStop() {
        kith.hidden()
        super.onStop()
    }

    private fun take(intent: Intent) {
        placeIn(intent)?.let(kith::openRoom)
        val address = intent.data ?: return
        if (intent.action == Intent.ACTION_VIEW && address.scheme == LOGIN_SCHEME) {
            kith.browserReturned(address.toString())
        }
    }
}
