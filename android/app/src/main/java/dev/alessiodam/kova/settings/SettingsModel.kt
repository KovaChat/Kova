package dev.alessiodam.kova.settings

import android.os.SystemClock
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.alessiodam.kova.core.AccountDetails
import dev.alessiodam.kova.core.AccountEvent
import dev.alessiodam.kova.core.AccountInfo
import dev.alessiodam.kova.core.AdminEvent
import dev.alessiodam.kova.core.AdminUser
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.Device
import dev.alessiodam.kova.core.EmailAddress
import dev.alessiodam.kova.core.EmailEvent
import dev.alessiodam.kova.core.IdentityEvent
import dev.alessiodam.kova.core.IdentityServer
import dev.alessiodam.kova.core.LoginCode
import dev.alessiodam.kova.core.Policies
import dev.alessiodam.kova.core.Problem
import dev.alessiodam.kova.core.QrLoginEvent
import dev.alessiodam.kova.core.RecoveryStatus
import dev.alessiodam.kova.core.SecurityCommand
import dev.alessiodam.kova.core.SecurityEvent
import dev.alessiodam.kova.core.StorageProtection
import dev.alessiodam.kova.core.Verification
import dev.alessiodam.kova.core.VerificationStage
import dev.alessiodam.kova.ui.Toasts

@Stable
class SettingsModel(
    private val client: ClientInterface,
    private val toasts: Toasts,
    private val failed: (Problem) -> Unit,
) {
    var accounts by mutableStateOf(emptyList<AccountInfo>())
    var active by mutableStateOf<String?>(null)
    var devices by mutableStateOf<List<Device>?>(null)
        private set
    var keySaved by mutableStateOf<Boolean?>(null)
        private set
    var keyBackup by mutableStateOf<Boolean?>(null)
        private set
    var verifiedOnly by mutableStateOf<Boolean?>(null)
        private set
    var recovery by mutableStateOf(RecoveryStatus.UNKNOWN)
    var recoveryKey by mutableStateOf<String?>(null)
        private set
    var keyPlace by mutableStateOf(KeyPlace.Show)
        private set
    var making by mutableStateOf<KeyPlace?>(null)
    var encryptionOpen by mutableStateOf(false)
    var hasRelay by mutableStateOf<Boolean?>(null)
    var unlocking by mutableStateOf(false)
    var unlockProblem by mutableStateOf<String?>(null)
    var details by mutableStateOf<AccountDetails?>(null)
        private set
    var protection by mutableStateOf<StorageProtection?>(null)
    var identity by mutableStateOf<IdentityServer?>(null)
        private set
    var isAdmin by mutableStateOf(false)
        private set
    var admin by mutableStateOf<AdminUser?>(null)
        private set
    var policies by mutableStateOf<Policies?>(null)
    var verification by mutableStateOf<Verification?>(null)
    var qrOffered by mutableStateOf(false)
        private set
    var qr by mutableStateOf<QrLoginEvent?>(null)
    var loginCode by mutableStateOf<ShownCode?>(null)
        private set
    private var wantsLoginCode = false
    var emails by mutableStateOf<List<EmailAddress>?>(null)
        private set
    val bridges = BridgesModel(client, failed)
    var onKeysExported: (() -> Unit)? = null

    fun account(event: AccountEvent) {
        when (event) {
            is AccountEvent.Details -> details = event.value
            AccountEvent.PasswordChanged -> toasts.info("Your password is changed.")
            else -> Unit
        }
    }

    fun admin(event: AdminEvent) {
        when (event) {
            is AdminEvent.User -> admin = event.value
            is AdminEvent.Failed -> failed(event.value)
            is AdminEvent.Status -> isAdmin = event.value
        }
    }

    fun identity(event: IdentityEvent) {
        when (event) {
            is IdentityEvent.Server -> identity = event.value
            is IdentityEvent.Published ->
                toasts.info("People can find you with ${contactText(event.value)} now.")
            is IdentityEvent.Unpublished ->
                toasts.info("${contactText(event.value)} is no longer on the identity server.")
            is IdentityEvent.EmailInvited -> toasts.info("Invited ${event.email}.")
            is IdentityEvent.PhoneInvited -> toasts.info("Invited ${event.phone}.")
            is IdentityEvent.Failed -> failed(event.value)
        }
    }

    fun recovered(problem: Problem?) {
        unlocking = false
        unlockProblem = problem?.let { "That key didn't work. Check it and try again. (${it.message})" }
    }

    fun expectKey(place: KeyPlace) {
        recoveryKey = null
        keyPlace = place
    }

    fun make(place: KeyPlace, request: () -> Unit) {
        if (making == null) {
            expectKey(place)
            making = place
            request()
        }
    }

    fun keyArrived(key: String) {
        recoveryKey = key
        making = null
    }

    fun hideKey() {
        recoveryKey = null
    }

    fun security(event: SecurityEvent) {
        when (event) {
            is SecurityEvent.Devices -> devices = event.value
            is SecurityEvent.LoginCode -> loginCodeArrived(event.value)
            is SecurityEvent.Keys -> {
                keySaved = event.saved
                keyBackup = event.backup
                verifiedOnly = event.verifiedOnly
            }
            is SecurityEvent.SavedKey -> {
                event.value?.let(::keyArrived)
                if (event.value == null) {
                    toasts.error("No recovery key is saved on this phone.")
                }
            }
            is SecurityEvent.QrLoginOffered -> qrOffered = event.value
            is SecurityEvent.Verification -> verificationChanged(event.value)
            is SecurityEvent.SignedOut -> client.security(SecurityCommand.LoadDevices)
            SecurityEvent.KeysExported -> {
                onKeysExported?.invoke()
                onKeysExported = null
                toasts.info("Your keys are in Download/Kova. Keep the file and its passphrase safe.")
            }
            is SecurityEvent.KeysImported -> toasts.info(
                when {
                    event.total == 0u -> "The file has no keys in it."
                    event.imported == 0u -> "You already had all the keys in this file."
                    else -> "Imported ${event.imported} of ${event.total} keys."
                },
            )
            is SecurityEvent.ScanFrame -> Unit
            is SecurityEvent.Failed -> failed(event.value)
        }
    }

    fun emails(event: EmailEvent) = when (event) {
        is EmailEvent.Addresses -> emails = event.value
        is EmailEvent.Failed -> failed(event.value)
    }

    fun makeLoginCode() {
        wantsLoginCode = true
        client.security(SecurityCommand.MakeLoginCode)
    }

    fun hideLoginCode() {
        loginCode = null
    }

    fun forgetLoginCode() {
        wantsLoginCode = false
        hideLoginCode()
    }

    private fun loginCodeArrived(made: LoginCode) {
        if (wantsLoginCode) {
            val lasts = made.expiresInMs.coerceAtMost(Int.MAX_VALUE.toULong()).toLong()
            loginCode = ShownCode(made.code, SystemClock.elapsedRealtime() + lasts)
        }
        wantsLoginCode = false
    }

    private fun verificationChanged(next: Verification) {
        val known = verification
        val incoming = next.stage is VerificationStage.Incoming
        when {
            known == null || known.id == next.id -> {
                val ended = next.stage is VerificationStage.Cancelled &&
                    (known == null || known.stage is VerificationStage.Incoming)
                verification = if (ended) null else next
            }
            incoming || known.stage is VerificationStage.Done ||
                known.stage is VerificationStage.Cancelled -> verification = next
        }
    }
}
