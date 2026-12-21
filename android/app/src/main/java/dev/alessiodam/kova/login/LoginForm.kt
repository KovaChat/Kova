package dev.alessiodam.kova.login

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.sp
import dev.alessiodam.kova.core.LoginMethods
import dev.alessiodam.kova.core.LoginProvider
import dev.alessiodam.kova.theme.LocalType
import dev.alessiodam.kova.theme.Palette
import dev.alessiodam.kova.theme.Shapes
import dev.alessiodam.kova.theme.Sizes
import dev.alessiodam.kova.ui.Button
import dev.alessiodam.kova.ui.ButtonKind
import dev.alessiodam.kova.ui.Field
import dev.alessiodam.kova.ui.Keyboards
import dev.alessiodam.kova.ui.SecretField
import dev.alessiodam.kova.ui.SwitchRow
import dev.alessiodam.kova.ui.Text

private val CodeSize = 32.sp

@Composable
fun LoginForm(state: LoginState, onScan: () -> Unit) {
    val methods = state.methods
    val code = state.code
    when {
        code != null -> CodeCard(code)
        state.page == LoginPage.Welcome -> Welcome(state)
        methods == null && state.page == LoginPage.Register -> Submit(state, "Try again")
        methods == null && state.again -> Submit(state, "Asking your homeserver")
        methods == null -> {
            val discover = discoverWithAccess(state)
            Labeled("Homeserver") {
                Field(
                    state.homeserver,
                    "matrix.org",
                    keyboard = Keyboards.Url,
                    onDone = discover,
                    enabled = state.busy == LoginBusy.No,
                )
            }
            Submit(state, "Continue", discover)
            if (!state.again) {
                Button("Scan a QR code", onScan, Modifier.fillMaxWidth())
            }
        }
        state.page == LoginPage.LogIn -> LogInForm(state, methods)
        state.page == LoginPage.Register -> RegisterForm(state, methods)
        else -> ResetForm(state)
    }
}

@Composable
private fun Welcome(state: LoginState) {
    Start(
        "I'm new to Matrix",
        "Create a free account. It takes a minute.",
        state::registerAtSuggested,
    )
    Start(
        "I already know Matrix",
        "Log in, or pick a homeserver yourself.",
        state::knowMatrix,
    )
}

@Composable
private fun Start(title: String, hint: String, onClick: () -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .clip(Shapes.Small)
            .background(Palette.Field)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(Sizes.Padding),
        verticalArrangement = Arrangement.spacedBy(Sizes.Gap / 2),
    ) {
        Text(title, style = LocalType.current.title)
        Text(hint, color = Palette.Muted)
    }
}

@Composable
private fun LogInForm(state: LoginState, methods: LoginMethods) {
    if (methods.oauth) {
        BrowserButton(state, "Continue in your browser", null)
    } else {
        methods.providers.forEach { BrowserButton(state, "Continue with ${it.name}", it) }
    }
    if (methods.deviceCode && !state.again) {
        Button(
            "Log in with a code",
            state::submitCode,
            Modifier.fillMaxWidth(),
            enabled = state.busy == LoginBusy.No,
        )
    }
    if (methods.qrCode && !state.again) {
        Button(
            "Log in with a QR code",
            state::submitQrCode,
            Modifier.fillMaxWidth(),
            enabled = state.busy == LoginBusy.No,
        )
    }
    if (methods.password && state.withPassword) {
        if (!state.again) {
            UserField("Username or email address", state.user, ContentType.Username)
        }
        PasswordField("Password", state.password, ContentType.Password, state::submit)
        Submit(state, "Log in")
    }
    if (!methods.password && !methods.oauth && methods.providers.isEmpty()) {
        Problem("This homeserver has no login method Kova can use.")
    }
}

@Composable
private fun RegisterForm(state: LoginState, methods: LoginMethods) {
    if (methods.oauth) {
        BrowserButton(state, "Create an account in your browser", null)
        return
    }
    methods.providers.forEach { BrowserButton(state, "Sign up with ${it.name}", it) }
    UserField("Username", state.user, ContentType.NewUsername)
    PasswordField("Password", state.password, ContentType.NewPassword)
    PasswordField("Password again", state.repeat, ContentType.NewPassword, state::submit)
    if (methods.homeserver == SUGGESTED_HOMESERVER) {
        HomeserverRules()
    }
    Submit(state, "Create account")
}

@Composable
private fun HomeserverRules() {
    Text(
        "$SUGGESTED_HOMESERVER has its own rules. Read them before you create an account.",
        color = Palette.Muted,
    )
    FlowRow(horizontalArrangement = Arrangement.spacedBy(Sizes.Padding)) {
        SuggestedHomeserverRules.forEach { (label, url) -> PageLink(label, url) }
    }
}

@Composable
private fun ResetForm(state: LoginState) {
    Labeled("Email") {
        Field(
            state.email,
            "The email address of your account",
            Modifier.semantics { contentType = ContentType.EmailAddress },
            keyboard = Keyboards.Email,
        )
    }
    PasswordField("New password", state.password, ContentType.NewPassword)
    PasswordField("New password again", state.repeat, ContentType.NewPassword, state::submit)
    SwitchRow("Log out all other devices", state.logOutDevices, { state.logOutDevices = it })
    Submit(state, "Send the link")
}

@Composable
private fun UserField(title: String, user: TextFieldState, type: ContentType) {
    Labeled(title) {
        Field(
            user,
            "Like alice",
            Modifier.semantics { contentType = type },
            keyboard = Keyboards.Name,
        )
    }
}

@Composable
private fun PasswordField(
    title: String,
    password: TextFieldState,
    type: ContentType,
    onDone: (() -> Unit)? = null,
) {
    Labeled(title) {
        SecretField(password, title, Modifier.semantics { contentType = type }, onDone)
    }
}

@Composable
private fun Submit(state: LoginState, label: String, onClick: () -> Unit = state::submit) {
    Button(
        if (state.busy == LoginBusy.Waiting) "One moment" else label,
        onClick,
        Modifier.fillMaxWidth(),
        kind = ButtonKind.Primary,
        enabled = state.busy == LoginBusy.No,
    )
}

@Composable
private fun BrowserButton(state: LoginState, label: String, provider: LoginProvider?) {
    val waiting = state.busy == LoginBusy.Browser
    val plain = state.methods?.password == true && state.withPassword
    val picture = provider?.icon?.let { state.icons[it.key] }
    Button(
        if (waiting) "Finish in your browser" else label,
        { state.submitBrowser(provider?.id) },
        Modifier.fillMaxWidth(),
        kind = if (plain) ButtonKind.Plain else ButtonKind.Primary,
        enabled = !waiting,
        leading = picture?.let { { Image(it, null, Modifier.size(Sizes.Icon)) } },
    )
}

@Composable
private fun CodeCard(code: DeviceCode) {
    val links = LocalUriHandler.current
    SelectionContainer {
        Text(
            code.code,
            Modifier
                .fillMaxWidth()
                .clip(Shapes.Small)
                .background(Palette.Field)
                .padding(Sizes.Padding),
            style = LocalType.current.code.copy(fontSize = CodeSize),
            color = Palette.TextBright,
            align = TextAlign.Center,
        )
    }
    Text("Open ${code.url} on any device.")
    code.fullUrl?.let { url ->
        Button("Open it on this phone", { links.openUri(url) }, Modifier.fillMaxWidth())
    }
}

@Composable
fun Labeled(title: String, content: @Composable () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(Sizes.Gap)) {
        Text(title, style = LocalType.current.label)
        content()
    }
}
