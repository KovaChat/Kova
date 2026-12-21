package dev.alessiodam.kova

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.semantics.clearAndSetSemantics
import dev.alessiodam.kova.calls.CallScreen
import dev.alessiodam.kova.calls.CallSlot
import dev.alessiodam.kova.calls.LocalCall
import dev.alessiodam.kova.core.ServerSupport
import dev.alessiodam.kova.device.DeviceEvents
import dev.alessiodam.kova.login.AuthDialog
import dev.alessiodam.kova.login.AuthPage
import dev.alessiodam.kova.login.LockedAccountScreen
import dev.alessiodam.kova.login.LoginScreen
import dev.alessiodam.kova.login.PageIntro
import dev.alessiodam.kova.login.UnlockScreen
import dev.alessiodam.kova.security.QrLoginPrompt
import dev.alessiodam.kova.settings.BridgePrompt
import dev.alessiodam.kova.security.VerificationPrompt
import dev.alessiodam.kova.settings.RecoveryKeyPrompt
import dev.alessiodam.kova.state.AppState
import dev.alessiodam.kova.state.LocalAvatars
import dev.alessiodam.kova.state.LocalBlocks
import dev.alessiodam.kova.state.LocalEmojiImages
import dev.alessiodam.kova.state.LocalPeople
import dev.alessiodam.kova.state.LocalPictures
import dev.alessiodam.kova.state.LocalPreferences
import dev.alessiodam.kova.state.LocalPreviews
import dev.alessiodam.kova.state.Overlay
import dev.alessiodam.kova.state.Screen
import dev.alessiodam.kova.state.openLink
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.ui.LocalWorking
import dev.alessiodam.kova.ui.Running
import dev.alessiodam.kova.ui.ToastHost
import dev.alessiodam.kova.ui.WorkingLine

@Composable
fun AppScreen(state: AppState?, device: DeviceEvents?, problem: String?) {
    Box(
        Modifier
            .fillMaxSize()
            .background(Palette.Background),
    ) {
        if (problem != null) {
            AuthPage { PageIntro("Kova couldn't start", problem) }
        }
        if (state != null) {
            val links = remember(state) {
                object : UriHandler {
                    override fun openUri(uri: String) = state.openLink(uri)
                }
            }
            CompositionLocalProvider(
                LocalAvatars provides state.avatars,
                LocalPictures provides state.pictures,
                LocalEmojiImages provides state.emoji.images,
                LocalPreviews provides state.previews,
                LocalPreferences provides state.preferences,
                LocalPeople provides state.people,
                LocalUriHandler provides links,
                LocalCall provides state.call,
                LocalBlocks provides state.blocks,
                LocalWorking provides state.working?.let { work ->
                    Running(
                        work.label,
                        work.sinceMs.toLong(),
                        state.client::cancelWork.takeIf { work.canCancel },
                    )
                },
            ) {
                Shown(state, device)
                WorkingLine()
                val settings = state.settings
                settings.recoveryKey?.takeIf { !settings.encryptionOpen }?.let { RecoveryKeyPrompt(state, it) }
                settings.verification?.let { VerificationPrompt(state, it) }
                settings.qr?.let { QrLoginPrompt(state, it, state.screen is Screen.Login) }
                settings.bridges.opened?.let { BridgePrompt(settings.bridges, it) }
                state.auth?.let { AuthDialog(it, state::answerAuth) }
            }
            ToastHost(
                state.toasts,
                Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .imePadding(),
            )
        }
    }
}

@Composable
private fun Shown(state: AppState, device: DeviceEvents?) {
    when (val screen = state.screen) {
        Screen.Starting -> Unit
        is Screen.Login -> {
            LoginScreen(
                screen.state,
                onScan = { state.overlay = Overlay.ScanToLogIn },
                onBack = if (state.canGoBack) state::goBack else null,
            )
            Overlays(state)
        }
        is Screen.Unlock -> UnlockScreen(state.client, screen.refusals)
        is Screen.Chats -> if (state.locked) {
            LockedAccountScreen(contactLines(state.support), state.client::logout)
        } else {
            val full = state.call.state != null && (state.call.open || state.call.small)
            CallSlot(state, device, full) {
                Box(if (full) Modifier.clearAndSetSemantics {} else Modifier) { ChatsScreen(state) }
                if (full && device != null) {
                    CallScreen(state, device.calls)
                }
            }
            Overlays(state)
        }
    }
}

fun contactLines(support: ServerSupport?): List<String> {
    val people = support?.contacts.orEmpty().mapNotNull { contact ->
        val address = contact.matrixId ?: contact.email ?: return@mapNotNull null
        val role = when (contact.role.substringAfterLast('.')) {
            "admin" -> "Admin"
            "security" -> "Security"
            else -> "Contact"
        }
        "$role: $address"
    }
    return people + listOfNotNull(support?.page)
}
