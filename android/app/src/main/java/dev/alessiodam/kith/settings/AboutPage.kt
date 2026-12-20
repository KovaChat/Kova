package dev.alessiodam.kith.settings

import android.os.Build
import androidx.compose.runtime.Composable
import dev.alessiodam.kith.BuildConfig
import dev.alessiodam.kith.core.buildCommit
import dev.alessiodam.kith.device.modelName
import dev.alessiodam.kith.device.systemName
import dev.alessiodam.kith.state.AppState
import dev.alessiodam.kith.state.openLink
import dev.alessiodam.kith.ui.Button
import dev.alessiodam.kith.ui.ButtonKind
import dev.alessiodam.kith.ui.ListRow

const val SOURCE = "https://github.com/KithApp/kith"
const val NEW_BUG = "$SOURCE/issues/new?template=bug.yml"
private const val UNKNOWN = "Unknown"

private fun facts(state: AppState): List<Pair<String, String>> {
    val details = state.settings.details
    val homeserver = if (details == null) {
        "Asking your homeserver"
    } else {
        details.serverSoftware ?: UNKNOWN
    }
    return listOf(
        "Version" to "${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE}), " +
            "${BuildConfig.BUILD_TYPE} build",
        "Commit" to buildCommit(),
        "System" to "$systemName, security patch ${Build.VERSION.SECURITY_PATCH}",
        "Phone" to "$modelName, ${Build.SUPPORTED_ABIS.firstOrNull()}",
        "Push" to when {
            !state.push.available -> "Not in this build"
            state.push.failed -> "Google's push service doesn't answer"
            state.preferences.now.push -> "On"
            else -> "Off"
        },
        "Homeserver" to homeserver,
    )
}

fun report(facts: List<Pair<String, String>>) =
    facts.joinToString("\n") { (label, value) -> "$label: $value" }

@Composable
fun AboutPage(state: AppState, back: () -> Unit) = SettingsPage(
    "About",
    "What a bug report needs to know about your Kith.",
    back,
) {
    val facts = facts(state)
    Button("Copy all", { state.copy(report(facts)) })
    Button("Report a bug", { state.openLink(NEW_BUG) }, kind = ButtonKind.Quiet)
    Button("Source code", { state.openLink(SOURCE) }, kind = ButtonKind.Quiet)
    Group("This Kith") {
        facts.forEach { (label, value) -> ListRow(label, detail = value) }
    }
}
