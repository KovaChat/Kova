package dev.alessiodam.kith.settings

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.semantics
import dev.alessiodam.kith.compose.copyForUpload
import dev.alessiodam.kith.core.RecoveryStatus
import dev.alessiodam.kith.core.SecurityCommand
import dev.alessiodam.kith.device.media.saveForUser
import dev.alessiodam.kith.state.AppState
import dev.alessiodam.kith.state.Overlay
import dev.alessiodam.kith.theme.LocalType
import dev.alessiodam.kith.theme.Palette
import dev.alessiodam.kith.theme.Sizes
import dev.alessiodam.kith.ui.SwitchRow
import dev.alessiodam.kith.ui.Text
import java.io.File
import kotlinx.coroutines.launch

private const val KEY_FILE = "kith-keys.txt"
private const val RESET_WARNING =
    "Only do this if you have no other device and no recovery key. Messages you can't read now stay unreadable for good, and people you talk to need to verify you again."

@Composable
fun EncryptionPage(state: AppState, back: () -> Unit) {
    val model = state.settings
    val client = state.client
    val locked = model.recovery == RecoveryStatus.INCOMPLETE ||
        model.recovery == RecoveryStatus.UNVERIFIED
    DisposableEffect(model) {
        model.encryptionOpen = true
        onDispose {
            model.encryptionOpen = false
            model.unlockProblem = null
            model.hideKey()
        }
    }
    SettingsPage(
        "Encryption",
        "Keep your encrypted messages readable on every device you log in to.",
        back,
    ) {
        Group("Status") { StatusRows(model, locked) }
        Group("Actions") {
            RecoveryActions(state)
            ActionRow(
                "Verify this device",
                "Unlock your messages without a key by scanning a code or comparing emoji with another device where you are logged in.",
                "Verify",
                { client.security(SecurityCommand.VerifyOwnDevice(null)) },
            )
            if (model.keySaved == true) {
                ActionRow(
                    "Show recovery key",
                    "Shows the key saved on this phone, so you can copy it somewhere safe.",
                    "Show",
                    {
                        model.expectKey(KeyPlace.Show)
                        client.security(SecurityCommand.ShowRecoveryKey)
                    },
                )
            }
            KeyBlock(state, KeyPlace.Show)
        }
        MessageKeys(state)
        Group("Advanced") {
            model.verifiedOnly?.let { on ->
                SwitchRow(
                    "Only send to verified devices",
                    on,
                    { client.security(SecurityCommand.SetVerifiedOnly(it)) },
                    detail = "Encrypted messages only go to devices their owner has verified. Turn this off if you need to reach an old app or a bot. Kith reconnects when you change it.",
                )
            }
            if (model.recovery == RecoveryStatus.ENABLED) {
                MakeRow(
                    state,
                    KeyPlace.Change,
                    "Change recovery key",
                    "Makes a new key and saves it on this phone. The old key stops working.",
                    "Change",
                ) { client.security(SecurityCommand.ChangeRecoveryKey) }
            }
            KeyBlock(state, KeyPlace.Change)
            ActionRow(
                "Reset encryption",
                "Last resort when you have no other device and no recovery key. Messages you could not read before stay unreadable.",
                if (model.making == KeyPlace.Reset) WORKING else "Reset",
                state::askReset,
                danger = true,
                enabled = model.making == null,
            )
            KeyBlock(state, KeyPlace.Reset)
        }
    }
}

fun AppState.askReset() {
    overlay = Overlay.Confirm(
        "Reset encryption?",
        "Reset encryption",
        RESET_WARNING,
        danger = true,
    ) {
        settings.make(KeyPlace.Reset) {
            client.security(SecurityCommand.ResetEncryption(null))
        }
    }
}

@Composable
private fun StatusRows(model: SettingsModel, locked: Boolean) {
    val device = model.devices?.firstOrNull { it.current }
    Status("This device", device?.verified, "Verified", "Not verified")
    Status(
        "Cross-signing",
        if (model.recovery == RecoveryStatus.UNKNOWN) null else !locked,
        "Ready",
        "Locked on this device",
    )
    Status(
        "Recovery",
        if (model.recovery == RecoveryStatus.UNKNOWN) null else model.recovery == RecoveryStatus.ENABLED,
        "Set up",
        when (model.recovery) {
            RecoveryStatus.INCOMPLETE -> "Set up, needs your key here"
            RecoveryStatus.UNFINISHED -> "Not fully saved"
            else -> "Not set up"
        },
    )
    Status("Recovery key on this phone", model.keySaved, "Saved", "Not saved")
    Status("Key backup", model.keyBackup, "On", "Off")
}

