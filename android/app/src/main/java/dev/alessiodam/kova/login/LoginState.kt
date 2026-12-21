package dev.alessiodam.kova.login

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import dev.alessiodam.kova.chat.trimmed
import dev.alessiodam.kova.core.ClientInterface
import dev.alessiodam.kova.core.LoginMethods

private const val PASSWORDS_DIFFER = "The two passwords are not the same."
private const val RESET_DONE = "Your password is changed. Log in with the new one."

const val SUGGESTED_HOMESERVER = "unredacted.org"
val SuggestedHomeserverRules = listOf(
    "Rules" to "https://unredacted.org/services/si/matrix/#:~:text=Chat%20service%20rules",
    "Terms of service" to "https://unredacted.org/terms-of-service/",
    "Privacy policy" to "https://unredacted.org/privacy-policy/",
)

val LoginMethods.takesNewAccounts get() = registration || oauth

enum class LoginPage { Welcome, LogIn, Register, Reset }

enum class LoginBusy { No, Waiting, Browser }

data class DeviceCode(val code: String, val url: String, val fullUrl: String?)

data class EndedSession(val userId: String, val again: Boolean)

@Stable
class LoginState(
    private val client: ClientInterface,
    ended: EndedSession? = null,
    homeserverOfSession: String? = null,
) {
    val homeserver = TextFieldState("matrix.org")
    val user = TextFieldState()
    val password = TextFieldState()
    val repeat = TextFieldState()
    val email = TextFieldState()
    val icons = mutableStateMapOf<String, ImageBitmap>()
    var page by mutableStateOf(if (ended == null) LoginPage.Welcome else LoginPage.LogIn)
        private set
    var busy by mutableStateOf(LoginBusy.No)
        private set
    var methods by mutableStateOf<LoginMethods?>(null)
        private set
    var code by mutableStateOf<DeviceCode?>(null)
        private set
    var ended by mutableStateOf(ended)
        private set
    var notice by mutableStateOf<String?>(null)
        private set
    var error by mutableStateOf<String?>(null)
        private set
    var withPassword by mutableStateOf(false)
    var logOutDevices by mutableStateOf(true)

    val again get() = ended?.again == true
    val goesBack get() = page != LoginPage.Welcome && (ended == null || methods != null || code != null)
    val onSuggested get() = methods?.homeserver.let { it == null || it == SUGGESTED_HOMESERVER }

    init {
        if (ended != null && !ended.again) {
            notice =
                "You are logged out of ${ended.userId}. The homeserver ended this session."
        } else if (ended != null && homeserverOfSession != null) {
            busy = LoginBusy.Waiting
            client.discoverLogin(homeserverOfSession)
        }
    }

    fun failed(message: String) {
        error = message
        busy = LoginBusy.No
        code = null
    }

    fun passwordReset() {
        show(LoginPage.LogIn)
        notice = RESET_DONE
    }

    fun discovered(found: LoginMethods) {
        if (page == LoginPage.Welcome) {
            return
        }
        found.providers.mapNotNull { it.icon }
            .filter { it.key !in icons }
            .forEach { client.loadLoginIcon(found.homeserver, it) }
        withPassword = !found.ssoPreferred
        methods = found
        busy = LoginBusy.No
        if (page == LoginPage.Register && !found.takesNewAccounts) {
            page = LoginPage.LogIn
            error = "${found.homeserver} takes no new accounts right now. Try another homeserver."
        }
    }

    fun showCode(shown: DeviceCode) {
        code = shown
    }

    fun show(next: LoginPage) {
        page = next
        notice = null
        error = null
        busy = LoginBusy.No
        password.clearText()
        repeat.clearText()
    }

    fun back() {
        when {
            code != null || busy != LoginBusy.No && methods != null -> cancel()
            methods == null || page == LoginPage.Register && onSuggested -> welcome()
            page != LoginPage.LogIn -> show(LoginPage.LogIn)
            else -> changeHomeserver()
        }
    }

    fun changeHomeserver() {
        cancel()
        methods = null
        ended = null
        show(LoginPage.LogIn)
    }

    fun welcome() {
        changeHomeserver()
        page = LoginPage.Welcome
    }

    fun knowMatrix() {
        if (busy == LoginBusy.No) {
            show(LoginPage.LogIn)
        }
    }

    fun cancel() {
        code = null
        if (busy != LoginBusy.No) {
            client.cancelLogin()
            busy = LoginBusy.No
        }
    }

    fun submitCode() = whenIdle { methods ->
        client.loginWithCode(methods.homeserver)
        busy = LoginBusy.Waiting
    }

    fun submitQrCode() = whenIdle { methods -> client.loginWithQrCode(methods.homeserver) }

    fun submitBrowser(provider: String?) = whenIdle { methods ->
        val server = methods.homeserver
        val registers = page == LoginPage.Register
        when {
            again && provider != null -> client.loginAgainSso(provider)
            again -> client.loginAgainOauth()
            registers && provider != null -> client.registerSso(server, provider)
            registers -> client.registerOauth(server)
            provider != null -> client.loginSso(server, provider)
            else -> client.loginOauth(server)
        }
        busy = LoginBusy.Browser
    }

    fun submit() {
        if (busy != LoginBusy.No) {
            return
        }
        notice = null
        val server = methods?.homeserver
        error = when {
            server == null -> discover()
            page == LoginPage.LogIn -> logIn(server)
            page == LoginPage.Register -> register(server)
            else -> reset(server)
        }
        if (error == null) {
            busy = LoginBusy.Waiting
        }
    }

    fun registerAtSuggested() {
        if (busy != LoginBusy.No) {
            return
        }
        homeserver.setTextAndPlaceCursorAtEnd(SUGGESTED_HOMESERVER)
        page = LoginPage.Register
        submit()
    }

    private fun whenIdle(act: (LoginMethods) -> Unit) {
        val found = methods
        if (found != null && busy == LoginBusy.No) {
            error = null
            act(found)
        }
    }

    private fun discover(): String? {
        val typed = homeserver.trimmed()
        if (typed.isEmpty()) {
            return "Fill in the homeserver."
        }
        client.discoverLogin(typed)
        return null
    }

    private fun logIn(server: String): String? {
        val secret = password.text.toString()
        val name = user.trimmed()
        return when {
            again && secret.isEmpty() -> "Fill in the password."
            again -> null.also { client.loginAgain(secret) }
            name.isEmpty() || secret.isEmpty() -> "Fill in the username or email address, and the password."
            else -> null.also { client.login(server, name, secret) }
        }
    }

    private fun newPasswordProblem(): String? = when {
        password.text.isEmpty() -> "Fill in a password."
        !password.text.contentEquals(repeat.text) -> PASSWORDS_DIFFER
        else -> null
    }

    private fun register(server: String): String? {
        val name = user.trimmed()
        if (name.isEmpty()) {
            return "Pick a username."
        }
        return newPasswordProblem().also { problem ->
            if (problem == null) {
                client.register(server, name, password.text.toString())
            }
        }
    }

    private fun reset(server: String): String? {
        val address = email.trimmed()
        if (address.isEmpty()) {
            return "Fill in the email address."
        }
        return newPasswordProblem().also { problem ->
            if (problem == null) {
                client.resetPassword(server, address, password.text.toString(), logOutDevices)
            }
        }
    }
}
