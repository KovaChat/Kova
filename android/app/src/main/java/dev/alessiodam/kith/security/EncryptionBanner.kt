package dev.alessiodam.kith.security

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import dev.alessiodam.kith.core.RecoveryStatus
import dev.alessiodam.kith.core.SecurityCommand
import dev.alessiodam.kith.settings.Section
import dev.alessiodam.kith.settings.askReset
import dev.alessiodam.kith.state.AppState
import dev.alessiodam.kith.state.Overlay
import dev.alessiodam.kith.state.Page
import dev.alessiodam.kith.theme.Icon
import dev.alessiodam.kith.theme.Icons
import dev.alessiodam.kith.theme.Palette
import dev.alessiodam.kith.theme.Sizes
import dev.alessiodam.kith.ui.Button
import dev.alessiodam.kith.ui.ButtonKind
import dev.alessiodam.kith.ui.Glyph
import dev.alessiodam.kith.ui.Prompt
import dev.alessiodam.kith.ui.Text

private const val UNVERIFIED =
    "Your encrypted messages are locked on this device. Open Kith or another Matrix app on a device where you are already logged in, and confirm this one there. Lost every other device? Reset encryption as a last resort."

private class Banner(val color: Color, val icon: Icon, val text: String, val action: String)

private fun bannerOf(recovery: RecoveryStatus) = when (recovery) {
    RecoveryStatus.INCOMPLETE -> Banner(
        Palette.Error,
        Icons.ShieldAlert,
        "This device can't read your encrypted messages yet. Messages may look broken until you unlock them.",
        "Unlock messages",
    )
    RecoveryStatus.UNVERIFIED -> Banner(
        Palette.Error,
        Icons.ShieldAlert,
        "This device isn't verified, so it can't read your encrypted messages. Messages may look broken until you verify it.",
        "Verify this device",
    )
    RecoveryStatus.DISABLED -> Banner(
        Palette.Idle,
        Icons.ShieldLock,
        "Recovery isn't set up. If you lose this device, you lose your encrypted messages.",
        "Set up recovery",
    )
    RecoveryStatus.ENABLED, RecoveryStatus.UNFINISHED, RecoveryStatus.UNKNOWN -> null
}

fun AppState.openEncryption() {
    when (rooms.view.recovery) {
        RecoveryStatus.INCOMPLETE -> page = Page.Settings(Section.Encryption)
        RecoveryStatus.UNVERIFIED -> overlay = Overlay.Unverified
        RecoveryStatus.DISABLED -> client.enableRecovery()
        RecoveryStatus.ENABLED, RecoveryStatus.UNFINISHED, RecoveryStatus.UNKNOWN -> Unit
    }
}

fun AppState.promptEncryption() {
    val locked = rooms.view.recovery == RecoveryStatus.INCOMPLETE ||
        rooms.view.recovery == RecoveryStatus.UNVERIFIED
    if (locked && !encryptionPrompted && overlay == null && settings.verification == null) {
        encryptionPrompted = true
        openEncryption()
    }
}

@Composable
fun EncryptionBanner(recovery: RecoveryStatus, onOpen: () -> Unit) {
    val banner = bannerOf(recovery) ?: return
    Column(
        Modifier
            .fillMaxWidth()
            .background(banner.color)
            .statusBarsPadding()
            .padding(horizontal = Sizes.Padding, vertical = Sizes.Gap),
        verticalArrangement = Arrangement.spacedBy(Sizes.Gap),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(Sizes.FieldPadding),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Glyph(banner.icon, color = Palette.OnAccent)
            Text(banner.text, color = Palette.OnAccent)
        }
        Button(banner.action, onOpen, Modifier.align(Alignment.End), kind = ButtonKind.Banner)
    }
}

@Composable
fun UnverifiedPrompt(state: AppState, onClose: () -> Unit) = Prompt(
    "Verify this device",
    "Verify with another device",
    {
        onClose()
        state.client.security(SecurityCommand.VerifyOwnDevice(null))
    },
    onClose,
    hint = UNVERIFIED,
    cancel = null,
) {
    Button(
        "Reset encryption",
        {
            onClose()
            state.askReset()
        },
        Modifier.align(Alignment.End),
        kind = ButtonKind.Danger,
    )
}