@Composable
private fun Status(title: String, good: Boolean?, yes: String, no: String) {
    FlowRow(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = Sizes.FieldPadding, vertical = Sizes.Gap)
            .semantics(mergeDescendants = true) {},
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(title, Modifier.padding(end = Sizes.Padding))
        Text(
            when (good) {
                null -> "Checking"
                true -> yes
                false -> no
            },
            style = LocalType.current.label,
            color = if (good == false) Palette.Error else Palette.TextSecondary,
        )
    }
}

@Composable
private fun RecoveryActions(state: AppState) {
    when (state.settings.recovery) {
        RecoveryStatus.INCOMPLETE -> UnlockKey(state)
        RecoveryStatus.ENABLED -> if (state.settings.keySaved == false) AddKey(state)
        RecoveryStatus.DISABLED -> MakeRow(
            state,
            KeyPlace.SetUp,
            "Set up recovery",
            "Makes a recovery key so you can read your messages on new devices. The key is kept on this phone.",
            "Set up",
            primary = true,
        ) { state.client.enableRecovery() }
        RecoveryStatus.UNFINISHED -> MakeRow(
            state,
            KeyPlace.SetUp,
            "Finish setting up recovery",
            "This device can read your messages, but your key backup is not fully saved in recovery. This saves it again with a new recovery key.",
            "Finish",
            primary = true,
        ) { state.client.security(SecurityCommand.ChangeRecoveryKey) }
        else -> Unit
    }
    KeyBlock(state, KeyPlace.SetUp)
}

@Composable
private fun MakeRow(
    state: AppState,
    place: KeyPlace,
    title: String,
    detail: String,
    action: String,
    primary: Boolean = false,
    onMake: () -> Unit,
) {
    val model = state.settings
    ActionRow(
        title,
        detail,
        if (model.making == place) WORKING else action,
        { model.make(place, onMake) },
        primary = primary,
        enabled = model.making == null,
    )
}

@Composable
private fun MessageKeys(state: AppState) {
    val client = state.client
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val importer = rememberLauncherForActivityResult(OpenDocument()) { address: Uri? ->
        if (address != null) {
            scope.launch {
                val path = copyForUpload(context, address) ?: return@launch
                state.overlay = Overlay.Asked(
                    Form(
                        "Import keys",
                        "Enter the passphrase the file was saved with.",
                        "Import",
                        listOf(Input("Passphrase", true)),
                    ) { values, _ ->
                        client.security(SecurityCommand.ImportKeys(path, values[0]))
                    },
                )
            }
        }
    }
    Group("Message keys") {
        val on = state.settings.keyBackup == true
        ActionRow(
            "Key backup",
            "Keeps your message keys on your homeserver, encrypted, so new devices can read older messages.",
            if (on) "Turn off" else "Turn on",
            {
                if (on) {
                    state.overlay = Overlay.Confirm(
                        "Turn off key backup?",
                        "Turn off",
                        "The backup is deleted from your homeserver. New devices can't read your older messages without it.",
                        danger = true,
                    ) { client.security(SecurityCommand.SetKeyBackup(false)) }
                } else {
                    state.settings.expectKey(KeyPlace.Backup)
                    client.security(SecurityCommand.SetKeyBackup(true))
                }
            },
            danger = on,
        )
        KeyBlock(state, KeyPlace.Backup)
        ActionRow(
            "Export keys",
            "Saves your message keys to a file, protected with a passphrase.",
            "Export",
            {
                state.overlay = Overlay.Asked(
                    Form(
                        "Export your keys",
                        "The file can decrypt your messages. The passphrase protects it, and you need it to import the file.",
                        "Export",
                        listOf(Input("Passphrase", true), Input("Passphrase again", true)),
                        repeats = true,
                    ) { values, _ ->
                        val file = File(context.cacheDir, KEY_FILE)
                        file.delete()
                        state.settings.onKeysExported = {
                            state.launch {
                                saveForUser(context, file, KEY_FILE)
                                file.delete()
                            }
                        }
                        client.security(SecurityCommand.ExportKeys(file.path, values[0]))
                    },
                )
            },
        )
        ActionRow(
            "Import keys",
            "Reads a key file from Kith, Element or another Matrix app.",
            "Import",
            { importer.launch(arrayOf("*/*")) },
        )
    }
}
