package dev.alessiodam.kova.state

import android.os.SystemClock
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.ClientInterface
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

private const val CHECK_EVERY_MS = 24 * 60 * 60 * 1000L

@Stable
class NewVersion(
    private val client: ClientInterface,
    private val preferences: Preferences,
    private val scope: CoroutineScope,
) {
    private var found by mutableStateOf<String?>(null)
    private var checkedAt: Long? = null
    val offered: String?
        get() = found?.takeIf {
            preferences.now.versionNotices && it != preferences.dismissedVersion
        }

    fun check() {
        val now = SystemClock.elapsedRealtime()
        val recent = checkedAt?.let { now - it < CHECK_EVERY_MS } == true
        if (recent || !preferences.now.versionNotices) return
        checkedAt = now
        scope.launch { client.newerVersion()?.let { found = it } }
    }

    fun dismiss() {
        found?.let(preferences::dismissVersion)
    }
}
